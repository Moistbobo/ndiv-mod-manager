# Mod Editor

For players who change mods. Back to the [README](../README.md).

The Mod Editor is hidden until you enable it. Open the settings (the gear button) and press the
version text at the bottom seven times, then confirm. Game balance is your responsibility, and you
should not expect support from a mod's original author for a mod you have edited.

Pick a mod in the **Mod Editor** tab, or right-click it on the **Mods** tab and choose **Edit**.
Change the values, then press **Save** with the game closed.

![The Mod Editor tab, in the light theme](screenshots/mod-editor.png)

The list shows these files under each mod:

- **Guns, shields and racks:** `data/equipment/guns`, `shields` and `racks`
- **Machines:** `data/tsf_stats`, and each custom TSF's `tsf/<folder>/tsf.json`
- **Aim profiles:** `data/pylon_fcs.json`, listed as **FCS profiles**
- **BETA numbers:** `data/beta_kinds.json`
- **Patches:** every `.json` under `patches/<mod id>/data`, marked **PATCH** and named after the game
  file it changes

Whole gun, shield, rack, machine and aim profile files have a form, and so do patches of the game's
guns, shields, machines and aim profiles. A machine's page sets its armour, movement, drag, rack
mounts and extra pylon arms. A rack patch has none, as the game
has no rack to read it on. The page of any other file says what it is and lets you set the mod's
author. Racks and patches need game version 0.7.10.

**Add… > FCS profiles** patches the profiles that decide how well pylon guns aim by themselves (game
0.7.10). Each profile has its aiming and target numbers, and a score and a range for each BETA class.
Pick one for a machine or for one of its extra arms on the machine's page.

**Add… > Pilot classes** patches the flying, shooting and sword values of ROOKIE, PILOT, VETERAN and
ACE (game 0.7.10). The modding kit does not include the game's file of these, so only the VETERAN
sword values are shown before you set them.

**Add… > Servo strain** patches what the special sword moves cost: the bar's numbers, and each move's
cost and joints (game 0.7.10). The values shown as the game's come from the modding kit's
`MODDING.txt` and `mod_reference.json`, so the moves listed match your game version. Only the values
you change are saved. From game 0.8.0, the bar also has the two-sword and NOE cost multipliers.

**Add… > BETA classes** patches the health, movement, attacks and armour of the 7 BETA classes
(game 0.7.10). Each class shows the settings it has, with the game's value beside each, and a saved
patch holds only what you changed. It needs the modding kit's `beta_kinds.json`. A mod's whole
`beta_kinds.json` has no form, and the `fire` settings of 0.7.12 are kept but not edited.

## Replace a texture or sound

On game version 0.7.10 or newer, choose **Add… > Replace a texture or sound** on a mod. Pick one of
the game's paths and then your file with the same ending. The manager checks the file, copies it into
the mod, and lists it under **Replacements**. The list of paths is `mods\game_files.txt`, which the
game writes when you start it once with `NDIV.exe -- --mods-list-files`.

## Change a game gun or shield

A patch holds only the values you change, so you don't copy the whole game file.

1. Press **New mod…** below the list and type a name, or use a mod you already have.
2. Press **Add…** on the mod's header and pick a gun or a shield.
3. Change the values and press **Save**.

Each row of a patch's form shows the game's value. **Reset** takes your change out of the patch.

**Add…** lists only the files that the modding kit in your game folder includes. The form shows the
kit's file with this mod's patch on it, and not what other mods change in the same file. Tick the mod
on the **Mods** tab to use it in the game.

To undo an **Add…**, right-click the patch or research tree in the list and choose **Remove from
mod…**. This deletes its file from the mod. A research tree stays while an item still unlocks from it.

You can change:

- **The mod:** author
- **Guns:** name, description, the 13 `stats`, fire modes, scope zoom, alternate fire, fire and
  reload sounds, whether it's held with one hand or two, whether it can ride a back pylon, and
  what it fires (rounds, explosive shells, beams or missiles, game 0.7.10) with its tracer, and how a
  missile gun locks on
- **Shields:** name, description, style, plates, and block lift
- **Pauldron racks:** name, description, missiles, salvo size and gap, launch point, what it fires
  (missiles or explosive rockets), and how missiles lock on. The page warns when no ticked mod gives
  a machine rack mounts, and links to the F-4 in the rack's mod. **Preview model** reads `.glb`
  models, not `.tscn` scenes
- **Machines:** armour, movement, drag, and a rack mount on each shoulder with its offset and
  rotation (game 0.7.10)
- **Custom TSFs:** everything a machine has, plus where each jump unit's exhaust flame sits, the
  cockpit voice and block, and the research that unlocks it (game 0.7.10; flame roll, width and
  thickness 0.7.11). Joints and the model are still set in the game's TSF BUILDER
- **In the hangar, for guns, shields and racks:** whether it is offered. From game 0.7.10 also the
  picker tab it goes under and the research that unlocks it. The page warns when no mod has that
  research
- **Research tree** (game 0.7.10): the points a mod pays, what a sortie earns, and the nodes that
  unlock guns, shields, racks or machines. **Add…** on the mod creates the tree. **Save** writes
  the tree and each unlocked item's `requires_tech` together. **Restore original** restores only
  the tree file
- **Drag, for guns, shields and racks:** what carrying it adds with the game's AIR DRAG (TRIAL) on.
  The game doesn't count a rack's yet

**Balance score.** Each gun and shield gets a score from 0.0 to 10.0, to show when one is too strong.
The game's own gun or shield of the same kind is 5. The colour goes from grey (weak) through green to
red (overpowered). It updates as you edit. It is the manager's estimate, not a number the game uses.
Edged shields always score 5, as their files hold nothing to compare. Racks have no score, as the game
has no rack of its own to compare with.

