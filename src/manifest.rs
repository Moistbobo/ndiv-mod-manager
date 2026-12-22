use serde::{Deserialize, Serialize};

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
}

impl ModManifest {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(Error::Manifest(text::file_too_large(
                MAX_MANIFEST_BYTES as u64,
            )));
        }
        let m: ModManifest =
            serde_json::from_slice(bytes).map_err(|e| Error::Manifest(e.to_string()))?;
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
    fn oversized_truncated_and_deeply_nested_manifests_are_refused() {
        let mut big = br#"{"id":"a","name":"A","version":"1"}"#.to_vec();
        big.resize(MAX_MANIFEST_BYTES + 1, b' ');
        assert!(matches!(ModManifest::parse(&big), Err(Error::Manifest(_))));

        assert!(matches!(
            ModManifest::parse(br#"{"id":"a","name":"A""#),
            Err(Error::Manifest(_))
        ));

        let deep = format!(
            r#"{{"id":"a","name":{}{},"version":"1"}}"#,
            "[".repeat(1000),
            "]".repeat(1000)
        );
        assert!(matches!(
            ModManifest::parse(deep.as_bytes()),
            Err(Error::Manifest(_))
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
                matches!(ModManifest::parse(bad), Err(Error::Manifest(_))),
                "{}",
                String::from_utf8_lossy(bad)
            );
        }
    }
}
