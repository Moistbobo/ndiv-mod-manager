# NDIV Mod Manager

A mod manager for [**Never Die in Vain**](https://ndiv.itch.io/neverdieinvain), in the style of
Mod Organizer. Your mods live in their own folder, and the manager links the ones you tick into the
game's `mods` folder. Untick a mod and its link goes away. The mod itself stays where it is.

The game is a free Windows download from [itch.io](https://ndiv.itch.io/neverdieinvain). The
manager's latest build is on the [Releases page](https://github.com/Moistbobo/ndiv-mod-manager/releases/latest).

![The manager in the dark theme](docs/screenshots/dark.png)

## Versions

| Manager | Never Die in Vain |
|---|---|
| 0.2.0 | 0.7.6 and older, and expected to work with later versions. Adds the Mod Editor. |
| 0.1.0 | 0.7.5 and older |

The version is in the window's title and in the settings. If a game update breaks something, the fix
comes as a patch release, such as 0.2.1.

## Features

- **Tick to enable.** Each ticked mod is linked into `<game>\mods`: a junction for a folder mod, a
  hard link for a zip, or a copy when the mods and the game are on different drives.
- **Profiles.** Keep a different set of ticks for each setup, and switch between them.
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
- **Select several.** Click a row to select it, Shift+click for a range, Ctrl+click to add or remove
  one. **Select All** and **Deselect All** sit above the list, and **Enable** and **Disable** act on
  the selected rows.
- **Right-click menu.** **Edit** opens a mod in the Mod Editor. **Open file location** shows the mod or pilot in Explorer. **Delete** removes
  it for good, after a dialog that lists every path.
- **Filter.** Search all fields, or pick one: name, version, game version or author.
- **Light, dark or system theme.**
- **Four languages.** English, 简体中文, 繁體中文 and 日本語. It follows the Windows language
  unless you pick one.
- **Mod Editor.** Change the numbers of a mod's guns and shields in a form, without opening its
  `.json`.
- **Three pages.** **Mods**, **Custom Pilots** and **Mod Editor** have their own tab and filter.
- **Date added.** Both lists show when the manager first saw each item. The date stays the same when
  a mod is rebuilt. For items you had already, it is when the file or folder was created.
- **Refresh.** Reads the game, mods and pilots folders again. It changes no links.
- **Settings behind the gear.** The gear button beside the tabs opens the settings: game folder, mods
  and pilots folders, theme and language.

![The manager in the light theme](docs/screenshots/light.png)

## Usage

1. Get the game from [itch.io](https://ndiv.itch.io/neverdieinvain) and the latest
   `ndiv_mod_manager.exe` from the [Releases page](https://github.com/Moistbobo/ndiv-mod-manager/releases/latest).
   Put the exe in a folder of its own. A subfolder of the game folder is easiest: the manager then
   finds the game by itself.
2. Start it. If it can't find the game, click **Choose…** in the top bar and select the Never Die in
   Vain folder, the one that contains `NDIV.exe`. You can change it later in the settings (the gear).
3. Add mods:
   - Drop a mod `.zip` or mod folder onto the window to copy it into the mods folder, **or**
   - Click the gear beside the tabs, then **Change…** under **Mods folder**, and choose a folder
     that already holds your mods.
4. Tick the boxes of the mods you want and press **Launch**. The manager links them into the game, then starts it.
5. **The first time** a mod is linked, tick it once in the game's MODS menu and restart the game.
   After that, ticking and unticking it in the manager is enough.

### Profiles

The **Profile** box above the mod list holds named sets of ticks. One profile is always active, and
every tick is saved into it. The manager starts with `Default`.

- **New…** makes a profile with the same ticks as the one shown, and switches to it.
- **Rename…** and **Delete…** act on the profile shown. Deleting a profile keeps the mods, and the
  only profile can't be deleted.
- Switching changes nothing in the game by itself. Press **Launch** to apply the profile. If a new
  build of a ticked mod finishes first, the whole profile is applied then.
- A mod that one profile leaves out and another brings back returns at the bottom of the game's
  MODS list, because the game keeps the load order (see below). Profiles don't store an order.
- Profiles hold mods only. Custom pilot ticks are the same in every profile.

### Mod Editor

The **Mod Editor** tab lists every mod that has a gun or a shield. Pick one to change it, or
right-click the mod on the **Mods** page and pick **Edit**.

- **Author:** the mod's author, saved into its `mod.json`. It belongs to the whole mod.

- **Guns:** name and description, the 13 numbers under `stats` (fire rate, damage, pellets, spread,
  round speed, penetration, magazine, reload, spares, sway, kick and bloom), the fire selector,
  scope zoom levels (two-handed guns) and the fire and reload sounds.
- **Held with:** one hand or two. It changes the defaults, and two hands adds the scope zoom. The
  mod's model points are not touched.
- **Fire rate:** type it in rounds a second, as the game counts it, or in rounds a minute. The
  **Input unit** switch changes only the form, and is remembered. The file always holds rounds a second.
- **Sounds:** pick one of the game's own, or **Choose file…** for an `.ogg` (Vorbis), `.wav` or
  `.mp3` of your own up to 4 MB. The whole file is decoded first, and one that can't be played is
  refused. On **Save** it is copied into the mod, under `assets/mods/<id>/editor_sounds/`.
- **Shields:** name and description, style, plates and block lift.
- A value marked **default** is left to the game. **Reset** puts a value back to that.
- The ranges are the modding kit's. A number already outside its range stays in the file, and the
  row shows what the game uses instead.
- **Save** writes into the mod's folder or zip, and needs the game closed. Only the values you
  changed are different afterwards. Model points and file paths are not editable.
- **Restore original** puts the file back as it was before your first save.
- A rebuild or an update of the mod replaces your changes. The page says so when that happens.
- Unsaved changes are kept while you look at other items, and are lost if you close the manager.
- In multiplayer everyone needs the same files.

The gun settings beyond rate, damage, spread and magazine need game version 0.7.6 or newer.

### Custom pilots

The **Custom Pilots** tab holds your `.glb` pilot models. Set their
folder in the settings (the gear), or drop a model onto the window.

- Click a row to open the pilot in the side panel. Click its box to tick it.
- A tick takes effect at once, and the game must be closed. Pick which character the pilot
  replaces in the game, under MODS > CUSTOM PILOTS.
- The first tick moves a loose `name.glb` into a `name\` folder, with the `pilot.json` the game
  keeps its settings in. The game's `custom_pilots` folder then holds a junction to it.
- A pilot added from the game's menu shows **ADDED IN GAME**. Unticking it moves its folder into
  your pilots folder.
- To update a model, drop the new `name.glb` beside the `name\` folder, then untick and tick it.

The side panel shows the pilot you clicked last:

- **Profile image.** The `portrait.png` in the pilot's folder, above the model. It shows at half
  of its native 244 × 250 size (122 × 125) when there is room and shrinks on shorter windows. A
  loose model has no folder yet, so the panel explains how to add one. The image is only shown,
  never changed.
- **Model.** Drag to rotate, scroll to zoom, right-drag to move, double-click to reset. It shows the
  rest pose with its base textures, without animations, facial morphs or the game's shading.
- **Background.** The `background` text in the pilot's `pilot.json`, which the game's AI chat reads.
  **Save** changes only that field, and needs the game closed. Unsaved text is kept while you look at
  other pilots, and is lost if you close the manager. Saving for a loose `name.glb` moves it into a
  `name\` folder first.

The game's custom pilot folders aren't documented in the modding kit, so a game update may change
them. This was written against 0.7.3.

### Localizations

The **Localizations** tab holds your `.po` translations of the game (0.7.6 or newer). Set their
folder in the settings (the gear), or drop a `.po` onto the window.

- A tick puts the file in the game's `user-dropbox` folder. The game must be closed. Then pick the
  language in the game, under SETTINGS > GAMEPLAY > LANGUAGE.
- A file you put in `user-dropbox` yourself shows **ADDED IN GAME**. Unticking it moves it into your
  localizations folder. Your music in the same folder is not touched.
- Dropping a file with the same name as one in the list replaces it.

### Deleting

**Delete** in the right-click menu can't be undone: nothing goes to the Recycle Bin. It needs the
game closed. The dialog lists the real files, which may be your build output.

- **A mod** is taken out of the game's `mods` folder, then deleted from your mods folder.
- **A pilot** is deleted everywhere it has that name: its folder, a loose model in your pilots
  folder, and the game's own folder if you added it from the game's menu.
- A junction is only unlinked. What it points to is kept.

Rows the filter hides are never selected, so **Enable**, **Disable** and **Delete** can't reach them.

### Things the manager can't do

- **Load order.** The game keeps the order of the MODS list itself. When two mods replace the
  same file, the one lower in that list wins. A mod you turn off and on again returns at the bottom
  of the list, so check the order in the game afterwards.
- **The first tick.** A mod the game has never seen must be ticked in its MODS menu once.
- **Changes while the game runs.** **Launch** does nothing while the game is running. Close the game
  first.

The manager never opens or changes the game's own files. It only adds and removes entries in the
game's `mods` and `custom_pilots` folders.

## Files

All of these sit beside the exe, so you can move the whole setup as one folder.

| File | What it holds |
|---|---|
| `config.json` | Game folder, mods and pilots folders, theme, language |
| `profiles.json` | The profiles, the mods ticked in each, and which one is active |
| `deployed_pilots.json` | The pilot links the manager has made |
| `custom_pilots\\` | Pilot models, unless you chose another folder |
| `deployed.json` | The links the manager has made in the game's `mods` folder |
| `added.json` | When each mod and pilot was first seen |
| `edit_backups\` | What **Restore original** in the Mod Editor uses |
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

An `id` may contain only lowercase letters, digits, `-` and `_`. In the mods folder, a zip must be
named after the `id` (`my_mod.zip`). A folder mod can have any folder name, and is linked into the
game as `mods\my_mod`. Edits to its files reach the game through the link, without a rebuild.

If two entries have the same `id`, only one is listed: the one named after the `id`, otherwise the
first by name. The log names the one that was skipped.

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

Every push to `master` runs the same checks on GitHub Actions and builds the exe. When the
`version` in `Cargo.toml` has no release yet, the build is also published as release `v<version>`,
with the commits since the last release as its notes. Download the latest one from the Releases
page.

To release, raise the version in `Cargo.toml`, run a build so that `Cargo.lock` follows, and add it
to the table under [Versions](#versions).

### Code layout

| Module | Role |
|---|---|
| `game.rs` | All Never Die in Vain rules: file names, ids, ignored files, launching |
| `store.rs`, `manifest.rs` | Reading mods and their `mod.json` |
| `deploy.rs` | Plans the links (a pure function), then applies them through the journal |
| `link.rs` | Junctions, hard links and copies, and recognising them later |
| `pilots.rs` | Listing custom pilots and switching them on and off |
| `localizations.rs` | Listing `.po` translations and switching them on and off |
| `equipment.rs` | Reading, changing and saving gun and shield files |
| `sound.rs` | Checking a sound file before it goes into a mod |
| `conflict.rs` | Files replaced by more than one mod |
| `watch.rs` | Noticing finished builds in the mods folder |
| `config.rs` | Versioned JSON files, saved atomically |
| `profiles.rs` | The named sets of ticked mods |
| `model.rs` | Reading a `.glb` into triangles for the preview |
| `added.rs` | The dates mods and pilots were first seen |
| `text.rs` | Every word the manager shows, in each language |
| `ui/` | The window, the themes, row selection and small painted widgets |

## Disclaimer

This is an unofficial, fan-made tool. It is not affiliated with, sponsored by or endorsed by ndiv,
the developer of Never Die in Vain.

The software is provided **"AS IS"**, without warranty of any kind, express or implied, including
but not limited to the warranties of merchantability, fitness for a particular purpose and
non-infringement. In no event shall the author be liable for any claim, damages or other liability,
whether in an action of contract, tort or otherwise, arising from, out of or in connection with
the software or the use or other dealings in the software.

The manager adds and removes links in your game folder, and **Delete** removes mod and pilot files
for good. Use it at your own risk, and keep copies of anything you don't want to lose.

## License

MIT. See [LICENSE.md](LICENSE.md).