A gun's score also counts what it fires: its blast, pierce and homing. It shows a dash when the
manager doesn't know what the gun fires, or the radius or damage of its blast.

![A weapon's 3D model in the preview window, with its balance score](screenshots/model-preview.png)

Good to know:

- **Fire rate** can be typed in rounds a second or rounds a minute. The file always stores rounds a
  second.
- **Models** for a gun's projectile, a pauldron rack and a rack's missiles can be your own `.glb`,
  `.gltf` (with its `.bin` and textures beside it) or `.tscn` file, on game version 0.7.10 or newer. The
  manager converts a `.glb` or `.gltf` when you pick it, so you don't need Godot. Only still meshes and
  base colour textures are kept, and textures are shrunk to 1024 pixels. Set which way the model's nose
  points before you save. Name objects `Missile1`, `Missile2` and so on in a rack's model to have each
  missile leave from its own place. A projectile model with more than 20,000 triangles gets a warning
  that it may cost frame rate.
- **Sounds** can be one of the game's own, or your own `.ogg` (Vorbis), `.wav`, or `.mp3` file up to
  4 MB. **Save** copies your file into the mod.
- **Play** beside a sound plays your own file. The game's sounds are packed inside the game, so the
  manager can't play them.
- **Preview model** opens a window with the weapon's 3D model. It needs the `.glb` or Godot's
  imported copy of a static model in the mod, or the `.glb` in the
  mod or among the game's files in the modding kit.
- **Alternate fire** in **FIRE CONTROL** adds or removes `points.muzzle2`, which is what gives a
  gun the alternate fire on G. Turning it on copies the gun's `muzzle` point (or starts at
  `[0, 1, -4]` when it has none), then the x, y and z fields set it. Turning it off or pressing
  **Reset** removes the point, so the gun has no alternate fire.
- **Adjust in 3D** beside the alternate fire point opens the model preview with colored X, Y and Z
  arrows. Drag an arrow to move that coordinate in the model's own frame, or drag elsewhere to
  turn the view. An orange arrow from the point shows the direction alternate fire travels (out
  of the barrel, along the model's -Z). **Save** writes the result into the item file; the `.glb`
  is not changed.
- **Move, Rotate and Scale** are buttons in the corner of **Adjust in 3D** when the open field has
  more than one of them. The keys are **W**, **E** and **R**. **Rotate** shows a ring for each angle,
  and **Scale** shows a square that resizes evenly. The value shows beside the handles while you
  drag, and one **Ctrl+Z** undoes the whole drag.
- **Back pylon** on a gun's page adds or removes its `pylon` block, which lets the gun ride a back
  pylon from game 0.7.10. You can set its offset, rotation and scale there. **Adjust in 3D** shows
  the gun against the F-4 pylon from the modding kit, where you can move, rotate and scale it. That
  view is approximate, so check the placement in the game.
- **Rack mounts** on a machine's page adds or removes its `pauldron_mounts`, without which the
  hangar offers no pauldron rack. **Copy to other side** mirrors a mount. On the F-4, **Adjust in
  3D** shows the body from the modding kit, where you can move and rotate the mount. An extra arm's
  mount works the same way. The rack or arm itself is not drawn, and the view is approximate, so
  check the placement in the game.
- **Custom TSF stats** start from the base machine's. Once you change one number in a group (drag,
  armour or movement), the whole group is written to `tsf.json`, so the rest of the group keeps the
  value you saw.
- **Adjust in 3D** on a custom TSF's **NOZZLE** card shows its model in plain grey, where you can move
  the exhaust flame, turn its pitch and outward angle, and change its size. The flame itself is not
  drawn: an orange arrow shows its direction and gets longer with the size. It needs a `.glb` with
  both nozzle joints. The view is approximate, so check the placement in the game.
- **Generate contact sheet** is in the right-click menu of every item in the Mod Editor's list. It
  renders the same nine-view JPG as a pilot's sheet, previews it in the contact sheet window, and
  suggests `<item> contact sheet.jpg` when saving. It needs the same model as **Preview model**: a `.glb`,
  or the copy Godot imported of a static one.
- **Overwrite defaults** saves your modified values as the new default: **Restore original** returns
  to them from then on. It asks first and can't be undone.
- A value marked **default** is left to the game. **Reset** returns a value to that.
- **Calibre** is what the LORE HUD shows for the gun: 57 shows 57mm, or up to 8 characters such as `.50 CAL`. It needs game version 0.7.8.
- **Ranges and defaults** come from `mods\MODDING_KIT\README.txt` in your game folder. From game
  version 0.7.7 the sound names come from `mods\MODDING_KIT\reference\gun_sounds.txt`. From 0.7.10,
  the values in `mods\MODDING_KIT\mod_reference.json` replace the README's. If the manager can't read
  the README, a banner says so, the sliders keep the 0.7.8 ranges, and you can type any number.
- **Ctrl+Z** undoes your last unsaved change to the item, and **Ctrl+Y** or **Ctrl+Shift+Z** redoes it. It works only in the Mod Editor tab. Save, Discard, Restore and Overwrite defaults are not undone.
- **Restore original** undoes everything since your first save. It asks first, because it can't be undone.
- Rebuilding or updating a mod replaces your edits.
- Closing the manager with unsaved edits, here or on a pilot, asks first.
- In multiplayer, everyone needs the same files.

The hold points of a two-handed gun (`two_palm`, `two_support`, `two_butt`) have no editor yet. A Positioning card was built, but changing them did not work in game 0.7.8, so it is hidden. It will be tried again in a future version. The points can still be edited by hand in the gun's `.json`, and the editor keeps them.

Gun stats other than fire rate, damage, spread, and magazine need game version 0.7.6 or newer.
