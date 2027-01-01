//! A machine: armour, movement, drag, rack mounts, extra arms and the aim of its pylons, as the
//! window's machine page has them.

use ndiv_mod_manager::equipment::{
    AUX_PYLONS, ArmKey, Document, ItemRef, MachineFcs, PAULDRON_MOUNTS, PYLON_FCS, Part,
    STANDARD_PROFILE, Side, machine_specs,
};
use ndiv_mod_manager::limits::Limits;
use serde_json::{Value, json};

use super::{Ctx, Draft, Field, Rule, Val, number, numbers, words};
use crate::Failure;

pub fn fields(ctx: &Ctx, _: &ItemRef, doc: &Document, _: Option<&str>) -> Vec<Field> {
    let limits = ctx.limits.as_ref();
    let mut fields: Vec<Field> = machine_specs()
        .map(|spec| {
            let range = Limits::machine_range(limits, spec.key);
            let rule = number(range.unwrap_or(0.0..=f64::MAX));
            let field = Field::new(spec.key, rule, move |ctx, draft, value| {
                match value {
                    Some(Val::Number(value)) => {
                        let specs = std::slice::from_ref(spec);
                        draft.doc.set_machine(specs, value, ctx.limits.as_ref());
                    }
                    _ => draft.doc.reset_machine(std::slice::from_ref(spec)),
                }
                Ok(())
            });
            let mut field = field.at(doc, &spec.path());
            if field.game.is_none() {
                field.game = doc.inherited_machine(spec).map(Value::from);
            }
            field
        })
        .collect();
    mounts(ctx, doc, &mut fields);
    arms(ctx, doc, &mut fields);
    fields
}

/// A key that only an empty value changes, which takes it all out.
fn whole(doc: &Document, key: &'static str) -> Field {
    Field::new(key, Rule::Any, move |_, draft, value| match value {
        None => {
            draft.doc.reset(&[key]);
            Ok(())
        }
        Some(_) => Err(Failure::new(format!(
            "set the parts of {key} one at a time, or {key}= to take it out"
        ))),
    })
    .at(doc, &[key])
}

/// A field of one side's entry in the list at `list`, which the patch or file must hold.
fn entry(mut field: Field, doc: &Document, list: &str, side: Side, key: &str) -> Field {
    if doc.is_set(&[list]) {
        field.in_file = doc.side_value(list, side, key).cloned();
    }
    field
}

fn side_key(list: &str, side: Side) -> String {
    format!("{list}.{}", side.word())
}

fn needs(present: bool, list: &str, side: Side) -> Result<(), Failure> {
    let key = side_key(list, side);
    if present {
        return Ok(());
    }
    Err(Failure::new(format!("set {key}=true first")))
}

/// A patch holds a whole list, so an empty value for one side's key would take out what the game's
/// file has there instead of the patch's change.
fn keeps_the_games(doc: &Document, value: &Option<Val>, list: &str) -> Result<(), Failure> {
    if value.is_some() || !doc.is_patch() {
        return Ok(());
    }
    Err(Failure::new(format!(
        "an empty value cannot take one side's change out of a patch; {list}= takes out every \
         change to {list}"
    )))
}

fn triple(values: &[f64]) -> [f64; 3] {
    [values[0], values[1], values[2]]
}

fn mounts(ctx: &Ctx, doc: &Document, fields: &mut Vec<Field>) {
    let limits = ctx.limits.as_ref();
    fields.push(whole(doc, PAULDRON_MOUNTS));
    for side in Side::ALL {
        let key = side_key(PAULDRON_MOUNTS, side);
        let mut on = Field::new(&key, Rule::Flag, move |_, draft, value| {
            keeps_the_games(&draft.doc, &value, PAULDRON_MOUNTS)?;
            let on = matches!(value, Some(Val::Flag(true)));
            draft.doc.set_rack_mount_on(side, on);
            Ok(())
        });
        on.in_file =
            (doc.is_set(&[PAULDRON_MOUNTS]) && doc.rack_mount(side).is_some()).then(|| json!(true));
        fields.push(on);
        for (part, range) in [
            ("offset", Limits::mount_offset_range(limits)),
            ("rot", Limits::mount_rot_range(limits)),
        ] {
            let rule = numbers(3, range);
            let field = Field::new(format!("{key}.{part}"), rule, move |_, draft, value| {
                let Some(Val::Numbers(values)) = value else {
                    return Err(Failure::new("a mount's offset and rot are x,y,z"));
                };
                needs(draft.doc.rack_mount(side).is_some(), PAULDRON_MOUNTS, side)?;
                match part {
                    "offset" => draft.doc.set_rack_offset(side, triple(&values)),
                    _ => draft.doc.set_rack_rot(side, triple(&values)),
                }
                Ok(())
            });
            fields.push(entry(field, doc, PAULDRON_MOUNTS, side, part));
        }
    }
}

