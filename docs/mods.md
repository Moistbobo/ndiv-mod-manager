# Mods and profiles

For players. Back to the [README](../README.md).

To use a folder that already holds your mods, such as your build output, open the settings and
change the **Mods folder**. Otherwise mods are kept in `store\` beside the exe.

- **All, Enabled, Disabled.** The switch above each list shows only the ticked or unticked rows. The
  other tabs have it too.
- **Select several.** Shift+click selects a range. Ctrl+click adds or removes one. **Enable** and
  **Disable** act on the selection.
- **Right-click** a mod to edit it, show it in Explorer, or delete it.
- **Keys.** **Ctrl+A** selects all the rows shown, **Delete** deletes the selection after asking, and
  **Ctrl+F** puts the cursor in the filter. They work on Mods, Custom pilots and User files, where
  they act on the panel you clicked last. In the Mod Editor, **Ctrl+F** finds an item and **Delete**
  removes a patch or research tree. **✕** beside a filter empties it.
- **Added in game.** The side panel lists the mods you put in the game's `mods` folder yourself
  under **ADDED IN GAME**; the manager does not change them.
- **Several versions.** Drop another version of a mod onto the window to keep both. The **VERSION**
  column then has a list: click a version to use it from the next launch, or **✕** to delete only
  that one. All profiles use the same version. Deleting the mod from its row deletes every version.
- **Filter** by name, version, game version, author, or all of them.
- **Conflicts.** The manager warns you when two ticked mods replace the same game file, or when their
  patch files (game version 0.7.10) set the same key to different values. Click the yellow warning to
  see each mod's value, and which one is used or overwritten. Point at a mod marked **CONFLICT** to
  highlight the mods it conflicts with. The game sets the load order: when two mods
  replace the same file, the one lower in the MODS list wins, and the list's UP and DN buttons
  move a mod. The manager only reads that order from the game's settings. A mod never conflicts with one it needs, because the game
  always loads that one first. The files of a mod's own switches (game version 0.8.0) count only
  while the switch is on, as the game saved it, or by its `default` before you change it.
- **Mods that need other mods.** From game version 0.7.10 a mod can list the mods it needs
  (`requires` in `mod.json`). Ticking it also ticks those, and unticking a mod also unticks the ones
  that need it. **NEEDS A MOD** marks a ticked mod the game will skip; hover over it to see why.
- **Collections.** A mod that needs two or more mods by its own author, such as the main mod of a
  big package, is shown as one row with its members folded under it. The triangle unfolds it. Its
  tick turns all of them on or off, and shows a dash while only some are on. Unticking it keeps the
  members that another ticked mod needs. There is one level only, and a mod that two collections
  need stays on its own row. When the filter or the switch hides some members of an unfolded
  collection, the row's tick still changes the whole package. **Select all** takes the collection's
  own row only if it matches too, and **Enable** / **Disable** do not add the hidden members to it.
  What a selected mod needs, or what needs it, still follows it as above.
- **Folders.** Sort the list into folders. Select mods, right-click them and use **Move to folder**,
  or drag them onto a folder's row. **New folder** above the list makes an empty one, and
  right-clicking a folder renames or deletes it. Deleting a folder keeps its mods. A folder's
  triangle unfolds it, and its tick turns all of its mods on or off. A mod is in one folder or none,
  folders are the same in every profile, and they do not change which mods load or their order. A
  collection moves as a whole. Mods with code are listed in the side panel and have no folders.
  **Auto categorize** files the mods that are in no folder by what they hold: guns, shields, racks,
  machines, aim profiles, Beta, pilots, strain or research. A mod with several of these goes to
  **Mixed**, a collection to **Packages**, and a mod with none, such as a texture or sound swap, to
  **Other**. A research tree that comes with other items does not make a mod Mixed. It asks before
  it moves anything.
- **Package folders.** Drop a folder that is not a mod but holds mods, such as an extracted package,
  to add them all. The manager looks for mod folders and zips in that folder and in its `mods`
  folder, and asks before adding them. A zip that holds only mods works the same way. A package that
  also loads scripts through `override.cfg` is a mod with code, described below.
- **Mods with code.** Some mods add scripts that the game loads through `override.cfg`. Drop the
  whole zip or folder on the window. A dialog lists what it runs and adds, what is left out, and
  which mods it may clash with. **Add** stays greyed until you tick **I understand**: these mods run
  code on your PC with your Windows account's access. The manager can't tell whether a mod is safe.
  Only add mods you trust, at your own risk. A mod with
  no `override.cfg` is taken when its `.txt` or `.md` files show the line, and you are asked to check
  it. `.bat` files are never run, read or stored. A mod that replaces part of the game, such as the
  game's mod loader, can be added, and the dialog warns you that the game or other mods may stop
  working.
  - The dialog also lists what the files it would install reach for: running other programs, native
    code, the network, building code or calling by name, and loading packed files. Compiled scripts
    and zips inside the package are searched too, and what can't be searched is listed as such. In an
    update, **NEW** marks what the version in use didn't have. This is a warning aid, not an
    antivirus: a mod with nothing listed is not thereby safe, and nothing listed blocks a mod. See
    [what sets it off](packaging-code-mods.md#code-that-players-are-warned-about).
  - A new one is off. Turning it on under **MODS WITH CODE** also ticks the ordinary mods that came
    with it, and turning it off leaves them ticked. Changes apply at **Launch**. Each profile has
    its own.
  - A package that shares a script name, or at least half of its folders, with an installed mod is
    offered as an **Update**, or you can **Add as a separate mod**. A name of the game's own, such
    as `Mods`, doesn't count. When all they share is Xinba's loader (`XinbaModules`) and their
    titles differ, adding it separately is the main button. The new version of an update is kept
    beside the old one. The row's version button switches back or deletes one, and
    right-clicking the row deletes the mod. Deleting all of it names how many files you or the mod
    added, which go with it.
  - Game 0.8.0 has Xinba's mod built in. A copy of the old one, in the library or put in by hand,
    is marked **BUILT IN**, and a note says what to turn off. The manager switches nothing off itself.
  - **CLASH** marks mods that are on and bring different files or settings under one name. Click
    the badge for the list.
  - Mods that are on are listed first, by priority, starting with the order you turned them on. In
    a clash the higher number, lower in the list, wins. Drag a row to another place, or right-click
    it to **Move up** (a lower number) or **Move down** (a higher one).
  - **CHANGED** marks a mod whose code differs from when you accepted it: its `.gd`, `.gdc`,
    `.gdshader`, `.gdextension`, `.tscn`, `.scn`, `.tres`, `.res`, `.dll`, `.exe`, `.pck` and `.zip`
    files. Click it to accept again, with the same list of what its files reach for. Launch isn't
    blocked.
  - At Launch their folders are linked beside `NDIV.exe`, and their settings go in one block at the
    end of `override.cfg`, between `;ndivmm-begin` and `;ndivmm-end`. Your own lines are not changed,
    and [your own settings win](#your-own-settings).
    A folder you put beside the game by hand is never touched: a mod that needs that name stays out,
    and the message says what to move. What a script saves in its folder is kept in the library,
    and follows the version in use. If your `override.cfg` has a line of the kind that greys the
    boxes below, no mod with code is put in the game. Mods with code are also off when the game or
    the manager is on a drive without NTFS, such as an exFAT drive. Install them by hand there.
  - An export carries these mods with every version and the files they saved. After an import they
    are off, and each asks you to accept the disclaimer again the first time you turn it on.
- **Installed by hand.** Scripts that `override.cfg` already loads from outside the game's `mods`
  folder are listed in the same panel, each with its path. Untick one to stop it loading from the
  next game start. Ticking it asks first. To switch a script off, the manager puts `;ndivmm-off ` in
  front of its lines, and takes only that away to switch it on. A line you commented out yourself is
  not listed. Changing RENDERER or RENDER THREAD in the game rewrites the file without comments, so
  the manager also keeps those lines in `config.json`. The script stays listed as **OFF** while its
  files are in the game folder, and ticking it puts its lines back.
  Boxes work only when every line of the file is blank, a `;` comment, a `[section]`, or a plain
  `key=value` whose value is a number, `true`, `false`, `null` or a `"..."` string with no `\` in it.
  A multi-line value such as an input map, a byte order mark, or a setting that makes the game load
  a second file greys every box: the scripts are listed but must be switched by hand. A script
  whose name also has a line that loads from `mods` or sets nothing is greyed on its own.
  **CHANGED** marks a script whose `.gd` files differ from when you last allowed them; click it to
  allow them again. **REPLACES GAME** marks one that stands in for a part of the game. The manager
  doesn't check, install or update these scripts.
- <a id="your-own-settings"></a>**Your own settings.** When a setting is set in several places, the
  last of these wins:
  1. Mods with code that are on. Among them, the higher number wins.
  2. Lines you put in `override.cfg` by hand.
  3. Your overrides file. **Edit my overrides**, under **MODS WITH CODE**, opens it in your text
     editor and makes it if it is not there. Each game folder has its own.

  The overrides file has the format of `override.cfg`, with each setting on one plain line. Changes
  apply at **Launch**, also when no mod with code is on. Delete a line, and the value below it applies
  again.
  - **OVERRIDDEN** marks a mod that is on and has a setting that yours replaces. Point at the badge
    to see each setting, and whether your line in `override.cfg` or your overrides file won. An old
    `[autoload]` line in `override.cfg` with the same name as a mod's also replaces the mod's script.
  - If the manager can't read a line of the overrides file, a message names the line, and none of
    your overrides is used. A setting that makes the game load a second file has the same effect.
  - The renderer, the render thread and settings under `ndiv/` are left out, with a message, as you
    choose those in the game.
- **New builds.** When a ticked mod is rebuilt, the manager links the new build. If the game is
  running, it waits until the game closes.
- **Refresh** reads your folders again. It changes no links.

## Profiles

A profile is a named set of ticked mods. Pick one in the **Profile** box, then press **Launch** to
apply it.

- **New…** copies the current ticks into a new profile.
- **Rename…** and **Delete…** act on the current profile. Deleting a profile keeps the mods.
- Profiles don't cover pilots, user files, or load order.
