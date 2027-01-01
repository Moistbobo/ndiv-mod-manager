use std::io::Read;
use std::path::{Path, PathBuf};

use clap::Subcommand;
use ndiv_mod_manager::equipment::number;
use ndiv_mod_manager::pilot_style::{
    self, DECIMALS, Edits, HEIGHT_MAX, HEIGHT_MIN, NAME_CHARS, NUMBER_MAX, RANGES, SKILL, SPAN_MIN,
    SWORD, Start, span_value,
};
use ndiv_mod_manager::pilots::{MAX_RECORD_BYTES, Pilot, PilotState, Pilots};
use ndiv_mod_manager::session::{Outcome, Session};
use serde_json::{Map, Value, json};

use crate::{Failure, Output, items, prepare};

#[derive(Subcommand)]
pub enum Command {
    /// Every custom pilot
    List,
    /// Copy a .glb model into the pilots folder
    Add { model: PathBuf },
    /// Put pilots into the game
    On {
        #[arg(required = true)]
        names: Vec<String>,
    },
    /// Take pilots out of the game
    Off {
        #[arg(required = true)]
        names: Vec<String>,
    },
    /// Delete pilots' files for good
    Delete {
        #[arg(required = true)]
        names: Vec<String>,
        #[arg(long)]
        yes: bool,
    },
    /// Show a pilot's background text, or replace it
    Background {
        name: String,
        #[arg(long, conflicts_with = "file")]
        set: Option<String>,
        /// Read the new text from a UTF-8 .txt or .md file
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Show how a pilot flies and fights, or change it as KEY=VALUE. An empty VALUE leaves it to
    /// the pilot's class.
    ///
    /// Keys: name (in the game), height (0.6 to 1.4), style.range (close, mid, long), style.blade
    /// (0 to 1), and the skill.NAME and melee.NAME values that the command lists without changes:
    /// a chance from 0 to 1, a number from 0 to 20, or for a span such as melee.tempo, min,max.
    Style { name: String, changes: Vec<String> },
}

pub fn library(session: &Session) -> Result<Pilots, Failure> {
    Ok(session
        .pilots()
        .ok_or(ndiv_mod_manager::Error::GameNotFound)?)
}

/// The pilots of these names, whatever their case, or an error naming the ones there are none of.
pub fn find(session: &Session, names: &[String]) -> Result<Vec<Pilot>, Failure> {
    let listed = library(session)?.list()?;
    names
        .iter()
        .map(|name| {
            listed
                .iter()
                .find(|p| p.name.to_lowercase() == name.to_lowercase())
                .cloned()
                .ok_or_else(|| {
                    let known: Vec<&str> = listed.iter().map(|p| p.name.as_str()).collect();
                    Failure::with(format!("no such pilot: {name}"), "pilots", json!(known))
                })
        })
        .collect()
}

fn state(state: PilotState) -> &'static str {
    match state {
        PilotState::Off => "off",
        PilotState::Linked => "on",
        PilotState::InGame => "added_by_game",
    }
}

fn list(session: &Session) -> Output {
    let listed: Vec<Value> = library(session)?
        .list()?
        .iter()
        .map(|p| {
            json!({
                "name": p.name,
                "state": state(p.state),
                "path": p.path,
                "model": p.model(),
                "folder": session
                    .pilot_folders
                    .as_ref()
                    .and_then(|f| f.of(&p.name.to_lowercase())),
            })
        })
        .collect();
    Ok(json!({ "pilots": listed }))
}

pub fn result(key: &str, outcome: Outcome) -> Value {
    let errors: Vec<String> = outcome.errors.iter().map(ToString::to_string).collect();
    json!({ key: outcome.done, "errors": errors })
}

/// The text of a file meant as text. Anything else is refused, so that a settings or key file
/// cannot be read out through a pilot's background.
fn text_file(path: &Path) -> Result<String, Failure> {
    let is_text = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("txt") || e.eq_ignore_ascii_case("md"));
    if !is_text {
        return Err(Failure::new("--file takes a .txt or .md file"));
    }
    let fail = |e: std::io::Error| Failure::new(format!("{}: {e}", path.display()));
    let mut text = String::new();
    std::fs::File::open(path)
        .map_err(fail)?
        .take(MAX_RECORD_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(fail)?;
    if text.len() as u64 > MAX_RECORD_BYTES {
        return Err(Failure::new(format!(
            "{} is too large for a background",
            path.display()
        )));
    }
    Ok(text)
}

fn set(session: &mut Session, names: &[String], on: bool, warnings: &mut Vec<String>) -> Output {
    let locked = prepare(session, warnings)?;
    let names: Vec<String> = find(&locked, names)?.into_iter().map(|p| p.name).collect();
    Ok(result("changed", locked.set_pilots(&names, on)?))
}

fn background(record: &Map<String, Value>) -> String {
    let text = record.get("background").and_then(Value::as_str);
    text.unwrap_or_default().to_owned()
}

/// Every key of a pilot's style, in the order the window shows them.
fn style_keys() -> impl Iterator<Item = &'static str> {
    let specs = SKILL.iter().chain(&SWORD).map(|spec| spec.key);
    ["name", "height", "style.range", "style.blade"]
        .into_iter()
        .chain(specs)
}

