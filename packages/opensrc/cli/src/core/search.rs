use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Duration;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::core::error::{Error, Result};
use crate::core::registries::http_client;

const GITHUB_API: &str = "https://api.github.com";
const MAX_PER_PAGE: u32 = 100;
/// GitHub returns at most this many results for any single search query.
/// `search_repos_all` bursts past it by sharding the query into star/date ranges.
pub const SEARCH_RESULT_CAP: u32 = 1000;
/// Star-range sharding ceiling; repos above it are captured by an open `stars:>` bucket.
const STAR_SHARD_MAX: u64 = 1_000_000;
/// No public GitHub repos predate this; lower bound for creation-date sharding.
const EARLIEST_REPO_YMD: (i32, u32, u32) = (2007, 1, 1);
/// Give up instead of sleeping absurdly long on a rate-limit reset.
const MAX_RATE_LIMIT_WAIT_SECS: u64 = 15 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoItem {
    pub full_name: String,
    pub description: Option<String>,
    pub stargazers_count: u64,
    pub language: Option<String>,
    pub html_url: String,
    pub fork: bool,
    pub archived: Option<bool>,
    pub pushed_at: Option<String>,
}

#[derive(Deserialize)]
struct RepoSearchResponse {
    total_count: u32,
    items: Vec<RepoItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CodeHit {
    pub repo: String,
    pub path: String,
    pub url: String,
    pub fragments: Vec<String>,
}

#[derive(Deserialize)]
struct CodeSearchResponse {
    total_count: u32,
    items: Vec<CodeItemRaw>,
}

#[derive(Deserialize)]
struct CodeItemRaw {
    path: String,
    html_url: String,
    repository: CodeRepoRaw,
    text_matches: Option<Vec<TextMatchRaw>>,
}

#[derive(Deserialize)]
struct CodeRepoRaw {
    full_name: String,
}

#[derive(Deserialize)]
struct TextMatchRaw {
    fragment: Option<String>,
}

/// Token for search endpoints: GITHUB_TOKEN / GH_TOKEN env, falling back to the
/// gh CLI's stored credentials. Cached for the process lifetime.
fn search_token() -> Option<String> {
    static TOKEN: OnceLock<Option<String>> = OnceLock::new();
    TOKEN
        .get_or_init(|| {
            for var in ["GITHUB_TOKEN", "GH_TOKEN"] {
                if let Ok(t) = std::env::var(var) {
                    if !t.is_empty() {
                        return Some(t);
                    }
                }
            }
            std::process::Command::new("gh")
                .args(["auth", "token"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|t| !t.is_empty())
        })
        .clone()
}

/// Seconds to wait if the response is a rate limit, None if it isn't one.
fn rate_limit_wait(resp: &reqwest::blocking::Response) -> Option<u64> {
    let header = |name: &str| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
    };

    if let Some(secs) = header("retry-after") {
        return Some(secs.max(1));
    }
    if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Some(60);
    }
    let remaining = resp
        .headers()
        .get("x-ratelimit-remaining")
        .and_then(|v| v.to_str().ok());
    if remaining == Some("0") {
        let now = chrono::Utc::now().timestamp() as u64;
        let reset = header("x-ratelimit-reset").unwrap_or(now + 60);
        return Some(reset.saturating_sub(now) + 1);
    }
    None
}

fn api_get<T: serde::de::DeserializeOwned>(url: &str, accept: &str, context: &str) -> Result<T> {
    let client = http_client();
    let mut server_errors = 0u32;

    loop {
        let mut req = client
            .get(url)
            .header("Accept", accept)
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = search_token() {
            req = req.header("Authorization", format!("Bearer {token}"));
        }

        let resp = req.send()?;
        let status = resp.status();

        if status.is_success() {
            return Ok(resp.json()?);
        }

        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(Error::AuthRequired(format!(
                "GitHub {context} requires authentication. Set GITHUB_TOKEN or GH_TOKEN, \
                 or log in with `gh auth login` (the gh CLI token is picked up automatically)."
            )));
        }

        if status == reqwest::StatusCode::FORBIDDEN
            || status == reqwest::StatusCode::TOO_MANY_REQUESTS
        {
            if let Some(secs) = rate_limit_wait(&resp) {
                if secs > MAX_RATE_LIMIT_WAIT_SECS {
                    return Err(Error::RateLimitExceeded);
                }
                eprintln!("  ⏳ GitHub rate limit hit, waiting {secs}s...");
                std::thread::sleep(Duration::from_secs(secs));
                continue;
            }
        }

        if status.is_server_error() && server_errors < 3 {
            server_errors += 1;
            std::thread::sleep(Duration::from_secs(2u64.pow(server_errors)));
            continue;
        }

        let message = resp
            .text()
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(String::from));
        return Err(Error::HttpStatus {
            context: context.to_string(),
            status: match message {
                Some(m) => format!("{status} — {m}"),
                None => status.to_string(),
            },
        });
    }
}

