# NDIV Mod Manager

A mod manager for **Never Die in Vain**, in the style of Mod Organizer. Your mods live in their own
folder, and the manager links the ones you tick into the game's `mods` folder. Untick a mod and its
link goes away. The mod itself stays where it is.

![The manager in the dark theme](docs/screenshots/dark.png)

## Features

- **Tick to enable.** Each ticked mod is linked into `<game>\mods`: a junction for a folder mod, a
  hard link for a zip, or a copy when the mods and the game are on different drives.
- **Your own mods folder.** By default, mods are kept in `store\` beside the exe. Point the manager
  at another folder, such as your build output, and it uses that instead.
- **New builds deployed as they finish.** The manager watches the mods folder. When a ticked mod is
  rebuilt, its new version is linked into the game. If the game is running, the update waits until
  the game exits.
- **Conflict check.** Two ticked mods that replace the same game file are flagged, with the file
  and the mods involved.
- **Safe changes.** Each link is recorded in `deployed.json` before it is made, so a crash or a
  power cut is rolled back on the next start. The manager only removes links it made itself.
- **Version check.** The top bar shows the installed game's version, read from the game's
  `CHANGELOG.txt`. Each mod shows the game version it was made for, in red with a **GAME VERSION**
  badge when it doesn't fit: a mod made for `0.7` fits any `0.7.x`.
- **Filter.** Search all fields, or pick one: name, version, game version or author.
- **Light, dark or system theme.**
- **Settings behind the gear.** The gear button beside the mod count opens the settings: game folder,
  mods folder and theme.

![The manager in the light theme](docs/screenshots/light.png)

## Usage

1. Put `ndiv_mod_manager.exe` in a folder of its own. A subfolder of the game folder is easiest:
   the manager then finds the game by itself.
2. Start it. If it can't find the game, click **Choose…** in the top bar and select the Never Die in
   Vain folder, the one that contains `NDIV.exe`. You can change it later in the settings (the gear).
3. Add mods:
   - Drop a mod `.zip` or mod folder onto the window to copy it into the mods folder, **or**
   - Click the gear beside the mod count, then **Change…** under **Mods folder**, and choose a folder
     that already holds your mods.
4. Tick the mods you want and press **Launch**. The manager links them into the game, then starts it.
5. **The first time** a mod is linked, tick it once in the game's MODS menu and restart the game.
   After that, ticking and unticking it in the manager is enough.

### Things the manager can't do

- **Load order.** The game keeps the order of the MODS list itself. When two mods replace the
  same file, the one lower in that list wins. A mod you turn off and on again returns at the bottom
  of the list, so check the order in the game afterwards.
- **The first tick.** A mod the game has never seen must be ticked in its MODS menu once.
- **Changes while the game runs.** **Launch** does nothing while the game is running. Close the game
  first.

The manager never opens or changes the game's own files. It only adds and removes entries in the
game's `mods` folder.

## Files

All of these sit beside the exe, so you can move the whole setup as one folder.

| File | What it holds |
|---|---|
| `config.json` | Game folder, mods folder, ticked mods, theme |
| `deployed.json` | The links the manager has made in the game's `mods` folder |
| `store\` | Mods dropped onto the window, unless you chose another mods folder |
| `ndiv_mod_manager.log` | A log of everything the manager did |

## Mod format

A mod is a `.zip` or a folder containing a `mod.json`:

```json
{
  "id": "my_mod",
  "name": "My Mod",
  "version": "1.0",
  "author": "you",
  "description": "What it does",
  "game_version": ""
}
```

An `id` may contain only lowercase letters, digits, `-` and `_`. In the mods folder, the zip or
folder must be named after the `id`: `my_mod.zip` or `my_mod\`.

## Building

You need Rust (stable, MSVC toolchain) on Windows.

```powershell
cargo build --release          # target\release\ndiv_mod_manager.exe
.\check.ps1                    # fmt, clippy -D warnings, tests
```

One test reads real mods and is skipped by default. To run it, set `NDIV_MODS_DIR` to a folder of
mods first:

```powershell
$env:NDIV_MODS_DIR = "C:\path\to\mods"; cargo test -- --ignored
```

### Code layout

| Module | Role |
|---|---|
| `game.rs` | All Never Die in Vain rules: file names, ids, ignored files, launching |
| `store.rs`, `manifest.rs` | Reading mods and their `mod.json` |
| `deploy.rs` | Plans the links (a pure function), then applies them through the journal |
| `link.rs` | Junctions, hard links and copies, and recognising them later |
| `conflict.rs` | Files replaced by more than one mod |
| `watch.rs` | Noticing finished builds in the mods folder |
| `config.rs` | Versioned JSON files, saved atomically |
| `ui/` | The window, the themes and small painted widgets |
