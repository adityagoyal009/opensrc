# opensrc

> **Fork** of [vercel-labs/opensrc](https://github.com/vercel-labs/opensrc) adding unlimited GitHub search: `opensrc search` (repo discovery past the 1000-result API cap), `opensrc search-code` (content search), and `opensrc grep` (unlimited local regex over fetched sources).

Give coding agents access to any package's source code — and search all of GitHub for it.

## Quick Start

```bash
npm install -g opensrc
```

```bash
# Search a package's source
rg "parse" $(opensrc path zod)

# Read a specific file
cat $(opensrc path zod)/src/types.ts

# Works with any registry
find $(opensrc path pypi:requests) -name "*.py"

# Discover repos (past GitHub's 1000-result cap with --all)
opensrc search "vector database" --language rust --limit 200

# Search code content across GitHub
opensrc search-code "AbortSignal.timeout" --repo vercel/next.js

# Unlimited local regex search over any repo or package
opensrc grep "useSyncExternalStore" facebook/react --ext js
```

`opensrc path` fetches on first use, then returns the cached path instantly. See the [CLI readme](packages/opensrc/README.md) for full usage.

## Packages

| Package | Description |
|---------|-------------|
| [`opensrc`](packages/opensrc) | CLI — fetch and cache source code from npm, PyPI, crates.io, and GitHub |
| [`@opensrc/docs`](apps/docs) | Documentation site |

## Development

This is a [Turborepo](https://turbo.build) monorepo using [pnpm](https://pnpm.io) workspaces. Use Node.js 24+ and pnpm 11.

```bash
pnpm install
turbo build
turbo dev
```

### CLI (Rust)

```bash
cargo build --manifest-path packages/opensrc/cli/Cargo.toml
cargo test --manifest-path packages/opensrc/cli/Cargo.toml
cargo fmt --manifest-path packages/opensrc/cli/Cargo.toml
cargo clippy --manifest-path packages/opensrc/cli/Cargo.toml -- -D warnings
```

### Docs (Next.js)

```bash
cd apps/docs
pnpm dev
```

## License

Apache-2.0
