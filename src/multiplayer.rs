//! Which of the player's mods other players must also have, and how two players' lists differ.
//!
//! The rules are the game's (MODDING.txt, "Adding equipment" and "When something goes wrong"):
//! everyone in a game needs the same `data/` files, patched or whole, the same sounds of modded
//! guns and shields, and the same armour and move blocks of a custom TSF. The code of a mod here is
//! the manager's own fingerprint of those files, not the game's join key.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::archive;
use crate::equipment;
use crate::error::{Error, Result};
use crate::game::{self, Switches};
use crate::link;
use crate::options;
use crate::patch;
use crate::reference::Reference;
use crate::store::{ModKind, Stamp, StoreMod};

/// The largest counting file that is fingerprinted.
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
/// The largest pasted list that is read, and the most mods in one.
const MAX_LIST_BYTES: usize = 256 * 1024;
const MAX_LIST_MODS: usize = 500;
const MAX_FIELD_CHARS: usize = 80;
const CODE_CHARS: usize = 12;
const HEADER: &str = "NDIV multiplayer list";

/// The files of one mod that must match, and the code made from them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fingerprint {
    /// Where they go in the game. Empty when the mod is the player's own.
    pub files: Vec<String>,
    pub code: String,
    /// The mod's settings that were on.
    pub switched_on: Vec<String>,
}

impl Fingerprint {
    pub fn counts(&self) -> bool {
        !self.files.is_empty()
    }
}

/// Fingerprints already made. They hold while the mod's files, the game folder and the modding
/// kit's reference stay the same.
#[derive(Default)]
pub struct Prints {
    game: Option<(PathBuf, Reference)>,
    mods: HashMap<PathBuf, (Stamp, Fingerprint)>,
}

impl Prints {
    /// Drops everything made for another game folder or reference.
    pub fn for_game(&mut self, dir: &Path, reference: &Reference) {
        let same = |(d, r): &(PathBuf, Reference)| d == dir && r == reference;
        if !self.game.as_ref().is_some_and(same) {
            self.game = Some((dir.to_owned(), reference.clone()));
            self.mods.clear();
        }
    }

    /// The last fingerprint made of the mod at `path`, with the files it was made from.
    pub fn get(&self, path: &Path) -> Option<&(Stamp, Fingerprint)> {
        self.mods.get(path)
    }

    pub fn insert(&mut self, path: PathBuf, stamp: Stamp, print: Fingerprint) {
        self.mods.insert(path, (stamp, print));
    }
}

/// What a counting file is fingerprinted from.
enum Part {
    Whole,
    /// Only these bytes of it count.
    Bytes(Vec<u8>),
}

