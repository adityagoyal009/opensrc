# opensrc

> **Fork** of [vercel-labs/opensrc](https://github.com/vercel-labs/opensrc) adding unlimited GitHub search: `opensrc search` (repo discovery past the 1000-result API cap), `opensrc search-code` (content search), and `opensrc grep` (unlimited local regex over fetched sources).

Give coding agents access to any package's source code. Resolves packages from registry APIs, shallow-clones at the correct version tag, and caches globally at `~/.opensrc/`.

## Install

```bash
npm install -g opensrc
```

Installing globally gives you the native Rust binary directly — no Node.js overhead on each run.

## Usage

`opensrc path` prints the absolute path to a package's source, fetching on cache miss. Compose it with any tool:

```bash
rg "parse" $(opensrc path zod)
cat $(opensrc path zod)/src/types.ts
find $(opensrc path pypi:requests) -name "*.py"
ls $(opensrc path crates:serde)/src/
grep -r "Router" $(opensrc path vercel/next.js)/packages/next/src/
```

Multiple packages at once:

```bash
rg "parse" $(opensrc path zod react next)
```

Specific versions:

```bash
rg "ZodError" $(opensrc path zod@3.22.0)
cat $(opensrc path pypi:flask@3.0.0)/src/flask/app.py
```

Options:
- `--cwd <path>` — working directory for lockfile version resolution
- `--verbose` — show progress during fetch

### Fetch source code

Pre-fetch one or more packages or repos into the cache without printing paths:

```bash
opensrc fetch zod
opensrc fetch pypi:requests crates:serde vercel/next.js
```

Options:
- `--cwd <path>` — working directory for lockfile version resolution
- `--quiet` / `-q` — suppress progress output

### Search GitHub repositories

Find repos without leaving the terminal — no 30-result page cap:

```bash
opensrc search "vector database" --language rust --limit 200
opensrc search "topic:knowledge-graph language:python" --all   # every match, past GitHub's 1000-result cap
opensrc search "http client" --min-stars 100 --sort stars --json
```

`--all` enumerates the complete result set by sharding the query into disjoint star/date ranges (GitHub serves at most 1000 results per query; each sharded subquery stays under it). Add `--fetch` to clone the results into the cache in the same step.

Options:
- `--limit <n>` — max results (default 30; values above 1000 engage sharding)
- `--all` — enumerate every matching repo
- `--language`, `--user`, `--org`, `--topic` (repeatable), `--min-stars <n>`
- `--sort best-match|stars|forks|updated`
- `--fetch` / `--fetch-limit <n>` — clone results into the cache
- `--json` — structured output (`{total_count, items}`)

### Search code content across GitHub

```bash
opensrc search-code "useSyncExternalStore" --language typescript
opensrc search-code "AbortSignal.timeout" --repo vercel/next.js --json
```

Searches file contents and prints matched fragments. Requires a GitHub token: `GITHUB_TOKEN`, `GH_TOKEN`, or a logged-in `gh` CLI (picked up automatically). GitHub hard-caps code search at 1000 results per query and its index silently skips some repos entirely — for exhaustive content search use `opensrc grep`.

Options:
- `--limit <n>` (max 1000 — GitHub's cap)
- `--language`, `--repo` (repeatable), `--user`, `--org`, `--path`, `--filename`, `--extension`
- `--fetch` / `--fetch-limit <n>` — clone the repos containing hits
- `--json`

### Grep fetched sources — unlimited

Regex search over full source trees, locally. No rate limits, no result caps, any branch or tag:

```bash
opensrc grep "class ZodError" zod
opensrc grep "useSyncExternalStore" facebook/react --ext js
opensrc grep "fn poll" crates:tokio --context 2
opensrc grep "TODO|FIXME"                    # no sources given = entire cache
```

Sources are fetched on cache miss, so discovery flows straight into ground truth: `opensrc search ... --fetch`, then grep everything.

Options:
- `-i` / `--ignore-case`, `-C` / `--context <n>`
- `--ext ts,tsx` — extension filter
- `--glob "src/**/*.rs"` — path filter (repeatable; globs without `/` match file names)
- `-l` / `--files-only`
- `--max-matches <n>` — stop after n matches (default 1000, `0` = unlimited)
- `--cwd`, `--quiet`, `--json`

### List cached sources

```bash
opensrc list          # human-readable
opensrc list --json   # JSON output
```

### Remove cached sources

```bash
opensrc remove zod
opensrc remove vercel/next.js
opensrc rm pypi:requests
```

### Clean cache

```bash
opensrc clean            # remove everything
opensrc clean --packages # only packages
opensrc clean --repos    # only repos
opensrc clean --npm      # only npm packages
opensrc clean --pypi     # only PyPI packages
opensrc clean --crates   # only crates.io packages
```

## Supported Registries

| Registry | Prefix | Example |
|----------|--------|---------|
| npm | _(default)_ or `npm:` | `opensrc path zod` |
| PyPI | `pypi:`, `pip:`, `python:` | `opensrc path pypi:requests` |
| crates.io | `crates:`, `cargo:`, `rust:` | `opensrc path crates:serde` |
| GitHub | `owner/repo` or URL | `opensrc path vercel/next.js` |
| GitLab | `gitlab:` or URL | `opensrc path gitlab:owner/repo` |
| Bitbucket | `bitbucket:` or URL | `opensrc path bitbucket:owner/repo` |

## How It Works

1. Resolves the package to a git repository URL via registry APIs
2. Detects the installed version from lockfiles (npm only) or uses latest
3. Shallow-clones the repo at the matching version tag
4. Caches in `~/.opensrc/repos/<host>/<owner>/<repo>/<version>/`
5. Tracks metadata in `~/.opensrc/sources.json`

The `OPENSRC_HOME` environment variable overrides the default cache location.

## Development

Requires [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 24+.

```bash
# Build
cargo build --manifest-path cli/Cargo.toml

# Run tests
cargo test --manifest-path cli/Cargo.toml

# Build release + copy to bin/
npm run build:native

# Format
cargo fmt --manifest-path cli/Cargo.toml

# Lint
cargo clippy --manifest-path cli/Cargo.toml -- -D warnings
```

## License

Apache-2.0
