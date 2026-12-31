# Agent notes for the Blood version

See [README.md](README.md) for setup, commands and checks. Run every command in this folder. Don't change the Tauri version from here.

## Catching up with the Tauri version

`SYNCED` has the last commit on `main` whose changes to the Tauri version are all here. When Johnny asks to catch up:

1. Run `git log --oneline "$(cat SYNCED)..main" -- .. ':!.'` to see what's new, and `git diff "$(cat SYNCED)" main -- .. ':!.'` to read it. Do it from this folder. If nothing is new, say so and stop.
2. Bring over what the app does, not the code line by line. The README in the parent folder says how the app should behave. Bring over changes to its tests too, and add tests for new screens.
3. Copy new or changed pictures and models from `../src/assets` to `src/assets`, and add new ones to `assets.c`.
4. Files that both versions read or write must stay the same: `settings.json`, `.sky` files, covers, pictures, models and Dolphin's settings.
5. Update this folder's README. If Blood can't do something yet, add it to "What's different" there and tell Johnny.
6. Check it as described below, and try it in the real game if the portal, figures or Dolphin changed.
7. Put the full hash of the commit you caught up with in `SYNCED`, in the same pull request.

Move to a newer version of Blood in its own pull request, before catching up. Then look through "What's different" for things that Blood can do now.

## Building

Run `blood build skylauncher.main -o build/skylauncher.exe` when Johnny asks for an exe to try, when you need one for testing, and for a version that will be shared or released. There's no separate quick build, because this only takes about 10 seconds after a change.

Before you say that something is done, run `blood check --all-errors`, `blood lint` and `blood test`.

## Testing in the real game

On Johnny's Windows PC, `~/.skylauncher-lab` runs the real Dolphin and Skylanders: Spyro's Adventure with the virtual portal, starting from save states so there are no cutscenes to sit through. Read `~/.skylauncher-lab/README.md` first, then use `lab.ps1`. Always run `lab.ps1 stop` when finished.

Never commit save states, game files or `.sky` figure files.
