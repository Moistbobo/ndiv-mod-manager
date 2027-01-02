# Packaging an `override.cfg` mod for the mod manager

For mod makers, and AI agents helping them, whose mod runs scripts through `override.cfg`. Follow
this and players can drop your zip on the manager to install, update, switch off and combine it
with other mods. Your mod still works when it is installed by hand.

This needs manager 0.6.0 or later. You need no `mod.json`, no installer and nothing written
specially for the manager.

**Using an AI agent?** Give it this prompt in your mod's folder:

```text
Read https://github.com/Moistbobo/ndiv-mod-manager/blob/master/docs/packaging-code-mods.md
and change how my mod is packaged to follow it. Don't change what the mod does. Keep my folder and
autoload names if the mod is already released. Tell me what you changed and what you couldn't check.
List every command in my mod that the manager warns players about, with the file, what it does
and why the mod needs it. Don't hide any of them.
```

## Quick version

```
MyMod_tag_v1.2.0.zip
├─ override.cfg
├─ README.txt
├─ MyMod_tag/            all your scripts and assets
│  └─ Boot.gd
└─ mods/                 only if you ship ordinary mods too
   └─ my_gun.zip
```

```ini
[autoload]
MyModTag="res://MyMod_tag/Boot.gd"
```

- [ ] `override.cfg` is at the top of the zip, beside your folder and not inside it
- [ ] Your folder and autoload names are unique, and stay the same in every version
- [ ] The zip name ends its name with the version, such as `_v1.2.0`
- [ ] `override.cfg` has only plain one-line settings
- [ ] The mod works without a `.bat`, and never edits `override.cfg` itself
- [ ] Files your mod creates have names that aren't in the zip

## The zip

**Put `override.cfg` at the top.** The manager treats the folder that holds it as the game folder.
If it is inside `MyMod_tag/`, your scripts land in the wrong place and the mod doesn't load. The
manager still accepts such a zip, and lists the scripts as missing in the Add dialog.

One or two folders around the whole package are fine, as long as nothing sits beside them.

**Keep everything in your own folder.** At **Launch** the manager links each top folder beside
`NDIV.exe`. Of the loose files at the top, it links only `.gd`, `.gdshader`, `.tscn`, `.tres`,
`.res`, `.json` and `.cfg`. Others, such as a `.png` or `.csv`, never reach the game.

**What is left out**

| In the zip | What happens |
|---|---|
| `.bat` and `.cmd`, anywhere | Not installed |
| `.exe`, `.dll`, `.pck`, `.ps1`, `.com` at the top | Not installed |
| `custom_pilots/`, `user-dropbox/`, `decals/`, `MISSION_KIT/` | Not installed. Tell players to add these separately |
| `mods/`, zips at the top, folders with a `mod.json` | Added to the player's mod list as ordinary mods |

So don't put scripts in `mods/`: the autoload won't find them.

**No `override.cfg` in the zip?** The manager looks in your `.txt` and `.md` files for a line such as
`MyModTag="res://MyMod_tag/Boot.gd"` and asks the player to confirm it. Shipping the file is safer.

## `override.cfg`

The manager doesn't copy your file over the player's. It adds your settings to one block at the end
of theirs, together with those of other mods. To do that it must understand every line:

- blank lines, `;` comments and `[section]` headers
- `key=value` on one line, where the value is a number, `true`, `false`, `null` or a `"..."` string
  with no `\` in it

| In your `override.cfg` | What happens |
|---|---|
| A value over several lines, such as an `[input]` action | Refused. Add the action in your script with `InputMap` |
| A `Vector2(...)`, `Color(...)` or array value | Refused. Set it in your script |
| A byte order mark (Notepad's "UTF-8 with BOM") | Refused. Save as plain UTF-8 |
| An autoload named `Mods`, `Crash`, `Terrain`, `Game`, `Net`, `Pilots` or `Xinba` | Allowed. The player is warned that you replace part of the game |
| `application/config/project_settings_override` | Refused, because it loads a second settings file |
| The renderer driver or `driver/threads/thread_model` | Ignored. They are the player's settings |

The player's own settings win over yours: their lines in `override.cfg`, and the file that **Edit my
overrides** opens. Your mod is then marked **OVERRIDDEN**.

One mod with one autoload is easiest to combine. Start your other scripts from that one.

If you replace part of the game, extend the game's own script, so that the rest keeps working. For
`Mods`, start your script with `extends "res://scripts/mods.gd"`.

## Names and versions

These mods have no ID, so the manager goes by names.

- **Version:** read from the zip's name. Use `v` and the number, as in `MyMod_tag_v1.2.0.zip`. If the
  game's version is in the name too, the number with the `v` wins. Without a version, the manager
  uses the date it was added.
- **New number for every release.** A version the player already has is refused.
- **Updates:** a zip is offered as an update if it shares an autoload name with an installed mod, or
  if at least half of its top folders are the same. The game's own names, such as `Mods`, don't
  count. Rename both and players get a second mod instead of an update. The player can also choose
  to add your zip as a separate mod.
- **Xinba's loader:** if all your zip shares with an installed mod is the `XinbaModules` autoload,
  and their titles differ, the dialog offers to add it as a separate mod first. The title is the
  file name without version numbers, a leading `NDIV_<game>` or `DIV_<game>`, and a trailing `Full`,
  `Update` or `R<n>`.
- **Generic names cause trouble.** With a folder called `Scripts` or an autoload called `Main`, your
  mod can be offered as an update of someone else's. Add your name or a tag.

## Files your mod writes

Your folder in the game is a link to the manager's library, so what you write there is kept.

- **New files follow the player to the next version**, if the next zip has no file of that name.
- **Changes to a file you shipped don't.** The new version's copy is used. Ship
  `settings.default.cfg` and create `settings.cfg` on first run.
- Settings can also go in `user://`, which doesn't depend on the version.
- Deleting the mod in the manager deletes what it wrote in its folder. Files in `user://` stay.
- **Don't write over your own code files:** `.gd`, `.gdc`, `.gdshader`, `.gdextension`, `.tscn`,
  `.scn`, `.tres`, `.res`, `.dll`, `.exe`, `.pck` or `.zip`. The manager then marks the mod
  **CHANGED** and asks the player to accept it again.

