//! Export all data and Import data, as the settings of the window do them.

use std::path::Path;

use ndiv_mod_manager::export::{self, Source};
use ndiv_mod_manager::import::{self, Destination, Kind, Target};
use ndiv_mod_manager::session::Session;
use ndiv_mod_manager::text;
use serde_json::{Value, json};

use crate::{Failure, MAX_NAME_CHARS, Output, cut, prepare};

pub fn export(
    session: &mut Session,
    out: &Path,
    force: bool,
    warnings: &mut Vec<String>,
) -> Output {
    // A full path, so that the export can tell it from the manager's own files and folders.
    let out = std::path::absolute(out).map_err(Failure::new)?;
    if !force && out.symlink_metadata().is_ok() {
        return Err(Failure::new(format!(
            "{} is already there; --force writes over it",
            out.display()
        )));
    }
    // The lock is not held while the files are copied.
    let source = Source::from_session(&*prepare(session, warnings)?)?;
    let report = export::write(&source, &out, |_, _, _| true)?
        .ok_or_else(|| Failure::new(text::export_cancelled()))?;
    let left_out: Vec<String> = report
        .left_out
        .iter()
        .map(|name| cut(name, MAX_NAME_CHARS))
        .collect();
    Ok(json!({ "export": report.path, "size": report.size, "left_out": left_out }))
}

fn listed(items: &[(Kind, String)]) -> Vec<Value> {
    items
        .iter()
        .map(|(kind, name)| {
            let kind = match kind {
                Kind::Mod => "mod",
                Kind::CodeMod => "code_mod",
                Kind::Pilot => "pilot",
                Kind::UserFile => "user_file",
                Kind::Profile => "profile",
            };
            json!({ "kind": kind, "name": cut(name, MAX_NAME_CHARS) })
        })
        .collect()
}

pub fn import(
    session: &mut Session,
    path: &Path,
    yes: bool,
    new_profile: Option<String>,
    warnings: &mut Vec<String>,
) -> Output {
    let target = match new_profile {
        None => Target::Merge,
        Some(name) => {
            let profiles = session
                .profiles
                .as_ref()
                .ok_or(ndiv_mod_manager::Error::ProfilesUnread)?;
            Target::NewProfile(profiles.check_name(&name, None).map_err(Failure::new)?)
        }
    };
    let archive = import::inspect(path)?;
    if !yes {
        let counts = archive.contents();
        return Ok(json!({
            "imported": false,
            "counts": {
                "mods": counts.mods,
                "code_mods": counts.script_mods,
                "pilots": counts.pilots,
                "user_files": counts.user_files,
                "profiles": counts.profiles,
            },
            "holds": listed(&archive.items()),
            "hint": "nothing was changed; pass --yes to import",
        }));
    }
    let to = Destination::from_session(&*session.lock()?)?;
    let staged = import::stage(archive, &to, import::free_space, |_, _, _| true)?
        .ok_or_else(|| Failure::new(text::import_cancelled()))?;
    // Only now, so that a refused or damaged import changes nothing.
    let mut locked = prepare(session, warnings)?;
    let report = import::commit(staged, target, &mut locked)?;
    let kept: Vec<Value> = report
        .kept
        .iter()
        .map(|(name, version)| {
            json!({
                "mod": cut(name, MAX_NAME_CHARS),
                "version": cut(version, MAX_NAME_CHARS),
            })
        })
        .collect();
    Ok(json!({
        "imported": true,
        "added": {
            "mods": report.mods,
            "code_mods": report.script_mods,
            "pilots": report.pilots,
            "user_files": report.user_files,
            "profiles": report.profiles,
        },
        "skipped": listed(&report.skipped),
        "kept": kept,
        "errors": report.not_on,
    }))
}
