---
name: opensrc
description: Fetch dependency source code and search all of GitHub (repos, code content, unlimited local grep) to give AI agents deeper implementation context. Use when the agent needs to understand how a library works internally, read source code for a package, discover repositories, search code across GitHub, or grep full source trees without API limits. Triggers include "fetch source for", "read the source of", "how does X work internally", "find repos that", "search GitHub for", "opensrc path", or any task requiring access to source code beyond types and docs.
allowed-tools: Bash(opensrc:*)
---

# Source Code Fetching & Unlimited Search with opensrc

Fetches dependency source code so agents can read implementations, not just types. Clones repositories at the correct version tag and caches them globally at `~/.opensrc/`.

## Core Pattern

```bash
rg "parse" $(opensrc path zod)
cat $(opensrc path zod)/src/types.ts
find $(opensrc path zod) -name "*.test.ts"
```

`opensrc path <pkg>` prints the absolute path to cached source. If not cached, it fetches automatically. Progress goes to stderr, path to stdout, so `$(opensrc path ...)` works in subshells.

## Fetching Source Code

```bash
opensrc path zod
opensrc path pypi:requests
opensrc path crates:serde
opensrc path facebook/react

# Multiple packages at once
opensrc path zod react next
opensrc path pypi:requests pypi:flask
opensrc path crates:serde crates:tokio

# Specific versions
opensrc path zod@3.22.0
opensrc path pypi:flask@3.0.0
opensrc path owner/repo@v1.0.0
opensrc path owner/repo#main
```

### Version Resolution

For npm packages, opensrc auto-detects the installed version from lockfiles (`package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`). Use `--cwd` to resolve from a different project:

```bash
opensrc path zod --cwd /path/to/project
```

For PyPI and crates.io, explicit versions or latest are used. For repos, use `@ref` or `#ref` to pin a branch, tag, or commit.

## Searching GitHub

```bash
# Discover repositories (metadata search: name, description, topics, readme)
opensrc search "vector database" --language rust --limit 200
opensrc search "topic:mcp language:python" --all        # every match, past the 1000-result cap
opensrc search "embedding" --min-stars 50 --sort stars --json

# Search code content (needs GITHUB_TOKEN/GH_TOKEN or a logged-in gh CLI)
opensrc search-code "useSyncExternalStore" --language typescript
opensrc search-code "AbortSignal.timeout" --repo vercel/next.js --json
```

`--fetch` on either command clones the results into the cache for local search.

## Unlimited Local Grep

GitHub's API caps code search at 1000 results and its index silently omits some repos. `opensrc grep` has no such limits — it fetches sources on cache miss and regex-searches the full trees locally:

```bash
opensrc grep "class ZodError" zod                       # npm package
opensrc grep "useSyncExternalStore" facebook/react --ext js
opensrc grep "fn poll" crates:tokio --context 2
opensrc grep "TODO|FIXME"                               # no sources = entire cache
opensrc grep "pattern" owner/repo --glob "src/**/*.ts" --json
```

Escalation ladder: `search` to discover → `search-code` for a quick API-side content scan → `grep` (optionally after `search --fetch`) for exhaustive ground truth.

## Managing the Cache

Source is cached globally at `~/.opensrc/` (override with `OPENSRC_HOME`).

```bash
opensrc list                     # show all cached sources
opensrc list --json              # JSON output

opensrc remove zod               # remove a package
opensrc remove facebook/react    # remove a repo

opensrc clean                    # remove everything
opensrc clean --npm              # only npm packages
opensrc clean --pypi             # only PyPI packages
opensrc clean --crates           # only crates.io packages
opensrc clean --packages         # all packages, keep repos
opensrc clean --repos            # all repos, keep packages
```

## When to Fetch Source

Fetch source when you need to:
- Understand internal behavior that types don't reveal
- Debug unexpected library behavior
- Learn patterns from well-known implementations
- Verify how a function handles edge cases

Don't fetch source for simple API usage questions that docs or types can answer.
