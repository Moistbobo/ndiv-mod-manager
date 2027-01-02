use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use clap::Subcommand;
use ndiv_mod_manager::package::{self, Package};
use ndiv_mod_manager::session::{AddedMod, AddedMods, Locked, Session};
use ndiv_mod_manager::store::{self, Scan, StoreMod};
use ndiv_mod_manager::{equipment, game, replacement, script_mod, text};
use serde_json::{Value, json};

use crate::{Failure, MAX_NAME_CHARS, Output, cut, folders, prepare};

#[derive(Subcommand)]
pub enum Mods {
    /// Every mod in the mods folder. `version` and `path` are of the version in use, and `versions`
    /// names all of them when there are several. `folder` is where the window lists the mod
    List,
    /// Copy a mod zip or folder into the mods folder. Another version of a mod already there is
    /// kept beside it and becomes the one in use. A folder that holds mods adds each one that is
    /// not there yet, and no scripts. A mod with code is refused: only the window adds one
    Add { path: PathBuf },
    /// Make an empty mod
    New { name: String },
    /// Show the mods a mod needs, or change them
    Needs {
        id: String,
        /// Need exactly these mods
        #[arg(long, value_delimiter = ',', conflicts_with = "clear")]
        set: Option<Vec<String>>,
        /// Need no mods
        #[arg(long)]
        clear: bool,
    },
    /// Set a mod's author
    Author { id: String, author: String },
    /// Put a picture or sound into a mod in place of one of the game's
    Replace {
        id: String,
        /// The game's path, as `mods replaceable` prints it
        game_path: String,
        file: PathBuf,
    },
    /// The game's pictures and sounds that a mod can replace
    Replaceable {
        /// Also show which of them this mod replaces
        id: Option<String>,
        /// Only the paths with this text in them
        #[arg(long, default_value = "")]
        filter: String,
    },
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
    /// Delete mods' files for good, every version of them
    Delete {
        #[arg(required = true)]
        ids: Vec<String>,
        /// Delete only this version of one mod that has others
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        yes: bool,
    },
    /// Put one installed version of a mod in use. `sync` or `launch` links it
    Use { id: String, version: String },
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

pub fn scan_versions(session: &Session, warnings: &mut Vec<String>) -> Result<Scan, Failure> {
    let mut scan = session.scan()?;
    warnings.append(&mut scan.problems);
    Ok(scan)
}

/// The mods, each at the version in use.
pub fn scan(session: &Session, warnings: &mut Vec<String>) -> Result<Vec<StoreMod>, Failure> {
    Ok(scan_versions(session, warnings)?.mods)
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

fn no_version(installed: &[StoreMod], version: &str) -> Failure {
    let known: Vec<String> = installed
        .iter()
        .map(|m| cut(&m.manifest.version, MAX_NAME_CHARS))
        .collect();
    Failure::with(
        format!("no such version: {version}"),
        "versions",
        json!(known),
    )
}

fn add_package(locked: &mut Locked, found: Package, warnings: &mut Vec<String>) -> Output {
    let AddedMods { results, saved } = locked.add_mods(&found.new)?;
    let mut added = Vec::new();
    let mut installed = found.installed;
    let mut errors: Vec<String> = found
        .unreadable_names()
        .iter()
        .map(|name| format!("could not read {name}"))
        .collect();
    for (path, result) in found.new.iter().zip(results) {
        match result {
            Ok(m) => added.push(json!({ "id": m.manifest.id, "path": m.path })),
            Err(ndiv_mod_manager::Error::AlreadyInStore { .. }) => installed += 1,
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    errors.extend(saved.err().map(|e| e.to_string()));
    if found.has_scripts {
        warnings.push("the scripts in this folder are not installed".into());
    }
    Ok(json!({ "added_mods": added, "already_installed": installed, "errors": errors }))
}

fn needs(
    session: &mut Session,
    id: &str,
    set: Option<Vec<String>>,
    warnings: &mut Vec<String>,
) -> Output {
    let Some(set) = set else {
        let mods = scan(session, warnings)?;
        let m = find(&mods, &[id.to_owned()])?[0];
        return Ok(json!({ "mod": id, "requires": m.manifest.requires }));
    };
    let locked = prepare(session, warnings)?;
    let mods = scan(&locked, warnings)?;
    let m = find(&mods, &[id.to_owned()])?[0];
    let mut needed: Vec<String> = Vec::new();
    for need in set {
        if !need.is_empty() && !needed.contains(&need) {
            needed.push(need);
        }
    }
    // The window offers only installed mods; one already named may stay.
    let added: Vec<String> = needed
        .iter()
        .filter(|need| !m.manifest.requires.contains(need))
        .cloned()
        .collect();
    find(&mods, &added)?;
    locked.set_needs(m, needed.clone())?;
    Ok(json!({ "mod": id, "requires": needed }))
}

/// The paths a mod can replace, from the game's own list.
fn game_files(session: &Session) -> Result<BTreeSet<String>, Failure> {
    let game_dir = session.config.game_dir.as_deref();
    game_dir
        .and_then(replacement::read_game_files)
        .ok_or_else(|| {
            Failure::new(format!(
                "{} {}",
                text::replace_no_list(),
                replacement::LIST_COMMAND
            ))
        })
}

fn replaceable(
    session: &Session,
    id: Option<String>,
    filter: &str,
    warnings: &mut Vec<String>,
) -> Output {
    let mut listed = game_files(session)?;
    let filter = filter.trim().to_lowercase();
    listed.retain(|path| path.to_lowercase().contains(&filter));
    let mut printed = json!({ "replaceable": listed });
    if let Some(id) = id {
        let mods = scan(session, warnings)?;
        let m = find(&mods, std::slice::from_ref(&id))?[0];
        printed["mod"] = json!(id);
        printed["replaced"] = json!(equipment::replaced_files(m, &listed)?);
    }
    Ok(printed)
}

fn replace(
    session: &mut Session,
    id: &str,
    target: &str,
    file: &Path,
    warnings: &mut Vec<String>,
) -> Output {
    let locked = prepare(session, warnings)?;
    let mods = scan(&locked, warnings)?;
    let m = find(&mods, &[id.to_owned()])?[0];
    if !game_files(&locked)?.contains(target) {
        return Err(Failure::new(format!(
            "{target} is not in the game's list of files a mod can replace; see `mods replaceable`"
        )));
    }
    let bytes = replacement::load(file, target)
        .map_err(|why| Failure::new(format!("{}: {why}", file.display())))?;
    locked.replace_file(m, target, bytes)?;
    Ok(json!({ "mod": id, "replaced": target }))
}

fn list(session: &Session, warnings: &mut Vec<String>) -> Output {
    let Scan { mods, versions, .. } = scan_versions(session, warnings)?;
    let deployed = session.deployed()?;
    let unmet = session.unmet(&mods, &deployed);
    let collections = folders::collections(&mods);
    let listed: Vec<Value> = mods
        .iter()
        .map(|m| {
            let manifest = &m.manifest;
            let name = m.entry_name();
            let versions = versions.get(&manifest.id).map(|all| {
                let all = all.iter().map(|v| cut(&v.manifest.version, MAX_NAME_CHARS));
                all.collect::<Vec<_>>()
            });
            json!({
                "id": manifest.id,
                "name": cut(&manifest.name, MAX_NAME_CHARS),
                "version": cut(&manifest.version, MAX_NAME_CHARS),
                "versions": versions,
                "author": cut(&manifest.author, MAX_NAME_CHARS),
                "game_version": cut(&manifest.game_version, MAX_NAME_CHARS),
                "requires": manifest.requires,
                "path": m.path,
                "enabled": session.enabled().contains(&manifest.id),
                "linked": deployed.iter().any(|(n, _)| *n == name),
                "missing_needs": unmet.get(&manifest.id),
                "folder": session
                    .folders
                    .as_ref()
                    .and_then(|f| folders::shown_in(f, &collections, &manifest.id)),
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
        Mods::New { name } => {
            let locked = prepare(session, warnings)?;
            let added = locked.create_mod(&name)?;
            Ok(json!({ "added": added.manifest.id, "path": added.path }))
        }
        Mods::Needs { id, set, clear } => {
            let set = set.or(clear.then(Vec::new));
            needs(session, &id, set, warnings)
        }
        Mods::Author { id, author } => {
            let locked = prepare(session, warnings)?;
            let mods = scan(&locked, warnings)?;
            let m = find(&mods, std::slice::from_ref(&id))?[0];
            let author = author.trim();
            locked.set_author(m, author.to_owned())?;
            Ok(json!({ "mod": id, "author": cut(author, MAX_NAME_CHARS) }))
        }
        Mods::Replace {
            id,
            game_path,
            file,
        } => replace(session, &id, &game_path, &file, warnings),
        Mods::Replaceable { id, filter } => replaceable(session, id, &filter, warnings),
        Mods::Add { path } => {
            let mut locked = prepare(session, warnings)?;
            // First, or a folder's ordinary mods would go in without its scripts.
            match script_mod::claim(&path) {
                Some(Ok(package)) if package.contents().is_some() => {
                    return Err(Failure::new(format!(
                        "{} is a mod with code, which only the player can add, in the manager's window",
                        path.display()
                    )));
                }
                Some(Err(refusal)) => return Err(Failure::new(refusal.message(&path))),
                _ => {}
            }
            if path.is_dir()
                && !path.join(game::MANIFEST_FILE).is_file()
                && let Some(found) = package::read(&locked.store, &path)?
            {
                return add_package(&mut locked, found, warnings);
            }
            let AddedMod { added, saved } = locked.add_mod(&path)?;
            let errors: Vec<String> = saved.err().iter().map(ToString::to_string).collect();
            Ok(json!({ "added": added.manifest.id, "path": added.path, "errors": errors }))
        }
        Mods::Enable { ids } => tick(session, ids, true, warnings),
        Mods::Disable { ids } => tick(session, ids, false, warnings),
        Mods::Delete { ids, version, yes } => {
            let mut locked = prepare(session, warnings)?;
            let Scan { mods, versions, .. } = scan_versions(&locked, warnings)?;
            let found = find(&mods, &ids)?;
            let targets: Vec<StoreMod> = match &version {
                None => found
                    .into_iter()
                    .flat_map(|m| store::installed(&mods, &versions, &m.manifest.id))
                    .cloned()
                    .collect(),
                Some(version) => {
                    let [id] = ids.as_slice() else {
                        return Err(Failure::new("--version takes exactly one mod"));
                    };
                    let installed = store::installed(&mods, &versions, id);
                    let one = installed.iter().find(|m| m.is_version(version));
                    let one = one.ok_or_else(|| no_version(installed, version))?;
                    if installed.len() == 1 {
                        return Err(Failure::new(
                            "this is the only version; delete the mod without --version",
                        ));
                    }
                    vec![one.clone()]
                }
            };
            if !yes {
                let paths: Vec<&PathBuf> = targets.iter().map(|m| &m.path).collect();
                return Err(Failure::with(
                    "this deletes files for good; pass --yes",
                    "would_delete",
                    json!(paths),
                ));
            }
            let report = locked.delete_mods(&targets)?;
            if version.is_none() {
                // Only when another version could not be deleted, which is in `errors`.
                let versions = report.versions.iter();
                warnings.extend(versions.map(|m| text::deleted_version(&m.name, &m.version)));
            }
            let errors: Vec<String> = report
                .kept
                .iter()
                .map(|(name, why)| format!("{name}: {why}"))
                .chain(report.errors.iter().map(ToString::to_string))
                .collect();
            let mut printed = json!({ "deleted": report.ids, "errors": errors });
            if version.is_some() {
                let versions = report.versions.iter().map(|m| &m.version);
                printed["deleted_versions"] = json!(versions.collect::<Vec<_>>());
            }
            Ok(printed)
        }
        Mods::Use { id, version } => {
            let mut locked = prepare(session, warnings)?;
            let Scan { mods, versions, .. } = scan_versions(&locked, warnings)?;
            find(&mods, std::slice::from_ref(&id))?;
            if !locked.use_version(&id, &version)? {
                let installed = store::installed(&mods, &versions, &id);
                return Err(no_version(installed, &version));
            }
            Ok(json!({ "mod": id, "version": version }))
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
    let unknown =
        |name: &str| Failure::with(format!("no such profile: {name}"), "profiles", json!(names));
    match command {
        Profile::List => {}
        Profile::Select { name } => {
            if !profiles.select(&name) {
                return Err(unknown(&name));
            }
        }
        Profile::Create { name } => profiles.create(&name).map_err(Failure::new)?,
        Profile::Rename { name, new_name } => {
            if !profiles
                .rename_named(&name, &new_name)
                .map_err(Failure::new)?
            {
                return Err(unknown(&name));
            }
        }
        Profile::Delete { name, yes } => {
            if !names.contains(&name) {
                return Err(unknown(&name));
            }
            if !yes {
                return Err(Failure::new("this deletes the profile; pass --yes"));
            }
            if !profiles.delete_named(&name) {
                return Err(Failure::new("the last profile cannot be deleted"));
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
    let scripts = locked.sync_scripts()?;
    let library = locked.script_mods()?.mods;
    for id in &scripts.in_game {
        let used = library
            .iter()
            .find(|m| m.id == *id)
            .map(|m| m.in_use(&locked.config.script_versions));
        if let Some(used) = used.filter(|v| v.changed()) {
            warnings.push(format!(
                "{}: its scripts changed since the player accepted them",
                cut(&used.record.name, MAX_NAME_CHARS)
            ));
        }
    }
    let errors: Vec<String> = report
        .apply
        .refused
        .iter()
        .chain(&report.apply.failed)
        .map(|(name, why)| format!("{name}: {why}"))
        .chain(scripts.troubles.iter().map(ToString::to_string))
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
        "script_mods": scripts.in_game,
        "override_cfg_hides": crate::overridden(&scripts.overridden),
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