fn repo_search_page(
    query: &str,
    sort: Option<&str>,
    page: u32,
    per_page: u32,
) -> Result<(u32, Vec<RepoItem>)> {
    let mut url = format!(
        "{GITHUB_API}/search/repositories?q={}&per_page={per_page}&page={page}",
        urlencoding::encode(query)
    );
    if let Some(sort) = sort {
        url.push_str(&format!("&sort={sort}&order=desc"));
    }
    let resp: RepoSearchResponse = api_get(&url, "application/vnd.github.v3+json", "repo search")?;
    Ok((resp.total_count, resp.items))
}

/// Wraps a qualifier value in quotes when it contains whitespace.
pub fn qualifier(key: &str, value: &str) -> String {
    if value.chars().any(char::is_whitespace) {
        format!("{key}:\"{value}\"")
    } else {
        format!("{key}:{value}")
    }
}

/// Straightforward paginated repository search, up to GitHub's per-query cap.
pub fn search_repos(
    query: &str,
    sort: Option<&str>,
    limit: u32,
    progress: &mut dyn FnMut(&str),
) -> Result<(u32, Vec<RepoItem>)> {
    let capped = limit.clamp(1, SEARCH_RESULT_CAP);
    let per_page = capped.min(MAX_PER_PAGE);
    let pages = capped.div_ceil(per_page);

    let mut total = 0;
    let mut items: Vec<RepoItem> = Vec::new();

    for page in 1..=pages {
        if page > 1 {
            progress(&format!(
                "  page {page}/{pages} ({} repos so far)...",
                items.len()
            ));
        }
        let (page_total, page_items) = repo_search_page(query, sort, page, per_page)?;
        total = page_total;
        let got = page_items.len();
        items.extend(page_items);
        if items.len() as u32 >= capped || got < per_page as usize {
            break;
        }
    }

    items.truncate(capped as usize);
    Ok((total, items))
}

/// Splits `base_query` into subqueries that each match at most SEARCH_RESULT_CAP
/// results, by bisecting star ranges and — where a single star count still
/// exceeds the cap — bisecting repo creation dates within it. `probe` maps a
/// query string to its total_count. Returns (query, count) pairs over disjoint
/// ranges, so their union covers every matching repo.
pub(crate) fn plan_shards(
    base_query: &str,
    star_floor: u64,
    today: NaiveDate,
    probe: &mut dyn FnMut(&str) -> Result<u32>,
    warn: &mut dyn FnMut(&str),
) -> Result<Vec<(String, u32)>> {
    let mut shards: Vec<(String, u32)> = Vec::new();

    let top = format!("{base_query} stars:>{STAR_SHARD_MAX}");
    let n = probe(&top)?;
    if n > 0 {
        if n <= SEARCH_RESULT_CAP {
            shards.push((top, n));
        } else {
            date_shard(&top, today, probe, warn, &mut shards)?;
        }
    }

    let mut stack: Vec<(u64, u64)> = vec![(star_floor, STAR_SHARD_MAX)];
    while let Some((lo, hi)) = stack.pop() {
        let query = format!("{base_query} stars:{lo}..{hi}");
        let n = probe(&query)?;
        if n == 0 {
            continue;
        }
        if n <= SEARCH_RESULT_CAP {
            shards.push((query, n));
        } else if lo == hi {
            date_shard(&query, today, probe, warn, &mut shards)?;
        } else {
            let mid = lo + (hi - lo) / 2;
            stack.push((mid + 1, hi));
            stack.push((lo, mid));
        }
    }

    Ok(shards)
}

fn date_shard(
    base_query: &str,
    today: NaiveDate,
    probe: &mut dyn FnMut(&str) -> Result<u32>,
    warn: &mut dyn FnMut(&str),
    shards: &mut Vec<(String, u32)>,
) -> Result<()> {
    let (y, m, d) = EARLIEST_REPO_YMD;
    let earliest = NaiveDate::from_ymd_opt(y, m, d).expect("valid constant date");

    let mut stack: Vec<(NaiveDate, NaiveDate)> = vec![(earliest, today)];
    while let Some((lo, hi)) = stack.pop() {
        let query = format!(
            "{base_query} created:{}..{}",
            lo.format("%Y-%m-%d"),
            hi.format("%Y-%m-%d")
        );
        let n = probe(&query)?;
        if n == 0 {
            continue;
        }
        if n <= SEARCH_RESULT_CAP {
            shards.push((query, n));
        } else if lo == hi {
            warn(&format!(
                "{n} results in shard \"{query}\"; only the first {SEARCH_RESULT_CAP} are retrievable ({} dropped)",
                n - SEARCH_RESULT_CAP
            ));
            shards.push((query, SEARCH_RESULT_CAP));
        } else {
            let days = (hi - lo).num_days();
            let mid = lo + chrono::Duration::days(days / 2);
            stack.push((mid + chrono::Duration::days(1), hi));
            stack.push((lo, mid));
        }
    }

    Ok(())
}

