use std::path::PathBuf;

use clap::Subcommand;
use ndiv_mod_manager::game;
use ndiv_mod_manager::session::Session;
use ndiv_mod_manager::store::StoreMod;
use serde_json::{Value, json};

use crate::{Failure, Output, prepare};

#[derive(Subcommand)]
pub enum Mods {
    /// Every mod in the mods folder
    List,
    /// Copy a mod zip or folder into the mods folder
    Add { path: PathBuf },
    /// Tick mods in the active profile, and the mods they need. `sync` or `launch` links them
    Enable {
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Untick mods, and the mods that need them
    Disable {
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Delete mods' files for good
    Delete {
        #[arg(required = true)]
        ids: Vec<String>,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum Profile {
    /// Every profile and what it ticks
    List,
    /// Make a profile the active one
    Select {
        name: String,
    },
    /// Add a profile that ticks what the active one does, and make it active
    Create {
        name: String,
    },
    Rename {
        name: String,
        new_name: String,
    },
    Delete {
        name: String,
        #[arg(long)]
        yes: bool,
    },
}

pub fn scan(session: &Session, warnings: &mut Vec<String>) -> Result<Vec<StoreMod>, Failure> {
    let scan = session.store.scan()?;
    warnings.extend(scan.problems.iter().map(ToString::to_string));
    Ok(scan.mods)
}

/// The mods of these ids, or an error naming the ones there are none of.
pub fn find<'a>(mods: &'a [StoreMod], ids: &[String]) -> Result<Vec<&'a StoreMod>, Failure> {
    let unknown: Vec<&String> = ids
        .iter()
        .filter(|id| !mods.iter().any(|m| m.manifest.id == **id))
        .collect();
    if !unknown.is_empty() {
        let known: Vec<&str> = mods.iter().map(|m| m.manifest.id.as_str()).collect();
        return Err(Failure::with(
            format!("no such mod: {unknown:?}"),
            "mods",
            json!(known),
        ));
    }
    Ok(mods
        .iter()
        .filter(|m| ids.contains(&m.manifest.id))
        .collect())
}

fn list(session: &Session, warnings: &mut Vec<String>) -> Output {
    let mods = scan(session, warnings)?;
    let deployed = session.deployed()?;
    let unmet = session.unmet(&mods, &deployed);
    let listed: Vec<Value> = mods
        .iter()
        .map(|m| {
            let manifest = &m.manifest;
            let name = m.entry_name();
            json!({
                "id": manifest.id,
                "name": manifest.name,
                "version": manifest.version,
                "author": manifest.author,
                "game_version": manifest.game_version,
                "requires": manifest.requires,
                "path": m.path,
                "enabled": session.enabled().contains(&manifest.id),
                "linked": deployed.iter().any(|(n, _)| *n == name),
                "missing_needs": unmet.get(&manifest.id),
            })
        })
        .collect();
    Ok(json!({ "mods": listed }))
}

fn tick(session: &mut Session, ids: Vec<String>, on: bool, warnings: &mut Vec<String>) -> Output {
    let mut locked = prepare(session, warnings)?;
    let mods = scan(&locked, warnings)?;
    find(&mods, &ids)?;
    let deployed = locked.deployed()?;
    let Some(ticked) = locked.set_mods(&mods, &deployed, ids, on) else {
        return Err(ndiv_mod_manager::Error::ProfilesUnread.into());
    };
    ticked.saved?;
    Ok(json!({
        "enabled": locked.enabled(),
        "also_changed": ticked.also,
    }))
}

pub fn run(session: &mut Session, command: Mods, warnings: &mut Vec<String>) -> Output {
    match command {
        Mods::List => list(session, warnings),
        Mods::Add { path } => {
            let added = session.store.add(&path)?;
            Ok(json!({ "added": added.manifest.id, "path": added.path }))
        }
        Mods::Enable { ids } => tick(session, ids, true, warnings),
        Mods::Disable { ids } => tick(session, ids, false, warnings),
        Mods::Delete { ids, yes } => {
            let mut locked = prepare(session, warnings)?;
            let mods = scan(&locked, warnings)?;
            let targets: Vec<StoreMod> = find(&mods, &ids)?.into_iter().cloned().collect();
            if !yes {
                let paths: Vec<&PathBuf> = targets.iter().map(|m| &m.path).collect();
                return Err(Failure::with(
                    "this deletes files for good; pass --yes",
                    "would_delete",
                    json!(paths),
                ));
            }
            let report = locked.delete_mods(&targets)?;
            let errors: Vec<String> = report
                .kept
                .iter()
                .map(|(name, why)| format!("{name}: {why}"))
                .chain(report.errors.iter().map(ToString::to_string))
                .collect();
            Ok(json!({ "deleted": report.ids, "errors": errors }))
        }
    }
}

pub fn profiles(session: &mut Session, command: Profile, warnings: &mut Vec<String>) -> Output {
    if let Profile::List = command {
        return listed(session);
    }
    let mut locked = prepare(session, warnings)?;
    let Some(profiles) = &mut locked.profiles else {
        return Err(ndiv_mod_manager::Error::ProfilesUnread.into());
    };
    let names: Vec<String> = profiles.names().into_iter().map(str::to_owned).collect();
    let was = profiles.active().to_owned();
    let pick = |profiles: &mut ndiv_mod_manager::profiles::Profiles, name: &str| {
        if profiles.select(name) {
            Ok(())
        } else {
            Err(Failure::with(
                format!("no such profile: {name}"),
                "profiles",
                json!(names),
            ))
        }
    };
    match command {
        Profile::List => {}
        Profile::Select { name } => pick(profiles, &name)?,
        Profile::Create { name } => profiles.create(&name).map_err(Failure::new)?,
        Profile::Rename { name, new_name } => {
            pick(profiles, &name)?;
            profiles.rename(&new_name).map_err(Failure::new)?;
            // Renaming another profile leaves the active one as it was.
            if was != name {
                profiles.select(&was);
            }
        }
        Profile::Delete { name, yes } => {
            pick(profiles, &name)?;
            if !yes {
                return Err(Failure::new("this deletes the profile; pass --yes"));
            }
            if !profiles.delete_active() {
                return Err(Failure::new("the last profile cannot be deleted"));
            }
            if was != name {
                profiles.select(&was);
            }
        }
    }
    locked.save_profiles()?;
    listed(&mut locked)
}

fn listed(session: &mut Session) -> Output {
    let Some(profiles) = &mut session.profiles else {
        return Err(ndiv_mod_manager::Error::ProfilesUnread.into());
    };
    let active = profiles.active().to_owned();
    let names: Vec<String> = profiles.names().into_iter().map(str::to_owned).collect();
    let mut all = serde_json::Map::new();
    // On a copy, as reading another profile's ticks means selecting it.
    let mut copy = profiles.clone();
    for name in names {
        copy.select(&name);
        all.insert(name, json!(copy.enabled()));
    }
    Ok(json!({ "active": active, "profiles": all }))
}

pub fn sync(session: &mut Session, warnings: &mut Vec<String>) -> Output {
    let running = session.game_running();
    let locked = prepare(session, warnings)?;
    if running {
        return Err(Failure::new("close the game before syncing"));
    }
    let mods = scan(&locked, warnings)?;
    let report = locked.sync(&mods)?;
    let errors: Vec<String> = report
        .apply
        .refused
        .iter()
        .chain(&report.apply.failed)
        .map(|(name, why)| format!("{name}: {why}"))
        .collect();
    let ids = |names: &[&str]| -> Vec<String> {
        names.iter().map(|n| game::entry_id(n).to_owned()).collect()
    };
    let missing: Vec<&str> = report
        .apply
        .source_missing
        .iter()
        .map(String::as_str)
        .collect();
    Ok(json!({
        "linked_now": ids(&report.created()),
        "source_missing": ids(&missing),
        "rolled_back": report.rolled_back,
        "linked": locked.deployed()?.into_iter().map(|(name, _)| name).collect::<Vec<_>>(),
        "errors": errors,
    }))
}

pub fn launch(session: &mut Session, warnings: &mut Vec<String>) -> Output {
    session.refuse_launch_while_running()?;
    let mut value = sync(session, warnings)?;
    let dir = session
        .config
        .game_dir
        .clone()
        .ok_or(ndiv_mod_manager::Error::GameNotFound)?;
    game::launch(&dir)?;
    value["launched"] = json!(true);
    Ok(value)
}