## Other mods

- **Don't edit `override.cfg`,** from a script or an installer. The manager writes its block again at
  Launch. Never touch lines that start with `;ndivmm-`.
- **Shared folders:** if two mods ship the same top folder, the manager merges them. Where the same
  file differs, the player sees **CLASH** and the mod with the higher priority number wins. Do
  this only on purpose, such as for an add-on, and give the add-on its own autoload name. An add-on
  is offered as an update of the main mod if half or more of its top folders are the main mod's.
  Give it at least two folders of its own for each one it shares.
- **Load order** is the order the player turned the mods on, or moved them to. If you need
  another mod, look for it with `get_node_or_null` once the game is running, not at startup.

## Scripts

- **Write full paths out:** `preload("res://MyMod_tag/Panel.gd")`. The Add dialog lists the scripts it
  can follow, and warns about ones that are missing. It can't follow a path built at run time.
- **Match upper and lower case** in paths exactly.
- **Support an off switch.** The game's `--no-mods` doesn't stop `override.cfg` scripts by itself.
  Check for it in your script, so that players can rule your mod out when something breaks:

  ```gdscript
  func _ready() -> void:
  	if "--no-mods" in OS.get_cmdline_args() + OS.get_cmdline_user_args():
  		set_process(false)
  		return
  ```

## Code that players are warned about

The manager searches the files it installs, including compiled scripts and zips inside your zip, and
shows the player what it finds before they accept your mod. In an update, anything new is marked
**NEW**.

| Shown to the player | What sets it off |
|---|---|
| Runs other programs | `execute` in a file that names `OS`, `execute_with_pipe`, `create_process`, `create_instance`, `shell_open` |
| Loads native code | `.gdextension`, `.dll`, `.exe`, `.com` and `.ps1` files, `GDExtensionManager`, `load_extension` |
| Uses the network | `HTTPRequest`, `StreamPeerTCP`, `PacketPeerUDP`, `WebSocketPeer` and Godot's other network classes |
| Builds code or calls by name | `source_code`, `Expression`, `bytes_to_var_with_objects`, `ClassDB`, and `call` or `callv` in a file that names `OS` |
| Loads packed files | `load_resource_pack` |
| Can't be checked | `.pck` files, zips inside a nested zip, damaged files, compiled scripts of an unknown Godot version, and anything past what the manager reads |

It looks for these words anywhere in a file, comments included. It doesn't follow what your code
does.

You may use these. A warning doesn't block your mod or say that it is harmful. But you must have a
good reason for each one, and be able to explain what that code does. If you can't, players may treat
your mod as dangerous.

- **Leave it out if you can.** Don't ship test code or tools that the mod doesn't need.
- **Explain it in your README.** For each warning, say which file it is in, what it does, why the mod
  needs it, and what it runs, contacts or loads. For example: "`Transcoder.gd` runs `ffmpeg` to turn
  your recorded clips into videos. It runs only when you save a clip."
- **Name anything you send or download,** and the address it goes to. Ask the player first.
- **Don't hide it.** Don't build the names of commands from pieces of text, or pack your scripts so
  that they can't be read. Ship plain `.gd` files if you can.
- **Explain what is new** in the notes of each update.
- **If an AI agent wrote the code, you still answer for it.** Have it explain each warning, and check
  that the explanation is right before you release.

## Your README

- Explain each warning, as [Code that players are warned about](#code-that-players-are-warned-about)
  says.
- Say that the mod contains code, and what it does. The manager shows players a warning and asks
  them to accept it.
- Give both ways to install:
  - **With the manager:** drop the zip on the window, accept the warning, turn it on under **MODS WITH
    CODE** and press **Launch**.
  - **By hand:** put the folder beside `NDIV.exe` and add your line under `[autoload]` in
    `override.cfg`. Don't tell players to overwrite the file, as it may hold other mods.
- **Moving from a copy installed by hand:** the manager never replaces a folder it didn't put there.
  Players have to remove your old folder and your line in `override.cfg` first. Tell them which
  files to keep.

## Check it

Drop the zip on the manager and read the dialog before you accept:

1. The name and version are right.
2. Your scripts are listed and none are missing.
3. Nothing you need is left out.
4. Every warning is one that your README explains.
5. If you have an older version installed, it is offered as an **Update**.

Then turn it on, press **Launch** and try it in the game.

| Message | Fix |
|---|---|
| it has scripts, but nothing says which one the game should load | Add `override.cfg` at the top of the package |
| its override.cfg sets nothing the manager would use | Add your line under `[autoload]` |
| the manager can't combine line N of its override.cfg | Make that line a plain one-line setting. For line 1, check for a byte order mark |
| its override.cfg loads a second settings file | Remove `project_settings_override` |
| it holds a file the manager will not write | Rename that file. Windows must allow the name, and links aren't accepted |
