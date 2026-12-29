# Skylauncher

Desktop app for Windows (primary), macOS and Linux. Built with Tauri 2, React, TypeScript and Vite.

## Setup

Requires [Bun](https://bun.sh), Rust, and the [Tauri system prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.

```sh
bun install
```

## Commands

| Command | What it does |
| --- | --- |
| `bun run dev` | Run the app with hot reload |
| `bun run build` | Build the release app and installers for the current OS |
| `bun run build --no-bundle` | Build only the release executable |
| `bun run typecheck` | Type-check the frontend |

Run `cargo fmt --check` and `cargo clippy -- -D warnings` from `src-tauri/` to check the Rust code.
