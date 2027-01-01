//! The servo strain numbers of `data/servo_strain.json`, as a patch of it sets them. The kit does
//! not ship the file, so the patch is read as a plain document. What the game uses comes from the
//! kit's `mod_reference.json` and the move table of its `MODDING.txt`.

use std::path::Path;

use serde_json::Value;

use super::{Document, lookup, number};
use crate::reference::{KeyRef, Reference};
use crate::{bounded, game, patch, text};

pub const SERVO_STRAIN_FILE: &str = "data/servo_strain.json";
pub const STRAIN_JOINTS: [&str; 4] = ["arms", "legs", "both", "none"];
const MOVES: &str = "moves";
/// Listed when the kit has no move table.
const KNOWN_MOVES: [&str; 8] = [
    "lunge",
    "noe_pivot_cut",
    "slash_360",
    "vault",
    "flurry",
    "spin",
    "plunge",
    "drill",
];
/// (follower, leader): 0.7.12 split each follower off its leader, and a mod that names only the
/// leader sets both.
const FOLLOWS: [(&str, &str); 2] = [("noe_spin", "spin"), ("vault_ground", "vault")];
const MAX_DOC_BYTES: u64 = 4 * 1024 * 1024;

/// One number of the bar.
pub struct BarSpec {
    pub key: &'static str,
    pub label: fn() -> &'static str,
    pub help: fn() -> &'static str,
    pub decimals: u8,
    pub suffix: &'static str,
    /// Where the slider ends when the kit states no range. It limits nothing that is typed.
    pub slider: (f64, f64),
    /// Drawn only when the kit states the key.
    pub listed_only: bool,
}

macro_rules! bar {
    ($($key:literal $label:ident $help:ident $dec:literal $suffix:literal $min:literal $max:literal $listed:literal;)*) => {
        [$(BarSpec {
            key: $key,
            label: text::$label,
            help: text::$help,
            decimals: $dec,
            suffix: $suffix,
            slider: ($min, $max),
            listed_only: $listed,
        }),*]
    };
}

/// The columns: key, label, help, decimals, suffix, slider ends, listed only.
pub const STRAIN_BAR: [BarSpec; 7] = bar! {
    "rest_s" strain_rest strain_rest_help 1 " s" 0.0 10.0 false;
    "drain_per_s" strain_drain strain_drain_help 1 " %" 1.0 100.0 false;
    "unlock_at" strain_unlock strain_unlock_help 0 " %" 0.0 99.0 false;
    "two_swords_k" strain_two_swords strain_two_swords_help 2 "" 0.0 5.0 true;
    "noe_k" strain_noe strain_noe_help 2 "" 0.0 5.0 true;
    "chip_hp" strain_chip_hp strain_chip_hp_help 1 " HP" 0.0 50.0 false;
    "chip_floor" strain_chip_floor strain_chip_floor_help 2 "" 0.0 1.0 false;
};

/// What the kit says of a number. A part it does not state is empty.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KitNumber {
    pub default: Option<f64>,
    pub range: Option<(f64, f64)>,
}

