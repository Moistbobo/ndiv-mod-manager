//! A pauldron rack: its card, what it fires, how it locks on and its place in the hangar, as the
//! window's rack page has them.

use ndiv_mod_manager::equipment::{Document, ItemRef, Kind, ModelSlot};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::{
    Control, FIELDS, HANGAR_FIELDS, HANGAR_TABS, LOCK_FIELDS, MODEL_SCALE, ProjectileKind,
    RACK_FIELDS,
};

use super::{Ctx, Draft, Field, Rule, Val, number, numbers, words};
use crate::Failure;
use crate::settings::{Settings, field_range};

pub fn fields(ctx: &Ctx, _: &ItemRef, doc: &Document, _: Option<&str>) -> Vec<Field> {
    let limits = ctx.limits.as_ref();
    let name_chars = limits.map_or(usize::MAX, |l| l.name_chars);
    let mut fields = vec![
        text("name", Rule::Text(name_chars)).at(doc, &["name"]),
        text("about", Rule::Any).at(doc, &["about"]),
    ];
    for spec in RACK_FIELDS {
        let stated = limits.and_then(|l| l.projectile(spec.key));
        let range = stated.and_then(|l| l.range.clone());
        let rule = number(range.unwrap_or(0.0..=f64::MAX));
        let field = Field::new(spec.key, rule, move |ctx, draft, value| {
            let path = spec.path();
            let Some(Val::Number(value)) = value else {
                draft.doc.reset(&path);
                return Ok(());
            };
            let limits = ctx.limits.as_ref();
            draft.doc.set_field_number(spec, value, limits);
            let default = limits.and_then(|l| l.projectile(spec.key)?.default.as_ref()?.as_f64());
            if let Some(default) = default {
                draft.doc.drop_default(&path, |_| default);
            }
            Ok(())
        });
        fields.push(field.at(doc, &spec.path()));
    }
    let rule = numbers(3, Limits::muzzle_range(limits));
    let muzzle = Field::new("muzzle", rule, |_, draft, value| {
        match value {
            Some(Val::Numbers(at)) => draft.doc.set_muzzle(Some([at[0], at[1], at[2]])),
            _ => draft.doc.reset(&["muzzle"]),
        }
        Ok(())
    });
    fields.push(muzzle.at(doc, &["muzzle"]));

    // `items set` of a gun writes these, so they are only shown and checked here.
    let kind = doc.projectile_kind();
    let fired = FIELDS.iter().chain(MODEL_SCALE).chain(LOCK_FIELDS);
    let fired = fired.filter(|spec| kind.is_some_and(|kind| spec.kinds.contains(&kind)));
    for spec in fired.chain(HANGAR_FIELDS) {
        let rule = if spec.control == Control::Checkbox {
            Rule::Flag
        } else {
            let (min, max) = field_range(doc, spec, limits);
            Rule::Number { min, max }
        };
        fields.push(Field::shown(spec.path().join("."), rule).at(doc, &spec.path()));
    }
    let kinds = doc.launcher().kinds().iter().map(|k| k.key());
    fields.push(Field::shown("projectile.kind", words(kinds)).at(doc, &["projectile", "kind"]));
    for slot in ModelSlot::ALL {
        fields.push(Field::shown(slot.path().join("."), Rule::Any).at(doc, slot.path()));
    }
    if kind == Some(ProjectileKind::Missile) {
        fields.push(Field::shown("lock.priority", Rule::Any).at(doc, &["lock", "priority"]));
    }
    fields.push(Field::shown("picker", words(HANGAR_TABS)).at(doc, &["picker"]));
    let research = words(ctx.research.iter().map(String::as_str));
    fields.push(Field::shown("requires_tech", research).at(doc, &["requires_tech"]));
    fields
}

fn text(key: &'static str, rule: Rule) -> Field {
    Field::new(key, rule, move |_, draft, value| {
        match value {
            Some(Val::Word(text)) => draft.doc.set_text(key, &text),
            _ => draft.doc.set_text(key, ""),
        }
        Ok(())
    })
}

/// The keys a rack shares with a gun, written the same way.
pub fn shared_setting(
    ctx: &Ctx,
    draft: &mut Draft,
    key: &str,
    value: &str,
) -> Result<bool, Failure> {
    let mut settings = Settings {
        m: ctx.m,
        kind: Kind::Rack,
        limits: ctx.limits.as_ref(),
        game_dir: ctx.game_dir.as_deref(),
        research: ctx.research.clone(),
        nose: ctx.nose,
        force: ctx.force,
        files: std::mem::take(&mut draft.files),
    };
    let done = settings.change(&mut draft.doc, key, value);
    draft.files = settings.files;
    done
}
