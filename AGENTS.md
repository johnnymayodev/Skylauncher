# Agent notes

See [README.md](README.md) for setup, commands and checks.

## Building

Use `bun run build:quick` when Johnny asks for an exe to try, or when you need one for testing. It makes `src-tauri/target/quick/skylauncher.exe`. Only use `bun run build` for a version that will be shared or released, or when Johnny asks for the full build.

## Testing in the real game

On Johnny's Windows PC, `~/.skylauncher-lab` runs the real Dolphin and Skylanders: Spyro's Adventure with the virtual portal, starting from save states so there are no cutscenes to sit through. Read `~/.skylauncher-lab/README.md` first, then use `lab.ps1`. Always run `lab.ps1 stop` when finished.

Never commit save states, game files or `.sky` figure files.

## The Blood version

`blood/` has a second, experimental version of the app, written in Blood. The Tauri version is the main app and gets new features first. Leave `blood/` alone unless Johnny asks for work on it, even if a change here makes it fall behind. When Johnny asks to catch it up, follow [blood/AGENTS.md](blood/AGENTS.md).
