use std::collections::{BTreeMap, BTreeSet};

use clap::{Subcommand, ValueEnum};
use ndiv_mod_manager::collection;
use ndiv_mod_manager::folders::{self as sorting, Folders};
use ndiv_mod_manager::session::{Locked, Session};
use ndiv_mod_manager::store::StoreMod;
use ndiv_mod_manager::text::{self, Lang};
use serde_json::{Map, Value, json};

use crate::{Failure, Output, mods, pilots, prepare};

/// Which list the folders are of. Each list has folders of its own.
#[derive(Clone, Copy, ValueEnum)]
pub enum Kind {
    Mods,
    Pilots,
}

#[derive(Subcommand)]
pub enum Command {
    /// Every folder, and the installed mods or pilots in it
    List { kind: Kind },
    /// Make an empty folder
    Create { kind: Kind, name: String },
    /// Rename a folder
    Rename {
        kind: Kind,
        from: String,
        to: String,
    },
    /// Delete a folder. What is in it stays installed, in no folder
    Delete {
        kind: Kind,
        name: String,
        #[arg(long)]
        yes: bool,
    },
    /// Move mods (by id) or pilots (by name) into a folder, or out of any. A collection moves
    /// with its members
    Move {
        kind: Kind,
        #[arg(required = true)]
        items: Vec<String>,
        /// The folder to move into, which must exist
        #[arg(long, required_unless_present = "out", conflicts_with = "out")]
        to: Option<String>,
        /// Take out of any folder
        #[arg(long)]
        out: bool,
    },
    /// Sort the mods that are in no folder into folders by what they hold, as the window's auto
    /// categorize does. Without --yes it only lists what would move
    Sort {
        #[arg(long)]
        yes: bool,
    },
}

pub fn collections(mods: &[StoreMod]) -> BTreeMap<String, BTreeSet<String>> {
    let manifests: Vec<_> = mods.iter().map(|m| &m.manifest).collect();
    collection::collections(&manifests)
}

/// The folder the window shows a mod in: a collection member is where its collection is.
pub fn shown_in<'a>(
    folders: &'a Folders,
    collections: &BTreeMap<String, BTreeSet<String>>,
    id: &str,
) -> Option<&'a str> {
    let collection = collections.iter().find(|(_, members)| members.contains(id));
    folders.of(collection.map_or(id, |(collection, _)| collection))
}

/// The folders of one list, refused when their file could not be read.
fn saved(session: &Session, kind: Kind) -> Result<&Folders, Failure> {
    let (folders, path) = match kind {
        Kind::Mods => (&session.folders, &session.paths.folders),
        Kind::Pilots => (&session.pilot_folders, &session.paths.pilot_folders),
    };
    folders.as_ref().ok_or_else(|| {
        Failure::new(format!(
            "{} could not be read, so folders are left as they are",
            path.display()
        ))
    })
}

/// Makes a change the way the window does, and saves it. Call `saved` first: the session leaves
/// folders it could not read alone, without an error.
fn change(locked: &mut Locked, kind: Kind, make: impl FnOnce(&mut Folders)) -> Result<(), Failure> {
    match kind {
        Kind::Mods => locked.change_folders(make)?,
        Kind::Pilots => locked.change_pilot_folders(make)?,
    }
    Ok(())
}

/// The folder of this name, whatever its case, as it is spelled.
fn existing(folders: &Folders, name: &str) -> Result<String, Failure> {
    let names = folders.names();
    let lower = name.trim().to_lowercase();
    let found = names.iter().find(|n| n.to_lowercase() == lower);
    found.map(|n| (*n).to_owned()).ok_or_else(|| {
        Failure::with(
            format!("no such folder: {name}"),
            "folders",
            json!(folders.names()),
        )
    })
}

fn list(session: &Session, kind: Kind, warnings: &mut Vec<String>) -> Output {
    let folders = saved(session, kind)?;
    // Each installed item with the folder it is shown in.
    let (key, items): (&str, Vec<(String, Option<&str>)>) = match kind {
        Kind::Mods => {
            let mods = mods::scan(session, warnings)?;
            let collections = collections(&mods);
            let items = mods.iter().map(|m| {
                let id = m.manifest.id.clone();
                let folder = shown_in(folders, &collections, &id);
                (id, folder)
            });
            ("mods", items.collect())
        }
        Kind::Pilots => {
            let pilots = pilots::library(session)?.list()?.into_iter();
            let items = pilots.map(|p| {
                let folder = folders.of(&p.name.to_lowercase());
                (p.name, folder)
            });
            ("pilots", items.collect())
        }
    };
    let listed: Vec<Value> = folders
        .names()
        .into_iter()
        .map(|name| {
            let inside = items.iter().filter(|(_, folder)| *folder == Some(name));
            let inside: Vec<&String> = inside.map(|(item, _)| item).collect();
            json!({ "name": name, key: inside })
        })
        .collect();
    Ok(json!({ "folders": listed }))
}

