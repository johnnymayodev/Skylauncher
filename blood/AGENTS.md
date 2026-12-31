# Agent notes

See [README.md](README.md) for setup, commands and checks.

## Building

Run `blood build skylauncher.main -o build/skylauncher.exe` when Johnny asks for an exe to try, when you need one for testing, and for a version that will be shared or released. There's no separate quick build, because this only takes about 10 seconds after a change.

Before you say that something is done, run `blood check --all-errors`, `blood lint` and `blood test`.

## Testing in the real game

On Johnny's Windows PC, `~/.skylauncher-lab` runs the real Dolphin and Skylanders: Spyro's Adventure with the virtual portal, starting from save states so there are no cutscenes to sit through. Read `~/.skylauncher-lab/README.md` first, then use `lab.ps1`. Always run `lab.ps1 stop` when finished.

Never commit save states, game files or `.sky` figure files.
