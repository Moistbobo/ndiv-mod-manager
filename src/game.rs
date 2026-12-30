//! Everything specific to Never Die in Vain. When a game update changes the mod rules, this is
//! the only file that should need to change. Section numbers refer to
//! `mods/MODDING_KIT/README.txt`.

use crate::bounded;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::store::{self, Stamp};

/// Section 1: "a FOLDER in the game's mods folder (next to NDIV.exe)".
pub const EXE_NAME: &str = "NDIV.exe";

/// Section 1: the folder the game scans for mods.
pub const MODS_DIR: &str = "mods";

/// Section 1: a mod is a folder, or a zip with this file at its root.
pub const MANIFEST_FILE: &str = "mod.json";

/// Section 3 step 6: mods ship as `.zip` ("NOT .pck: the game refuses a .pck").
pub const ZIP_EXTENSION: &str = "zip";

/// Header and "Contents": the kit folder sits in mods/ and the game ignores it (no mod.json).
/// Section 2: `--mods-list-files` writes mods/game_files.txt. Neither is ours to touch.
pub const RESERVED_ENTRIES: &[&str] = &["MODDING_KIT", "game_files.txt"];

/// Section 1 (mod.json "id"): lower case letters, digits, - and _.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// The most switches one mod has in `mod.json` "settings" (0.8.0).
pub const MAX_SETTINGS: usize = 24;

pub fn is_valid_setting_id(id: &str) -> bool {
    id.len() <= 64 && is_valid_id(id)
}

/// Engine settings no mod may carry.
const BLOCK_NAMES: &[&str] = &["project.godot", "override.cfg", ".godot/extension_list.cfg"];

/// Network settings no mod may change.
const NET_LOCKED: &[&str] = &["data/master_server.json", "data/servers.json"];

/// Whether the game refuses a mod that puts a file at `path`.
pub fn is_refused_path(path: &str) -> bool {
    BLOCK_NAMES
        .iter()
        .chain(NET_LOCKED)
        .any(|refused| refused.eq_ignore_ascii_case(path))
}

pub fn is_reserved_entry(name: &str) -> bool {
    RESERVED_ENTRIES
        .iter()
        .any(|r| r.eq_ignore_ascii_case(name))
}

/// Observed in game tests: the entry in mods/ carries the mod id (`<id>` or `<id>.zip`).
pub fn entry_name(id: &str, is_zip: bool) -> String {
    if is_zip {
        format!("{id}.{ZIP_EXTENSION}")
    } else {
        id.to_string()
    }
}

/// The mod id an entry in mods/ stands for: the inverse of `entry_name`.
pub fn entry_id(name: &str) -> &str {
    let suffix = format!(".{ZIP_EXTENSION}");
    match name.len().checked_sub(suffix.len()) {
        Some(at) if name.is_char_boundary(at) && name[at..].eq_ignore_ascii_case(&suffix) => {
            &name[..at]
        }
        _ => name,
    }
}

/// Custom pilots are not in the modding kit. Observed in 0.7.3, after adding one from the game's
/// menu: a folder per pilot here, next to NDIV.exe, holding `<name>.glb`, `pilot.json`, and usually
/// `portrait.png`.
pub const PILOTS_DIR: &str = "custom_pilots";
pub const PILOT_RECORD: &str = "pilot.json";
pub const PILOT_PORTRAIT: &str = "portrait.png";
pub const PILOT_MODEL_EXTENSIONS: &[&str] = &["glb"];

/// `pilot.json` as the game writes it for a newly added model.
pub fn new_pilot_record(name: &str) -> String {
    let name = serde_json::Value::from(name.to_uppercase());
    format!(
        "{{\n\t\"name\": {name},\n\t\"height\": 1.0,\n\t\"unlit\": false,\n\t\"background\": \"\"\n}}"
    )
}

