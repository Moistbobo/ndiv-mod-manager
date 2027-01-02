# File inputs

Every file, and every other outside text, that the manager reads.

**Trust.** *Outside* means a mod, a download, a dropped or picked file. It is treated as hostile.
*Game* and *manager* files are written by the game, its modding kit or the manager. A bad one must
give a clean error or be ignored, but is not fuzzed.

Limits are in the code under the names given. A read through `bounded::read_file` stops one byte
past its limit.

## Outside files

| Input | Arrives by | Entry points | Size limit | A bad file | Tests | Fuzz target, or why none |
|---|---|---|---|---|---|---|
| Mod zip and `mod.json` | drop, mods folder, CLI | `store::read_manifest`, `archive::open` | manifest and entry limits in `manifest` and `archive`; `archive::MAX_ENTRIES`, checked on the zip's footer before its list is read | listed as unreadable or refused | `oversized_or_truncated_manifests_are_refused_without_panicking`, `rejects_non_mods`, `a_zip_may_have_any_name_and_is_linked_as_its_id`, `too_many_entries_are_rejected`, `a_zip_holds_exactly_as_many_entries_as_the_limit`, `large_inputs_are_not_held_in_memory`, `hostile_paths_are_not_read` | `manifest` |
| Mod package folder | drop, CLI | `package::read` | `manifest` limits per mod | the entry is listed as unreadable | `mods_are_found_in_the_folder_and_in_its_mods_folder`, `a_folder_without_mods_is_no_package` | `manifest` covers the parser; the rest lists a folder |
| Mod with code, zip or folder | drop; stored by `Session::add_script_mod` | `script_mod::inspect`, `Package::stage` | `archive::MAX_ENTRIES`; `MAX_OVERRIDE_BYTES`, and `MAX_TEXT_BYTES` and `READ_BUDGET` for the text files and scripts it looks in; free disk space | refused with a reason, nothing changed | `names_that_can_not_be_written_are_refused`, `settings_that_can_not_be_used_refuse_the_package`, `nothing_is_left_behind_when_unpacking_stops` | `script_mod` |
| Item JSON in a mod | mod | `equipment::read`, `Document::parse` | `equipment::MAX_ITEM_BYTES` | error on the item | `truncated_and_oversized_item_files_are_refused_without_panicking`, `oversized_entries_are_rejected` | `item_json` |
| Patch in a mod | mod | `patch::Patch::parse` | `equipment::MAX_ITEM_BYTES` | skipped, as the game does | `a_patch_the_game_skips_is_not_read` | `item_json` |
| Picture or sound in a mod that replaces a game file | mod | `equipment::read_media` | `replacement::MAX_FILE_BYTES` | not shown or played | `oversized_entries_are_rejected` | `image`, `audio` |
| Picked replacement | file dialog, CLI | `replacement::load` | `MAX_FILE_BYTES`, `MAX_PICTURE_SIDE`, `MAX_PICTURE_ALLOC` | refused, nothing written | `a_file_over_the_size_bound_is_refused_unread`, `contents_that_do_not_match_the_ending_are_refused`, `the_picked_file_must_have_the_targets_ending` | `image`, `audio` |
| Picked sound for an item | file dialog, CLI | `sound::load` | the kit's limit; decoded audio `sound::MAX_PCM_BYTES` | refused | `a_sound_over_its_cap_is_refused_before_decoding`, `anything_else_is_refused` | `audio` |
| Dropped music (`.ogg`, `.wav`, `.mp3`) | drop, CLI | `Dropbox::add`, `sound::check_music` | `game::MUSIC_MAX_MEGABYTES` | refused, nothing copied | `music_check_takes_real_audio_within_the_cap_and_refuses_the_rest`, `a_dropped_wav_that_overflows_the_decoder_is_refused_and_not_copied` | `audio` |
| Dropped translation (`.po`) | drop, CLI | `Dropbox::add` | none; only the first 4 KiB is read, and copies are compared a buffer at a time | copied as it is | `large_inputs_are_not_held_in_memory` | none: one header line is looked for, there is no parser |
| Zip of translations | drop | `dropbox::unpack_translations` | `archive::MAX_ENTRIES`; `dropbox::MAX_ZIPPED_TRANSLATIONS` for all its `.po` files together | refused with a reason, nothing added; a zip that can't be opened is refused as a mod zip | `the_translations_in_a_zip_share_one_limit`, `a_translation_that_cannot_be_unpacked_refuses_the_zip_with_the_reason`, `two_translations_of_one_name_refuse_the_zip` | none: the `.po` files are copied as they are |
| Dropped decal (`.png`, `.jpg`) | drop, CLI | `Dropbox::add`, `dropbox::check_decal` | none; only the header is read | refused if the header is not that of its ending | `a_file_that_is_not_the_picture_it_says_is_refused_and_not_kept` | none: the header reader is the `image` crate's, run by `image` |
| Dropped pilot `.glb` | drop, CLI | `Pilots::add`, `model::check_container` | none to add it; every later reader has `MAX_MODEL_BYTES` | refused if the container is broken | `a_file_that_is_not_a_model_is_refused_and_not_copied` | `model` |
| `.glb` for the preview, sheets and pylon | mod, library | `model::load`, `load_asset`, `load_placed`, `nozzle_joints` | `model::MAX_MODEL_BYTES`, and `model::LIMITS` on what it expands into | error in place of the model | `oversized_models_and_libraries_are_refused_before_parsing`, `truncated_and_corrupted_models_are_clean_errors`, `a_file_that_repeats_a_mesh_or_a_picture_past_the_limit_is_refused`, `a_picture_that_its_bytes_do_not_give_away_is_still_counted`, `a_very_deep_chain_of_nodes_is_followed_without_running_out_of_stack`, `a_damaged_model_gives_no_nozzle_joints` | `model` (starts from one seed) |
| Portrait PNG in a pilot folder | library | `ui/portrait.rs` `read_portrait` | `portrait::MAX_FILE_BYTES`, checked before the read | a reason in place of the picture | `a_file_over_the_size_cap_is_refused_before_decoding`, `corrupt_and_non_png_files_are_rejected` | `image` |
| `pilot.json` | library, import | `pilots::Pilot::record` | `pilots::MAX_RECORD_BYTES` | error, the file is left alone | `a_truncated_or_oversized_record_is_an_error`, `a_broken_record_is_left_alone` | none: plain `serde_json` |
| Picked `.glb` or `.gltf` for a projectile or rack | file dialog, CLI | `tscn::load`, `gltf_pack::pack` | `MAX_MODEL_BYTES` with the side files, `model::LIMITS`, `tscn::MAX_SCENE_BYTES` | refused | `a_picked_file_over_the_limit_or_cut_short_is_refused`, `a_gltf_over_the_limit_with_its_files_is_refused` | `gltf`, `tscn` |
| Picked `.tscn` | file dialog, CLI | `tscn::load` | `MAX_MODEL_BYTES` | refused unless it stands alone | `a_scene_is_copied_as_it_is_unless_it_needs_other_files` | none: two text checks, then copied unchanged |
| Export archive | file dialog, drop, CLI | `import::inspect`, `import::stage` | `export::MAX_ENTRIES` (checked on the footer, as for a mod zip), `config::MAX_CONFIG_BYTES` per header, free disk space | refused, nothing changed | `a_bad_archive_changes_nothing`, `a_header_over_the_limit_is_refused`, `a_zip64_footer_past_the_limit_is_refused_from_the_footer_alone`, `too_little_space_is_refused_before_anything_is_written`, `a_mod_with_code_that_a_dropped_package_could_not_be_is_refused` | `export_archive` |
| Edit backups brought by an import | export archive | `Backups::state`, `Backups::save` | `equipment::MAX_ITEM_BYTES` | ignored | `a_backup_too_large_to_be_an_item_file_is_ignored` | none: compared, not parsed |
| Pilot background from `--file` | CLI | `ndivmm-cli` `pilots::text_file` | `MAX_RECORD_BYTES`; `.txt` or `.md` only | refused | `a_background_is_read_from_a_text_file_of_a_size_that_can_be_kept` | none: text kept as it is |
| Multiplayer mod list, pasted or from `--file` | paste, CLI | `multiplayer::List::parse`, `List::read` | 256 KiB and 500 mods | not a list | `other_text_or_a_cut_off_list_is_not_a_list`, `text_that_is_not_a_multiplayer_list_is_refused` | `mod_list` |
| `override.cfg` | game folder, often installed by a mod package | `override_cfg::read`, `entries` | `MAX_OVERRIDE_BYTES` | error or locked rows | `an_oversized_override_file_is_not_read`, `any_other_shape_of_line_locks_every_row_and_reads_none_as_off` | `override_cfg` |
| Manual overrides, `overrides\*.txt` | typed by the player, in the manager's folder | `override_cfg::read_overrides`, `block::read_mod` | `MAX_OVERRIDE_BYTES` | none of it is used, and a message names the line or the reason | `an_overrides_file_that_can_not_be_used_is_named_and_the_mods_still_go_in` | `override_cfg` |

