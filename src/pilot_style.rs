//! How one custom pilot flies and fights: the `skill`, `melee` and `style` keys of its
//! `pilot.json` (MODDING.txt "One pilot's own AI"), and unsaved changes to the record.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::equipment::{insert_path, lookup, number, remove_path};
use crate::text;

/// Which way the modding kit says a value is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Better {
    Lower,
    Higher,
    Neither,
}

/// What a value is, with the one written when the user first sets it: the kit's default flying
/// value, or the VETERAN class's sword value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Start {
    /// 0 to 1, shown as a percentage.
    Chance(f64),
    /// 0 to `NUMBER_MAX`.
    Number(f64),
    /// `[shortest, longest]`, from `SPAN_MIN` to `NUMBER_MAX`.
    Span(f64, f64),
}

pub const NUMBER_MAX: f64 = 20.0;
pub const SPAN_MIN: f64 = 0.1;
pub const HEIGHT_MIN: f64 = 0.6;
pub const HEIGHT_MAX: f64 = 1.4;
pub const NAME_CHARS: usize = 24;
pub const BLADE_START: f64 = 0.3;
/// Decimals kept in the file.
pub const DECIMALS: u8 = 3;

/// A text in the current language.
pub type Words = fn() -> &'static str;

/// Each `style.range` the game reads, with its name.
pub const RANGES: [(&str, Words); 3] = [
    ("close", text::range_close),
    ("mid", text::range_mid),
    ("long", text::range_long),
];

pub struct AiSpec {
    /// Dotted path in the record, such as `skill.react`.
    pub key: &'static str,
    pub label: Words,
    pub help: Words,
    pub better: Better,
    pub start: Start,
}

macro_rules! specs {
    ($($key:literal $label:ident $help:ident $better:ident $start:expr;)*) => {
        [$(AiSpec {
            key: $key,
            label: text::$label,
            help: text::$help,
            better: Better::$better,
            start: $start,
        }),*]
    };
}

use Start::{Chance, Number, Span};

pub const SKILL: [AiSpec; 26] = specs! {
    "skill.react" ai_react ai_react_help Lower Number(1.0);
    "skill.aim_turn" ai_aim_turn ai_aim_turn_help Higher Number(1.0);
    "skill.wobble" ai_wobble ai_wobble_help Lower Number(1.0);
    "skill.spread" ai_spread ai_spread_help Lower Number(0.0);
    "skill.lead_err" ai_lead_err ai_lead_err_help Lower Number(0.0);
    "skill.fire_cone" ai_fire_cone ai_fire_cone_help Lower Number(4.0);
    "skill.poor_pick" ai_poor_pick ai_poor_pick_help Lower Chance(0.0);
    "skill.steer" ai_steer ai_steer_help Higher Number(1.0);
    "skill.damp" ai_damp ai_damp_help Higher Number(1.0);
    "skill.drift" ai_drift ai_drift_help Lower Number(1.0);
    "skill.fight_accel" ai_fight_accel ai_fight_accel_help Higher Number(1.0);
    "skill.order_lag" ai_order_lag ai_order_lag_help Lower Number(0.0);
    "skill.hesitate" ai_hesitate ai_hesitate_help Lower Chance(0.0);
    "skill.freeze" ai_freeze ai_freeze_help Lower Chance(0.0);
    "skill.fidget" ai_fidget ai_fidget_help Neither Number(1.0);
    "skill.dash" ai_dash ai_dash_help Higher Chance(1.0);
    "skill.qd_chain" ai_qd_chain ai_qd_chain_help Higher Number(1.0);
    "skill.qd_combat" ai_qd_combat ai_qd_combat_help Higher Number(0.0);
    "skill.jink" ai_jink ai_jink_help Higher Number(1.0);
    "skill.chaff_at" ai_chaff_at ai_chaff_at_help Lower Number(0.6);
    "skill.flank" ai_flank ai_flank_help Higher Chance(0.0);
    "skill.shake" ai_shake ai_shake_help Lower Number(1.0);
    "skill.guard" ai_guard ai_guard_help Higher Number(0.0);
    "skill.hd" ai_hd ai_hd_help Higher Chance(0.7);
    "skill.reverse" ai_reverse ai_reverse_help Higher Chance(0.6);
    "skill.blind" ai_blind ai_blind_help Lower Chance(0.0);
};

