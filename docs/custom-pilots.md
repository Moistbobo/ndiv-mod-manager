# Custom pilots

For players. Back to the [README](../README.md).

Drop a `.glb` model onto the window, then tick it. The game must be closed. In the game, choose
which character it replaces under MODS > CUSTOM PILOTS.

Click a pilot to open the side panel:

- **Profile image** shows `portrait.png` from the pilot's folder.
- **Model** is a 3D preview. Drag to rotate, scroll to zoom, right-drag to move, and double-click to
  reset.
- **Background** is the text the game's AI chat reads.
- **Fighting style** sets the pilot's name and height, how far from the BETA it fights, and how
  readily it takes up the sword. **Advanced** holds its flying, shooting and sword values. A value
  you never set is left to the pilot's class. Needs game version 0.7.10 or newer.
- **Save** writes the background and style to `pilot.json`, and needs the game closed.

Right-click the pilot row and choose **Generate contact sheet** (Mod Editor items have the same
entry in their list's right-click menu):

- **Generate contact sheet** makes a shareable JPG of the model with a fixed 3×3 grid of nine
  angles spaced around it (0° to 320°, a full 360° turn) and a band of statistics: triangles,
  materials, draw calls, textures, and estimated VRAM usage (every image in the file as uncompressed RGBA with
  mipmaps, plus the mesh data). Every angle shows the model in
  its resting T/A pose, with no animation applied, so models that do not work with the shared
  animation clips still produce a clean sheet. Morph targets stay in their default shape.
  - Choosing **Generate contact sheet** renders the sheet in the background and opens a preview.
    Once it is ready, **Save JPG…** asks where to save it (suggesting `<pilot> contact sheet.jpg`).
    Nothing is written into the pilot's folder or anywhere else until you save it.
  - One sheet renders at a time; switching pilots or tabs does not stop it. Pending jobs can be
    removed, a running job can be cancelled, and failed jobs can be retried. **Clear finished**
    releases stored sheets. Choosing **Generate contact sheet** again while a finished sheet is
    still current reuses it without rendering it again.
  - If the model changes, its old sheet is marked as stale. Choose **Generate contact sheet**
    again, then save it to refresh the file.
  - Everything is rendered inside the manager with the preview's shaders and the fonts the window
    already uses. Blender or another external tool is not needed.

- **Folders.** Sort the pilot list into folders the same way as mods: select pilots, right-click
  them and use **Move to folder**, or drag them onto a folder's row. **New folder** above the list
  makes an empty one, and right-clicking a folder renames or deletes it. Deleting a folder keeps
  its pilots. A folder's triangle unfolds it, and its tick turns all of its pilots on or off. A
  pilot is in one folder or none, and folders do not change which pilots are on.

To update a model, put the new `name.glb` beside the pilot's `name\` folder, then untick and tick
it.

A pilot you added from the game's menu shows **ADDED IN GAME**. Unticking it moves it into your
pilots folder.

The modding kit doesn't document custom pilots, so a game update may break this. It was written
against game version 0.7.3.
