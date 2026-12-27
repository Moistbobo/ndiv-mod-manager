//! The pilot classes of `data/pilot_ranks.json`, as a patch of it sets them. The kit does not
//! ship the file, so the patch is read as a plain document and its records are edited in place:
//! `{"classes": {"__merge_by_id": [{"id": "VETERAN", "melee": {"parry": 0.55}}]}}`.

use serde_json::{Map, Value, json};

use super::{Document, insert_path, lookup, number, remove_path};
use crate::pilot_style::{DECIMALS, SKILL, SWORD, Start, span_value};

pub const PILOT_RANKS_FILE: &str = "data/pilot_ranks.json";
/// The classes with a tab.
pub const PILOT_CLASSES: [&str; 4] = ["ROOKIE", "PILOT", "VETERAN", "ACE"];

const CLASSES: &str = "classes";
const MERGE_BY_ID: &str = "__merge_by_id";

fn path(key: &str) -> Vec<&str> {
    key.split('.').collect()
}

fn is_class(record: &Value, class: &str) -> bool {
    record.get("id").and_then(Value::as_str) == Some(class)
}

impl Document {
    /// False when `classes` is anything but absent or `{"__merge_by_id": [objects]}`.
    pub fn edits_classes(&self) -> bool {
        self.values.get(CLASSES).is_none_or(|classes| {
            classes.as_object().is_some_and(|keys| keys.len() == 1)
                && classes
                    .get(MERGE_BY_ID)
                    .and_then(Value::as_array)
                    .is_some_and(|records| records.iter().all(Value::is_object))
        })
    }

