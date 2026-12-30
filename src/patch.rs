//! Patch files (NDIV 0.7.10): `patches/<mod id>/data/<file>.json` changes only the keys it names.
//!
//! The game lays every patch on its file in load order (MODDING.txt, "Patch files"): a JSON Merge
//! Patch, where `{"__merge_by_id": [...]}` stands for a list of records. Two patches clash when the
//! order they go on in changes the result.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::text;

const MERGE_BY_ID: &str = "__merge_by_id";
const REMOVE: &str = "__remove";

/// The keys down to a value. A record of a `__merge_by_id` list is `[id]`.
pub type KeyPath = Vec<String>;

/// The most characters of a value that are shown.
const SHOWN_CHARS: usize = 200;

/// What a patch does at a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Sets it to this JSON.
    Set(String),
    Remove,
    /// Changes only parts of it, written `dmg = 3, rate = 12`.
    Part(String),
}

/// Every value a patch sets, by where it sets it. `null` removes what is there.
#[derive(Debug, Clone, PartialEq)]
pub struct Patch(BTreeMap<KeyPath, Value>);

/// The game file that `path` in the mod `id` patches: `data/<file>.json`. `None` when the game
/// doesn't read `path` as a patch.
pub fn target<'a>(id: &str, path: &'a str) -> Option<&'a str> {
    let file = path
        .strip_prefix("patches/")?
        .strip_prefix(id)?
        .strip_prefix('/')?;
    (file.starts_with("data/") && file.ends_with(".json")).then_some(file)
}

impl Patch {
    /// `None` for a patch the game skips.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let mut set = BTreeMap::new();
        collect(serde_json::from_slice(bytes).ok()?, Vec::new(), &mut set)?;
        Some(Self(set))
    }

    /// Lays `later` on this one, so that the two read as one patch.
    pub fn lay(&mut self, later: Self) {
        self.0.retain(|ours, _| {
            let replaced = |theirs: &KeyPath| ours.starts_with(theirs) || theirs.starts_with(ours);
            !later.0.keys().any(replaced)
        });
        self.0.extend(later.0);
    }

    /// Where the order of these two patches matters: both set a key, to different values, or one
    /// replaces or removes something the other changes a part of. Each is the outer key.
    pub fn clashes(&self, other: &Self) -> BTreeSet<KeyPath> {
        let mut found = BTreeSet::new();
        for (a, b) in [(self, other), (other, self)] {
            for (path, value) in &a.0 {
                for len in 0..=path.len() {
                    let differs = match b.0.get(&path[..len]) {
                        Some(theirs) => len < path.len() || !same(value, theirs),
                        None => false,
                    };
                    if differs {
                        found.insert(path[..len].to_vec());
                        break;
                    }
                }
            }
        }
        found
    }

    /// The name this patch gives the record that `key` is in, or `None`.
    pub fn record_name(&self, key: &[String]) -> Option<&str> {
        let record = key.iter().rposition(|k| k.starts_with('['))?;
        let mut name = key[..=record].to_vec();
        name.push("name".into());
        self.0.get(&name)?.as_str()
    }

    /// What this patch does at `key`; `None` when it leaves it alone.
    pub fn change_at(&self, key: &[String]) -> Option<Change> {
        let text = |value: &Value| match value {
            Value::Null => text::patch_removed().to_owned(),
            value => value.to_string(),
        };
        match self.0.get(key) {
            Some(Value::Null) => return Some(Change::Remove),
            Some(value) => return Some(Change::Set(shorten(text(value)))),
            None => {}
        }
        let parts: Vec<String> = self
            .0
            .iter()
            .filter(|(path, _)| path.starts_with(key))
            .map(|(path, value)| format!("{} = {}", shown(&path[key.len()..]), text(value)))
            .collect();
        (!parts.is_empty()).then(|| Change::Part(shorten(parts.join(", "))))
    }
}

fn shorten(text: String) -> String {
    match text.char_indices().nth(SHOWN_CHARS) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text,
    }
}

/// Adds what `value` sets at `at`.
fn collect(value: Value, at: KeyPath, set: &mut BTreeMap<KeyPath, Value>) -> Option<()> {
    let below = |key: String| {
        let mut path = at.clone();
        path.push(key);
        path
    };
    match value {
        Value::Object(mut keys) if keys.contains_key(MERGE_BY_ID) => {
            // It must be the only key, and each record needs an id.
            let Some(Value::Array(records)) = keys.remove(MERGE_BY_ID) else {
                return None;
            };
            if !keys.is_empty() {
                return None;
            }
            for record in records {
                let Value::Object(mut record) = record else {
                    return None;
                };
                let id = match record.remove("id")? {
                    Value::String(id) => id,
                    Value::Number(id) => id.to_string(),
                    _ => return None,
                };
                let path = below(format!("[{id}]"));
                if record.get(REMOVE) == Some(&Value::Bool(true)) {
                    set.insert(path, Value::Null);
                } else {
                    collect(Value::Object(record), path, set)?;
                }
            }
        }
        Value::Object(keys) => {
            for (key, value) in keys {
                collect(value, below(key), set)?;
            }
        }
        value => {
            set.insert(at, value);
        }
    }
    Some(())
}

/// Equal as the game reads them: it has one kind of number, so 2 and 2.0 are the same.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, x)| y.get(key).is_some_and(|y| same(x, y)))
        }
        _ => a == b,
    }
}