/// Exhaustive repository search: enumerates past GitHub's per-query result cap
/// by sharding into disjoint star/date ranges. Results are deduplicated and
/// sorted by stars descending. `limit` still applies (use u32::MAX for all).
pub fn search_repos_all(
    base_query: &str,
    star_floor: u64,
    limit: u32,
    progress: &mut dyn FnMut(&str),
    warn: &mut dyn FnMut(&str),
) -> Result<(u32, Vec<RepoItem>)> {
    let floored_query = if star_floor > 0 {
        format!("{base_query} stars:>={star_floor}")
    } else {
        base_query.to_string()
    };

    let (total, _) = repo_search_page(&floored_query, None, 1, 1)?;
    if total <= SEARCH_RESULT_CAP {
        return search_repos(
            &floored_query,
            Some("stars"),
            limit.min(total.max(1)),
            progress,
        );
    }

    progress(&format!(
        "{total} repos match — sharding past GitHub's {SEARCH_RESULT_CAP}-result cap (probing takes a while on big queries)..."
    ));

    let today = chrono::Utc::now().date_naive();
    let mut probe = |q: &str| repo_search_page(q, None, 1, 1).map(|(count, _)| count);
    let shards = plan_shards(base_query, star_floor, today, &mut probe, warn)?;

    progress(&format!("  {} shards planned", shards.len()));

    let mut seen: HashSet<String> = HashSet::new();
    let mut items: Vec<RepoItem> = Vec::new();

    'outer: for (i, (query, count)) in shards.iter().enumerate() {
        let pages = count
            .div_ceil(MAX_PER_PAGE)
            .min(SEARCH_RESULT_CAP / MAX_PER_PAGE);
        for page in 1..=pages {
            let (_, page_items) = repo_search_page(query, Some("stars"), page, MAX_PER_PAGE)?;
            if page_items.is_empty() {
                break;
            }
            for item in page_items {
                if seen.insert(item.full_name.clone()) {
                    items.push(item);
                }
            }
            if items.len() as u64 >= limit as u64 {
                break 'outer;
            }
        }
        progress(&format!(
            "  shard {}/{}: {} repos collected",
            i + 1,
            shards.len(),
            items.len()
        ));
    }

    items.sort_by(|a, b| b.stargazers_count.cmp(&a.stargazers_count));
    if items.len() as u64 > limit as u64 {
        items.truncate(limit as usize);
    }
    Ok((total, items))
}

