//! The aim profiles for pylon guns, as the window's FCS profiles page has them: the standard
//! profile and the file's own, each picked in turn there and named in the key here.

use ndiv_mod_manager::equipment::{
    AIMING, CHOOSING, CLASSES, ClassValue, Document, FcsSpec, IdProblem, ItemRef, STANDARD_PROFILE,
};
use ndiv_mod_manager::limits::Limits;

use super::{Ctx, Field, MANY, Rule, Val, number};
use crate::Failure;

pub fn fields(ctx: &Ctx, _: &ItemRef, doc: &Document, asked: Option<&str>) -> Vec<Field> {
    let limits = ctx.limits.as_ref();
    let mut fields = Vec::new();
    let own = doc.profile_ids();
    // A large file keeps only what it sets and what is asked for.
    let all = own.len() <= MANY;
    let keep = |field: &Field| all || field.in_file.is_some() || asked == Some(field.key.as_str());
    for id in std::iter::once(STANDARD_PROFILE).chain(own.iter().map(String::as_str)) {
        if id != STANDARD_PROFILE {
            fields.push(profile(id));
        }
        for spec in AIMING.iter().chain(&CHOOSING) {
            let rule = number(Limits::fcs_range(limits, spec.key, spec.range));
            let key = format!("profiles.{id}.{}", spec.key);
            let field = value(doc, key, rule, id, &[spec.key], spec.decimals);
            if keep(&field) {
                fields.push(field);
            }
        }
        for class_value in ClassValue::ALL {
            for class in &CLASSES {
                let range = class_value.kit_range();
                let rule = number(Limits::fcs_range(limits, class_value.key(), range));
                let path = [class_value.key(), class.class];
                let key = format!("profiles.{id}.{}.{}", path[0], path[1]);
                let field = value(doc, key, rule, id, &path, 0);
                if keep(&field) {
                    fields.push(field);
                }
            }
        }
    }
    // A profile to add is a field only once it is named.
    let new = asked.and_then(|key| key.strip_prefix("profiles."));
    let named = |id: &&str| own.iter().any(|o| o == id) || names_a_value(id);
    if let Some(id) = new.filter(|id| !named(id)) {
        fields.push(profile(id));
    }
    fields
}

/// Whether the key goes on past a profile's id to one of its numbers.
fn names_a_value(key: &str) -> bool {
    let specs = AIMING.iter().chain(&CHOOSING);
    let ends = |spec: &FcsSpec| key.ends_with(&format!(".{}", spec.key));
    let mut classes = ClassValue::ALL.iter().flat_map(|value| {
        CLASSES
            .iter()
            .map(move |class| format!(".{}.{}", value.key(), class.class))
    });
    specs.into_iter().any(ends) || classes.any(|end| key.ends_with(&end))
}

/// Whether the file has the profile: true adds it and false removes it.
fn profile(id: &str) -> Field {
    let owned = id.to_owned();
    let key = format!("profiles.{id}");
    Field::new(key, Rule::Flag, move |_, draft, value| {
        let there = draft.doc.profile_ids().contains(&owned);
        match value {
            Some(Val::Flag(true)) if there => {}
            Some(Val::Flag(true)) => draft.doc.add_profile(&owned).map_err(|problem| {
                Failure::new(match problem {
                    IdProblem::Empty => "a profile needs a name",
                    IdProblem::TooLong => "the profile's name is too long",
                    IdProblem::Note => "the game reads this name as a note",
                    IdProblem::Taken => "that name is taken",
                })
            })?,
            _ => draft.doc.remove_profile(&owned),
        }
        Ok(())
    })
}

/// One number of the profile `id`.
fn value(
    doc: &Document,
    key: String,
    rule: Rule,
    id: &str,
    path: &[&'static str],
    decimals: u8,
) -> Field {
    let full: Vec<&str> = ["profiles", id]
        .into_iter()
        .chain(path.iter().copied())
        .collect();
    let (id, path) = (id.to_owned(), path.to_vec());
    let field = Field::new(key, rule, move |_, draft, value| {
        match value {
            Some(Val::Number(value)) => {
                draft.doc.set_profile_value(&id, &path, value, decimals);
            }
            _ => draft.doc.reset_profile_value(&id, &path),
        }
        Ok(())
    });
    field.at(doc, &full)
}
