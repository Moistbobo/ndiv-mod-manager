//! The modding kit's `mod_reference.json` (0.7.10 and newer): every file a mod can change, and for
//! each of its keys the default, range and allowed values. Looked up by the file's path pattern,
//! such as `data/equipment/guns/<id>.json`, and the key, such as `stats.dmg`.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use crate::bounded;

pub const MAX_REFERENCE_BYTES: u64 = 16 * 1024 * 1024;
const FORMAT: u64 = 1;
/// The starts of the files that game 0.8.1's MAP IMPORT saves. The game leaves them out of its join
/// check (`LOCAL_ONLY` in its `scripts/mods.gd`), and the kit does not mark them.
const IMPORTED_MAP_FILES: [&str; 3] = [
    "data/zones/map_",
    "data/missions/open_map_",
    "data/sorties/zones/map_",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    files: HashMap<String, FileEntry>,
    /// The path patterns of the files that are each player's own in multiplayer.
    local_only: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct FileEntry {
    title: String,
    keys: HashMap<String, KeyRef>,
}

/// What the kit says about one key. A part it leaves out, or words in an unknown way, is empty.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyRef {
    pub default: Option<Value>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// The `enum` of the file.
    pub choices: Vec<Value>,
}

#[derive(Deserialize)]
struct RawReference {
    files: Vec<RawFile>,
}

#[derive(Deserialize)]
struct RawFile {
    path: String,
    title: String,
    #[serde(default)]
    local_only: bool,
    #[serde(default)]
    keys: Vec<RawKey>,
}

#[derive(Deserialize)]
struct RawKey {
    key: String,
    #[serde(default)]
    default: Value,
    #[serde(default)]
    min: Value,
    #[serde(default)]
    max: Value,
    #[serde(default, rename = "enum")]
    choices: Value,
}

impl Reference {
    /// `None` when the kit has no such file, as before 0.7.10, or it can't be understood.
    pub fn load(path: &Path) -> Option<Self> {
        let bytes = match bounded::read_file(path, MAX_REFERENCE_BYTES) {
            Ok(bytes) => bytes,
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    log::warn!("{}: {e}", path.display());
                }
                return None;
            }
        };
        Self::parse(&bytes)
            .inspect_err(|e| log::warn!("{}: {e}", path.display()))
            .ok()
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let json: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if json.get("format").and_then(Value::as_u64) != Some(FORMAT) {
            return Err(format!("not format {FORMAT}"));
        }
        let raw = RawReference::deserialize(json).map_err(|e| e.to_string())?;
        let local_only = raw.files.iter().filter(|f| f.local_only);
        let local_only = local_only.map(|f| f.path.clone()).collect();
        let files = raw.files.into_iter().map(|file| {
            let keys = file.keys.into_iter().map(|k| {
                let read = KeyRef {
                    default: (!k.default.is_null()).then_some(k.default),
                    min: k.min.as_f64(),
                    max: k.max.as_f64(),
                    choices: match k.choices {
                        Value::Array(choices) => choices,
                        _ => Vec::new(),
                    },
                };
                (k.key, read)
            });
            let entry = FileEntry {
                title: file.title,
                keys: keys.collect(),
            };
            (file.path, entry)
        });
        Ok(Self {
            files: files.collect(),
            local_only,
        })
    }

    /// Whether the game file `path` is left out of the multiplayer join key, by the kit or as part
    /// of an imported map.
    pub fn is_local_only(&self, path: &str) -> bool {
        let imported_map = IMPORTED_MAP_FILES
            .iter()
            .any(|start| path.starts_with(start));
        imported_map
            || self.local_only.iter().any(|pattern| {
                let (mut parts, mut wanted) = (path.split('/'), pattern.split('/'));
                loop {
                    match (parts.next(), wanted.next()) {
                        (None, None) => break true,
                        (Some(part), Some(wanted)) if part_matches(part, wanted) => {}
                        _ => break false,
                    }
                }
            })
    }

    pub fn key(&self, file: &str, key: &str) -> Option<&KeyRef> {
        self.files.get(file)?.keys.get(key)
    }

    pub fn title(&self, file: &str) -> Option<&str> {
        Some(&self.files.get(file)?.title)
    }
}

/// `<word>` in a pattern's part stands for any text.
fn part_matches(part: &str, wanted: &str) -> bool {
    match wanted.split_once('<').zip(wanted.rsplit_once('>')) {
        Some(((before, _), (_, after))) => part
            .strip_prefix(before)
            .is_some_and(|rest| rest.ends_with(after)),
        None => part == wanted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{"format":1,"later":true,"files":[
        {"path":"a/<id>.json","title":"A","keys":[
            {"key":"n","default":7,"min":0,"max":null,"enum":null,"later":1},
            {"key":"s","min":"low","enum":["x","y"]}
        ]},
        {"path":"b.json","title":"B"}
    ]}"#;

    #[test]
    fn keys_are_looked_up_by_file_and_name() {
        let with_bom = [b"\xef\xbb\xbf", JSON.as_bytes()].concat();
        let reference = Reference::parse(&with_bom).unwrap();
        let n = reference.key("a/<id>.json", "n").unwrap();
        assert_eq!(n.default, Some(Value::from(7)));
        assert_eq!((n.min, n.max), (Some(0.0), None));
        assert!(n.choices.is_empty());
        let s = reference.key("a/<id>.json", "s").unwrap();
        assert_eq!((&s.default, s.min, s.max), (&None, None, None));
        assert_eq!(s.choices, ["x", "y"]);
        assert_eq!(reference.title("b.json"), Some("B"));
        assert_eq!(reference.key("b.json", "n"), None);
        assert_eq!(reference.key("c.json", "n"), None);
    }

    #[test]
    fn a_missing_damaged_unknown_or_oversized_file_gives_nothing() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("mod_reference.json");
        assert_eq!(Reference::load(&path), None);
        for bad in [&JSON[..40], r#"{"format":2,"files":[]}"#, r#"{"files":[]}"#] {
            std::fs::write(&path, bad).unwrap();
            assert_eq!(Reference::load(&path), None, "{bad}");
        }
        let mut big = JSON.as_bytes().to_vec();
        big.resize(MAX_REFERENCE_BYTES as usize, b' ');
        std::fs::write(&path, &big).unwrap();
        assert!(Reference::load(&path).is_some());
        big.push(b' ');
        std::fs::write(&path, &big).unwrap();
        assert_eq!(Reference::load(&path), None);
    }
}
