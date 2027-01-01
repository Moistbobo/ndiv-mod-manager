# User files

For players. Back to the [README](../README.md).

The **User files** tab has two panels: **Translations** or **Decals** on the left, and **Music** on the right. All
work the same way and need game version 0.7.6 or newer.

- **Translations:** drop a `.po` file, or a `.zip` that holds `.po` files, onto the window, then tick
  it. In the game, pick the language under SETTINGS > GAMEPLAY > LANGUAGE. **Get translations** opens
  the pages where you can download translations or request a language.
- **Translations in a zip:** drag the zip itself, not a file out of the zip's Explorer window. Every
  `.po` in it is added, up to 100 MB unpacked, and other files are left out. If two have the same name,
  nothing is added: unzip it and drop the one you want. A mod's zip that holds a `.po` is still added as
  a mod.
- **Music:** drop an `.mp3`, `.ogg` (Vorbis only) or `.wav` file, up to 100 MB. A new song is copied
  in and switched on straight away. In the game, press `,` until it says MY MUSIC; `.` plays the next
  song.
- **Where a song plays:** right-click a song and pick **Play in**: Anywhere, Title screen, Base or
  Sorties. It moves to the `menu`, `base` or `combat` folder in your User Dropbox folder and the
  game's. Needs game version 0.7.10 or newer.
- **Decals:** switch the left panel to **DECALS**, or drop a `.png` or `.jpg` onto the window. A new
  decal is copied in and switched on straight away. In the game, place it on your TSF in the hangar's
  DECALS tab. Ticked decals go into the game's `decals` folder; unticked ones stay in the `decals`
  folder of your User Dropbox folder. Decals already in another game folder are not picked up by
  themselves: drop them onto the window once.

Each panel has its own filter, **All / Enabled / Disabled** switch, **Select all** / **Deselect all**,
**Enable** / **Disable**, and right-click menu (show in Explorer, delete).

The game must be closed to tick, untick or delete.

- Ticked files go into the game's `user-dropbox` folder. Unticked files stay in your **User Dropbox**
  folder (`user_dropbox\` beside the exe, unless you chose another folder in the settings), which
  holds both translations and music. The game's own files there are never touched.
- A file you put in the game's `user-dropbox` folder yourself shows **ADDED IN GAME**. Unticking it
  moves it into your User Dropbox folder.
- To update a translation or a song, drop a file with the same name. It replaces the copy in your
  User Dropbox folder. If it was ticked it is relinked; if you had unticked it, it stays off.
- A new song dropped while the game is running is copied in and switched on as soon as the game
  closes.
- Music is checked when it is added: the extension, the 100 MB limit, that the contents match the
  extension, and that an `.ogg` is Vorbis rather than Opus or FLAC.