pub fn fingerprint(
    m: &StoreMod,
    reference: &Reference,
    switches: &Switches,
) -> Result<Fingerprint> {
    let id = &m.manifest.id;
    let switched_on = options::switched_on(&m.manifest, switches);
    let put = options::put_files(m, switches)?;
    // By where the file goes, then by which of the sources for that place it is.
    let mut parts: BTreeMap<(&str, usize), (&str, Part)> = BTreeMap::new();
    let mut sounds = BTreeSet::new();
    for (path, sources) in &put {
        let target = patch::target(id, path);
        let data = target.unwrap_or(path);
        for (i, file) in sources.iter().enumerate() {
            if data.starts_with("data/") && (target.is_some() || !path.starts_with("patches/")) {
                if reference.is_local_only(data) {
                    continue;
                }
                if target.is_some() && data.starts_with("data/missions/") && only_art(m, file) {
                    continue;
                }
                if data.starts_with("data/equipment/")
                    && data.ends_with(".json")
                    && let Ok(json) = read_json(m, file)
                {
                    named_sounds(&json, false, &mut sounds);
                }
                parts.insert((path, i), (file, Part::Whole));
            } else if is_custom_tsf(path)
                && let Some(blocks) = read_json(m, file).ok().and_then(|json| tsf_blocks(&json))
            {
                parts.insert((path, i), (file, Part::Bytes(blocks)));
            }
        }
    }
    for sound in sounds {
        // A Godot export of a sound ships its `.import` in place of the file.
        for path in [format!("{sound}.import"), sound] {
            if let Some((path, sources)) = put.get_key_value(&path) {
                for (i, file) in sources.iter().enumerate() {
                    parts.insert((path, i), (file, Part::Whole));
                }
            }
        }
    }
    if parts.is_empty() {
        return Ok(Fingerprint {
            switched_on,
            ..Fingerprint::default()
        });
    }
    let mut hasher = Sha256::new();
    let mut zip = match m.kind {
        ModKind::Zip => Some(archive::open(&m.path)?),
        ModKind::Folder => None,
    };
    for (&(path, _), &(file, ref part)) in &parts {
        let digest = match (part, &mut zip) {
            (Part::Bytes(bytes), _) => Sha256::digest(bytes).to_vec(),
            (Part::Whole, Some(zip)) => {
                let entry = zip.by_name(file).map_err(|source| Error::Zip {
                    path: m.path.clone(),
                    source,
                })?;
                digest(entry).map_err(Error::io(&m.path))?
            }
            (Part::Whole, None) => {
                let path = link::confined_rel(&m.path, file)?;
                let open = fs::File::open(&path).map_err(Error::io(&path))?;
                digest(open).map_err(Error::io(&path))?
            }
        };
        // A patch is under its own mod's id, so the id is left out: a renamed copy still matches.
        let name =
            patch::target(id, path).map_or_else(|| path.to_owned(), |t| format!("patch:{t}"));
        hasher.update((name.len() as u64).to_le_bytes());
        hasher.update(name.as_bytes());
        hasher.update(&digest);
    }
    let code = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let mut files: Vec<String> = parts.keys().map(|&(path, _)| path.to_owned()).collect();
    files.dedup();
    Ok(Fingerprint {
        files,
        code: code[..CODE_CHARS].to_owned(),
        switched_on,
    })
}

fn digest(reader: impl Read) -> io::Result<Vec<u8>> {
    let mut hasher = Sha256::new();
    let mut limited = reader.take(MAX_FILE_BYTES + 1);
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let n = limited.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    if limited.limit() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file is too large",
        ));
    }
    Ok(hasher.finalize().to_vec())
}

fn read_json(m: &StoreMod, file: &str) -> std::result::Result<Value, String> {
    let bytes = equipment::read(m, file).map_err(|e| e.to_string())?;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|e| e.to_string())
}

/// A patch that only swaps a mission's picture isn't compared.
fn only_art(m: &StoreMod, file: &str) -> bool {
    read_json(m, file).is_ok_and(|json| {
        json.as_object()
            .is_some_and(|keys| keys.keys().all(|k| k == "board_art" || k.starts_with('_')))
    })
}

/// Every `res://` path in a `"sounds"` block, wherever the block is.
fn named_sounds(json: &Value, inside: bool, found: &mut BTreeSet<String>) {
    match json {
        Value::String(s) if inside => {
            if let Some(rel) = s.strip_prefix("res://") {
                found.insert(rel.to_owned());
            }
        }
        Value::Array(list) => list.iter().for_each(|v| named_sounds(v, inside, found)),
        Value::Object(map) => {
            for (key, v) in map {
                named_sounds(v, inside || key == "sounds", found);
            }
        }
        _ => {}
    }
}

fn is_custom_tsf(file: &str) -> bool {
    file.strip_prefix("tsf/")
        .and_then(|rest| rest.strip_suffix("/tsf.json"))
        .is_some_and(|id| !id.contains('/'))
}

fn tsf_blocks(json: &Value) -> Option<Vec<u8>> {
    let blocks: Map<String, Value> = ["armour", "move"]
        .into_iter()
        .filter_map(|key| Some((key.to_owned(), json.get(key)?.clone())))
        .collect();
    (!blocks.is_empty()).then(|| Value::Object(blocks).to_string().into_bytes())
}

/// `"0.7"` loads on every 0.7: each part the mod gives must match the game's.
/// Game 0.8 also loads every mod made for 0.7.
pub fn made_for(mod_version: &str, game_version: &str) -> bool {
    let wanted = mod_version.trim();
    let carried =
        wanted.split('.').take(2).eq(["0", "7"]) && game_version.split('.').take(2).eq(["0", "8"]);
    wanted.is_empty()
        || carried
        || wanted
            .split('.')
            .enumerate()
            .all(|(i, part)| game_version.split('.').nth(i) == Some(part))
}