/// Code-content search across GitHub. Requires authentication; capped at
/// SEARCH_RESULT_CAP per query by GitHub (use `opensrc grep` for unlimited
/// local search over fetched sources).
pub fn search_code(
    query: &str,
    limit: u32,
    progress: &mut dyn FnMut(&str),
) -> Result<(u32, Vec<CodeHit>)> {
    if search_token().is_none() {
        return Err(Error::AuthRequired(
            "GitHub code search requires authentication. Set GITHUB_TOKEN or GH_TOKEN, \
             or log in with `gh auth login` (the gh CLI token is picked up automatically)."
                .to_string(),
        ));
    }

    let capped = limit.clamp(1, SEARCH_RESULT_CAP);
    let per_page = capped.min(MAX_PER_PAGE);
    let pages = capped.div_ceil(per_page);

    let mut total = 0;
    let mut hits: Vec<CodeHit> = Vec::new();

    for page in 1..=pages {
        if page > 1 {
            progress(&format!(
                "  page {page}/{pages} ({} hits so far)...",
                hits.len()
            ));
        }
        let url = format!(
            "{GITHUB_API}/search/code?q={}&per_page={per_page}&page={page}",
            urlencoding::encode(query)
        );
        let resp: CodeSearchResponse = api_get(
            &url,
            "application/vnd.github.text-match+json",
            "code search",
        )?;
        total = resp.total_count;
        let got = resp.items.len();
        for item in resp.items {
            hits.push(CodeHit {
                repo: item.repository.full_name,
                path: item.path,
                url: item.html_url,
                fragments: item
                    .text_matches
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|m| m.fragment)
                    .collect(),
            });
        }
        if hits.len() as u32 >= capped || got < per_page as usize {
            break;
        }
    }

    hits.truncate(capped as usize);
    Ok((total, hits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_qualifier_plain() {
        assert_eq!(qualifier("language", "rust"), "language:rust");
    }

    #[test]
    fn test_qualifier_quoted() {
        assert_eq!(
            qualifier("language", "objective c"),
            "language:\"objective c\""
        );
    }

    /// A synthetic repo universe: evaluates shard queries the way GitHub would,
    /// by parsing the stars/created qualifiers appended to the base query.
    fn probe_universe(universe: &[(u64, NaiveDate)]) -> impl FnMut(&str) -> Result<u32> + '_ {
        move |query: &str| {
            let mut star_range: (u64, u64) = (0, u64::MAX);
            let mut date_range: Option<(NaiveDate, NaiveDate)> = None;

            for token in query.split_whitespace() {
                if let Some(spec) = token.strip_prefix("stars:") {
                    if let Some(min) = spec.strip_prefix('>') {
                        star_range = (min.parse::<u64>().unwrap() + 1, u64::MAX);
                    } else if let Some((lo, hi)) = spec.split_once("..") {
                        star_range = (lo.parse().unwrap(), hi.parse().unwrap());
                    }
                } else if let Some(spec) = token.strip_prefix("created:") {
                    let (lo, hi) = spec.split_once("..").unwrap();
                    date_range = Some((
                        NaiveDate::parse_from_str(lo, "%Y-%m-%d").unwrap(),
                        NaiveDate::parse_from_str(hi, "%Y-%m-%d").unwrap(),
                    ));
                }
            }

            let count = universe
                .iter()
                .filter(|(stars, created)| {
                    *stars >= star_range.0
                        && *stars <= star_range.1
                        && date_range.is_none_or(|(lo, hi)| *created >= lo && *created <= hi)
                })
                .count();
            Ok(count as u32)
        }
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn test_plan_shards_covers_universe_disjointly() {
        let mut universe: Vec<(u64, NaiveDate)> = Vec::new();
        // A star count that alone exceeds the cap, spread over two days.
        for _ in 0..600 {
            universe.push((0, date(2008, 1, 1)));
        }
        for _ in 0..600 {
            universe.push((0, date(2008, 1, 2)));
        }
        // Star counts that bisection can separate.
        for _ in 0..500 {
            universe.push((1, date(2009, 6, 15)));
        }
        for _ in 0..800 {
            universe.push((5, date(2009, 6, 15)));
        }
        // Repos above the shard ceiling land in the open top bucket.
        for _ in 0..3 {
            universe.push((2_000_000, date(2012, 3, 1)));
        }

        let mut warnings: Vec<String> = Vec::new();
        let shards = {
            let mut probe = probe_universe(&universe);
            let mut warn = |msg: &str| warnings.push(msg.to_string());
            plan_shards("q", 0, date(2010, 1, 1), &mut probe, &mut warn).unwrap()
        };

        assert!(
            warnings.is_empty(),
            "no shard should overflow: {warnings:?}"
        );
        for (query, count) in &shards {
            assert!(
                *count <= SEARCH_RESULT_CAP,
                "shard \"{query}\" exceeds cap with {count}"
            );
        }

        // Re-evaluating every shard against the universe must cover it exactly:
        // disjoint ranges mean the counts sum to the universe size.
        let mut probe = probe_universe(&universe);
        let recount: u32 = shards.iter().map(|(q, _)| probe(q).unwrap()).sum();
        assert_eq!(recount as usize, universe.len());
    }

    #[test]
    fn test_plan_shards_warns_when_single_day_overflows() {
        let mut universe: Vec<(u64, NaiveDate)> = Vec::new();
        for _ in 0..1500 {
            universe.push((0, date(2008, 5, 5)));
        }

        let mut warnings: Vec<String> = Vec::new();
        let shards = {
            let mut probe = probe_universe(&universe);
            let mut warn = |msg: &str| warnings.push(msg.to_string());
            plan_shards("q", 0, date(2010, 1, 1), &mut probe, &mut warn).unwrap()
        };

        assert_eq!(warnings.len(), 1, "expected exactly one overflow warning");
        assert!(warnings[0].contains("500 dropped"));
        let capped_total: u32 = shards.iter().map(|(_, n)| n).sum();
        assert_eq!(capped_total, SEARCH_RESULT_CAP);
    }

    #[test]
    fn test_plan_shards_respects_star_floor() {
        let universe = vec![
            (0, date(2008, 1, 1)),
            (50, date(2008, 1, 1)),
            (100, date(2008, 1, 1)),
        ];

        let shards = {
            let mut probe = probe_universe(&universe);
            let mut warn = |_: &str| {};
            plan_shards("q", 10, date(2010, 1, 1), &mut probe, &mut warn).unwrap()
        };

        let mut probe = probe_universe(&universe);
        let covered: u32 = shards.iter().map(|(q, _)| probe(q).unwrap()).sum();
        assert_eq!(covered, 2, "star floor should exclude the 0-star repo");
    }
}
