//! Mods with code. No command here adds one, accepts one or turns one on: only the player does, in
//! the window.

use clap::{Subcommand, ValueEnum};
use ndiv_mod_manager::script_mod::{ScriptMod, Version};
use ndiv_mod_manager::session::Session;
use ndiv_mod_manager::text;
use serde_json::json;

use crate::{Failure, MAX_NAME_CHARS, Output, cut, prepare};

#[derive(Subcommand)]
pub enum Command {
    /// Turn one off in the active profile. The mods that came with it stay ticked. `sync` or
    /// `launch` takes it out of the game
    Off { id: String },
    /// Move one that is on by one place. In a clash the last wins. `sync` or `launch` applies it
    Move { id: String, direction: Direction },
    /// Put one installed version in use. Only the window accepts a version or its changes.
    /// `sync` or `launch` applies it
    Use { id: String, version: String },
    /// Delete one, every version of it, with the files that it and the player added
    Delete {
        id: String,
        /// Delete only this version of a mod that has others
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Direction {
    /// Toward the first, which loses a clash
    Up,
    /// Toward the last, which wins a clash
    Down,
}

fn library(session: &Session, warnings: &mut Vec<String>) -> Result<Vec<ScriptMod>, Failure> {
    let found = session.script_mods()?;
    warnings.extend(found.problems);
    Ok(found.mods)
}

fn no_mod(mods: &[ScriptMod], id: &str) -> Failure {
    let known: Vec<&str> = mods.iter().map(|m| m.id.as_str()).collect();
    Failure::with(format!("no such mod: {id}"), "script_mods", json!(known))
}

fn find<'a>(mods: &'a [ScriptMod], id: &str) -> Result<&'a ScriptMod, Failure> {
    mods.iter()
        .find(|m| m.id == id)
        .ok_or_else(|| no_mod(mods, id))
}

fn find_version<'a>(m: &'a ScriptMod, release: &str) -> Result<&'a Version, Failure> {
    m.version(release).ok_or_else(|| {
        let releases = m.versions.iter();
        let known: Vec<String> = releases
            .map(|v| cut(&v.record.release, MAX_NAME_CHARS))
            .collect();
        Failure::with(
            format!("no such version: {release}"),
            "versions",
            json!(known),
        )
    })
}

/// Refuses a version whose code the player has not accepted as it is.
fn accepted(version: &Version) -> Result<(), Failure> {
    if !version.record.unaccepted && !version.changed() {
        return Ok(());
    }
    Err(Failure::new(format!(
        "the player has not accepted version {} as it is; only they can, in the manager's window",
        cut(&version.record.release, MAX_NAME_CHARS)
    )))
}

/// The ids of those that are on, the winner of a clash last.
fn order(session: &Session, mods: &[ScriptMod]) -> Vec<String> {
    let (active, _) = session.active_scripts(mods);
    active.iter().map(|a| a.id.to_owned()).collect()
}

fn off(session: &mut Session, id: &str, warnings: &mut Vec<String>) -> Output {
    let mut locked = prepare(session, warnings)?;
    let mods = library(&locked, warnings)?;
    // One that is on but gone from the library can still be turned off.
    let on = locked.profiles.as_ref();
    if !on.is_some_and(|p| p.scripts().iter().any(|s| s == id)) {
        find(&mods, id)?;
    }
    locked.set_script_mod(id, false)?.saved?;
    Ok(json!({ "mod": id, "on": false }))
}

fn reorder(
    session: &mut Session,
    id: &str,
    direction: Direction,
    warnings: &mut Vec<String>,
) -> Output {
    let mut locked = prepare(session, warnings)?;
    let mods = library(&locked, warnings)?;
    find(&mods, id)?;
    if !order(&locked, &mods).iter().any(|on| on == id) {
        return Err(Failure::new(format!(
            "{id} is not on, so it has no place in the order"
        )));
    }
    locked.move_script_mod(id, matches!(direction, Direction::Up))?;
    Ok(json!({ "order": order(&locked, &mods) }))
}

fn use_version(
    session: &mut Session,
    id: &str,
    release: &str,
    warnings: &mut Vec<String>,
) -> Output {
    let mut locked = prepare(session, warnings)?;
    let mods = library(&locked, warnings)?;
    let version = find_version(find(&mods, id)?, release)?;
    accepted(version)?;
    let release = &version.record.release;
    if !locked.use_script_version(id, release)? {
        return Err(no_mod(&mods, id));
    }
    Ok(json!({ "mod": id, "version": release }))
}

fn delete(
    session: &mut Session,
    id: &str,
    release: Option<&str>,
    yes: bool,
    warnings: &mut Vec<String>,
) -> Output {
    let mut locked = prepare(session, warnings)?;
    if locked.game_running() {
        return Err(Failure::new(text::close_before_delete()));
    }
    let mods = library(&locked, warnings)?;
    let m = find(&mods, id)?;
    let going = match release {
        None => m.versions.iter().collect(),
        Some(release) => {
            let one = find_version(m, release)?;
            if m.versions.len() == 1 {
                return Err(Failure::new(
                    "this is the only version; delete the mod without --version",
                ));
            }
            // Deleting the version in use puts another in its place.
            let chosen = &locked.config.script_versions;
            if m.in_use(chosen) == one {
                let mut left = m.clone();
                left.versions.retain(|v| v != one);
                accepted(left.in_use(chosen))?;
            }
            vec![one]
        }
    };
    let releases: Vec<&str> = going.iter().map(|v| v.record.release.as_str()).collect();
    if !yes {
        // With a version left, the added files move to it.
        let (files, bytes) = match release {
            None => locked.added_to_script_mod(id)?,
            Some(_) => (0, 0),
        };
        let mut failure = Failure::with(
            format!(
                "this deletes files for good, with {files} that the mod or the player added; \
                 pass --yes"
            ),
            "would_delete",
            json!({ "mod": id, "versions": releases }),
        );
        failure.add("added_files", json!({ "count": files, "bytes": bytes }));
        return Err(failure);
    }
    let report = locked.delete_script_mod(id, release)?;
    let left = library(&locked, warnings)?;
    let left = left.iter().find(|m| m.id == id);
    let deleted: Vec<&str> = releases
        .iter()
        .copied()
        .filter(|r| !left.is_some_and(|m| m.versions.iter().any(|v| v.record.release == *r)))
        .collect();
    let errors: Vec<String> = report.troubles.iter().map(ToString::to_string).collect();
    Ok(json!({ "mod": id, "deleted_versions": deleted, "errors": errors }))
}

pub fn run(session: &mut Session, command: Command, warnings: &mut Vec<String>) -> Output {
    match command {
        Command::Off { id } => off(session, &id, warnings),
        Command::Move { id, direction } => reorder(session, &id, direction, warnings),
        Command::Use { id, version } => use_version(session, &id, &version, warnings),
        Command::Delete { id, version, yes } => {
            delete(session, &id, version.as_deref(), yes, warnings)
        }
    }
}