/// One counting mod, as it is copied and pasted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub code: String,
    pub version: String,
    pub name: String,
}

/// A player's counting mods, in load order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub game_version: String,
    pub mods: Vec<Entry>,
}

/// One line, without the separator, and no longer than a name is shown.
fn field(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() || c == '|' { ' ' } else { c })
        .take(MAX_FIELD_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

impl List {
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "{HEADER}\ngame {} | {} mods\n",
            field(&self.game_version),
            self.mods.len()
        );
        for m in &self.mods {
            let (version, name) = (field(&m.version), field(&m.name));
            text += &format!("{} | {} | {version} | {name}\n", m.id, m.code);
        }
        text
    }

    /// `None` when `text` holds no whole list. Chat around the list is skipped.
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > MAX_LIST_BYTES {
            return None;
        }
        let mut lines = text.lines().map(str::trim);
        lines.find(|line| line.ends_with(HEADER))?;
        let (game_version, count) = lines.next()?.strip_prefix("game ")?.split_once('|')?;
        let count: usize = count.trim().strip_suffix(" mods")?.parse().ok()?;
        if count > MAX_LIST_MODS {
            return None;
        }
        let mut mods: Vec<Entry> = Vec::new();
        for line in lines {
            if mods.len() == count {
                break;
            }
            let mut parts = line.splitn(4, '|').map(str::trim);
            let (Some(id), Some(code), Some(version), Some(name)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let is_code = code.len() == CODE_CHARS && code.bytes().all(|b| b.is_ascii_hexdigit());
            if game::is_valid_id(id) && is_code && !mods.iter().any(|m| m.id == id) {
                mods.push(Entry {
                    id: id.to_owned(),
                    code: code.to_ascii_lowercase(),
                    version: field(version),
                    name: field(name),
                });
            }
        }
        // A list cut short would read as mods the other player doesn't have.
        (mods.len() == count).then(|| Self {
            game_version: field(game_version),
            mods,
        })
    }
}

/// A mod the player has, switched on or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub entry: Entry,
    /// Switched on, and the game will load it.
    pub loads: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Difference {
    Same,
    OtherVersion,
    /// Not installed, or installed and unable to load.
    Needed,
    /// Installed with the same code, but switched off.
    TurnOn,
    OnlyYours,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub yours: Option<String>,
    pub theirs: Option<String>,
    pub difference: Difference,
}

/// Their mods in their order, then the ones only this player loads. `mine` holds every installed
/// mod whose id matters; one with an empty code has nothing that counts.
pub fn compare(mine: &[Installed], theirs: &List) -> Vec<Row> {
    let mut rows: Vec<Row> = theirs
        .mods
        .iter()
        .map(|their| {
            let ours = mine.iter().find(|m| m.entry.id == their.id);
            let difference = match ours {
                None => Difference::Needed,
                Some(m) if m.entry.code != their.code => Difference::OtherVersion,
                Some(m) if m.loads => Difference::Same,
                Some(_) => Difference::TurnOn,
            };
            Row {
                id: their.id.clone(),
                name: their.name.clone(),
                yours: ours.map(|m| m.entry.version.clone()),
                theirs: Some(their.version.clone()),
                difference,
            }
        })
        .collect();
    let only = mine.iter().filter(|m| {
        m.loads && !m.entry.code.is_empty() && !theirs.mods.iter().any(|t| t.id == m.entry.id)
    });
    rows.extend(only.map(|m| Row {
        id: m.entry.id.clone(),
        name: m.entry.name.clone(),
        yours: Some(m.entry.version.clone()),
        theirs: None,
        difference: Difference::OnlyYours,
    }));
    rows
}

