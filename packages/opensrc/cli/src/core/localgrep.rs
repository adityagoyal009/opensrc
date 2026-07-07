use std::fs;
use std::path::Path;

use crate::core::error::Result;

/// Files larger than this are skipped (and counted in `GrepStats::skipped`).
const MAX_FILE_SIZE: u64 = 5 * 1024 * 1024;
const BINARY_SNIFF_BYTES: usize = 8192;

pub struct GrepOptions {
    /// Lines of context captured around each match.
    pub context: usize,
    /// Lowercased extensions without the dot; empty = all files.
    pub extensions: Vec<String>,
    /// Glob filters; globs without `/` match the file name, others the relative path.
    pub globs: Vec<String>,
    /// Emit at most one match per file.
    pub files_only: bool,
}

pub struct GrepMatch {
    pub rel_path: String,
    pub line: usize,
    pub text: String,
    pub before: Vec<(usize, String)>,
    pub after: Vec<(usize, String)>,
}

#[derive(Debug, Default)]
pub struct GrepStats {
    pub files_scanned: u64,
    pub files_matched: u64,
    pub matches_found: u64,
    pub skipped: u64,
    pub truncated: bool,
}

struct CompiledGlob {
    regex: regex::Regex,
    against_name: bool,
}

/// Translates a glob (`*`, `**`, `?`) into an anchored regex over `/`-separated paths.
pub(crate) fn glob_to_regex(glob: &str) -> String {
    let mut re = String::from("^");
    let mut chars = glob.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' => {
                if chars.peek() == Some(&'*') {
                    chars.next();
                    if chars.peek() == Some(&'/') {
                        chars.next();
                        re.push_str("(?:.*/)?");
                    } else {
                        re.push_str(".*");
                    }
                } else {
                    re.push_str("[^/]*");
                }
            }
            '?' => re.push_str("[^/]"),
            c if "\\.+()[]{}^$|".contains(c) => {
                re.push('\\');
                re.push(c);
            }
            c => re.push(c),
        }
    }
    re.push('$');
    re
}

struct TreeGrep<'a> {
    pattern: &'a regex::Regex,
    opts: &'a GrepOptions,
    globs: Vec<CompiledGlob>,
    budget: Option<u64>,
    stats: GrepStats,
}

