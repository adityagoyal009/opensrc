mod commands;
mod core;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "opensrc")]
#[command(about = "Fetch source code for packages to give coding agents deeper context")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Fetch source code for one or more packages or repos into the cache
    Fetch {
        /// Packages or repo specs (e.g., zod, pypi:requests, owner/repo)
        #[arg(required = true)]
        packages: Vec<String>,
        /// Working directory for lockfile version resolution
        #[arg(long)]
        cwd: Option<String>,
        /// Suppress progress output
        #[arg(long, short)]
        quiet: bool,
    },
    /// Print the absolute path to cached source (fetches on cache miss)
    Path {
        /// Packages or repo specs (e.g., zod, pypi:requests, owner/repo)
        #[arg(required = true)]
        packages: Vec<String>,
        /// Working directory for lockfile version resolution
        #[arg(long)]
        cwd: Option<String>,
        /// Show progress during fetch
        #[arg(long)]
        verbose: bool,
    },
    /// List all globally cached sources
    List {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Remove cached source code for packages or repos
    #[command(alias = "rm")]
    Remove {
        /// Packages or repos to remove
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// Search GitHub repositories (name, description, topics, readme)
    Search {
        /// Search query; may include raw GitHub qualifiers (e.g. "http client language:rust")
        #[arg(required = true)]
        query: Vec<String>,
        /// Maximum results (values above 1000 automatically engage sharding)
        #[arg(long, default_value_t = 30)]
        limit: u32,
        /// Enumerate every matching repo, bursting GitHub's 1000-result cap
        #[arg(long)]
        all: bool,
        /// Filter by primary language
        #[arg(long)]
        language: Option<String>,
        /// Filter by owner (user)
        #[arg(long)]
        user: Option<String>,
        /// Filter by organization
        #[arg(long)]
        org: Option<String>,
        /// Filter by topic (repeatable)
        #[arg(long)]
        topic: Vec<String>,
        /// Only repos with at least this many stars
        #[arg(long)]
        min_stars: Option<u64>,
        /// Sort order
        #[arg(long, value_parser = ["best-match", "stars", "forks", "updated"])]
        sort: Option<String>,
        /// Also fetch the found repos into the local cache
        #[arg(long)]
        fetch: bool,
        /// Max repos to fetch with --fetch
        #[arg(long, default_value_t = 50)]
        fetch_limit: u32,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Search code content across GitHub (needs auth; GitHub caps at 1000 — use grep for unlimited)
    SearchCode {
        /// Search query; may include raw GitHub qualifiers (e.g. "useSyncExternalStore repo:facebook/react")
        #[arg(required = true)]
        query: Vec<String>,
        /// Maximum results (GitHub hard-caps code search at 1000)
        #[arg(long, default_value_t = 30)]
        limit: u32,
        /// Filter by language
        #[arg(long)]
        language: Option<String>,
        /// Restrict to a repo (repeatable, owner/name)
        #[arg(long)]
        repo: Vec<String>,
        /// Filter by owner (user)
        #[arg(long)]
        user: Option<String>,
        /// Filter by organization
        #[arg(long)]
        org: Option<String>,
        /// Filter by path fragment
        #[arg(long)]
        path: Option<String>,
        /// Filter by file name
        #[arg(long)]
        filename: Option<String>,
        /// Filter by file extension
        #[arg(long)]
        extension: Option<String>,
        /// Also fetch the repos containing hits into the local cache
        #[arg(long)]
        fetch: bool,
        /// Max repos to fetch with --fetch
        #[arg(long, default_value_t = 50)]
        fetch_limit: u32,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Regex-search fetched sources locally — no API limits (fetches on cache miss)
    Grep {
        /// Regular expression to search for
        pattern: String,
        /// Packages or repos to search (e.g., zod, pypi:requests, owner/repo@ref); empty = entire cache
        specs: Vec<String>,
        /// Case-insensitive matching
        #[arg(long, short = 'i')]
        ignore_case: bool,
        /// Lines of context around each match
        #[arg(long, short = 'C', default_value_t = 0)]
        context: usize,
        /// Comma-separated file extensions to include (e.g. ts,tsx)
        #[arg(long)]
        ext: Option<String>,
        /// Glob filter on paths (repeatable; e.g. "src/**/*.ts")
        #[arg(long)]
        glob: Vec<String>,
        /// Print matching files only
        #[arg(long, short = 'l')]
        files_only: bool,
        /// Stop after this many matches (0 = unlimited)
        #[arg(long, default_value_t = 1000)]
        max_matches: u64,
        /// Working directory for lockfile version resolution
        #[arg(long)]
        cwd: Option<String>,
        /// Suppress fetch progress
        #[arg(long, short)]
        quiet: bool,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Remove all cached packages and/or repos
    Clean {
        /// Only remove packages (all registries)
        #[arg(long)]
        packages: bool,
        /// Only remove repos
        #[arg(long)]
        repos: bool,
        /// Only remove npm packages
        #[arg(long)]
        npm: bool,
        /// Only remove PyPI packages
        #[arg(long)]
        pypi: bool,
        /// Only remove crates.io packages
        #[arg(long)]
        crates: bool,
    },
}

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Some(Commands::Fetch {
            packages,
            cwd,
            quiet,
        }) => commands::fetch::run(&packages, cwd.as_deref(), quiet),

        Some(Commands::Path {
            packages,
            cwd,
            verbose,
        }) => commands::path::run(&packages, cwd.as_deref(), verbose),

        Some(Commands::Search {
            query,
            limit,
            all,
            language,
            user,
            org,
            topic,
            min_stars,
            sort,
            fetch,
            fetch_limit,
            json,
        }) => commands::search::run(commands::search::SearchArgs {
            query: query.join(" "),
            limit,
            all,
            language,
            user,
            org,
            topics: topic,
            min_stars,
            sort,
            fetch,
            fetch_limit,
            json,
        }),

        Some(Commands::SearchCode {
            query,
            limit,
            language,
            repo,
            user,
            org,
            path,
            filename,
            extension,
            fetch,
            fetch_limit,
            json,
        }) => commands::search_code::run(commands::search_code::SearchCodeArgs {
            query: query.join(" "),
            limit,
            language,
            repos: repo,
            user,
            org,
            path,
            filename,
            extension,
            fetch,
            fetch_limit,
            json,
        }),

        Some(Commands::Grep {
            pattern,
            specs,
            ignore_case,
            context,
            ext,
            glob,
            files_only,
            max_matches,
            cwd,
            quiet,
            json,
        }) => commands::grep::run(commands::grep::GrepArgs {
            pattern,
            specs,
            ignore_case,
            context,
            ext,
            globs: glob,
            files_only,
            max_matches,
            cwd,
            quiet,
            json,
        }),

        Some(Commands::List { json }) => commands::list::run(json),

        Some(Commands::Remove { packages }) => commands::remove::run(&packages),

        Some(Commands::Clean {
            packages,
            repos,
            npm,
            pypi,
            crates,
        }) => {
            let registry = if npm {
                Some(core::registries::Registry::Npm)
            } else if pypi {
                Some(core::registries::Registry::PyPI)
            } else if crates {
                Some(core::registries::Registry::Crates)
            } else {
                None
            };

            commands::clean::run(packages || registry.is_some(), repos, registry)
        }

        None => {
            Cli::parse_from(["opensrc", "--help"]);
            Ok(())
        }
    };

    if let Err(e) = result {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
