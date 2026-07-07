use std::time::Instant;

use crate::core::error::Result;
use crate::core::search::{qualifier, search_code, SEARCH_RESULT_CAP};

pub struct SearchCodeArgs {
    pub query: String,
    pub limit: u32,
    pub language: Option<String>,
    pub repos: Vec<String>,
    pub user: Option<String>,
    pub org: Option<String>,
    pub path: Option<String>,
    pub filename: Option<String>,
    pub extension: Option<String>,
    pub fetch: bool,
    pub fetch_limit: u32,
    pub json: bool,
}

pub fn run(args: SearchCodeArgs) -> Result<()> {
    let mut query = args.query.clone();
    if let Some(ref language) = args.language {
        query.push(' ');
        query.push_str(&qualifier("language", language));
    }
    for repo in &args.repos {
        query.push(' ');
        query.push_str(&qualifier("repo", repo));
    }
    if let Some(ref user) = args.user {
        query.push(' ');
        query.push_str(&qualifier("user", user));
    }
    if let Some(ref org) = args.org {
        query.push(' ');
        query.push_str(&qualifier("org", org));
    }
    if let Some(ref path) = args.path {
        query.push(' ');
        query.push_str(&qualifier("path", path));
    }
    if let Some(ref filename) = args.filename {
        query.push(' ');
        query.push_str(&qualifier("filename", filename));
    }
    if let Some(ref extension) = args.extension {
        query.push(' ');
        query.push_str(&qualifier("extension", extension));
    }

    let mut limit = args.limit;
    if limit > SEARCH_RESULT_CAP {
        eprintln!(
            "  ⚠ GitHub caps code search at {SEARCH_RESULT_CAP} results per query — clamping. \
             For exhaustive content search: opensrc grep <pattern> <repo...>"
        );
        limit = SEARCH_RESULT_CAP;
    }

    let started = Instant::now();
    let mut progress = |msg: &str| eprintln!("{msg}");
    let (total, hits) = search_code(&query, limit, &mut progress)?;

    if args.json {
        let out = serde_json::json!({ "total_count": total, "items": hits });
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        for hit in &hits {
            println!("{} › {}", hit.repo, hit.path);
            for fragment in &hit.fragments {
                for line in fragment.lines() {
                    let trimmed = line.trim_end();
                    if !trimmed.trim_start().is_empty() {
                        println!("    {trimmed}");
                    }
                }
            }
            println!();
        }
    }

    eprintln!(
        "{} of {} matching files in {:.1}s",
        hits.len(),
        total,
        started.elapsed().as_secs_f64()
    );
    if total > hits.len() as u32 {
        if total > SEARCH_RESULT_CAP {
            eprintln!(
                "  → GitHub only serves the first {SEARCH_RESULT_CAP}; for everything, fetch repos and run: opensrc grep <pattern> <repo...>"
            );
        } else {
            eprintln!("  → raise --limit to see the rest");
        }
    }

    if args.fetch {
        let mut names: Vec<String> = Vec::new();
        for hit in &hits {
            if !names.contains(&hit.repo) {
                names.push(hit.repo.clone());
            }
        }
        super::search::fetch_found(&names, args.fetch_limit);
    }

    Ok(())
}