    fn class_records(&self) -> &[Value] {
        lookup(&self.values, &[CLASSES, MERGE_BY_ID])
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// What the patch sets for the class at the dotted `key`, such as `skill.react`.
    pub fn class_value(&self, class: &str, key: &str) -> Option<&Value> {
        let path = path(key);
        self.class_records()
            .iter()
            .rev()
            .filter(|record| is_class(record, class))
            .find_map(|record| lookup(record.as_object()?, &path))
    }

    /// Sets the class's value, or with `None` takes it out of the patch. A `null` is never
    /// written, as it deletes the game's key.
    pub fn set_class_value(&mut self, class: &str, key: &str, value: Option<Value>) {
        let path = path(key);
        match value {
            Some(value) => insert_path(self.class_record(class, &path), &path, value),
            None => self.reset_class_value(class, &path),
        }
    }

    /// The record that a value at `path` goes in: the last of the class that has the key, else
    /// the last of the class, else a new one.
    fn class_record(&mut self, class: &str, path: &[&str]) -> &mut Map<String, Value> {
        let records = self.class_records();
        let has_key = |record: &Value| record.as_object().and_then(|r| lookup(r, path)).is_some();
        let found = records
            .iter()
            .rposition(|r| is_class(r, class) && has_key(r))
            .or_else(|| records.iter().rposition(|r| is_class(r, class)));
        let classes = self.values.entry(CLASSES).or_insert_with(|| json!({}));
        let records = &mut classes[MERGE_BY_ID];
        if records.is_null() {
            *records = json!([]);
        }
        let records = records.as_array_mut().expect("`edits_classes` was asked");
        let at = found.unwrap_or_else(|| {
            records.push(json!({ "id": class }));
            records.len() - 1
        });
        records[at]
            .as_object_mut()
            .expect("`edits_classes` was asked")
    }

    fn reset_class_value(&mut self, class: &str, path: &[&str]) {
        let Some(records) = self
            .values
            .get_mut(CLASSES)
            .and_then(|classes| classes.get_mut(MERGE_BY_ID))
            .and_then(Value::as_array_mut)
        else {
            return;
        };
        let mut removed = false;
        records.retain_mut(|record| {
            if !is_class(record, class) {
                return true;
            }
            let Some(record) = record.as_object_mut() else {
                return true;
            };
            let took = remove_path(record, path);
            removed |= took;
            !(took && record.len() == 1)
        });
        if removed && records.is_empty() {
            self.values.shift_remove(CLASSES);
        }
    }
}

/// What the manager knows the game's class uses. `kit` is the kit's `pilot_ranks.json`, which no
/// kit ships yet. Without it only the VETERAN class's sword values are known, from MODDING.txt.
pub fn known_value(kit: Option<&Map<String, Value>>, class: &str, key: &str) -> Option<Value> {
    let sword = SWORD.iter().find(|spec| spec.key == key);
    let first = |start| match start {
        Start::Chance(x) | Start::Number(x) => number(x, DECIMALS),
        Start::Span(min, max) => span_value(min, max),
    };
    let Some(kit) = kit else {
        return sword
            .filter(|_| class == "VETERAN")
            .map(|spec| first(spec.start));
    };
    let record = kit
        .get(CLASSES)?
        .as_array()?
        .iter()
        .find(|record| is_class(record, class))?
        .as_object()?;
    if let Some(value) = lookup(record, &path(key)) {
        return Some(value.clone());
    }
    // MODDING.txt: a `skill` key left out takes its default, and a `melee` key counts as 0.
    match sword {
        Some(spec) => Some(match spec.start {
            Start::Span(..) => span_value(1.0, 2.1),
            _ => number(0.0, DECIMALS),
        }),
        None => SKILL
            .iter()
            .find(|spec| spec.key == key)
            .map(|spec| first(spec.start)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(patch: Value) -> Document {
        Document::parse(patch.to_string().as_bytes()).unwrap()
    }

    fn saved(doc: &Document) -> Value {
        serde_json::from_slice(&doc.to_bytes()).unwrap()
    }

    #[test]
    fn one_change_names_only_its_class_and_key_and_reset_takes_it_back() {
        let mut patch = doc(json!({}));
        assert!(patch.edits_classes());
        patch.set_class_value("VETERAN", "melee.parry", Some(json!(0.55)));
        assert_eq!(
            saved(&patch),
            json!({"classes": {"__merge_by_id": [{"id": "VETERAN", "melee": {"parry": 0.55}}]}})
        );
        assert_eq!(
            patch.class_value("VETERAN", "melee.parry"),
            Some(&json!(0.55))
        );
        assert_eq!(patch.class_value("ACE", "melee.parry"), None);
        patch.set_class_value("VETERAN", "melee.parry", None);
        assert_eq!(saved(&patch), json!({}));
    }

    #[test]
    fn what_is_not_edited_stays() {
        let before = json!({
            "classes": {"__merge_by_id": [
                {"id": "ACE", "skill": {"react": 0.4}},
                {"id": "VETERAN", "name": "Old Hand", "skill": {"react": 0.9, "mine": 1}},
                {"id": "VETERAN", "needs": 3},
            ]},
            "ace_styles": {"cast": {"kurenai": "duelist"}},
            "unknown": null,
        });
        let mut patch = doc(before.clone());
        patch.set_class_value("VETERAN", "skill.react", Some(json!(0.5)));
        let mut expected = before.clone();
        expected["classes"]["__merge_by_id"][1]["skill"]["react"] = json!(0.5);
        assert_eq!(saved(&patch), expected);

        patch.set_class_value("VETERAN", "skill.react", None);
        let records = &mut expected["classes"]["__merge_by_id"];
        records[1]["skill"] = json!({"mine": 1});
        assert_eq!(saved(&patch), expected);
    }

    #[test]
    fn reset_takes_the_key_out_of_every_record_of_the_class() {
        let mut patch = doc(json!({"classes": {"__merge_by_id": [
            {"id": "PILOT", "skill": {"react": 0.9}},
            {"id": "PILOT", "skill": {"react": 0.8}},
        ]}}));
        assert_eq!(patch.class_value("PILOT", "skill.react"), Some(&json!(0.8)));
        patch.set_class_value("PILOT", "skill.react", None);
        assert_eq!(saved(&patch), json!({}));
    }

    #[test]
    fn classes_of_another_shape_are_not_edited() {
        for classes in [
            json!([{"id": "ACE"}]),
            json!(null),
            json!({}),
            json!({"__merge_by_id": [1]}),
            json!({"__merge_by_id": [], "more": 1}),
        ] {
            assert!(!doc(json!({ "classes": classes })).edits_classes());
        }
    }

    #[test]
    fn without_the_kit_file_only_the_veteran_sword_is_known() {
        assert_eq!(
            known_value(None, "VETERAN", "melee.tempo"),
            Some(json!([1.0, 2.1]))
        );
        assert_eq!(
            known_value(None, "VETERAN", "melee.parry"),
            Some(json!(0.45))
        );
        assert_eq!(known_value(None, "ACE", "melee.parry"), None);
        assert_eq!(known_value(None, "VETERAN", "skill.react"), None);
    }

    #[test]
    fn the_kit_file_gives_every_class_its_values() {
        let kit = json!({"classes": [
            {"id": "ACE", "skill": {"react": 0.4}, "melee": {"parry": 0.9}},
        ]});
        let known = |class, key| known_value(kit.as_object(), class, key);
        assert_eq!(known("ACE", "skill.react"), Some(json!(0.4)));
        assert_eq!(known("ACE", "melee.parry"), Some(json!(0.9)));
        assert_eq!(known("ACE", "skill.hd"), Some(json!(0.7)));
        assert_eq!(known("ACE", "melee.read"), Some(json!(0.0)));
        assert_eq!(known("ACE", "melee.tempo"), Some(json!([1.0, 2.1])));
        assert_eq!(known("VETERAN", "melee.parry"), None);
    }
}