impl KitNumber {
    fn of(key: Option<&KeyRef>) -> Self {
        let Some(key) = key else {
            return Self::default();
        };
        Self {
            default: key.default.as_ref().and_then(Value::as_f64),
            range: key.min.zip(key.max).filter(|(min, max)| min <= max),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KitMove {
    pub id: String,
    pub strain: Option<f64>,
    pub joints: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrainKit {
    pub moves: Vec<KitMove>,
    /// In the order of `STRAIN_BAR`.
    pub bar: [KitNumber; 7],
    pub cost: KitNumber,
}

impl Default for StrainKit {
    fn default() -> Self {
        let unknown = |id: &str| KitMove {
            id: id.to_owned(),
            strain: None,
            joints: None,
        };
        Self {
            moves: KNOWN_MOVES.map(unknown).into(),
            bar: Default::default(),
            cost: KitNumber::default(),
        }
    }
}

impl StrainKit {
    pub fn load(game_dir: &Path) -> Self {
        let mut kit = Self::default();
        if let Some(reference) = Reference::load(&game::modding_kit_reference(game_dir)) {
            let number = |key: &str| KitNumber::of(reference.key(SERVO_STRAIN_FILE, key));
            for (slot, spec) in kit.bar.iter_mut().zip(&STRAIN_BAR) {
                *slot = number(spec.key);
            }
            kit.cost = number("moves.<move>.strain");
        }
        let docs = game::modding_kit_readme(game_dir).with_file_name("MODDING.txt");
        if let Ok(bytes) = bounded::read_file(&docs, MAX_DOC_BYTES) {
            let moves = move_table(&String::from_utf8_lossy(&bytes));
            if !moves.is_empty() {
                kit.moves = moves;
            }
        }
        kit
    }

    /// The bar's numbers that the page has a row for, with what the kit says of each.
    pub fn bar_rows(&self) -> impl Iterator<Item = (&'static BarSpec, KitNumber)> {
        let rows = STRAIN_BAR.iter().zip(self.bar);
        rows.filter(|(spec, said)| !spec.listed_only || *said != KitNumber::default())
    }

    pub fn lists(&self, id: &str) -> bool {
        self.moves.iter().any(|m| m.id == id)
    }
}

/// The rows `| `id` | what | strain | joints |` of the move table under "## Servo strain".
fn move_table(docs: &str) -> Vec<KitMove> {
    let mut moves: Vec<KitMove> = Vec::new();
    let rows = docs
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "## Servo strain")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .skip_while(|line| !line.starts_with("| Move |"))
        .skip(1)
        .take_while(|line| line.starts_with('|'));
    for row in rows {
        let cells: Vec<&str> = row.trim_matches('|').split('|').map(str::trim).collect();
        let [first, .., strain, joints] = cells.as_slice() else {
            continue;
        };
        let Some(id) = first.strip_prefix('`').and_then(|id| id.strip_suffix('`')) else {
            continue;
        };
        let plain = id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if id.is_empty() || !plain || moves.iter().any(|m| m.id == id) {
            continue;
        }
        moves.push(KitMove {
            id: id.to_owned(),
            strain: strain.parse().ok().filter(|n: &f64| n.is_finite()),
            joints: STRAIN_JOINTS.contains(joints).then(|| (*joints).to_owned()),
        });
    }
    moves
}

/// A number as it is written: whole when it can be, else to two places.
pub fn strain_number(value: f64) -> Value {
    let rounded = (value * 100.0).round() / 100.0;
    number(rounded, if rounded.fract() == 0.0 { 0 } else { 2 })
}

fn leader(id: &str) -> Option<&'static str> {
    FOLLOWS
        .iter()
        .find(|(follower, _)| *follower == id)
        .map(|(_, leader)| *leader)
}

impl Document {
    /// False when `moves` or an entry of it is not an object, so that a save cannot write over it.
    pub fn edits_strain(&self) -> bool {
        self.values.get(MOVES).is_none_or(|moves| {
            moves
                .as_object()
                .is_some_and(|moves| moves.values().all(Value::is_object))
        })
    }

    /// What the patch says at a path, such as `["rest_s"]`.
    pub fn strain_value(&self, path: &[&str]) -> Option<&Value> {
        lookup(&self.values, path)
    }

    /// The move whose numbers `id` takes: the patch names that one and not `id`.
    pub fn strain_follows(&self, id: &str) -> Option<&'static str> {
        let leader = leader(id)?;
        let set = |key| self.strain_value(&[MOVES, leader, key]).is_some();
        (self.strain_value(&[MOVES, id]).is_none() && (set("strain") || set("joints")))
            .then_some(leader)
    }

    /// What the patch gives the move at `key`, by its own name or its leader's.
    pub fn move_value(&self, id: &str, key: &str) -> Option<&Value> {
        self.strain_value(&[MOVES, id, key]).or_else(|| {
            let leader = self.strain_follows(id)?;
            self.strain_value(&[MOVES, leader, key])
        })
    }

    /// Writes the value. The game's own is left out of the patch, except for a follower whose
    /// leader the patch names, as leaving it out would give it the leader's.
    pub fn set_strain(&mut self, path: &[&str], value: Value, game: Option<&Value>) {
        let follower_needs_it = matches!(
            path,
            [MOVES, id, _] if leader(id).is_some_and(|l| self.strain_value(&[MOVES, l]).is_some())
        );
        if !follower_needs_it && game.is_some_and(|game| patch::same(game, &value)) {
            self.reset(path);
        } else {
            self.set(path, Some(value));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc(patch: Value) -> Document {
        Document::parse(patch.to_string().as_bytes()).unwrap()
    }

    fn saved(doc: &Document) -> Value {
        serde_json::from_slice(&doc.to_bytes()).unwrap()
    }

    fn table(rows: &[(&str, &str, &str)]) -> String {
        let rows: String = rows
            .iter()
            .map(|(id, strain, joints)| format!("| `{id}` | Q+E: a move | {strain} | {joints} |\n"))
            .collect();
        format!(
            "## Other\n| Move | What it is | strain | joints |\n|---|---|---|---|\n\
             | `elsewhere` | x | 1 | arms |\n\n## Servo strain\n\ntext\n\n\
             | Move | What it is | strain | joints |\n|---|---|---|---|\n{rows}\n\
             **The bar:**\n\n| Key | The game's | Range | What it does |\n|---|---|---|---|\n\
             | `rest_s` | 1.5 | 0 to 10 | s |\n\n## BETA classes\n"
        )
    }

    fn ids(moves: &[KitMove]) -> Vec<&str> {
        moves.iter().map(|m| m.id.as_str()).collect()
    }

    #[test]
    fn the_move_table_of_the_section_is_read() {
        let eight: Vec<_> = KNOWN_MOVES.map(|id| (id, "15", "arms")).into();
        assert_eq!(ids(&move_table(&table(&eight))), KNOWN_MOVES);

        let mut ten = eight.clone();
        ten.insert(3, ("vault_ground", "20", "both"));
        ten.insert(8, ("noe_spin", "soon", "head"));
        let moves = move_table(&table(&ten));
        assert_eq!(moves.len(), 10);
        assert_eq!(
            moves[3],
            KitMove {
                id: "vault_ground".into(),
                strain: Some(20.0),
                joints: Some("both".into()),
            }
        );
        assert_eq!((moves[8].strain, &moves[8].joints), (None, &None));
        assert!(move_table("## Guns\n| Move | x |\n| `lunge` | a | 1 | arms |").is_empty());
    }

    #[test]
    fn a_kit_without_files_gives_the_moves_and_no_values() {
        let t = tempfile::tempdir().unwrap();
        let kit = StrainKit::load(t.path());
        assert_eq!(kit, StrainKit::default());
        assert_eq!(ids(&kit.moves), KNOWN_MOVES);
    }

    #[test]
    fn the_kit_files_give_the_moves_and_the_bar() {
        let t = tempfile::tempdir().unwrap();
        let readme = game::modding_kit_readme(t.path());
        std::fs::create_dir_all(readme.parent().unwrap()).unwrap();
        std::fs::write(
            readme.with_file_name("MODDING.txt"),
            table(&[("vault", "30", "both")]),
        )
        .unwrap();
        let reference = json!({"format": 1, "files": [{
            "path": SERVO_STRAIN_FILE,
            "title": "Servo strain",
            "keys": [
                {"key": "drain_per_s", "default": 10, "min": 1, "max": 100},
                {"key": "moves.<move>.strain", "default": null, "min": 0, "max": 100},
            ],
        }]});
        std::fs::write(game::modding_kit_reference(t.path()), reference.to_string()).unwrap();
        let kit = StrainKit::load(t.path());
        assert_eq!(ids(&kit.moves), ["vault"]);
        assert_eq!(kit.bar[1].default, Some(10.0));
        assert_eq!(kit.bar[1].range, Some((1.0, 100.0)));
        assert_eq!(kit.bar[0], KitNumber::default());
        assert_eq!(kit.cost.range, Some((0.0, 100.0)));
    }

    #[test]
    fn one_change_saves_only_its_key() {
        let mut patch = doc(json!({}));
        patch.set_strain(
            &["moves", "vault", "strain"],
            strain_number(40.0),
            Some(&json!(25)),
        );
        assert_eq!(saved(&patch), json!({"moves": {"vault": {"strain": 40}}}));
        patch.reset(&["moves", "vault", "strain"]);
        assert_eq!(saved(&patch), json!({}));
    }

    #[test]
    fn the_games_value_is_left_out() {
        let mut patch = doc(json!({"drain_per_s": 20}));
        patch.set_strain(&["drain_per_s"], strain_number(10.0), Some(&json!(10.0)));
        assert_eq!(saved(&patch), json!({}));
        patch.set_strain(&["rest_s"], strain_number(1.504), Some(&json!(1.5)));
        assert_eq!(saved(&patch), json!({}));
        patch.set_strain(&["rest_s"], strain_number(2.256), None);
        assert_eq!(saved(&patch), json!({"rest_s": 2.26}));
    }

    #[test]
    fn unknown_keys_and_moves_survive() {
        let before = json!({
            "about": "mine",
            "_x": [1],
            "moves": {"later_move": {"strain": 3}, "vault": {"extra": true}},
        });
        let mut patch = doc(before.clone());
        assert!(patch.edits_strain());
        patch.set_strain(&["moves", "vault", "joints"], json!("legs"), None);
        patch.reset(&["moves", "vault", "joints"]);
        assert_eq!(saved(&patch), before);
    }

    #[test]
    fn a_follower_shows_its_leader_until_it_is_named() {
        let game = json!(30);
        let mut patch = doc(json!({"moves": {"spin": {"strain": 50}}}));
        assert_eq!(patch.strain_follows("noe_spin"), Some("spin"));
        assert_eq!(patch.move_value("noe_spin", "strain"), Some(&json!(50)));
        assert_eq!(patch.move_value("noe_spin", "joints"), None);
        assert_eq!(patch.strain_follows("vault_ground"), None);

        patch.set_strain(&["moves", "noe_spin", "strain"], game.clone(), Some(&game));
        assert_eq!(patch.strain_follows("noe_spin"), None);
        assert_eq!(
            saved(&patch),
            json!({"moves": {"spin": {"strain": 50}, "noe_spin": {"strain": 30}}})
        );
    }

    #[test]
    fn moves_of_another_shape_are_not_edited() {
        for moves in [
            json!(null),
            json!([]),
            json!({"vault": 40}),
            json!({"vault": null}),
        ] {
            assert!(!doc(json!({ "moves": moves })).edits_strain());
        }
        assert!(doc(json!({"moves": {}})).edits_strain());
    }
}