pub const SWORD: [AiSpec; 17] = specs! {
    "melee.read" ai_read ai_read_help Lower Number(0.26);
    "melee.read_p" ai_read_p ai_read_p_help Higher Chance(0.72);
    "melee.parry" ai_parry ai_parry_help Higher Chance(0.45);
    "melee.timing" ai_timing ai_timing_help Lower Number(0.09);
    "melee.whiff" ai_whiff ai_whiff_help Lower Chance(0.1);
    "melee.space" ai_space ai_space_help Lower Number(2.2);
    "melee.tell" ai_tell ai_tell_help Lower Number(0.52);
    "melee.vary" ai_vary ai_vary_help Higher Chance(0.7);
    "melee.tempo" ai_tempo ai_tempo_help Lower Span(1.0, 2.1);
    "melee.recover" ai_recover ai_recover_help Lower Number(1.05);
    "melee.panic" ai_panic ai_panic_help Lower Chance(0.015);
    "melee.counter" ai_counter ai_counter_help Higher Chance(0.55);
    "melee.tactics" ai_tactics ai_tactics_help Higher Chance(0.82);
    "melee.pass_err" ai_pass_err ai_pass_err_help Lower Number(3.2);
    "melee.lunge" ai_lunge ai_lunge_help Higher Chance(0.55);
    "melee.feint" ai_feint ai_feint_help Higher Chance(0.0);
    "melee.draw" ai_draw ai_draw_help Lower Number(1.0);
};

/// Unsaved changes to a pilot's record, by dotted path. `None` removes the key.
pub type Edits = BTreeMap<&'static str, Option<Value>>;

/// A span as the file holds it. The longest is never under the shortest.
pub fn span_value(min: f64, max: f64) -> Value {
    Value::from(vec![number(min, DECIMALS), number(max.max(min), DECIMALS)])
}

fn path(key: &str) -> Vec<&str> {
    key.split('.').collect()
}

/// The value the record would hold once `edits` are saved.
pub fn value<'a>(record: &'a Map<String, Value>, edits: &'a Edits, key: &str) -> Option<&'a Value> {
    match edits.get(key) {
        Some(edit) => edit.as_ref(),
        None => lookup(record, &path(key)),
    }
}

/// Changes only the edited keys.
pub fn apply(record: &mut Map<String, Value>, edits: &Edits) {
    for (key, edit) in edits {
        match edit {
            Some(value) => insert_path(record, &path(key), value.clone()),
            None => {
                remove_path(record, &path(key));
            }
        }
    }
}

/// `1` and `1.0` are the same setting.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        _ => a == b,
    }
}

/// Drops the edits that would leave the record as it is.
pub fn prune(edits: &mut Edits, record: &Map<String, Value>) {
    edits.retain(|key, edit| match (edit, lookup(record, &path(key))) {
        (Some(new), Some(old)) => !same(new, old),
        (Some(new), None) => !(*key == "background" && new.as_str() == Some("")),
        (None, old) => old.is_some(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn record(json: Value) -> Map<String, Value> {
        json.as_object().unwrap().clone()
    }

    #[test]
    fn an_edit_that_matches_the_record_is_not_a_change() {
        let record = record(json!({"height": 1, "melee": {"tempo": [1, 2]}}));
        let mut edits = Edits::from([
            ("height", Some(json!(1.0))),
            ("melee.tempo", Some(json!([1.0, 2.0]))),
            ("background", Some(json!(""))),
            ("style.range", None),
        ]);
        prune(&mut edits, &record);
        assert!(edits.is_empty(), "{edits:?}");

        let mut edits = Edits::from([("height", None), ("style.range", Some(json!("close")))]);
        prune(&mut edits, &record);
        assert_eq!(edits.len(), 2);
    }

    #[test]
    fn a_span_is_never_longest_before_shortest() {
        assert_eq!(span_value(3.0, 2.0), json!([3.0, 3.0]));
        assert_eq!(span_value(0.6, 1.2004), json!([0.6, 1.2]));
    }

    #[test]
    fn only_the_edited_keys_change() {
        let mut saved = record(json!({
            "picture": "face.png",
            "skill": {"react": 0.5, "mine": "kept"},
            "style": {"range": "close"},
        }));
        apply(
            &mut saved,
            &Edits::from([
                ("skill.react", None),
                ("style.range", None),
                ("melee.parry", Some(json!(0.8))),
            ]),
        );
        assert_eq!(
            Value::Object(saved),
            json!({"picture": "face.png", "skill": {"mine": "kept"}, "melee": {"parry": 0.8}})
        );
    }
}