fn arms(ctx: &Ctx, doc: &Document, fields: &mut Vec<Field>) {
    let limits = ctx.limits.as_ref();
    let profiles = || {
        let own = ctx.profiles.iter().map(String::as_str);
        std::iter::once(STANDARD_PROFILE).chain(own)
    };
    fields.push(whole(doc, AUX_PYLONS));
    for side in Side::ALL {
        let key = side_key(AUX_PYLONS, side);
        let mut on = Field::new(&key, Rule::Flag, move |_, draft, value| {
            keeps_the_games(&draft.doc, &value, AUX_PYLONS)?;
            let on = matches!(value, Some(Val::Flag(true)));
            draft.doc.set_arm_on(side, on);
            Ok(())
        });
        on.in_file = (doc.is_set(&[AUX_PYLONS]) && doc.arm(side).is_some()).then(|| json!(true));
        fields.push(on);

        let rule = words(Part::ALL.map(Part::word));
        let part = Field::new(format!("{key}.part"), rule, move |_, draft, value| {
            needs(draft.doc.arm(side).is_some(), AUX_PYLONS, side)?;
            let part = Part::ALL
                .into_iter()
                .find(|part| matches!(&value, Some(Val::Word(word)) if word == part.word()));
            let part = part.ok_or_else(|| Failure::new("part is torso or hips"))?;
            draft.doc.set_arm_part(side, part);
            Ok(())
        });
        fields.push(entry(part, doc, AUX_PYLONS, side, "part"));

        for arm_key in ArmKey::ALL {
            let range = Limits::arm_range(limits, arm_key);
            let rule = match arm_key {
                ArmKey::Offset | ArmKey::Rot => numbers(3, range),
                ArmKey::Yaw | ArmKey::Pitch => numbers(2, range),
                ArmKey::Reach | ArmKey::Stow => number(range),
            };
            let name = format!("{key}.{}", arm_key.key());
            let field = Field::new(name, rule, move |_, draft, value| {
                needs(draft.doc.arm(side).is_some(), AUX_PYLONS, side)?;
                keeps_the_games(&draft.doc, &value, AUX_PYLONS)?;
                set_arm(draft, side, arm_key, value);
                Ok(())
            });
            fields.push(entry(field, doc, AUX_PYLONS, side, arm_key.key()));
        }

        let rule = words(profiles());
        let fcs = Field::new(format!("{key}.fcs"), rule, move |_, draft, value| {
            needs(draft.doc.arm(side).is_some(), AUX_PYLONS, side)?;
            let Some(Val::Word(id)) = value else {
                return Err(Failure::new("fcs is an aim profile"));
            };
            draft.doc.set_arm_fcs(side, &id);
            Ok(())
        });
        fields.push(entry(fcs, doc, AUX_PYLONS, side, "fcs"));
    }

    let rule = Rule::Pair(profiles().map(str::to_owned).collect());
    let fcs = Field::new(PYLON_FCS, rule, |_, draft, value| {
        let Some(Val::Words(ids)) = value else {
            draft.doc.reset(&[PYLON_FCS]);
            return Ok(());
        };
        draft.doc.set_machine_fcs(match ids.as_slice() {
            [both] => MachineFcs::Both(both.clone()),
            _ => MachineFcs::Split([ids[0].clone(), ids[1].clone()]),
        });
        Ok(())
    });
    fields.push(fcs.at(doc, &[PYLON_FCS]));
}

/// An empty value takes the arm's key out, so that the game's default applies.
fn set_arm(draft: &mut Draft, side: Side, key: ArmKey, value: Option<Val>) {
    let doc = &mut draft.doc;
    match (key, value) {
        (ArmKey::Offset, Some(Val::Numbers(v))) => doc.set_arm_offset(side, triple(&v)),
        (ArmKey::Rot, Some(Val::Numbers(v))) => doc.set_arm_rot(side, triple(&v)),
        (ArmKey::Yaw, Some(Val::Numbers(v))) => doc.set_arm_yaw(side, [v[0], v[1]]),
        (ArmKey::Pitch, Some(Val::Numbers(v))) => doc.set_arm_pitch(side, [v[0], v[1]]),
        (ArmKey::Reach, Some(Val::Number(v))) => doc.set_arm_reach(side, v),
        (ArmKey::Stow, Some(Val::Number(v))) => doc.set_arm_stow(side, v),
        _ => doc.reset_arm(side, key),
    }
}
