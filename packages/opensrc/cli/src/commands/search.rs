use std::time::Instant;

use crate::core::error::Result;
use crate::core::fetcher::ensure_cached;
use crate::core::search::{qualifier, search_repos, search_repos_all, RepoItem, SEARCH_RESULT_CAP};

pub struct SearchArgs {
    pub query: String,
    pub limit: u32,
    pub all: bool,
    pub language: Option<String>,
    pub user: Option<String>,
    pub org: Option<String>,
    pub topics: Vec<String>,
    pub min_stars: Option<u64>,
    pub sort: Option<String>,
    pub fetch: bool,
    pub fetch_limit: u32,
    pub json: bool,
}

pub fn run(args: SearchArgs) -> Result<()> {
    let mut query = args.query.clone();
    if let Some(ref language) = args.language {
        query.push(' ');
        query.push_str(&qualifier("language", language));
    }
    if let Some(ref user) = args.user {
        query.push(' ');
        query.push_str(&qualifier("user", user));
    }
    if let Some(ref org) = args.org {
        query.push(' ');
        query.push_str(&qualifier("org", org));
    }
    for topic in &args.topics {
        query.push(' ');
        query.push_str(&qualifier("topic", topic));
    }

    let started = Instant::now();
    let mut progress = |msg: &str| eprintln!("{msg}");
    let mut warn = |msg: &str| eprintln!("  ⚠ {msg}");

    let sharded = args.all || args.limit > SEARCH_RESULT_CAP;
    let (total, items) = if sharded {
        let limit = if args.all { u32::MAX } else { args.limit };
        search_repos_all(
            &query,
            args.min_stars.unwrap_or(0),
            limit,
            &mut progress,
            &mut warn,
        )?
    } else {
        if let Some(min_stars) = args.min_stars {
            query.push_str(&format!(" stars:>={min_stars}"));
        }
        let sort = args.sort.as_deref().filter(|s| *s != "best-match");
        search_repos(&query, sort, args.limit, &mut progress)?
    };

    if args.json {
        let out = serde_json::json!({ "total_count": total, "items": items });
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        for item in &items {
            println!("{}", format_repo_line(item));
        }
    }

    eprintln!(
        "\n{} of {} matching repos in {:.1}s",
        items.len(),
        total,
        started.elapsed().as_secs_f64()
    );
    if !sharded && total > items.len() as u32 {
        eprintln!(
            "  → raise --limit (sharding engages past {SEARCH_RESULT_CAP}) or pass --all for every match"
        );
    }

    if args.fetch {
        let names: Vec<String> = items.iter().map(|i| i.full_name.clone()).collect();
        fetch_found(&names, args.fetch_limit);
    }

    Ok(())
}

fn format_repo_line(item: &RepoItem) -> String {
    let language = item.language.as_deref().unwrap_or("-");
    let mut description = item
        .description
        .as_deref()
        .unwrap_or("")
        .replace(['\n', '\r'], " ");
    if description.chars().count() > 100 {
        description = format!("{}…", description.chars().take(99).collect::<String>());
    }
    let archived = if item.archived == Some(true) {
        " [archived]"
    } else {
        ""
    };
    format!(
        "{}  ★{}  {}{}  — {}",
        item.full_name, item.stargazers_count, language, archived, description
    )
}

/// Fetches search results into the local cache so they become greppable.
pub(crate) fn fetch_found(names: &[String], fetch_limit: u32) {
    let capped = (fetch_limit as usize).min(names.len());
    if capped < names.len() {
        eprintln!(
            "\nFetching first {capped} of {} repos (raise --fetch-limit for more)...",
            names.len()
        );
    } else {
        eprintln!("\nFetching {capped} repos into the cache...");
    }

    for name in &names[..capped] {
        match ensure_cached(name, ".", false) {
            Ok(outcome) => eprintln!(
                "  ✓ {}@{} ({})",
                outcome.name,
                outcome.version,
                outcome.path.display()
            ),
            Err(e) => eprintln!("  ✗ {name}: {e}"),
        }
    }
}