/// From 0.7.6 (CHANGELOG.txt): a `.po` file here can be picked under SETTINGS > GAMEPLAY >
/// LANGUAGE. The folder also holds the player's own music.
pub const TRANSLATIONS_DIR: &str = "user-dropbox";
pub const TRANSLATION_EXTENSION: &str = "po";
/// 0.7.6 (CHANGELOG.txt): "Decals ... Use your own PNG or JPG images." The game reads them from
/// `decals/` beside `NDIV.exe`.
pub const DECALS_DIR: &str = "decals";
pub const DECAL_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];
/// `user-dropbox/README.txt` (0.7.9): "Put your own music in this folder: MP3, OGG (Vorbis) or WAV,
/// up to 100 MB a file." Music arrived in 0.7.6 beside translations.
pub const MUSIC_MAX_MEGABYTES: u64 = 100;
/// 0.7.6 (CHANGELOG.txt): translations and your own music in `user-dropbox/`.
pub const USER_FILES_SINCE: &str = "0.7.6";
/// 0.7.10 compares the finished data when a player joins, and ships `mod_reference.json`.
pub const MULTIPLAYER_TAB_SINCE: &str = "0.7.10";
/// The version whose music folders are `MusicPlace`.
pub const MUSIC_FOLDERS_SINCE: &str = "0.7.10";
/// 0.7.10 (MODDING.txt "A gun's projectile"): a gun's "projectile" block.
pub const PROJECTILE_SINCE: &str = "0.7.10";
/// The first version that reads a pilot's own `skill`, `melee` and `style`.
pub const PILOT_AI_SINCE: &str = "0.7.10";
/// The first version with missile lock-on.
pub const LOCK_SINCE: &str = "0.7.10";
/// The first version with pauldron racks.
pub const RACK_SINCE: &str = "0.7.10";

/// Where the game plays a song. 0.7.10 (CHANGELOG.txt): "put songs in user-dropbox/menu, base or
/// combat to give the title screen, the base and sorties their own music. Loose songs still play
/// anywhere."
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MusicPlace {
    Anywhere,
    Menu,
    Base,
    Combat,
}

impl MusicPlace {
    pub const ALL: [Self; 4] = [Self::Anywhere, Self::Menu, Self::Base, Self::Combat];

    /// The folder in `user-dropbox/`. `None` is `user-dropbox/` itself.
    pub fn folder(self) -> Option<&'static str> {
        match self {
            Self::Anywhere => None,
            Self::Menu => Some("menu"),
            Self::Base => Some("base"),
            Self::Combat => Some("combat"),
        }
    }
}

pub fn translations_dir(game_dir: &Path) -> PathBuf {
    game_dir.join(TRANSLATIONS_DIR)
}

pub fn pilots_dir(game_dir: &Path) -> PathBuf {
    game_dir.join(PILOTS_DIR)
}

/// Section 1 lists mod.json, README.txt and CHANGELOG.txt as per-mod files; section 3 says the
/// export also carries project.binary and Godot's caches ("that's normal, the game allows them").
/// Two mods both having these is not a clash over a game file.
const CONFLICT_IGNORED: &[&str] = &[
    "mod.json",
    "README.txt",
    "CHANGELOG.txt",
    "project.binary",
    ".godot/global_script_class_cache.cfg",
    ".godot/uid_cache.bin",
];

/// Section 3: Godot's import cache. Files here are named by content hash, so a clash means
/// the same import twice, not two mods replacing one game file.
const IMPORT_CACHE_PREFIX: &str = ".godot/imported/";

pub fn is_conflict_ignored(path: &str) -> bool {
    CONFLICT_IGNORED
        .iter()
        .any(|i| i.eq_ignore_ascii_case(path))
}

pub fn is_import_cache(path: &str) -> bool {
    path.starts_with(IMPORT_CACHE_PREFIX)
}

/// The game sits next to the manager, or the manager sits in a subfolder of the game.
pub fn detect_game_dir(exe_dir: &Path) -> Option<PathBuf> {
    [Some(exe_dir), exe_dir.parent()]
        .into_iter()
        .flatten()
        .find(|d| is_game_dir(d))
        .map(Path::to_path_buf)
}

pub fn is_game_dir(dir: &Path) -> bool {
    dir.join(EXE_NAME).is_file()
}

pub fn mods_dir(game_dir: &Path) -> PathBuf {
    game_dir.join(MODS_DIR)
}

/// Every path a mod can replace, written by the game when started with `--mods-list-files`.
pub fn game_files_list(game_dir: &Path) -> PathBuf {
    mods_dir(game_dir).join("game_files.txt")
}

