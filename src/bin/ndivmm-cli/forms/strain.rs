//! The servo strain, as the window's page for a patch of the file has it: the bar's numbers, and
//! each move's cost and the joints it wears.

use ndiv_mod_manager::equipment::{Document, ItemRef, KitNumber, STRAIN_JOINTS, strain_number};
use serde_json::Value;

use super::{Ctx, Field, Rule, Val, number, words};

pub fn fields(ctx: &Ctx, _: &ItemRef, doc: &Document, _: Option<&str>) -> Vec<Field> {
    let mut fields = Vec::new();
    for (spec, said) in ctx.strain.bar_rows() {
        let path = vec![spec.key.to_owned()];
        fields.push(field(
            doc,
            path,
            range(said),
            said.default.map(strain_number),
            None,
        ));
    }
    for kit_move in &ctx.strain.moves {
        let path = |key: &str| vec!["moves".to_owned(), kit_move.id.clone(), key.to_owned()];
        let game = kit_move.strain.map(strain_number);
        // The window's box holds a whole number.
        let cost = field(doc, path("strain"), range(ctx.strain.cost), game, Some(0));
        fields.push(cost);
        let game = kit_move.joints.as_deref().map(Value::from);
        let joints = words(STRAIN_JOINTS);
        fields.push(field(doc, path("joints"), joints, game, None));
    }
    fields
}

fn range(said: KitNumber) -> Rule {
    let (min, max) = said.range.unwrap_or((0.0, f64::MAX));
    number(min..=max)
}

/// `game` is the game's own value, which is left out of the patch.
fn field(
    doc: &Document,
    path: Vec<String>,
    rule: Rule,
    game: Option<Value>,
    decimals: Option<i32>,
) -> Field {
    let key = path.join(".");
    let set = {
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        doc.strain_value(&path).cloned()
    };
    let standard = game.clone();
    let mut field = Field::new(key, rule, move |_, draft, value| {
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        let value = match value {
            Some(Val::Number(value)) => {
                let scale = decimals.map(|places| 10f64.powi(places));
                let value = scale.map_or(value, |scale| (value * scale).round() / scale);
                strain_number(value)
            }
            Some(Val::Word(word)) => word.into(),
            _ => {
                draft.doc.reset(&path);
                return Ok(());
            }
        };
        draft.doc.set_strain(&path, value, standard.as_ref());
        Ok(())
    });
    field.in_file = set;
    field.game = game;
    field
}
