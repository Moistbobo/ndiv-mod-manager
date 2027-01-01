//! A custom TSF: a machine's page, with where its exhausts sit, its cockpit and the research that
//! unlocks it.

use ndiv_mod_manager::equipment::{COCKPIT_OFFSET_RANGE, Document, ItemRef, NOZZLE, Side};
use ndiv_mod_manager::limits::Limits;

use super::{Ctx, Field, Val, machine, number, numbers, words};
use crate::Failure;

/// The word a file names each exhaust's unit by.
const UNITS: [(&str, Side); 2] = [("r", Side::Right), ("l", Side::Left)];

pub fn fields(ctx: &Ctx, item: &ItemRef, doc: &Document, asked: Option<&str>) -> Vec<Field> {
    let limits = ctx.limits.as_ref();
    let mut fields = machine::fields(ctx, item, doc, asked);

    let mirror = words(["right", "left", "false"]);
    fields.push(Field::new("nozzle.mirror", mirror, |_, draft, value| {
        let (side, mirrored) = match &value {
            Some(Val::Word(word)) if word == "right" => (Side::Right, true),
            Some(Val::Word(word)) if word == "left" => (Side::Left, true),
            Some(Val::Word(word)) if word == "false" => (Side::Right, false),
            _ => return Err(Failure::new("nozzle.mirror is right, left or false")),
        };
        draft.doc.set_nozzle_mirrored(side, mirrored);
        Ok(())
    }));
    for (unit, side) in UNITS {
        for spec in NOZZLE {
            let rule = number(Limits::nozzle_range(limits, spec));
            let key = format!("nozzle.{unit}.{}", spec.key);
            let field = Field::new(key, rule, move |_, draft, value| {
                match value {
                    Some(Val::Number(value)) => draft.doc.set_nozzle(side, spec, value),
                    _ => draft.doc.reset_nozzle(side, spec),
                }
                Ok(())
            });
            fields.push(field.at(doc, &["nozzle", unit, spec.key]));
        }
    }

    let hidden = Field::new("cockpit", words(["hide"]), |_, draft, value| {
        match value {
            Some(_) => draft.doc.set_cockpit_hidden(true),
            None => draft.doc.reset(&["cockpit"]),
        }
        Ok(())
    });
    fields.push(hidden.at(doc, &["cockpit"]));

    let range = limits.map_or(COCKPIT_OFFSET_RANGE, |l| l.cockpit_offset.clone());
    let offset = Field::new("cockpit_offset", numbers(3, range), |_, draft, value| {
        match value {
            Some(Val::Numbers(v)) => draft.doc.set_cockpit_offset([v[0], v[1], v[2]]),
            _ => draft.doc.reset(&["cockpit_offset"]),
        }
        Ok(())
    });
    fields.push(offset.at(doc, &["cockpit_offset"]));

    let voices = Limits::cockpit_voices(limits);
    let voice = words(voices.iter().map(String::as_str));
    let voice = Field::new("cockpit_voice", voice, |_, draft, value| {
        match value {
            Some(Val::Word(voice)) => draft.doc.set_cockpit_voice(&voice),
            _ => draft.doc.reset(&["cockpit_voice"]),
        }
        Ok(())
    });
    fields.push(voice.at(doc, &["cockpit_voice"]));

    let research = words(ctx.research.iter().map(String::as_str));
    let research = Field::new("requires_tech", research, |_, draft, value| {
        match value {
            Some(Val::Word(id)) => draft.doc.set_text("requires_tech", &id),
            _ => draft.doc.reset(&["requires_tech"]),
        }
        Ok(())
    });
    fields.push(research.at(doc, &["requires_tech"]));
    fields
}
