use std::path::PathBuf;
use std::time::Instant;

use regex::RegexBuilder;

use crate::core::cache::{get_absolute_path, list_sources};
use crate::core::error::{Error, Result};
use crate::core::fetcher::ensure_cached;
use crate::core::localgrep::{grep_tree, GrepMatch, GrepOptions, GrepStats};

pub struct GrepArgs {
    pub pattern: String,
    pub specs: Vec<String>,
    pub ignore_case: bool,
    pub context: usize,
    pub ext: Option<String>,
    pub globs: Vec<String>,
    pub files_only: bool,
    pub max_matches: u64,
    pub cwd: Option<String>,
    pub quiet: bool,
    pub json: bool,
}

pub fn run(args: GrepArgs) -> Result<()> {
    let pattern = RegexBuilder::new(&args.pattern)
        .case_insensitive(args.ignore_case)
        .build()
        .map_err(|e| Error::Other(format!("Invalid regex \"{}\": {e}", args.pattern)))?;

    let opts = GrepOptions {
        context: args.context,
        extensions: args
            .ext
            .as_deref()
            .unwrap_or("")
            .split(',')
            .map(|e| e.trim().trim_start_matches('.').to_lowercase())
            .filter(|e| !e.is_empty())
            .collect(),
        globs: args.globs.clone(),
        files_only: args.files_only,
    };

    let started = Instant::now();
    let targets = resolve_targets(&args)?;

    let mut remaining = if args.max_matches == 0 {
        None
    } else {
        Some(args.max_matches)
    };
    let mut totals = GrepStats::default();
    let mut json_out: Vec<serde_json::Value> = Vec::new();

    for (label, root) in &targets {
        if remaining == Some(0) {
            totals.truncated = true;
            break;
        }

        let mut emit = |m: GrepMatch| {
            if args.json {
                if args.files_only {
                    json_out.push(serde_json::json!({
                        "source": label,
                        "path": m.rel_path,
                        "file": root.join(&m.rel_path),
                    }));
                } else {
                    json_out.push(serde_json::json!({
                        "source": label,
                        "path": m.rel_path,
                        "file": root.join(&m.rel_path),
                        "line": m.line,
                        "text": m.text,
                        "before": m.before,
                        "after": m.after,
                    }));
                }
            } else if args.files_only {
                println!("{label} {}", m.rel_path);
            } else {
                for (line, text) in &m.before {
                    println!("{label} {}:{line}- {text}", m.rel_path);
                }
                println!("{label} {}:{}: {}", m.rel_path, m.line, m.text);
                for (line, text) in &m.after {
                    println!("{label} {}:{line}- {text}", m.rel_path);
                }
                if args.context > 0 {
                    println!();
                }
            }
        };

        let stats = grep_tree(root, &pattern, &opts, remaining, &mut emit)?;

        if let Some(ref mut budget) = remaining {
            *budget = budget.saturating_sub(stats.matches_found);
        }
        totals.files_scanned += stats.files_scanned;
        totals.files_matched += stats.files_matched;
        totals.matches_found += stats.matches_found;
        totals.skipped += stats.skipped;
        totals.truncated |= stats.truncated;
    }

    if args.json {
        println!("{}", serde_json::to_string_pretty(&json_out)?);
    }

    eprintln!(
        "\n{} matches in {} files across {} sources ({} files scanned, {} skipped) in {:.1}s",
        totals.matches_found,
        totals.files_matched,
        targets.len(),
        totals.files_scanned,
        totals.skipped,
        started.elapsed().as_secs_f64()
    );
    if totals.truncated {
        eprintln!(
            "  ⚠ stopped at --max-matches {} — pass --max-matches 0 for unlimited",
            args.max_matches
        );
    }

    Ok(())
}

/// Resolves grep targets: explicit specs are fetched on cache miss; with no
/// specs the entire local cache is searched.
fn resolve_targets(args: &GrepArgs) -> Result<Vec<(String, PathBuf)>> {
    let mut targets: Vec<(String, PathBuf)> = Vec::new();

    if args.specs.is_empty() {
        let (packages, repos) = list_sources()?;
        if packages.is_empty() && repos.is_empty() {
            return Err(Error::Other(
                "Nothing to search: the cache is empty and no packages/repos were given.\n\
                 Usage: opensrc grep <pattern> <package|owner/repo>..."
                    .to_string(),
            ));
        }
        for pkg in packages {
            targets.push((
                format!("{}@{}", pkg.name, pkg.version),
                get_absolute_path(&pkg.path)?,
            ));
        }
        for repo in repos {
            targets.push((
                format!("{}@{}", repo.name, repo.version),
                get_absolute_path(&repo.path)?,
            ));
        }
        if !args.quiet {
            eprintln!("Searching all {} cached sources...", targets.len());
        }
    } else {
        for spec in &args.specs {
            let outcome = ensure_cached(spec, args.cwd.as_deref().unwrap_or("."), !args.quiet)?;
            targets.push((
                format!("{}@{}", outcome.name, outcome.version),
                outcome.path,
            ));
        }
    }

    Ok(targets)
}