/// The pairs of `clashing` that the two lists load in opposite orders, the first above the second in
/// theirs.
pub fn order_differs<'a>(
    mine: &[Entry],
    theirs: &[Entry],
    clashing: impl IntoIterator<Item = &'a (String, String)>,
) -> BTreeSet<(String, String)> {
    let at = |list: &[Entry], id: &str| list.iter().position(|m| m.id == id);
    clashing
        .into_iter()
        .filter_map(|(a, b)| {
            let theirs_first = at(theirs, a)? < at(theirs, b)?;
            let mine_first = at(mine, a)? < at(mine, b)?;
            (theirs_first != mine_first).then(|| match theirs_first {
                true => (a.clone(), b.clone()),
                false => (b.clone(), a.clone()),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    fn reference() -> Reference {
        Reference::parse(
            br#"{"format":1,"files":[
                {"path":"data/research/<file>.json","title":"R","local_only":true},
                {"path":"data/wardrobe.json","title":"W","local_only":true}
            ]}"#,
        )
        .unwrap()
    }

    fn print_of(id: &str, files: &[(&str, &str)]) -> Fingerprint {
        switched(id, "", &[], files)
    }

    /// `more` is more of mod.json.
    fn switched(
        id: &str,
        more: &str,
        saved: &[(&str, bool)],
        files: &[(&str, &str)],
    ) -> Fingerprint {
        let t = tempfile::tempdir().unwrap();
        let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1"{more}}}"#);
        for (path, text) in files.iter().chain(&[("mod.json", manifest.as_str())]) {
            let path = t.path().join(id).join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let scan = Store::new(t.path()).scan().unwrap();
        let switches = saved.iter().map(|(k, on)| (k.to_string(), *on)).collect();
        fingerprint(&scan.mods[0], &reference(), &switches).unwrap()
    }

    #[test]
    fn a_switched_on_options_files_change_the_code() {
        let more = r#","settings":[{"id":"s"}]"#;
        let base = ("data/x.json", "1");
        let files = [base, ("options/s/data/y.json", "2")];
        let off = switched("a", more, &[], &files);
        let on = switched("a", more, &[("a/s", true)], &files);
        assert_ne!(on.code, off.code);
        assert_eq!(on.files, ["data/x.json", "data/y.json"]);
        assert_eq!(on.switched_on, ["s"]);
        assert_eq!(off.code, print_of("a", &[base]).code);
        let whole = print_of("a", &[base, ("data/y.json", "2")]);
        assert_eq!(on.code, whole.code);
    }

    #[test]
    fn a_switch_that_is_not_saved_is_as_its_default() {
        for default in [true, false] {
            let more = format!(r#","settings":[{{"id":"s","default":{default}}}]"#);
            let files = [("options/s/data/x.json", "1")];
            let unsaved = switched("a", &more, &[], &files);
            assert_eq!(unsaved, switched("a", &more, &[("a/s", default)], &files));
            assert_eq!(unsaved.counts(), default);
        }
    }

    #[test]
    fn an_options_patch_goes_on_top_of_the_mods_own() {
        let more = r#","settings":[{"id":"s","default":true}]"#;
        let base = ("patches/a/data/x.json", r#"{"hp":1}"#);
        let option = ("options/s/patches/a/data/x.json", r#"{"mag":2}"#);
        let both = switched("a", more, &[], &[base, option]);
        assert_eq!(both.files, ["patches/a/data/x.json"]);
        assert_ne!(both.code, print_of("a", &[base]).code);
        let option_only = switched("a", more, &[], &[option]);
        assert_ne!(both.code, option_only.code);
        assert_eq!(
            option_only.code,
            print_of("a", &[("patches/a/data/x.json", r#"{"mag":2}"#)]).code
        );
    }

    #[test]
    fn the_later_of_two_switches_with_one_file_wins() {
        let more = r#","settings":[{"id":"z","default":true},{"id":"b","default":true}]"#;
        let files = [
            ("options/z/data/x.json", "z"),
            ("options/b/data/x.json", "b"),
        ];
        let print = switched("a", more, &[], &files);
        assert_eq!(print.code, print_of("a", &[("data/x.json", "b")]).code);
    }

    #[test]
    fn a_setting_file_the_game_refuses_turns_every_setting_off() {
        let more = r#","settings":[{"id":"s","default":true},{"id":"t","default":true}]"#;
        let base = ("data/x.json", "1");
        for refused in ["options/t/Data/Servers.json", "options/t/override.cfg"] {
            let files = [base, ("options/s/data/y.json", "2"), (refused, "{}")];
            let print = switched("a", more, &[], &files);
            assert_eq!(print.code, print_of("a", &[base]).code, "{refused}");
        }
    }

    #[test]
    fn looks_research_and_replaced_sounds_are_the_players_own() {
        let own = print_of(
            "a",
            &[
                ("assets/x.png", "picture"),
                ("assets/sounds/shot.wav", "sound"),
                ("data/wardrobe.json", "{}"),
                ("data/research/tree.json", "{}"),
                ("patches/a/data/research/tree.json", "{}"),
                ("patches/a/data/missions/m.json", r#"{"board_art":"x"}"#),
                ("patches/other/data/x.json", "{}"),
                ("tsf/k/tsf.json", r#"{"name":"K"}"#),
            ],
        );
        assert_eq!(own, Fingerprint::default());
    }

    #[test]
    fn imported_maps_are_the_players_own_and_other_data_counts() {
        let map: &[(&str, &str)] = &[
            ("data/zones/map_a.json", "{}"),
            ("data/missions/open_map_a.json", "{}"),
            ("data/sorties/zones/map_a.json", "{}"),
            ("patches/a/data/zones/map_b.json", "{}"),
        ];
        assert_eq!(print_of("a", map), Fingerprint::default());
        let others = [
            "data/missions/map_a.json",
            "data/sorties/zones/a.json",
            "data/zones/a_map_.json",
        ];
        let files: Vec<_> = map
            .iter()
            .copied()
            .chain(others.map(|path| (path, "{}")))
            .collect();
        assert_eq!(print_of("a", &files).files, others);
    }

    #[test]
    fn data_patches_equipment_sounds_and_tsf_blocks_count() {
        let gun = r#"{"name":"G","sounds":{"fire":"res://assets/mods/a/shot.wav","reload":"mag"}}"#;
        let files: &[(&str, &str)] = &[
            ("data/equipment/guns/g.json", gun),
            ("assets/mods/a/shot.wav", "bang"),
            ("assets/mods/a/other.wav", "not named"),
            (
                "patches/a/data/missions/m.json",
                r#"{"board_art":"x","hp":2}"#,
            ),
            ("tsf/k/tsf.json", r#"{"name":"K","armour":{"head":1}}"#),
        ];
        let print = print_of("a", files);
        assert_eq!(
            print.files,
            [
                "assets/mods/a/shot.wav",
                "data/equipment/guns/g.json",
                "patches/a/data/missions/m.json",
                "tsf/k/tsf.json",
            ]
        );
        assert_eq!(print.code.len(), CODE_CHARS);
    }

    #[test]
    fn the_code_follows_only_what_counts() {
        let gun = r#"{"sounds":{"fire":"res://s.wav"}}"#;
        let tsf = |name: &str, armour: u8| format!(r#"{{"name":"{name}","move":{armour}}}"#);
        let code = |sound: &str, picture: &str, tsf: &str| {
            let files = [
                ("data/equipment/guns/g.json", gun),
                ("s.wav", sound),
                ("assets/x.png", picture),
                ("tsf/k/tsf.json", tsf),
            ];
            print_of("a", &files).code
        };
        let base = code("bang", "red", &tsf("K", 1));
        assert_eq!(base, code("bang", "blue", &tsf("L", 1)));
        assert_ne!(base, code("boom", "red", &tsf("K", 1)));
        assert_ne!(base, code("bang", "red", &tsf("K", 2)));
    }

    #[test]
    fn the_code_of_the_same_files_never_changes() {
        let print = print_of(
            "a",
            &[
                (
                    "data/equipment/guns/g.json",
                    r#"{"sounds":{"fire":"res://s.wav"}}"#,
                ),
                ("s.wav", "bang"),
                ("patches/a/data/missions/m.json", r#"{"hp":2}"#),
                ("tsf/k/tsf.json", r#"{"name":"K","armour":{"head":1}}"#),
            ],
        );
        assert_eq!(print.code, "9567c861f59b");
    }

    #[test]
    fn a_zip_and_its_folder_give_the_same_code() {
        let t = tempfile::tempdir().unwrap();
        let zip = t.path().join("z.zip");
        crate::store::testutil::make_zip(&zip, "z", &["data/x.json"]);
        let store = Store::new(t.path().join("store"));
        store.add(&zip).unwrap();
        let zipped = fingerprint(
            &store.scan().unwrap().mods[0],
            &reference(),
            &Switches::new(),
        )
        .unwrap();
        assert_eq!(zipped.files, ["data/x.json"]);
        let mut archive = archive::open(&zip).unwrap();
        let out = t.path().join("folders/z");
        archive.extract(&out).unwrap();
        let folder = Store::new(t.path().join("folders")).scan().unwrap();
        assert_eq!(
            fingerprint(&folder.mods[0], &reference(), &Switches::new()).unwrap(),
            zipped
        );
    }

    #[test]
    fn a_game_version_matches_each_part_the_mod_gives() {
        for (made, game, loads) in [
            ("", "0.7.12", true),
            ("0.7", "0.7.12", true),
            ("0.7.12", "0.7.12", true),
            ("0.7.1", "0.7.12", false),
            ("0.6", "0.7.12", false),
            ("", "0.8.0", true),
            ("0.7", "0.8.0", true),
            ("0.7.13", "0.8.0", true),
            ("0.6", "0.8.0", false),
            ("0.70", "0.8.0", false),
            ("0.8", "0.7.13", false),
            ("0.7", "0.9.0", false),
        ] {
            assert_eq!(made_for(made, game), loads, "{made} on {game}");
        }
    }

    fn entry(id: &str, code: u8, version: &str) -> Entry {
        Entry {
            id: id.into(),
            code: format!("{code:012x}"),
            version: version.into(),
            name: id.to_uppercase(),
        }
    }

    fn list(mods: &[Entry]) -> List {
        List {
            game_version: "0.7.12".into(),
            mods: mods.to_vec(),
        }
    }

    #[test]
    fn a_copied_list_is_read_back_out_of_a_chat_message() {
        let mut odd = entry("a_b", 1, "1.0\nbeta|2");
        odd.name = "Guns | and\tmore".into();
        let sent = list(&[odd, entry("c", 2, "")]);
        let pasted = format!("here you go\n```\n{}```\nsee you", sent.to_text());
        let read = List::parse(&pasted).unwrap();
        assert_eq!(read.game_version, "0.7.12");
        assert_eq!(read.mods[0].version, "1.0 beta 2");
        assert_eq!(read.mods[0].name, "Guns   and more");
        assert_eq!(read.mods[1], sent.mods[1]);
        assert_eq!(List::parse(&list(&[]).to_text()), Some(list(&[])));
    }

    #[test]
    fn other_text_or_a_cut_off_list_is_not_a_list() {
        let text = list(&[entry("a", 1, "1"), entry("b", 2, "1")]).to_text();
        let cut = text.lines().take(3).collect::<Vec<_>>().join("\n");
        for bad in ["", "hello", HEADER, &cut, &"x".repeat(MAX_LIST_BYTES + 1)] {
            assert_eq!(List::parse(bad), None, "{bad:.60}");
        }
    }

    #[test]
    fn lists_are_compared_by_id_and_code_not_by_version() {
        let mine = |id: &str, code: u8, version: &str, loads| Installed {
            entry: entry(id, code, version),
            loads,
        };
        let mine = [
            mine("same", 1, "9", true),
            mine("changed", 2, "1", true),
            mine("off", 3, "1", false),
            mine("extra", 4, "1", true),
            mine("unused", 5, "1", false),
        ];
        let theirs = list(&[
            entry("same", 1, "1"),
            entry("changed", 7, "1"),
            entry("off", 3, "1"),
            entry("new", 6, "2"),
        ]);
        let got: Vec<_> = compare(&mine, &theirs)
            .into_iter()
            .map(|r| (r.id, r.difference))
            .collect();
        use Difference::*;
        let want = [
            ("same", Same),
            ("changed", OtherVersion),
            ("off", TurnOn),
            ("new", Needed),
            ("extra", OnlyYours),
        ];
        assert_eq!(got, want.map(|(id, d)| (id.to_owned(), d)));
    }

    #[test]
    fn only_clashing_mods_in_another_order_are_reported() {
        let [a, b, c] = ["a", "b", "c"].map(|id| entry(id, 1, "1"));
        let mine = [a.clone(), b.clone(), c.clone()];
        let theirs = [b, a, c];
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        let clashing = [pair("a", "b"), pair("a", "c"), pair("a", "gone")];
        assert_eq!(
            order_differs(&mine, &theirs, &clashing),
            BTreeSet::from([pair("b", "a")])
        );
    }
}
