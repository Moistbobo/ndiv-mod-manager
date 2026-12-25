use std::io::Read;
use std::path::{Path, PathBuf};

use clap::Subcommand;
use ndiv_mod_manager::pilot_style::Edits;
use ndiv_mod_manager::pilots::{MAX_RECORD_BYTES, Pilot, PilotState, Pilots};
use ndiv_mod_manager::session::{Outcome, Session};
use serde_json::{Map, Value, json};

use crate::{Failure, Output, prepare};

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