## Game and kit files

| Input | Entry points | Size limit | A bad file | Tests | Fuzz target |
|---|---|---|---|---|---|
| `CHANGELOG.txt`, `settings.cfg` | `game::installed_version`, `game::settings_text` | 4 MiB | ignored | `an_oversized_changelog_or_settings_file_is_not_read` | none: game-written |
| Kit `README.txt`, `gun_sounds.txt` | `Limits::load` | `reference::MAX_REFERENCE_BYTES` | built-in limits are used | `an_oversized_readme_or_sound_list_gives_no_limits`, `a_readme_that_leaves_something_out_gives_no_limits` | none: game-written |
| Kit `mod_reference.json` | `Reference::load` | `MAX_REFERENCE_BYTES` | ignored | `a_missing_damaged_unknown_or_oversized_file_gives_nothing` | none: game-written |
| Kit `MODDING.txt` | `equipment/strain.rs` | `MAX_DOC_BYTES` | no values shown | `a_kit_without_files_gives_the_moves_and_no_values` | none: game-written |
| Kit item JSON | `item_name::names` | `MAX_ITEM_BYTES` | no name | `a_kit_file_past_the_item_limit_gives_no_name` | `item_json` |
| Kit gun, shield, machine, pilot class and BETA class JSON | `equipment::game_files` | `MAX_ITEM_BYTES` | left out | `only_the_guns_and_shields_in_the_kit_are_listed`; none for a bad file | `item_json` |
| Kit body `assets/tsf/f4/f4_torso.glb` and `reference/tsf_f4_skeleton.glb` | `body::Body::load` | `MAX_MODEL_BYTES`; `model::LIMITS` for the torso | error in place of the model | `each_part_sits_on_its_joint_and_a_part_without_one_is_left_out`; none for a bad file | `model` covers the torso; the skeleton's joints are not fuzzed (game-written) |
| Kit sounds | `equipment::sound_bytes` | `replacement::MAX_FILE_BYTES` | error | `an_oversized_kit_sound_is_refused_before_it_is_read` | `audio` |
| Kit `.glb`, pylon pivot JSON | `Mounted::load` | `MAX_MODEL_BYTES`, `pylon::MAX_PIVOT_BYTES` | error | `oversized_or_cut_short_pivots_are_an_error` | `model` |
| Animation library `.glb` (also a chosen file) | `model::load_animation_library` | `MAX_MODEL_BYTES`, `model::LIMITS` | error | `oversized_models_and_libraries_are_refused_before_parsing`, `animation_keys_are_counted_for_every_channel` | `model` |
| `mods/game_files.txt` | `replacement::read_game_files` | 16 MiB | no list | `the_game_files_list_keeps_replaceable_paths_once` | none: game-written |