/// What moving these mods takes: each one, and a collection's members with it. A member moves only
/// with its collection.
fn mod_keys(
    session: &Session,
    ids: &[String],
    warnings: &mut Vec<String>,
) -> Result<Vec<String>, Failure> {
    let mods = mods::scan(session, warnings)?;
    let collections = collections(&mods);
    let mut keys = BTreeSet::new();
    for m in mods::find(&mods, ids)? {
        let id = &m.manifest.id;
        let collection = collections.iter().find(|(_, members)| members.contains(id));
        if let Some((collection, _)) = collection
            && !ids.contains(collection)
        {
            return Err(Failure::new(format!(
                "{id} is part of the collection {collection}; move {collection} instead"
            )));
        }
        keys.insert(id.clone());
        keys.extend(collections.get(id).into_iter().flatten().cloned());
    }
    Ok(keys.into_iter().collect())
}

/// `to` is the folder to move into, or none to move out of any.
fn move_items(
    session: &mut Session,
    kind: Kind,
    items: &[String],
    to: Option<&str>,
    warnings: &mut Vec<String>,
) -> Output {
    let mut locked = prepare(session, warnings)?;
    let folders = saved(&locked, kind)?;
    let to = to.map(|name| existing(folders, name)).transpose()?;
    let keys = match kind {
        Kind::Mods => mod_keys(&locked, items, warnings)?,
        Kind::Pilots => {
            let found = pilots::find(&locked, items)?.into_iter();
            found.map(|p| p.name.to_lowercase()).collect()
        }
    };
    change(&mut locked, kind, |folders| {
        folders.file(&keys, to.as_deref())
    })?;
    Ok(json!({ "moved": keys, "folder": to }))
}

/// Auto categorize names folders in the player's language, unlike the rest of what is printed.
fn in_language<T>(lang: Lang, run: impl FnOnce() -> T) -> T {
    text::set_lang(lang);
    let done = run();
    text::set_lang(Lang::En);
    done
}

fn sort(session: &mut Session, yes: bool, warnings: &mut Vec<String>) -> Output {
    let mut locked = prepare(session, warnings)?;
    let mods = mods::scan(&locked, warnings)?;
    let folders = saved(&locked, Kind::Mods)?;
    let plan = sorting::plan(&mods, &collections(&mods), folders);
    let lang = locked.config.language.lang();
    let mut after = folders.clone();
    in_language(lang, || after.apply(&plan));
    let moves: Map<String, Value> = plan
        .keys()
        .map(|id| (id.clone(), json!(after.of(id))))
        .collect();
    if !yes && !moves.is_empty() {
        return Err(Failure::with(
            "this moves mods into folders; pass --yes",
            "would_move",
            moves.into(),
        ));
    }
    change(&mut locked, Kind::Mods, |folders| {
        in_language(lang, || folders.apply(&plan));
    })?;
    Ok(json!({ "moved": moves }))
}

pub fn run(session: &mut Session, command: Command, warnings: &mut Vec<String>) -> Output {
    match command {
        Command::List { kind } => list(session, kind, warnings),
        Command::Create { kind, name } => {
            let mut locked = prepare(session, warnings)?;
            let checked = saved(&locked, kind)?.check_name(&name, None);
            let name = checked.map_err(Failure::new)?;
            change(&mut locked, kind, |folders| {
                folders.create(&name);
            })?;
            Ok(json!({ "created": name }))
        }
        Command::Rename { kind, from, to } => {
            let mut locked = prepare(session, warnings)?;
            let folders = saved(&locked, kind)?;
            let from = existing(folders, &from)?;
            let checked = folders.check_name(&to, Some(&from));
            let to = checked.map_err(Failure::new)?;
            change(&mut locked, kind, |folders| {
                folders.rename(&from, &to);
            })?;
            Ok(json!({ "renamed": from, "to": to }))
        }
        Command::Delete { kind, name, yes } => {
            let mut locked = prepare(session, warnings)?;
            let name = existing(saved(&locked, kind)?, &name)?;
            if !yes {
                return Err(Failure::new("this deletes the folder; pass --yes"));
            }
            change(&mut locked, kind, |folders| folders.delete(&name))?;
            Ok(json!({ "deleted": name }))
        }
        Command::Move {
            kind,
            items,
            to,
            out: _,
        } => move_items(session, kind, &items, to.as_deref(), warnings),
        Command::Sort { yes } => sort(session, yes, warnings),
    }
}