/// Lays `patch` on `target` as a JSON Merge Patch (RFC 7386): `null` removes a key. It does not
/// read `__merge_by_id`.
pub fn merge(target: &mut Map<String, Value>, patch: &Map<String, Value>) {
    for (key, value) in patch {
        match value {
            Value::Null => {
                target.shift_remove(key);
            }
            Value::Object(keys) => {
                let entry = target.entry(key.clone()).or_insert(Value::Null);
                if !entry.is_object() {
                    *entry = Value::Object(Map::new());
                }
                if let Value::Object(inner) = entry {
                    merge(inner, keys);
                }
            }
            value => {
                target.insert(key.clone(), value.clone());
            }
        }
    }
}

/// Whether any key in `value` asks for records to be merged by id.
pub fn merges_by_id(value: &Map<String, Value>) -> bool {
    value
        .iter()
        .any(|(key, value)| key == MERGE_BY_ID || value.as_object().is_some_and(merges_by_id))
}

/// `items[my_hat].price`, or `*` for the whole file.
pub fn shown(path: &[String]) -> String {
    let mut text = String::new();
    for key in path {
        if !text.is_empty() && !key.starts_with('[') {
            text.push('.');
        }
        text.push_str(key);
    }
    if text.is_empty() { "*".into() } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clashes(a: &str, b: &str) -> Vec<String> {
        let [a, b] = [a, b].map(|p| Patch::parse(p.as_bytes()).unwrap());
        let found = a.clashes(&b);
        assert_eq!(found, b.clashes(&a), "the same either way round");
        found.iter().map(|key| shown(key)).collect()
    }

    #[test]
    fn only_the_mods_own_json_patches_of_data_count() {
        assert_eq!(
            target("a", "patches/a/data/x/y.json"),
            Some("data/x/y.json")
        );
        for path in [
            "patches/b/data/x.json",
            "patches/ab/data/x.json",
            "patches/a/assets/x.json",
            "patches/a/data/x.txt",
            "data/x.json",
        ] {
            assert_eq!(target("a", path), None, "{path}");
        }
    }

    #[test]
    fn patches_clash_only_where_the_order_changes_the_result() {
        let dmg = r#"{"stats":{"dmg":1.8}}"#;
        assert_eq!(clashes(dmg, r#"{"stats":{"dmg":3}}"#), ["stats.dmg"]);
        assert!(clashes(dmg, r#"{"stats":{"rate":3}}"#).is_empty());
        assert!(clashes(dmg, dmg).is_empty());
        assert!(clashes(r#"{"a":2}"#, r#"{"a":2.0}"#).is_empty());
        // An object that sets nothing changes nothing.
        assert!(clashes(dmg, r#"{"stats":{}}"#).is_empty());
        // One takes away, or replaces, what the other changes a part of.
        assert_eq!(clashes(dmg, r#"{"stats":null}"#), ["stats"]);
        assert_eq!(clashes(dmg, r#"{"stats":[1]}"#), ["stats"]);
        assert_eq!(clashes(dmg, "[]"), ["*"]);
        assert_eq!(
            clashes(r#"{"a":1,"b":{"c":1}}"#, r#"{"a":2,"b":{"c":2}}"#),
            ["a", "b.c"]
        );
    }

    #[test]
    fn records_are_compared_by_id() {
        let list = |records: &str| format!(r#"{{"items":{{"__merge_by_id":[{records}]}}}}"#);
        let cheap = list(r#"{"id":"hat","price":60}"#);
        assert!(clashes(&cheap, &list(r#"{"id":"cap","price":90}"#)).is_empty());
        assert!(clashes(&cheap, &list(r#"{"id":"hat","name":"Hat"}"#)).is_empty());
        assert_eq!(
            clashes(&cheap, &list(r#"{"id":"hat","price":90}"#)),
            ["items[hat].price"]
        );
        assert_eq!(
            clashes(&cheap, &list(r#"{"id":"hat","__remove":true}"#)),
            ["items[hat]"]
        );
        assert_eq!(clashes(&cheap, r#"{"items":[]}"#), ["items"]);
    }

    #[test]
    fn a_change_says_what_the_patch_does_at_a_key() {
        let patch =
            Patch::parse(br#"{"stats":{"dmg":3,"mag":null},"name":"Gun","about":null}"#).unwrap();
        let at = |keys: &[&str]| {
            let keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
            patch.change_at(&keys)
        };
        assert_eq!(at(&["stats", "dmg"]), Some(Change::Set("3".into())));
        assert_eq!(at(&["name"]), Some(Change::Set("\"Gun\"".into())));
        assert_eq!(at(&["about"]), Some(Change::Remove));
        assert_eq!(
            at(&["stats"]),
            Some(Change::Part("dmg = 3, mag = removed".into()))
        );
        assert_eq!(at(&["rate"]), None);
    }

    #[test]
    fn a_patch_the_game_skips_is_not_read() {
        for bad in [
            "not json",
            r#"{"items":{"__merge_by_id":[{"name":"no id"}]}}"#,
            r#"{"items":{"__merge_by_id":{},"other":1}}"#,
            r#"{"items":{"__merge_by_id":[],"other":1}}"#,
        ] {
            assert!(Patch::parse(bad.as_bytes()).is_none(), "{bad}");
        }
    }
}