/// Each file under `game_dir` that the Mod Editor reads with the mods, so it can tell whether one
/// changed. A missing one is left out; `None` when one cannot be looked at.
pub fn editor_stamp(game_dir: &Path) -> Option<Stamp> {
    let kit = modding_kit_files(game_dir);
    let mut files = vec![
        modding_kit_reference(game_dir),
        modding_kit_readme(game_dir).with_file_name("MODDING.txt"),
        game_files_list(game_dir),
    ];
    if kit.try_exists().ok()? {
        let mut found = Vec::new();
        store::walk(&kit, "", &mut found).ok()?;
        files.extend(found.iter().map(|rel| kit.join(rel)));
    }
    let mut stamp = Stamp::new();
    for path in files {
        match fs::metadata(&path) {
            Ok(meta) => {
                let at = path.to_string_lossy().into_owned();
                stamp.insert(at, (meta.len(), meta.modified().ok()?));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    Some(stamp)
}

/// The modding kit's README, which gives the limits of guns and shields.
pub fn modding_kit_files(game_dir: &Path) -> PathBuf {
    mods_dir(game_dir).join("MODDING_KIT").join("game_files")
}

pub fn modding_kit_readme(game_dir: &Path) -> PathBuf {
    mods_dir(game_dir).join("MODDING_KIT").join("README.txt")
}

/// The modding kit's list of every file a mod can change (0.7.10).
pub fn modding_kit_reference(game_dir: &Path) -> PathBuf {
    mods_dir(game_dir)
        .join("MODDING_KIT")
        .join("mod_reference.json")
}

/// The game ships this beside NDIV.exe; its first version heading is the installed version.
/// Reading it keeps the manager out of NDIV.exe and NDIV.pck.
pub const CHANGELOG_FILE: &str = "CHANGELOG.txt";

/// Where the game keeps its settings, among them the order of the MODS list. Only ever read.
pub fn settings_file() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(Path::new(&appdata).join("Godot/app_userdata/NDIV/settings.cfg"))
}

/// The text of `settings.cfg`, or nothing when it can't be read.
pub fn settings_text() -> String {
    settings_file()
        .and_then(|path| read_text(&path))
        .unwrap_or_default()
}

/// The mod ids in the game's MODS list, top first, from the text of `settings.cfg`. Empty when it
/// has none. MODDING.txt, "How overriding works": "Ticks and order are saved in
/// `user://settings.cfg` under `[mods]`."
pub fn mods_list_order(settings: &str) -> Vec<String> {
    mods_list(settings, "order=")
}

/// The mod ids ticked in the game's MODS menu.
pub fn mods_list_ticked(settings: &str) -> Vec<String> {
    mods_list(settings, "enabled=")
}

/// The saved switches of mods, `<mod id>/<setting id>` to on or off. One not saved is as its
/// `mod.json` has it by default.
pub type Switches = BTreeMap<String, bool>;

/// SETTINGS > MOD SETTINGS saves under `[mod_settings]`. Only `true` is on.
pub fn mod_switches(settings: &str) -> Switches {
    section(settings, "[mod_settings]")
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.to_owned(), value == "true"))
        .collect()
}

