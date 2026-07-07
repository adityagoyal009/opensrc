# opensrc

## 0.8.0

<!-- release:start -->
### New Features

- **`opensrc search`** — GitHub repository search from the CLI with real pagination (`--limit` up to 1000) and `--all`, which enumerates every matching repo past GitHub's 1000-result cap by sharding the query into disjoint star and creation-date ranges. Filters: `--language`, `--user`, `--org`, `--topic`, `--min-stars`, `--sort`; `--fetch` clones results straight into the cache; `--json` for scripts.
- **`opensrc search-code`** — code-content search across GitHub with matched text fragments. Authenticates via `GITHUB_TOKEN`/`GH_TOKEN` or a logged-in `gh` CLI (picked up automatically). Honest about GitHub's limits: the API caps code search at 1000 results per query and its index silently omits some repos — the summary points to `grep` for exhaustive search.
- **`opensrc grep`** — unlimited local regex search over fetched sources: fetches packages/repos on cache miss (any registry, any ref) and greps the full trees with context lines, glob/extension filters, match budgets, and JSON output. With no sources given, greps the entire cache. No API rate limits or result caps apply.

### Improvements

- **Search rate-limit handling** — search API calls sleep until the reset window on primary/secondary rate limits (with progress on stderr) instead of failing, and retry transient server errors.

### Contributors

- @adityagoyal009
- Claude Fable 5
<!-- release:end -->

## 0.7.3

### Bug Fixes

- **Authenticated clone host validation** — Parse clone URLs and require exact GitHub, GitLab, and Bitbucket hosts before adding tokens, preventing host-prefix confusion attacks (#66)

### Improvements

- **Error handling** — Replace ad hoc boxed errors with a typed error model across the CLI, including cache directory resolution that now returns errors instead of exiting directly (#56)
- **Fetch documentation** — Document `opensrc fetch` in the CLI README and docs commands page (#56)
- **Docs search and CI** — Include the authentication page in docs search and add docs type-checking to CI (#56)

### Contributors

- @ctate

## 0.7.2

### New Features

- **`opensrc fetch` subcommand** — Cache a package's source without printing paths, for use in scripts and CI where you just want the source downloaded (#53)
- **Bitbucket Cloud support** — Fetch source from Bitbucket repos, with private repo authentication via `BITBUCKET_TOKEN` (#52)
- **Authentication docs** — New docs page covering private repo authentication across GitHub, GitLab, and Bitbucket (#52)

### Improvements

- **Lockfile parsers** — Rewrite lockfile parsers with proper transitive dependency resolution for pnpm workspaces (#51)
- **Skills location** — Move agent skill to a top-level `skills/` directory for easier discovery (#46)
- **Docs favicon** — Add favicon to the docs site (#50)

### Contributors

- @ctate

## 0.7.1

### New Features

- **Private repo support** — Authenticate with GitHub and GitLab private repos via `GITHUB_TOKEN` and `GITLAB_TOKEN` environment variables (#38)

### Bug Fixes

- **`remove` command** — Accept the same repo formats as `fetch` (e.g. `github:owner/repo`, full URLs) instead of only `owner/repo` (#39)

## 0.7.0

### New Features

- **Rust rewrite** — Replace the TypeScript CLI with a native Rust binary for ~10x faster startup
- **Global cache** — Switch from per-project `opensrc/` folder to a global `~/.opensrc/` cache, shared across all projects
- **`opensrc path` command** — Print absolute path to cached source for subshell usage: `rg "parse" $(opensrc path zod)`
- **Docs site** — New Next.js documentation site with MDX content, syntax highlighting, dark mode, full-text search, and Ask AI chat
- **Turborepo monorepo** — Restructure as `packages/opensrc` (CLI) + `apps/docs` (Next.js)
- **Cross-platform binaries** — Build and distribute native binaries for 7 platforms (Linux x64/ARM64, Linux musl x64/ARM64, macOS x64/ARM64, Windows x64)

### Improvements

- **Version sync** — Automated checks to keep `package.json` and `Cargo.toml` versions in sync
- **CI/CD** — Rust lint, format, and test checks; cross-platform release workflow with npm publish and GitHub releases

### Contributors

- @ctate

## 0.6.0

### New Features

- **Multi-registry support** — Fetch source from crates.io and PyPI in addition to npm
- **GitHub/GitLab repo support** — Fetch source directly from repositories with `owner/repo` syntax
- **Private repo support** — Authenticate via `OPENSRC_GITHUB_TOKEN` and `OPENSRC_GITLAB_TOKEN`
- **Agent skill** — Add opensrc agent skill for AI coding agents (#34)

### Bug Fixes

- Fixed **`allowFileModifications`** not being respected in the remove command (#8)
- Fixed **`--cwd`** not propagating to subcommands (#13)
- Fixed **fetch output** not showing local paths after fetch (#7)

## 0.5.0

### New Features

- **`--modify` flag** — Explicitly control whether opensrc can modify project files like AGENTS.md

## 0.4.4

### New Features

- **File modification prompt** — Ask before modifying project files, with persistent preference in `opensrc/settings.json`

## 0.4.3

### Improvements

- Excluded `opensrc/` directory from TypeScript compilation

## 0.4.2

### Improvements

- Internal formatting and cleanup

## 0.4.1

### Improvements

- Updated README with better usage documentation

## 0.4.0

### Improvements

- **Smart re-fetch** — Replace `--force` flag with automatic version-aware updates that skip re-fetching when source is already up to date

## 0.3.3

### Bug Fixes

- Fixed version resolution edge cases

## 0.3.2

### Bug Fixes

- Fixed version resolution bugs

## 0.3.1

### Bug Fixes

- Fixed AGENTS.md marker parsing

## 0.3.0

### Improvements

- **`opensrc/` directory** — Store fetched sources in a dedicated `opensrc/` folder

## 0.2.0

### New Features

- **AGENTS.md auto-update** — Automatically inject source code references into AGENTS.md for AI coding agents
- **`sources.json` index** — Track fetched packages in a package manifest

## 0.1.0

### New Features

- **`fetch` command** — Download source code for npm packages
- **`list` command** — List all fetched sources
- **`remove` command** — Remove fetched sources
- **Version resolution** — Automatically detect installed versions from lockfiles
- **`.gitignore` auto-update** — Automatically add source directories to `.gitignore`
