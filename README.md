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

Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` from `src-tauri/` to check the Rust code.

## Dolphin setup

Skylauncher runs games with the [Dolphin](https://dolphin-emu.org) emulator, which users install themselves. On first run it looks for a copy in the usual places for the OS, or lets the user choose one. The choice is saved in `settings.json` in the app's config folder (`%APPDATA%\com.skylauncher.desktop` on Windows) and checked again at every start. Delete that file to go through setup again.

Finding, checking and starting Dolphin happens in `src-tauri/src/dolphin.rs`. The frontend never sends file paths; it only asks for the actions in `src-tauri/src/commands.rs`.