/// The lines under `header`, up to the next section.
fn section<'a>(settings: &'a str, header: &'a str) -> impl Iterator<Item = &'a str> {
    settings
        .lines()
        .map(str::trim)
        .skip_while(move |line| *line != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
}

fn mods_list(settings: &str, key: &str) -> Vec<String> {
    section(settings, "[mods]")
        .find_map(|line| line.strip_prefix(key))
        .and_then(|list| serde_json::from_str(list).ok())
        .unwrap_or_default()
}

/// The most bytes read of the game's changelog or settings.
const MAX_GAME_TEXT_BYTES: u64 = 4 * 1024 * 1024;

fn read_text(path: &Path) -> Option<String> {
    String::from_utf8(bounded::read_file(path, MAX_GAME_TEXT_BYTES).ok()?).ok()
}

/// The installed game version, such as `0.7.1`, from the changelog. `None` if it can't be read.
pub fn installed_version(game_dir: &Path) -> Option<String> {
    let text = read_text(&game_dir.join(CHANGELOG_FILE))?;
    text.lines()
        .map(str::trim)
        .find(|l| is_version(l))
        .map(str::to_owned)
}

/// The first version whose guns read pellets, round speed, reload time, sounds and scope.
pub const GUN_SETTINGS_SINCE: &str = "0.7.6";

/// The first version that reads `requires` in mod.json. An older one loads the mod regardless.
pub const REQUIRES_SINCE: &str = "0.7.10";

/// The first version that reads `patches/` in a mod, and the kit's example racks.
pub const PATCHES_SINCE: &str = "0.7.10";

/// The first version that reads a plain picture or sound in a mod (MODDING.txt "Replacing a
/// texture or a sound").
pub const REPLACEMENT_SINCE: &str = "0.7.10";

/// The first version that offers a gun with a `pylon` block on the back pylons.
pub const PYLON_SINCE: &str = "0.7.10";

/// A custom TSF's `nozzle` block, cockpit voice, research lock and stat blocks.
pub const NOZZLE_SINCE: &str = "0.7.10";

/// The `nozzle` block's `roll`, `width` and `thickness`.
pub const NOZZLE_SHAPE_SINCE: &str = "0.7.11";

/// The hangar's picker tabs, research locks and carried drag. `order` and `issued` are older.
pub const HANGAR_SINCE: &str = "0.7.10";
/// The first version with research trees.
pub const RESEARCH_SINCE: &str = "0.7.10";

/// From 0.7.8 a two-handed gun may leave out `two_support`, `two_palm` and `two_butt`: it is then
/// held the way the Type 87 Support is.
pub const TWO_HAND_HOLD_SINCE: &str = "0.7.8";

/// The first version with Xinba's mod built in.
pub const XINBA_BUILT_IN_SINCE: &str = "0.8.0";

pub fn is_older(version: &str, than: &str) -> bool {
    let parts = |v: &str| -> Vec<u32> { v.split('.').map_while(|p| p.parse().ok()).collect() };
    parts(version) < parts(than)
}

fn is_version(s: &str) -> bool {
    !s.is_empty()
        && s.split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

fn normalize_exe(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// Is one of `process_exes` this game's `NDIV.exe`? Compares full paths, case-insensitively, so
/// another program with the same exe name elsewhere does not count.
pub fn is_running<'a>(game_dir: &Path, process_exes: impl IntoIterator<Item = &'a Path>) -> bool {
    let ours = normalize_exe(&game_dir.join(EXE_NAME));
    process_exes
        .into_iter()
        .any(|exe| normalize_exe(exe) == ours)
}

/// Exe paths of every process whose path can be read.
pub fn running_exes() -> Vec<PathBuf> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut system) = System::new() else {
        return Vec::new();
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    system
        .processes()
        .values()
        .filter_map(|p| p.exe().map(Path::to_path_buf))
        .collect()
}

/// Launched plainly with the game folder as working directory: launch flags change how the
/// game starts (`--mods=<id>` gives a windowless game).
pub fn launch(game_dir: &Path) -> Result<()> {
    let exe = game_dir.join(EXE_NAME);
    if !exe.is_file() {
        return Err(Error::GameNotFound);
    }
    launch_command(game_dir).spawn().map_err(Error::io(exe))?;
    Ok(())
}

/// The command that starts the game: `NDIV.exe` in its folder, with no arguments.
pub fn launch_command(game_dir: &Path) -> std::process::Command {
    let mut command = std::process::Command::new(game_dir.join(EXE_NAME));
    command.current_dir(game_dir);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mods_list_order_is_read_from_its_own_section() {
        let text = "[ai]\r\n\r\norder=[\"x\"]\r\n\r\n[mods]\r\n\r\nenabled=[\"b\"]\r\norder=[\"a\", \"b\"]\r\n";
        assert_eq!(mods_list_order(text), ["a", "b"]);
        assert_eq!(mods_list_ticked(text), ["b"]);
        for none in [
            "",
            "[mods]\nenabled=[]\n[menu]\norder=[\"x\"]",
            "[mods]\norder=oops",
        ] {
            assert!(mods_list_order(none).is_empty(), "{none}");
        }
    }

    #[test]
    fn mod_switches_are_read_as_the_game_writes_them() {
        let text = "[mods]\r\n\r\nenabled=[\"a\"]\r\n\r\n[mod_settings]\r\n\r\n\
                    example_settings/hard_rounds=false\r\nexample_settings/cheap_hats=true\r\n\
                    a/word=\"true\"\r\n\r\n[menu]\r\nb/other=true\r\n";
        let want = [
            ("a/word", false),
            ("example_settings/cheap_hats", true),
            ("example_settings/hard_rounds", false),
        ];
        assert_eq!(
            mod_switches(text),
            want.map(|(key, on)| (key.to_owned(), on)).into()
        );
        assert!(mod_switches("[mods]\nenabled=[]").is_empty());
    }

    #[test]
    fn installed_version_is_the_first_changelog_heading() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(installed_version(t.path()), None);
        std::fs::write(
            t.path().join(CHANGELOG_FILE),
            "NEVER DIE IN VAIN: CHANGELOG\r\n\r\n0.7.1\r\n-----\r\n- Fixed 0.7.0 bug.\r\n\r\n0.7.0\r\n",
        )
        .unwrap();
        assert_eq!(installed_version(t.path()).as_deref(), Some("0.7.1"));
        std::fs::write(t.path().join(CHANGELOG_FILE), "no versions here\n").unwrap();
        assert_eq!(installed_version(t.path()), None);
    }

    #[test]
    fn an_oversized_changelog_or_settings_file_is_not_read() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join(CHANGELOG_FILE);
        std::fs::write(&path, "0.7.1\n").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(MAX_GAME_TEXT_BYTES + 1)
            .unwrap();
        assert_eq!(installed_version(t.path()), None);
        assert_eq!(read_text(&path), None);
    }

    #[test]
    fn id_rules() {
        assert!(is_valid_id("mk57"));
        assert!(is_valid_id("my_mod-2"));
        for bad in ["", "My", "a b", "a.b", "a/b", "ü"] {
            assert!(!is_valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn running_check_uses_the_full_path_case_insensitively() {
        let game = Path::new(r"D:\Games\ndiv");
        let procs = [
            PathBuf::from(r"C:\Windows\explorer.exe"),
            PathBuf::from(r"d:\GAMES\Ndiv\ndiv.EXE"),
        ];
        assert!(is_running(game, procs.iter().map(PathBuf::as_path)));
        let elsewhere = [PathBuf::from(r"D:\copy\NDIV.exe")];
        assert!(!is_running(game, elsewhere.iter().map(PathBuf::as_path)));
        assert!(!is_running(game, []));
    }

    #[test]
    fn entry_ids() {
        assert_eq!(entry_id("mk57.zip"), "mk57");
        assert_eq!(entry_id("MK57.ZIP"), "MK57");
        assert_eq!(entry_id("folder_mod"), "folder_mod");
        assert_eq!(entry_id("zip"), "zip");
    }

    #[test]
    fn ignore_rules() {
        assert!(is_conflict_ignored("mod.json"));
        assert!(is_conflict_ignored(".godot/uid_cache.bin"));
        assert!(!is_conflict_ignored("data/mod.json"));
        assert!(is_import_cache(".godot/imported/x.scn"));
    }

    #[test]
    fn launch_command_runs_only_the_game_exe_with_no_arguments() {
        let game = Path::new(r"D:\Games\NDIV");
        let command = launch_command(game);
        assert_eq!(command.get_program(), game.join(EXE_NAME).as_os_str());
        assert_eq!(command.get_args().count(), 0);
        assert_eq!(command.get_current_dir(), Some(game));
    }

    #[test]
    fn launch_command_keeps_a_crafted_game_dir_out_of_the_arguments() {
        let game = Path::new(r#"C:\Games\mod "x" & 100%\NDIV"#);
        let command = launch_command(game);
        assert_eq!(command.get_program(), game.join(EXE_NAME).as_os_str());
        assert_eq!(command.get_args().count(), 0);
        assert_eq!(command.get_current_dir(), Some(game));
    }

    #[test]
    fn launch_refuses_a_missing_or_directory_exe() {
        let t = tempfile::tempdir().unwrap();
        assert!(matches!(launch(t.path()), Err(Error::GameNotFound)));
        std::fs::create_dir(t.path().join(EXE_NAME)).unwrap();
        assert!(matches!(launch(t.path()), Err(Error::GameNotFound)));
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn versions_compare_by_number_not_by_text() {
        assert!(is_older("0.7.5", "0.7.6"));
        assert!(!is_older("0.7.6", "0.7.6"));
        assert!(!is_older("0.10", "0.7.6"));
        assert!(is_older("0.7.9", MUSIC_FOLDERS_SINCE));
        assert!(!is_older("0.7.10", MUSIC_FOLDERS_SINCE));
        assert!(is_older("0.7.7", TWO_HAND_HOLD_SINCE));
        assert!(!is_older("0.7.8", TWO_HAND_HOLD_SINCE));
    }
}
