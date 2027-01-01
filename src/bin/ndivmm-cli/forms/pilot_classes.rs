//! The pilot classes, as the window's page for a patch of the file has them: each class's flying,
//! shooting and sword values, with the ranges of its boxes.

use ndiv_mod_manager::equipment::{
    Document, ItemRef, PILOT_CLASSES, PILOT_RANKS_FILE, known_value, number as written,
};
use ndiv_mod_manager::pilot_style::{
    DECIMALS, NUMBER_MAX, SKILL, SPAN_MIN, SWORD, Start, span_value,
};

use super::{Ctx, Field, Val, number, numbers};

pub fn fields(ctx: &Ctx, _: &ItemRef, doc: &Document, _: Option<&str>) -> Vec<Field> {
    let kit = ctx.game_files.get(PILOT_RANKS_FILE).map(AsRef::as_ref);
    let mut fields = Vec::new();
    for class in PILOT_CLASSES {
        for spec in SKILL.iter().chain(&SWORD) {
            let rule = match spec.start {
                Start::Chance(_) => number(0.0..=1.0),
                Start::Number(_) => number(0.0..=NUMBER_MAX),
                Start::Span(..) => numbers(2, SPAN_MIN..=NUMBER_MAX),
            };
            let key = format!("{class}.{}", spec.key);
            let mut field = Field::new(key, rule, move |_, draft, value| {
                let value = match value {
                    Some(Val::Number(value)) => Some(written(value, DECIMALS)),
                    Some(Val::Numbers(span)) => Some(span_value(span[0], span[1])),
                    _ => None,
                };
                draft.doc.set_class_value(class, spec.key, value);
                Ok(())
            });
            field.in_file = doc.class_value(class, spec.key).cloned();
            field.game = known_value(kit, class, spec.key);
            fields.push(field);
        }
    }
    fields
}
