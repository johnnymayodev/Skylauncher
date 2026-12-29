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

## Skylauncher portal

The Skylauncher portal is a virtual Portal of Power. Users place, swap and remove figures on Skylauncher's Portal screen, and games see a real portal on USB. It works on Windows only for now. On other systems the app hides it, and everything else works without it.

### Using it

- Figures are `.sky` files. The user chooses a folder, and Skylauncher lists every figure in it and in the folders inside it. The choice is saved in `settings.json`.
- The game saves progress straight to the figure's file, so users should keep a backup. It saves in its own time, about 20 seconds after collecting gold in Spyro's Adventure. Progress it hasn't saved is lost when the figure is removed, as with a real portal.
- Open Dolphin from Skylauncher. While the portal is plugged in, that turns off Dolphin's own emulated portal and gives Dolphin the Skylauncher portal, for that session only. It also replaces the user's own list of USB devices passed through to games for that session. Nothing is written to Dolphin's settings.

### The USB driver

The portal needs [usbip-win2](https://github.com/vadimgrn/usbip-win2) 0.9.8.1, a free driver by Vadym Hrynchyshyn (BSD 2-Clause). Skylauncher doesn't include it. The setup step on the Portal screen downloads the installer from GitHub, checks its SHA-256 hash and signature, and only then asks Windows for permission to run it. Setup ends with a restart. Users can remove the driver in Settings, which also needs a restart.

While the driver is installed, any program on the PC can plug in virtual USB devices without administrator permission. The setup step says so. Keep that warning if you change the text.

To move to another driver version, update `installer` in `src-tauri/src/driver/mod.rs`, then test installing, using and removing it on a real PC.

### Code

| Where | What it does |
| --- | --- |
| `src-tauri/src/portal/` | The portal, its figures, and offering it as a USB device over USB/IP on `127.0.0.1` |
| `src-tauri/src/driver/` | Installing, removing and using the USB driver |
| `src-tauri/src/figures.rs` | Finding figure files. The frontend gets IDs, never paths |
| `src/components/portal-screen.tsx`, `portal-setup.tsx` | The Portal screen and the setup step |

`cargo test` never installs or removes the driver. One test is skipped because it needs the real installer. To check a downloaded copy against the pinned hash and signature, set `SKYLAUNCHER_DRIVER_INSTALLER` to its path and run `cargo test -- --ignored`.
