use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::game;
use crate::text;

/// The largest mod.json the manager reads. A real one is a few hundred bytes.
pub const MAX_MANIFEST_BYTES: usize = 256 * 1024;

/// mod.json (README section 1). Unknown fields are ignored so a game update that adds fields
/// does not break parsing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub game_version: String,
    /// The ids of the mods this one needs (0.7.10).
    #[serde(default, deserialize_with = "ids")]
    pub requires: Vec<String>,
    /// The mod's own on/off switches (0.8.0), in the order it lists them.
    #[serde(default, deserialize_with = "settings")]
    pub settings: Vec<Setting>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Setting {
    pub id: String,
    pub default: bool,
}

/// Unsaved changes to a mod's mod.json. `None` means the field is as saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ManifestEdit {
    pub author: Option<String>,
    pub requires: Option<Vec<String>>,
}

/// A list of ids, or one id as a word, as the game takes it. Anything else is left out rather than
/// refusing the mod.
fn ids<'de, D: Deserializer<'de>>(de: D) -> std::result::Result<Vec<String>, D::Error> {
    let listed = match Value::deserialize(de)? {
        Value::Array(list) => list,
        one => vec![one],
    };
    let mut ids: Vec<String> = Vec::new();
    for id in listed.iter().filter_map(Value::as_str).map(str::trim) {
        if !id.is_empty() && !ids.iter().any(|known| known == id) {
            ids.push(id.to_owned());
        }
    }
    Ok(ids)
}

/// The entries the game takes. It leaves out the others and still loads the mod.
fn settings<'de, D: Deserializer<'de>>(de: D) -> std::result::Result<Vec<Setting>, D::Error> {
    let Value::Array(list) = Value::deserialize(de)? else {
        return Ok(Vec::new());
    };
    let mut settings: Vec<Setting> = Vec::new();
    for entry in &list {
        if settings.len() == game::MAX_SETTINGS {
            break;
        }
        let Some(id) = entry.get("id").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        let default = match entry.get("default") {
            None => false,
            Some(Value::Bool(on)) => *on,
            Some(_) => continue,
        };
        if game::is_valid_setting_id(id) && !settings.iter().any(|s| s.id == id) {
            settings.push(Setting {
                id: id.to_owned(),
                default,
            });
        }
    }
    Ok(settings)
}

impl ModManifest {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(Error::Manifest(text::file_too_large(
                MAX_MANIFEST_BYTES as u64,
            )));
        }
        let m: ModManifest =
            serde_json::from_slice(bytes).map_err(|e| Error::ManifestSyntax(e.to_string()))?;
        if !game::is_valid_id(&m.id) {
            return Err(Error::Manifest(text::bad_mod_id(&m.id)));
        }
        if m.name.trim().is_empty() {
            return Err(Error::Manifest(text::mod_name_empty().into()));
        }
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_tolerates_unknown_fields() {
        let m = ModManifest::parse(
            br#"{"id":"a_b-1","name":"A","version":"1.0","author":"me","future":{"x":1}}"#,
        )
        .unwrap();
        assert_eq!(m.id, "a_b-1");
        assert_eq!(m.description, "");
    }

    #[test]
    fn requires_is_a_list_or_one_word_and_never_refuses_a_mod() {
        for (json, want) in [
            (r#"["core","lib","core"]"#, &["core", "lib"][..]),
            (r#""core""#, &["core"]),
            (r#"[1,"core",null]"#, &["core"]),
            ("{}", &[]),
            ("null", &[]),
        ] {
            let text = format!(r#"{{"id":"a","name":"A","version":"1","requires":{json}}}"#);
            assert_eq!(
                ModManifest::parse(text.as_bytes()).unwrap().requires,
                want,
                "{json}"
            );
        }
    }

    #[test]
    fn settings_the_game_leaves_out_are_left_out_and_never_refuse_a_mod() {
        let parsed = |settings: &str| {
            let text = format!(r#"{{"id":"a","name":"A","version":"1","settings":{settings}}}"#);
            let settings = ModManifest::parse(text.as_bytes()).unwrap().settings;
            settings
                .into_iter()
                .map(|s| (s.id, s.default))
                .collect::<Vec<_>>()
        };
        let long = "x".repeat(65);
        let listed = format!(
            r#"[{{"id":"on","default":true}},{{"id":" off "}},{{"id":"on"}},{{"id":"No"}},
                {{"id":"{long}"}},{{"id":"word","default":"yes"}},{{"default":true}},7]"#
        );
        let want = [("on".to_owned(), true), ("off".to_owned(), false)];
        assert_eq!(parsed(&listed), want);
        for none in ["{}", "null", r#""on""#] {
            assert!(parsed(none).is_empty(), "{none}");
        }
        let many: Vec<String> = (0..30).map(|i| format!(r#"{{"id":"s{i}"}}"#)).collect();
        assert_eq!(parsed(&format!("[{}]", many.join(","))).len(), 24);
    }

    #[test]
    fn oversized_truncated_and_deeply_nested_manifests_are_refused() {
        let mut big = br#"{"id":"a","name":"A","version":"1"}"#.to_vec();
        big.resize(MAX_MANIFEST_BYTES + 1, b' ');
        assert!(matches!(ModManifest::parse(&big), Err(Error::Manifest(_))));

        assert!(matches!(
            ModManifest::parse(br#"{"id":"a","name":"A""#),
            Err(Error::ManifestSyntax(_))
        ));

        let deep = format!(
            r#"{{"id":"a","name":{}{},"version":"1"}}"#,
            "[".repeat(1000),
            "]".repeat(1000)
        );
        assert!(matches!(
            ModManifest::parse(deep.as_bytes()),
            Err(Error::ManifestSyntax(_))
        ));
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            &br#"{"id":"Bad Id","name":"A","version":"1"}"#[..],
            br#"{"name":"A","version":"1"}"#,
            br#"{"id":"a","version":"1"}"#,
            br#"{"id":"a","name":"A"}"#,
            br#"{"id":"","name":"A","version":"1"}"#,
            br#"{"id":"a","name":" ","version":"1"}"#,
            b"not json",
        ] {
            assert!(
                matches!(
                    ModManifest::parse(bad),
                    Err(Error::Manifest(_) | Error::ManifestSyntax(_))
                ),
                "{}",
                String::from_utf8_lossy(bad)
            );
        }
    }
}
