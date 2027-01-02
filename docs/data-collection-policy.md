# Data collection policy

For players. Back to the [README](../README.md).

This page says what the manager sends to the developer, and then how to back up, remove and delete
your data on your own PC.

## Crash reports and usage statistics

On its first start, a release asks whether it may send crash reports and usage statistics to the
developer. Nothing is sent before you press **Share**, and nothing after **No thanks**. Change the
answer in the settings with **Share crash reports and usage statistics**. The question and
the settings both link to this page.

They go to [Sentry](https://sentry.io), an online service. This is all that is sent:

- **When the manager starts and closes**, and whether it crashed.
- **A crash:** where in the manager's code it happened, and the names of the program files and
  Windows libraries that were loaded, without their folders. The error message is sent only when it
  is fixed text of the program.
- **Features:** that you opened a tab or used a feature, such as Launch, a new profile, a contact
  sheet or an export.
- **Once per start:** the game's version, the language, whether the Mod Editor is on, and how many
  mods, pilots and user files you have. This is sent when the manager knows the game folder, or
  when you close it without one. The version then reads `no_folder`.
- **With all of these:** the manager's version, a random ID, and, with a crash, the Windows version
  and the type of processor.

Never sent: the names of mods, pilots, profiles or files, folder paths, anything you type, the name
of your PC, the log, or the game's saves. Sentry sees your IP address when the manager connects, as
any site does, and is set not to store it.

The random ID is made when you press **Share**, and turning sharing off deletes it. Exports don't
hold it. `ndivmm-cli` sends nothing, and neither does a manager you build yourself. The code is in
[src/telemetry.rs](../src/telemetry.rs).

### Why it is collected

The data is used to fix crashes and to decide which features to work on. It is not sold, and it is
not used for advertising. It is collected only with your consent, which you give with **Share** and
can take back in the settings at any time.

### Ask for your data or have it deleted

Write to <moistbobosub@gmail.com> to get a copy of what was sent from your copy of the manager, or
to have it deleted. Include your random ID. The settings show it under **Share crash reports and
usage statistics** while sharing is on, and **Copy** puts it on the clipboard. Copy it before you
turn sharing off, because that deletes the ID, and without it your data cannot be told apart from
anyone else's.

## Back up your data

In the settings, **Export all data…** writes one zip file with your mods, pilots and their records,
translations, music, decals, mods with code, profiles, mod and pilot folders, dates added, Mod Editor originals,
and settings. It also records what is switched on, except for mods with code. Folder paths, the links
the manager made, allowed scripts, the permission for `ndivmm-cli`, the log and the game's saves
are not in it. [`ndivmm-cli`](command-line.md) can export and import the same file.

Only files the manager recognizes are exported. Anything else in your folders is listed when the
export ends. Pilots added from the game's own menu live in the game folder and are not included.

**Import data…** reads such a file and adds what it holds. Nothing is deleted or replaced: a mod
version, pilot, file or profile you already have is kept and listed as skipped. If you already have
another version of a mod, the new one is added and yours stays in use. The archive's mod and pilot
folders are added, and a mod or pilot you already filed stays where you put it. An install with nothing set
up also takes the archive's profiles, settings and what was switched on. **Into a new profile** puts
the archive's ticked mods in a profile of their own and leaves your other profiles and settings as
they are. A damaged file, one from a newer manager, a running game or too little free space changes
nothing. Allowed scripts and the permission for `ndivmm-cli` are never imported. A mod with code
arrives off and waits for you to accept the disclaimer. One whose settings or files a dropped
package could not bring makes the whole file count as damaged. An export that holds mods with code
needs a manager that knows them, and so do one that holds folders or pilot folders.

## Remove the manager

In the settings, **Delete all data…** offers two levels. The game must be closed.

- **Remove from the game** takes out every link and copy the manager made in `mods`,
  `custom_pilots`, `user-dropbox` and `decals`, takes mods with code out of the game folder and
  `override.cfg`, takes your overrides out of `override.cfg`, and unticks the mods of the active
  profile. The library, profiles, settings and your overrides file stay. The next **Launch** puts
  the overrides in again.
- **Also delete the library and settings** then deletes the `store`, `custom_pilots`,
  `user_dropbox`, `edit_backups`, `script_mods` and `overrides` folders beside the manager, its settings, journals and log, and
  the permission for `ndivmm-cli`. It is permanent, and you type `DELETE` first.

Your own files in the game, the game's saves and the manager's `.exe` stay. So does any mods, pilots
or user files folder you chose yourself, and a data folder that is also a folder of the game, as
`custom_pilots` is when the manager sits beside `NDIV.exe`. Because the game has a folder of that
name, `custom_pilots` also stays unless the manager recorded that it made it. A folder that was
already there, including one from an earlier version of the manager, is kept. Marks the manager made in
`override.cfg` to switch scripts off stay too. If something is in use, the dialog names it, and
**Try again** picks up where it stopped.

## Deleting

**Delete** is permanent. Nothing goes to the Recycle Bin.

The game must be closed. The dialog lists every file that will be deleted, so check it: the list may
include your build output. If an entry is a junction, only the link is removed.

## Limits

- **Load order** is set by the game. See [Conflicts](mods.md).
- While the game is running, the **Launch** button reads **Game running** and does nothing. If
  your ticks differ from the mods in the game, the Mods tab says when they apply.
- **Files** the manager reads, with their size limits, are listed in
  [file-inputs.md](file-inputs.md).

The manager doesn't change the game's own files. It adds and removes entries in `mods`,
`custom_pilots`, `user-dropbox` and `decals`.

## Files

Everything sits beside the exe, so you can move the whole setup as one folder.

| File or folder | What it holds |
|---|---|
| `config.json` | Your settings, the `override.cfg` lines you switched off, and whether you share crash reports, with the random ID |
| `profiles.json` | Your profiles |
| `folders.json` | The folders of the mod list, once you make one |
| `pilot_folders.json` | The folders of the pilot list, once you make one |
| `store\` | Mods, unless you chose another folder |
| `custom_pilots\` | Pilots, unless you chose another folder |
| `user_dropbox\` | Translations, music and (in `decals\`) decals, unless you chose another folder |
| `deployed.json`, `deployed_pilots.json`, `deployed_localizations.json` | The links the manager made (`deployed_localizations.json` covers both translations and music) |
| `deployed_music_menu.json`, `deployed_music_base.json`, `deployed_music_combat.json` | The links to songs in the game's music folders |
| `deployed_decals.json` | The links to decals in the game's `decals` folder |
| `script_mods\` | Mods with code, each version in a folder of its own. `.merged` in it holds the folders that several of them share |
| `deployed_scripts.json`, `script_blocks.json` | The links to mods with code, and what the manager wrote in `override.cfg` |
| `overrides\` | Your settings that win over mods with code and `override.cfg`, in one file for each game folder. An export leaves them out |
| `added.json` | When each item was first seen |
| `edit_backups\` | The originals for **Restore original** |
| `ndiv_mod_manager.log` | What the manager did |

The manager records each link before it makes it. After a crash or a power cut, it rolls back the
unfinished change on the next start. It only removes links it made itself.

Upgrading from a version with a `localizations\` folder: on first start it is renamed to
`user_dropbox\` and its links are kept. A custom translations folder chosen in the settings becomes
the User Dropbox folder.
