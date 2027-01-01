//! The BETA classes' numbers, as the window's page for a patch of the file has them. Each is in
//! the file's unit, so a share is 0.5 where the window shows 50 %.

use ndiv_mod_manager::equipment::{
    BETA_KINDS, BETA_PARTS, BETA_ROUNDS, BETA_SPECS, Document, ItemRef,
};
use serde_json::Value;

use super::{Ctx, Field, Val, number};

pub fn fields(ctx: &Ctx, _: &ItemRef, doc: &Document, _: Option<&str>) -> Vec<Field> {
    let parts = BETA_PARTS.iter().flat_map(|(part, _)| {
        BETA_ROUNDS
            .iter()
            .map(move |(round, _)| vec!["armour", *part, *round])
    });
    let tails: Vec<Vec<&'static str>> = BETA_SPECS
        .iter()
        .map(|spec| spec.path.to_vec())
        .chain(parts)
        .collect();
    let mut fields = Vec::new();
    for (kind, _) in BETA_KINDS {
        for tail in &tails {
            let path: Vec<&'static str> = ["kinds", kind]
                .into_iter()
                .chain(tail.iter().copied())
                .collect();
            if !doc.beta_has(&path) {
                continue;
            }
            let key = path.join(".");
            let range = ctx.beta_ranges.get(&key).cloned();
            let rule = number(range.unwrap_or(0.0..=f64::MAX));
            let written = path.clone();
            let field = Field::new(key, rule, move |_, draft, value| {
                match value {
                    Some(Val::Number(value)) => draft.doc.set_beta(&written, value),
                    _ => draft.doc.reset(&written),
                }
                Ok(())
            });
            let mut field = field.at(doc, &path);
            // A patch that replaces a whole class has none of the game's number left to read.
            field.in_file = field.in_file.filter(|v: &Value| !v.is_null());
            fields.push(field);
        }
    }
    fields
}