fn bounded(key: &str, text: &str, min: f64, max: f64) -> Result<f64, Failure> {
    let value = items::number(text)?;
    items::within(key, value, min, max, false)
        .map_err(|_| Failure::new(format!("{key} must be {min} to {max}, not {value}")))?;
    Ok(value)
}

/// The value the record is to hold for `key`.
fn style_value(key: &str, text: &str) -> Result<Value, Failure> {
    let chance = |text| bounded(key, text, 0.0, 1.0).map(|x| number(x, DECIMALS));
    Ok(match key {
        "name" if text.chars().count() > NAME_CHARS => {
            return Err(Failure::new(format!(
                "name is at most {NAME_CHARS} characters"
            )));
        }
        "name" => text.into(),
        "height" => number(bounded(key, text, HEIGHT_MIN, HEIGHT_MAX)?, DECIMALS),
        "style.range" => {
            let ranges = RANGES.map(|(range, _)| range);
            if !ranges.contains(&text) {
                return Err(Failure::new(format!("style.range is one of {ranges:?}")));
            }
            text.into()
        }
        "style.blade" => chance(text)?,
        _ => {
            let mut specs = SKILL.iter().chain(&SWORD);
            let spec = specs.find(|spec| spec.key == key);
            match spec.map(|spec| spec.start) {
                Some(Start::Chance(_)) => chance(text)?,
                Some(Start::Number(_)) => number(bounded(key, text, 0.0, NUMBER_MAX)?, DECIMALS),
                Some(Start::Span(..)) => {
                    let Some((min, max)) = text.split_once(',') else {
                        return Err(Failure::new(format!("{key} is min,max")));
                    };
                    let side = |text| bounded(key, text, SPAN_MIN, NUMBER_MAX);
                    span_value(side(min)?, side(max)?)
                }
                None => return Err(Failure::new(format!("a pilot has no setting {key:?}"))),
            }
        }
    })
}

fn style(
    session: &mut Session,
    name: &str,
    changes: &[String],
    warnings: &mut Vec<String>,
) -> Output {
    let mut edits = Edits::default();
    for change in changes {
        let (key, text) = change
            .split_once('=')
            .ok_or_else(|| Failure::new(format!("{change:?} is not KEY=VALUE")))?;
        let key = style_keys()
            .find(|known| *known == key)
            .ok_or_else(|| Failure::new(format!("a pilot has no setting {key:?}")))?;
        let text = text.trim();
        let value = (!text.is_empty()).then(|| style_value(key, text));
        edits.insert(key, value.transpose()?);
    }
    let name = [name.to_owned()];
    if edits.is_empty() {
        let pilot = find(session, &name)?.remove(0);
        return Ok(shown(&pilot.name, &pilot.record()?));
    }
    let locked = prepare(session, warnings)?;
    let pilot = find(&locked, &name)?.remove(0);
    let mut record = pilot.record()?;
    pilot_style::prune(&mut edits, &record);
    if !edits.is_empty() {
        locked.set_pilot(&pilot.name, &record, &edits)?;
        pilot_style::apply(&mut record, &edits);
    }
    Ok(shown(&pilot.name, &record))
}

fn shown(pilot: &str, record: &Map<String, Value>) -> Value {
    let unchanged = Edits::default();
    let style: Map<String, Value> = style_keys()
        .map(|key| {
            let value = pilot_style::value(record, &unchanged, key);
            (key.to_owned(), value.cloned().unwrap_or_default())
        })
        .collect();
    json!({ "pilot": pilot, "style": style })
}

pub fn run(session: &mut Session, command: Command, warnings: &mut Vec<String>) -> Output {
    match command {
        Command::List => list(session),
        Command::Add { model } => {
            let locked = prepare(session, warnings)?;
            let name = library(&locked)?.add(&model)?;
            Ok(json!({ "added": name }))
        }
        Command::On { names } => set(session, &names, true, warnings),
        Command::Off { names } => set(session, &names, false, warnings),
        Command::Delete { names, yes } => {
            let mut locked = prepare(session, warnings)?;
            let found = find(&locked, &names)?;
            let names: Vec<String> = found.into_iter().map(|p| p.name).collect();
            if !yes {
                let library = library(&locked)?;
                let mut paths = Vec::new();
                for name in &names {
                    paths.extend(library.files(name)?);
                }
                return Err(Failure::with(
                    "this deletes files for good; pass --yes",
                    "would_delete",
                    json!(paths),
                ));
            }
            Ok(result("deleted", locked.delete_pilots(&names)?))
        }
        Command::Style { name, changes } => style(session, &name, &changes, warnings),
        Command::Background { name, set, file } => {
            let new = match file {
                Some(path) => Some(text_file(&path)?),
                None => set,
            };
            let Some(new) = new else {
                let pilot = find(session, &[name])?.remove(0);
                let background = background(&pilot.record()?);
                return Ok(json!({ "name": pilot.name, "background": background }));
            };
            let locked = prepare(session, warnings)?;
            let pilot = find(&locked, &[name])?.remove(0);
            let mut edits = Edits::default();
            edits.insert("background", Some(new.as_str().into()));
            locked.set_pilot(&pilot.name, &pilot.record()?, &edits)?;
            Ok(json!({ "name": pilot.name, "background": new }))
        }
    }
}
