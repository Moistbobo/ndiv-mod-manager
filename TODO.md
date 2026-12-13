# TODO

- [ ] Hover tooltips on the badges in the right pane (`src/ui/mod.rs`, `side_pane`). Hovering a badge should
      explain it:
  - `HARDLINK`: the game's mods folder holds a hard link to the zip in your mods folder: one file, two names,
    no extra disk space. Also `JUNCTION` (folder mods) and `COPY` (mods folder on another drive).
  - `ON LAUNCH`: ticked, but not linked into the game's mods folder yet; pressing Launch links it. Consider
    renaming it to `NOT LINKED YET`.
- [ ] Embed the app icon (`src/ui/icon.rs`) in the exe as a `.ico` resource, so Explorer shows it on the file.