/// Regex-searches every text file under `root`, streaming matches to `on_match`.
/// `budget` caps the number of emitted matches (None = unlimited); when it runs
/// out, `stats.truncated` is set. `.git` directories and symlinks are skipped;
/// binary and oversized files are skipped and counted.
pub fn grep_tree(
    root: &Path,
    pattern: &regex::Regex,
    opts: &GrepOptions,
    budget: Option<u64>,
    on_match: &mut dyn FnMut(GrepMatch),
) -> Result<GrepStats> {
    let globs = opts
        .globs
        .iter()
        .map(|g| {
            regex::Regex::new(&glob_to_regex(g))
                .map(|regex| CompiledGlob {
                    regex,
                    against_name: !g.contains('/'),
                })
                .map_err(|e| crate::core::error::Error::Other(format!("Invalid glob \"{g}\": {e}")))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut walker = TreeGrep {
        pattern,
        opts,
        globs,
        budget,
        stats: GrepStats::default(),
    };
    walker.walk(root, root, on_match)?;
    Ok(walker.stats)
}

impl TreeGrep<'_> {
    fn exhausted(&self) -> bool {
        self.budget == Some(0)
    }

    fn walk(&mut self, dir: &Path, root: &Path, on_match: &mut dyn FnMut(GrepMatch)) -> Result<()> {
        let Ok(read_dir) = fs::read_dir(dir) else {
            self.stats.skipped += 1;
            return Ok(());
        };

        let mut entries: Vec<_> = read_dir.filter_map(|e| e.ok()).collect();
        entries.sort_by_key(|e| e.file_name());

        for entry in entries {
            if self.exhausted() {
                self.stats.truncated = true;
                return Ok(());
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let path = entry.path();
            if file_type.is_dir() {
                if entry.file_name() == ".git" {
                    continue;
                }
                self.walk(&path, root, on_match)?;
            } else if file_type.is_file() {
                self.scan_file(&path, root, on_match);
            }
        }
        Ok(())
    }

    fn scan_file(&mut self, path: &Path, root: &Path, on_match: &mut dyn FnMut(GrepMatch)) {
        let rel_path = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        if !self.opts.extensions.is_empty() {
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !self.opts.extensions.contains(&ext) {
                return;
            }
        }
        if !self.globs.is_empty()
            && !self.globs.iter().any(|g| {
                g.regex.is_match(if g.against_name {
                    &file_name
                } else {
                    &rel_path
                })
            })
        {
            return;
        }

        if let Ok(meta) = path.metadata() {
            if meta.len() > MAX_FILE_SIZE {
                self.stats.skipped += 1;
                return;
            }
        }
        let Ok(bytes) = fs::read(path) else {
            self.stats.skipped += 1;
            return;
        };
        if bytes[..bytes.len().min(BINARY_SNIFF_BYTES)].contains(&0) {
            self.stats.skipped += 1;
            return;
        }

        self.stats.files_scanned += 1;
        let content = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = content.lines().collect();

        let mut matched_file = false;
        for (idx, line) in lines.iter().enumerate() {
            if self.exhausted() {
                self.stats.truncated = true;
                break;
            }
            if !self.pattern.is_match(line) {
                continue;
            }

            matched_file = true;
            let context = self.opts.context;
            let before = lines[idx.saturating_sub(context)..idx]
                .iter()
                .enumerate()
                .map(|(i, l)| (idx.saturating_sub(context) + i + 1, l.to_string()))
                .collect();
            let after_end = (idx + 1 + context).min(lines.len());
            let after = lines[idx + 1..after_end]
                .iter()
                .enumerate()
                .map(|(i, l)| (idx + 2 + i, l.to_string()))
                .collect();

            on_match(GrepMatch {
                rel_path: rel_path.clone(),
                line: idx + 1,
                text: line.to_string(),
                before,
                after,
            });
            self.stats.matches_found += 1;
            if let Some(ref mut budget) = self.budget {
                *budget -= 1;
            }
            if self.opts.files_only {
                break;
            }
        }
        if matched_file {
            self.stats.files_matched += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use regex::RegexBuilder;
    use std::path::PathBuf;

    fn fixture(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("opensrc_grep_test_{name}"));
        let _ = fs::remove_dir_all(&root);
        for (rel, content) in files {
            let path = root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, content).unwrap();
        }
        root
    }

    fn collect(
        root: &Path,
        pattern: &str,
        ignore_case: bool,
        opts: &GrepOptions,
        budget: Option<u64>,
    ) -> (Vec<GrepMatch>, GrepStats) {
        let regex = RegexBuilder::new(pattern)
            .case_insensitive(ignore_case)
            .build()
            .unwrap();
        let mut matches = Vec::new();
        let stats = grep_tree(root, &regex, opts, budget, &mut |m| matches.push(m)).unwrap();
        (matches, stats)
    }

    fn default_opts() -> GrepOptions {
        GrepOptions {
            context: 0,
            extensions: vec![],
            globs: vec![],
            files_only: false,
        }
    }

    #[test]
    fn test_basic_match_with_line_numbers() {
        let root = fixture("basic", &[("a.ts", b"foo bar\nbaz\nfoo again\n" as &[u8])]);
        let (matches, stats) = collect(&root, "foo", false, &default_opts(), None);
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].line, 1);
        assert_eq!(matches[1].line, 3);
        assert_eq!(matches[1].text, "foo again");
        assert_eq!(stats.files_matched, 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_case_insensitive() {
        let root = fixture("icase", &[("a.ts", b"FOO\nbar\n" as &[u8])]);
        let (matches, _) = collect(&root, "foo", true, &default_opts(), None);
        assert_eq!(matches.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_extension_filter() {
        let root = fixture(
            "ext",
            &[
                ("a.ts", b"needle\n" as &[u8]),
                ("b.rs", b"needle\n" as &[u8]),
            ],
        );
        let mut opts = default_opts();
        opts.extensions = vec!["rs".to_string()];
        let (matches, _) = collect(&root, "needle", false, &opts, None);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].rel_path, "b.rs");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_glob_name_only_and_path() {
        let root = fixture(
            "glob",
            &[
                ("src/deep/a.ts", b"needle\n" as &[u8]),
                ("src/b.ts", b"needle\n" as &[u8]),
                ("other/c.ts", b"needle\n" as &[u8]),
                ("src/d.rs", b"needle\n" as &[u8]),
            ],
        );

        let mut opts = default_opts();
        opts.globs = vec!["*.ts".to_string()];
        let (matches, _) = collect(&root, "needle", false, &opts, None);
        assert_eq!(matches.len(), 3, "name-only glob matches .ts anywhere");

        opts.globs = vec!["src/**/*.ts".to_string()];
        let (matches, _) = collect(&root, "needle", false, &opts, None);
        let mut paths: Vec<_> = matches.iter().map(|m| m.rel_path.clone()).collect();
        paths.sort();
        assert_eq!(paths, vec!["src/b.ts", "src/deep/a.ts"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_binary_and_oversized_skipped() {
        let big = vec![b'a'; (MAX_FILE_SIZE + 1) as usize];
        let root = fixture(
            "skip",
            &[
                ("bin.dat", b"nee\0dle\n" as &[u8]),
                ("big.txt", big.as_slice()),
                ("ok.txt", b"needle\n" as &[u8]),
            ],
        );
        let (matches, stats) = collect(&root, "needle", false, &default_opts(), None);
        assert_eq!(matches.len(), 1);
        assert_eq!(stats.skipped, 2);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_budget_truncation() {
        let root = fixture("budget", &[("a.txt", b"x\nx\nx\nx\nx\n" as &[u8])]);
        let (matches, stats) = collect(&root, "x", false, &default_opts(), Some(2));
        assert_eq!(matches.len(), 2);
        assert!(stats.truncated);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_context_capture() {
        let root = fixture("ctx", &[("a.txt", b"one\ntwo\nhit\nfour\nfive\n" as &[u8])]);
        let mut opts = default_opts();
        opts.context = 2;
        let (matches, _) = collect(&root, "hit", false, &opts, None);
        assert_eq!(matches.len(), 1);
        assert_eq!(
            matches[0].before,
            vec![(1, "one".to_string()), (2, "two".to_string())]
        );
        assert_eq!(
            matches[0].after,
            vec![(4, "four".to_string()), (5, "five".to_string())]
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_files_only_single_match_per_file() {
        let root = fixture(
            "fonly",
            &[("a.txt", b"x\nx\nx\n" as &[u8]), ("b.txt", b"x\n" as &[u8])],
        );
        let mut opts = default_opts();
        opts.files_only = true;
        let (matches, stats) = collect(&root, "x", false, &opts, None);
        assert_eq!(matches.len(), 2);
        assert_eq!(stats.files_matched, 2);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_git_dir_skipped() {
        let root = fixture(
            "git",
            &[
                (".git/config", b"needle\n" as &[u8]),
                ("a.txt", b"needle\n" as &[u8]),
            ],
        );
        let (matches, _) = collect(&root, "needle", false, &default_opts(), None);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].rel_path, "a.txt");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_glob_to_regex() {
        assert_eq!(glob_to_regex("*.ts"), "^[^/]*\\.ts$");
        assert_eq!(glob_to_regex("src/**/*.ts"), "^src/(?:.*/)?[^/]*\\.ts$");
        assert_eq!(glob_to_regex("a?c"), "^a[^/]c$");
    }
}
