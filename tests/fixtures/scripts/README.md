`run.gdc` and `scene.scn` are what Godot 4.7.2 makes of `run.gd` and `scene.tscn`: an
`--export-pack` to a zip, with the export preset's `script_export_mode=2` (compressed binary
tokens). The tests of `src/script_mod/findings.rs` read them.
