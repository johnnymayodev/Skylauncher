# Skylauncher

Desktop app for Windows (primary), macOS and Linux. Built with Tauri 2, React, TypeScript and Vite.

There's also an experimental version written in [Blood](https://github.com/anomalyco/blood), in [`blood/`](blood/README.md). It follows this one and is usually a little behind. Only this one is released.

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
| `bun run build:quick` | Build an executable for testing in `src-tauri/target/quick`, much faster after the first time |
| `bun run typecheck` | Type-check the frontend |

Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` from `src-tauri/` to check the Rust code.

## Dolphin setup

Skylauncher runs games with the [Dolphin](https://dolphin-emu.org) emulator, which users install themselves. On first run it looks for a copy in the usual places for the OS, or lets the user choose one. The choice is saved in `settings.json` in the app's config folder (`%APPDATA%\com.skylauncher.desktop` on Windows) and checked again at every start. Delete that file to go through setup again.

**Open Dolphin** brings Dolphin to the front if the chosen copy is already open. On Linux it always starts Dolphin again, because there's no way to do this that works on every desktop.

Finding, checking and starting Dolphin happens in `src-tauri/src/dolphin.rs`. The frontend never sends file paths; it only asks for the actions in `src-tauri/src/commands.rs`.

### Game library

The Library shows the five Skylanders games for the original Wii: Spyro's Adventure, Giants, Swap Force, Trap Team and SuperChargers Racing. The ones in Dolphin's game folders are in color, and the others are gray. Skylauncher never changes those folders. Users can launch any found game directly with **Play** (which also turns on and plugs in the portal when its driver is ready, then opens the Portal screen). With **Plug in the portal when you press Play** off in Settings, Play only starts the game and leaves the portal as it is. While that setting is on and the driver isn't ready, the Library says that figures won't work. The Library starts at the game that's running, or the last one that ran. The arrow keys go between games, and a double-click on one plays it.

- Only one game can run at a time. **Play** switches to the game if it's already open, and refuses while any copy of Dolphin runs another one. Skylauncher remembers the Dolphin it started, because the window title only names the game a few seconds later. If Skylauncher didn't start it, the title is all there is to go by. It can't tell if the user has turned off **Show Active Title in Window Title** in Dolphin. macOS and Linux have no titles to read, and on macOS Skylauncher can't follow the Dolphin it starts either.
- It reads the folders from `Dolphin.ini`, and looks inside subfolders only if Dolphin does. It looks again when Skylauncher's window gets focus and when Dolphin opens or closes. On macOS and Linux it only notices the window getting focus.
- Dolphin saves a new folder when its Settings window or Dolphin itself closes. Until then Skylauncher can't see it, and says so while Dolphin is open.
- It reads the start of each file to tell what game it is, so file names don't matter, and any region counts. It can read ISO, GCM, BIN, CISO, GCZ, WBFS, WIA and RVZ files.
- The covers are in `src/assets/covers`, all 900×1200. They come from [IGDB](https://www.igdb.com). It only has small ones for Spyro's Adventure and Swap Force, so the fine detail in those comes from larger official pictures on [LaunchBox](https://gamesdb.launchbox-app.com) and the [Skylanders Wiki](https://skylanders.fandom.com). `imaginators.jpg` isn't used yet.
- Users can choose their own cover instead. Skylauncher keeps a copy in `covers` in its config folder.

`src-tauri/src/library.rs` looks for the games, `games.rs` has the list of them, `disc.rs` reads the files, `covers.rs` keeps the covers that users choose and `user_folder.rs` finds Dolphin's settings.

## Skylauncher portal

The Skylauncher portal is a virtual Portal of Power. Users place, swap and remove figures on Skylauncher's Portal screen, and games see a real portal on USB. It works on Windows only for now. On other systems the app hides it, and everything else works without it.

### Using it

- Clicking a figure places it. Clicking one that's on the portal, there or in the list, asks whether to swap or remove it. Dragging a figure onto the portal or off it does the same, with an outline of where it will go; nothing changes until the user lets go, and Escape cancels. Dragging anything else on the 3D portal turns it. If the figures folder changes, figures from the old one stay on the portal, and are listed under it so they can still be removed.
- Figures are `.sky` files. By default Skylauncher keeps them in `collection` in its config folder; users can add Spyro's Adventure figures and Trap Team traps from a built-in list, import existing `.sky` files, export individual figures or the whole collection, remove figures (with confirmation), or choose another folder (and folders inside it count too). A chosen folder is saved in `settings.json`.
- The game saves progress straight to the figure's file, so users should keep a backup. It saves in its own time, about 20 seconds after collecting gold in Spyro's Adventure. Progress it hasn't saved is lost when the figure is removed, as with a real portal.
- The user turns the portal on for each Skylanders game in Settings. After that it doesn't matter how or when they open Dolphin, and they can plug the portal in while the game runs. A game that was already running when it was turned on needs a restart, but Dolphin doesn't. Settings says so if the user changes the game that's running.
- A Dolphin save state brings back the game as it was, including which portal it was using, so the game may not see this one after loading an older state. If that happens, start the game normally and make a new state. Saves made inside the game aren't affected.

### Companion app

**Companion app** on the Portal screen starts a small web server and shows a QR code. The page it leads to is the Portal screen for a phone's browser: the same portal and figures, in 3D if the phone can show that. It places, swaps and removes figures, and follows what happens on the PC. Adding figures and plugging in the portal stay on the PC.

- It's off until the user turns it on, and stops with **Turn off** or when Skylauncher closes.
- Everyone on the network can reach it, so the address has a random key, new each time it's turned on. Only the page and the files it's made of can be read without the key: they're the same for everyone. A phone gets what the Portal screen gets: figures by ID and the portal's state, never paths.
- It's plain HTTP on the PC's address on the local network, at whatever port is free. The phone has to be on the same network. The first time, Windows asks whether Skylauncher may be reached from the network.
- Set `SKYLAUNCHER_COMPANION_HOST=127.0.0.1` to try it in a browser on the same PC, without that question.
- A finger also scrolls, so the figures scroll across the way to the portal: sideways in a row under it, or up and down beside it when the phone is on its side. Moving a finger the way they scroll is scrolling, and moving it towards the portal drags the figure at once. Resting a finger on a figure for a moment picks it up too. The page stays still until the figure is let go. On a touch screen on the PC, where the figures scroll up and down under the portal, that means resting on a figure or starting the drag sideways.
- Under the portal, the figures are as big as the room for them is high, in two or three rows where that many fit.
- When the figures in the folder change, Skylauncher tells the phones, and they ask for the list again. It notices when it looks at the folder itself, which it does after every change made in the app.
- Pictures and 3D models are the ones Skylauncher has: the made ones, or the portraits once the Portal screen has read them.
- The page is `companion.html` and `src/companion/`, a second page in the same Vite build. It uses the Portal screen's own components, so a change to those shows on the phone too. Skylauncher serves it from the files that are built into the app. With `bun run tauri dev` those come from `dist`, so run `bun run build` first, and again after changing the page.
- `src-tauri/src/companion/` has the server, `qr.rs` makes the code, and `commands.rs` answers the phone's requests.

### Pictures

- At first, the figures' pictures are the round portraits from Spyro's Adventure. Skylauncher reads them from the user's own copy of the game, with the `DolphinTool.exe` that comes with Dolphin, and only keeps them in memory. **Never commit pictures from a game.**
- A figure's file has a number for its character, so its name doesn't matter. There are pictures for the 32 characters of Spyro's Adventure and five of their Dark and Legendary versions. Other figures show their initials, and so does every figure if there's no copy of the game or no `DolphinTool.exe`.
- **Make pictures** in Settings replaces the portraits with pictures of the whole figures, made from the 3D models in the user's copy of the game. Spyro's Adventure gives 37: the 32 characters, Dark Spyro and four Legendary versions. Trap Team gives its 61 traps, but not its characters yet. Skylauncher also makes a 3D model of each, which is what the 3D portal shows. One of the two games is enough to start with. Its pictures stay when the other one is added later.
- Skylauncher keeps those pictures and models (`.glb` files) in `figures` in its local data folder (`%LOCALAPPDATA%\com.skylauncher.desktop` on Windows). While it makes them, it unpacks up to 1 GB of a game into its cache folder, and removes that afterwards. It doesn't start if the drive has less than 1.5 GB free. **Remove pictures** in Settings deletes them.
- The Portal screen shows a portal in 3D: the one from Trap Team for that game, and the one from Spyro's Adventure for the others. In the app, it goes by the game that's running, or the last one that ran. On a phone, it goes by the one that's running. `src/components/portal-design.ts` has which portal goes with which game. Users turn it by dragging or with the arrow keys, and a double-click turns it back. Figures without a model stand on it as flat pictures. If the PC or phone can't show WebGL 2, a flat picture of the portal takes its place.
- The portal from Spyro's Adventure is `src/assets/portals/spyros-adventure.glb`, made from a 3D scan of the real one in [Skylanders-Models](https://github.com/TheDevAtlas/Skylanders-Models). The scan has a million triangles and this has 24,000. Its sizes are in meters, and the middle of the surface that figures stand on is at zero. That repository doesn't have a license or say who made the scan.
- The portal from Trap Team is `src/assets/portals/trap-team.glb`, made from a 3D scan of a real one that was made for Skylauncher. `bun scripts/trap-team-portal.js <folder with the scan>` cleans up the scan and makes the model from it. The stones, the gate and the clamps are the scan's own, with fewer triangles. The ring, the clear floor and the grille behind the gate didn't scan well, so the script makes them again from the sizes, colors, bumps, cracks and holes that the scan does have. It also makes what the scan is missing, such as the sides of the clamps' feet. The scan itself isn't in this repository because it's 28 MB. Add `1024` after the folder for smaller textures, which is quicker for trying things out.
- The size of a new portal comes from its model, but the surface that figures stand on must be as big as on the others. A material with `BLEND` in its `alphaMode` is clear, such as the floor of the one from Trap Team.
- The first trap on the portal from Trap Team sits in the hole at the front, like the real ones. All traps have the same six-sided stem, and the hole is 12 mm across so that every one of them fits with 0.1 to 0.2 mm to spare. `trapSlot` in `portal-design.ts` has where a trap comes to rest. A trap also stands among the figures if it's the second one, or if the portal has no hole for it.
- The 3D figures stand on the bases of the real ones: a sculpted part for each of the eight elements, on plastic in the color of the game that the figure came with. Both come from the numbers in the figure's file, and only the characters of Spyro's Adventure have them for now. The bases in `src/assets/bases` are Skylauncher's own, not from a game or a scan. `scripts/figure-bases.js` makes them: `bun scripts/figure-bases.js fire`.
- The flat pictures are `original.webp` and `trap-team.webp` in `src/assets/portals`, rendered from the 3D models at a tilt of one radian. Those ending in `-light` are only the parts that light up, in gray, which the app gives the color that the game sets. After a change to a model, its pictures need to be rendered again. `src/components/portal.tsx` shows them.
- **Don't add pictures from shops or individual creators**: use game databases, or read them from the user's own game.

### Games in Dolphin

Dolphin only shows a game the USB devices on a list in its settings. It also has settings for single games, in the `GameSettings` folder of its user folder, and reads them each time that game starts. Turning on a game puts this in the file for all its regions, such as `SSP.ini` for Spyro's Adventure:

```ini
[Dolphin.USBPassthrough]
Devices = 1430:0150
[Dolphin.EmulatedUSBDevices]
EmulateSkylanderPortal = False
```

- A game's own list replaces the user's list for every game, so Skylauncher copies those devices into it. Devices the user adds to that list later don't reach the game until they turn it off and on again.
- Dolphin's own emulated portal is off in games that are turned on, because a game would use that one instead.
- Files for one region or version, such as `SSPE52.ini`, win over the shared one. Skylauncher changes those too if they already have these settings.
- Turning off a game takes the settings out again. Everything else in the files stays as it was.
- Skylauncher finds the user folder with the same rules as Dolphin, for the copy chosen in Skylauncher. A different portable copy, or a Dolphin started with `-u`, has its own settings.

### The USB driver

The portal needs [usbip-win2](https://github.com/vadimgrn/usbip-win2) 0.9.8.1, a free driver by Vadym Hrynchyshyn (BSD 2-Clause). Skylauncher doesn't include it. The setup step on the Portal screen downloads the installer from GitHub, checks its SHA-256 hash and signature, and only then asks Windows for permission to run it. Setup ends with a restart. Users can remove a driver that Skylauncher installed in Settings, which also needs a restart.

A PC has one copy of this driver, shared by every program that uses it. Skylauncher must never get in the way of the others:

- It uses a copy that's already there, and never updates, replaces or removes a copy it didn't install. `ownDriver` in `settings.json` tells which copy is its own.
- Some programs, such as the game streaming host Rubylight, lock the driver so that only administrators can use it. Skylauncher leaves the lock alone. When the user plugs in the portal, Windows asks for permission, and only the driver's own `usbip.exe attach` command runs as administrator. Skylauncher and Dolphin don't. The portal isn't plugged in at startup then, because that would show a prompt nobody asked for.

While the driver is installed, any program on the PC can plug in virtual USB devices without administrator permission. The setup step says so. Keep that warning if you change the text.

To move to another driver version, update `installer` in `src-tauri/src/driver/mod.rs`, then test installing, using and removing it on a real PC.

### Code

| Where | What it does |
| --- | --- |
| `src-tauri/src/portal/` | The portal, its figures, and offering it as a USB device over USB/IP on `127.0.0.1` |
| `src-tauri/src/driver/` | Installing, removing and using the USB driver |
| `src-tauri/src/games.rs` | Turning the portal on and off for games, in Dolphin's settings |
| `src-tauri/src/figures.rs`, `catalog.rs` | Finding, creating and importing figure files, and the catalog of Spyro's Adventure figures and Trap Team traps. The frontend gets IDs, never paths |
| `src-tauri/src/pictures.rs`, `lzma.rs` | Reading the figures' pictures from the game, and unpacking its files |
| `src-tauri/src/models/`, `dolphin_tool.rs` | Making pictures and 3D models of whole figures from the game's models, and running `DolphinTool.exe` |
| `src/components/figure-picture.tsx` | Showing the figures' pictures |
| `src/components/portal-3d.tsx`, `src/lib/portal-scene.ts`, `src/lib/glb.ts` | The 3D portal: turning it, drawing it, and reading model files |
| `src/components/portal-screen.tsx`, `portal-setup.tsx`, `add-figures.tsx` | The Portal screen, the setup step, and adding or importing figures |
| `src/components/settings-screen.tsx`, `settings-layout.tsx` | The Settings screen, and the sections and rows it's made of |

To see the locked state on your own PC, start the driver with the security setting `D:P(A;;GA;;;SY)(A;;GA;;;BA)` on its device, `ROOT\USB\0000`, and clear the setting afterwards.

`cargo test` never installs or removes the driver. It skips three tests that need real files:

- To check a downloaded driver installer against the pinned hash and signature, set `SKYLAUNCHER_DRIVER_INSTALLER` to its path and run `cargo test -- --ignored installer`.
- To make the pictures from real copies of Spyro's Adventure and Trap Team, set `SKYLAUNCHER_GAMES` to the folder with both games, `SKYLAUNCHER_GAME` to the file of Spyro's Adventure and `SKYLAUNCHER_DOLPHIN` to `Dolphin.exe`, then run `cargo test --release -- --ignored real_game`. To look at the pictures, run only `every_picture` or `every_portrait` with `SKYLAUNCHER_PICTURES` set to an empty folder outside the repository.
