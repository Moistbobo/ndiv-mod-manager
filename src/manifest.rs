use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::game;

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
        let m: ModManifest =
            serde_json::from_slice(bytes).map_err(|e| Error::Manifest(e.to_string()))?;
        if !game::is_valid_id(&m.id) {
            return Err(Error::Manifest(format!(
                "id \"{}\" must use only lower case letters, digits, - and _",
                m.id
            )));
        }
        if m.name.trim().is_empty() {
            return Err(Error::Manifest("name is empty".into()));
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
