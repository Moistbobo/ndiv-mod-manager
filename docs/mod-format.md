# Mod format

For mod authors. Back to the [README](../README.md).

A mod is a `.zip` or a folder with a `mod.json`:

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

- An `id` may contain only lowercase letters, digits, `-`, and `_`.
- A zip or a folder can have any name, such as `my_mod-1.2.0.zip`, and adding a mod keeps it. It is
  linked as `mods\my_mod.zip` or `mods\my_mod`.
- A folder is linked, not copied, so your edits reach the game without a rebuild.
- Mods that share an `id` are versions of one mod and take one row. The highest `version` is used
  until you choose another. `1` and `1.0` are the same version. If two share the `id` and the
  `version`, only one is listed: the one named after the `id`, then the first by name. The log names
  the other.

For a mod that runs scripts through `override.cfg`, see
[packaging-code-mods.md](packaging-code-mods.md).