## Manager files

Config, profiles, added dates, the link journals, `script_blocks.json`, and each script mod's `package.json` and `merged.json` are read by `config::load`
(`config::MAX_CONFIG_BYTES`; `truncated_oversized_and_deeply_nested_configs_are_refused`).
`session::snapshot` and `removal`'s `pilots_made` list are read whole: only the manager writes
them. None is fuzzed.

System fonts (`ui/fonts.rs`, `render/canvas.rs`) come from the operating system and are out of
scope.

## Read only to copy or hash

These read a file a buffer at a time and parse nothing in it.

| Input | Entry points | Size limit |
|---|---|---|
| Mods, pilots and other data being exported | `export::write` | none; the file must not change while it is copied |
| Mods and pilots being linked or copied, and their links being checked | `link::copy_file_new`, `link::identity` | none |
| Mod files, for the multiplayer code | `multiplayer::fingerprint` | 256 MiB a file |
| `override.cfg` script targets and the scripts in their folders, for approvals | `override_cfg::Fingerprinter::of` | scripts are counted against a budget; a target has none |

## Paths named inside files

| Named by | Kept inside by | Tests |
|---|---|---|
| Zip entry names | `archive::is_safe_name` | `safe_names_are_relative_and_have_no_traversal`, `editing_a_hostile_zip_writes_nothing_outside` |
| Export archive entry names | `import::is_writable_name` | `a_bad_archive_changes_nothing` |
| Script mod entry names, with `\` read as `/` | `import::is_writable_name`, `import::Names` | `names_that_can_not_be_written_are_refused`, `a_backslash_between_folders_is_read_as_a_slash` |
| `.po` entry names in a zip of translations, with `\` read as `/`; only the file name is used | `import::is_writable_name` | `a_translation_with_an_unsafe_name_refuses_the_zip` |
| `res://` names in item files | `equipment::mod_path`, `link::confined_rel` | `folder_read_refuses_relative_paths_that_escape`, `unsafe_pending_sound_paths_are_not_written` |
| `.gltf` URIs | `gltf_pack::uri_path`, `folder_reader` | `a_gltf_cannot_name_a_file_outside_its_folder` |
| `.tscn` references | `tscn::check_scene` | `a_scene_is_copied_as_it_is_unless_it_needs_other_files` |
| `merged.json` of script mods | `link::child`, `link::confined_rel` | none |
| Link journals | `link::child`, `link::is_under` | `a_journal_name_that_escapes_is_dropped_and_outside_stays` |
| `override.cfg` script targets | **not kept inside**: a target may be read from outside the game folder. Nothing is written. It needs a product decision. | none |

## Known limits of this audit

- A zip's central directory is read twice: once to check the counts its footers list, then to
  open it.
- A release build does not check integer overflow. The decoder panic on a WAV with too many
  channels was seen in a debug build; what a release build did with it was not tried.
