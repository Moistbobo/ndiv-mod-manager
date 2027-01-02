# NDIV Mod Manager

A mod manager for [**Never Die in Vain**](https://ndiv.itch.io/neverdieinvain), in the style of
Mod Organizer. Tick a mod and the manager links it into the game. Untick it and the link goes away.
The mod itself stays where it is.

![The Mods tab](docs/screenshots/mods.png)

## Get started

New here? The [illustrated user guide](https://moistbobo.github.io/ndiv-mod-manager/) shows every part with
pictures, in the same languages as the manager.

1. Download the game from [itch.io](https://ndiv.itch.io/neverdieinvain). It's free, for Windows.
2. Download `ndiv_mod_manager.exe` from the
   [Releases page](https://github.com/Moistbobo/ndiv-mod-manager/releases/latest).
3. Put the exe in its own folder. If that folder is inside the game folder, the manager finds the
   game by itself.
4. Start the manager. If it can't find the game, click **Choose…** and select the folder that
   contains `NDIV.exe`.
5. Drop a mod `.zip` or mod folder onto the window.
6. Tick the mod and press **Launch**.

**The first time you use a mod**, also tick it in the game's MODS menu and restart the game. After
that, the tick in the manager is enough.

If you change the game folder later, the pilots, translations, music and decals you had on are switched on
in the new folder. If the game is running, this happens when it closes. A file or pilot of the same
name already in the new folder is kept, and the manager tells you. If your pilots or user files
folder cannot be reached, the manager finishes once it is back.

### Verifying the download

The exe is not code-signed, so Windows SmartScreen may warn about an unknown publisher. Every
release is built by GitHub Actions, sent to [VirusTotal](https://www.virustotal.com) for a scan, and
listed with its SHA-256 in the release notes. A release is published even if the scan fails or an
engine flags the file, so check the report linked in its notes; no link means there is no result.
A clean scan means no engine flagged the file. It is not a guarantee. To check that a download is
the unmodified build from this repository:

```powershell
gh attestation verify ndiv_mod_manager.exe --repo Moistbobo/ndiv-mod-manager
(Get-FileHash ndiv_mod_manager.exe).Hash   # compare with the SHA-256 in the release notes
```

Each release also attaches `ndiv_mod_manager.cdx.json`, a CycloneDX SBOM listing every crate in the build.

## What's in it

| Tab | What you do there |
|---|---|
| **Mods** | Turn mods on and off, and keep profiles |
| **Custom Pilots** | Turn `.glb` pilot models on and off, preview them, and edit their background and fighting style |
| **User files** | Install `.po` translations and your own music (`.mp3`, `.ogg`, `.wav`) into the game's `user-dropbox` folder, and your own decals (`.png`, `.jpg`) into its `decals` folder |
| **Multiplayer** | See which of your mods other players need, and compare your list with theirs. Needs game 0.7.10 and the modding kit |
| **Mod Editor** | Change the stats of a mod's guns, shields, pauldron racks, machines, custom TSFs and aim profiles, edit its research tree, pilot classes and servo strain, preview models, and check the balance score of guns and shields. It also lists a mod's BETA numbers and patches. Hidden until you [enable it](docs/mod-editor.md) |

The gear button holds the settings: folders, theme, and language. The manager is available in
English, 简体中文, 繁體中文, 日本語, 한국어, Español, Русский, Português (Brasil), Ελληνικά, Deutsch,
Français, Français (Canada), Polski, and Українська. It follows the Windows language unless you
pick one.

| Guide | What it covers |
|---|---|
| [Mods and profiles](docs/mods.md) | Conflicts, mods that need other mods, collections, folders, mods with code |
| [Custom pilots](docs/custom-pilots.md) | Models, backgrounds, fighting style, contact sheets |
| [User files](docs/user-files.md) | Translations, music and decals |
| [Multiplayer](docs/multiplayer.md) | Comparing your mods with other players' |
| [Mod Editor](docs/mod-editor.md) | Changing a mod's values, textures, sounds and models |
| [Data collection policy](docs/data-collection-policy.md) | Crash reports, back up, removing the manager, deleting, limits, files |
| [Command line](docs/command-line.md) | `ndivmm-cli` |
| [Mod format](docs/mod-format.md) | What goes in a mod |
| [Packaging mods with code](docs/packaging-code-mods.md) | Mods that run scripts through `override.cfg` |
| [Developing](docs/developing.md) | Building, tests, releasing, code layout |

## Back up, remove or delete

**Export all data…** in the settings saves everything to one zip. **Delete all data…** removes the
manager from the game. See [Back up your data](docs/data-collection-policy.md#back-up-your-data) and
[Remove the manager](docs/data-collection-policy.md#remove-the-manager).

## Crash reports and usage statistics

On its first start, a release asks whether it may send crash reports and usage statistics to the
developer. Nothing is sent unless you press **Share**, and you can turn it off in the settings at
any time. No names of mods, pilots or files, no folder paths and nothing you type are sent.

The [Data collection policy](docs/data-collection-policy.md) lists everything that is sent, says why,
and says how to get a copy of your data or have it deleted.

## Versions

| Manager | Never Die in Vain |
|---|---|
| 0.6.3 | 0.8.1 and older. Adds translations from a dropped zip and a **Get translations** menu. The first-start question and the settings link to the data collection policy, and the settings show your random ID. |
| 0.6.2 | 0.8.1 and older. Draws the window with DirectX 12 where the PC supports it, to avoid a startup crash in a Vulkan graphics driver. |
| 0.6.1 | 0.8.1 and older. Adds rotate and scale to **Adjust in 3D** and the four missing classes to the aim profile editor. Leaves maps made with **MAP IMPORT** out of the Multiplayer tab. |
| 0.6.0 | 0.7.10 and older. Adds a Multiplayer tab that compares mod lists, keeping several versions of a mod, handling a big mod package as one, and more in the Mod Editor: racks, machines, custom TSFs, pilot classes, research trees, patches of game files, replaced textures and sounds, and custom projectile and rack models. Also sets a custom pilot's flying style and turns `override.cfg` scripts on and off. |
| 0.5.0 | 0.7.10 and older. Adds conflict detection, required mods, music for the title screen, base or sorties, restoring pilots and user files when the game folder changes, estimated VRAM and draw calls on contact sheets, and nine more interface languages. The Mod Editor is now hidden until you enable it. |
| 0.4.1 | 0.7.10 and older. Adds alternate fire editing with a 3D point tool and firing-direction arrow, contact sheets, a Korean interface, and a caution for mods that use `override.cfg`. |
| 0.3.1 | 0.7.8 and older. Saving a mod in the editor no longer changes its game version. |
| 0.3.0 | 0.7.8 and older. Reads the 0.7.8 modding kit's higher limits, adds a Calibre card, and no longer warns that a two-handed gun lacks hand points on 0.7.8, where they are optional. |
| 0.2.2 | 0.7.7 and older. Adds the balance score, model preview, playing a gun's sound files, overwriting defaults, setting a mod's game version on save, and zip mods under any file name. |
| 0.2.1 | 0.7.7 and older. Reads the 0.7.7 modding kit, keeps the editor's sliders without a kit, and drops the game version warning. |
| 0.2.0 | 0.7.6 and older, and expected to work with later versions. Adds the Mod Editor, Localizations, and three interface languages. |
| 0.1.0 | 0.7.5 and older |

If a game update breaks something, the fix arrives as a patch release, such as 0.2.1.

## Disclaimer

This is an unofficial, fan-made tool. It is not affiliated with, sponsored by or endorsed by ndiv,
the developer of Never Die in Vain.

The software is provided **"AS IS"**, without warranty of any kind, express or implied, including
but not limited to the warranties of merchantability, fitness for a particular purpose and
non-infringement. In no event shall the author be liable for any claim, damages or other liability,
whether in an action of contract, tort or otherwise, arising from, out of or in connection with
the software or the use or other dealings in the software.

The manager adds and removes links in your game folder, and **Delete** removes files for good. Use
it at your own risk, and keep copies of anything you don't want to lose.

## License

MIT. See [LICENSE.md](LICENSE.md).
