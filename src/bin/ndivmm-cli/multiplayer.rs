//! The window's Multiplayer tab. Only reads.

use std::collections::HashMap;
use std::path::PathBuf;

use clap::Subcommand;
use ndiv_mod_manager::conflict;
use ndiv_mod_manager::multiplayer::{self, Difference, List, Row, Setup, Snapshot, Unavailable};
use ndiv_mod_manager::reference::Reference;
use ndiv_mod_manager::session::Session;
use ndiv_mod_manager::store::{Scan, StoreMod};
use ndiv_mod_manager::{Error, game, text};
use serde_json::{Value, json};

use crate::mods::scan_versions;
use crate::{Failure, MAX_NAME_CHARS, Output, cut};

#[derive(Subcommand)]
pub enum Command {
    /// The list to send to the other players, and each mod in it with its code
    List,
    /// Compare another player's list with yours, and say what to do about each mod
    Compare {
        /// A text file with the list they copied
        #[arg(long)]
        file: PathBuf,
    },
}

fn unavailable(why: Unavailable, version: &str) -> Failure {
    Failure::new(match why {
        Unavailable::OldGame => format!(
            "multiplayer lists need game {} or newer, and this is {version}",
            game::MULTIPLAYER_TAB_SINCE
        ),
        Unavailable::NoKit => {
            "multiplayer lists need the game's modding kit, and its mod_reference.json is missing \
             or cannot be read"
                .into()
        }
    })
}

fn snapshot(
    session: &Session,
    reference: &Reference,
    game_version: Option<&str>,
    warnings: &mut Vec<String>,
) -> Result<Snapshot, Failure> {
    let Scan {
        mods, duplicates, ..
    } = scan_versions(session, warnings)?;
    let settings = game::settings_text();
    let switches = game::mod_switches(&settings);
    let mut prints = HashMap::new();
    for m in &mods {
        match multiplayer::fingerprint(m, reference, &switches) {
            Ok(print) => {
                prints.insert(m.path.clone(), print);
            }
            Err(e) => log::warn!("{}: {e}", m.manifest.id),
        }
    }
    let on: Vec<&StoreMod> = mods
        .iter()
        .filter(|m| session.enabled().contains(&m.manifest.id))
        .collect();
    // As in the window, a mod that cannot be read does not stop the rest.
    let conflicts = conflict::analyze(&on, &switches).unwrap_or_else(|e| {
        warnings.push(e.to_string());
        Vec::new()
    });
    let deployed = session.deployed()?;
    let setup = Setup {
        mods: &mods,
        load_order: &session.load_order(&mods),
        enabled: session.enabled(),
        ticked: &game::mods_list_ticked(&settings),
        unmet: &session.unmet(&mods, &deployed),
        duplicates: &duplicates,
        by_hand: &session.mods_added_by_hand(&deployed),
        conflicts: &conflicts,
        game_version,
        reference,
    };
    Ok(multiplayer::snapshot(&setup, &prints))
}

fn list(snapshot: &Snapshot, game_version: &str) -> Value {
    let mods = snapshot.counting().map(|m| {
        let entry = &m.installed.entry;
        json!({
            "id": entry.id,
            "name": cut(&entry.name, MAX_NAME_CHARS),
            "version": cut(&entry.version, MAX_NAME_CHARS),
            "code": entry.code,
            "files": m.print.files,
        })
    });
    json!({
        "text": snapshot.list(game_version).to_text(),
        "mods": mods.collect::<Vec<_>>(),
    })
}

fn rows(snapshot: &Snapshot, rows: &[Row]) -> Value {
    let version = |v: &Option<String>| v.as_ref().map(|v| cut(v, MAX_NAME_CHARS));
    let listed = rows.iter().map(|row| {
        json!({
            "id": row.id,
            "name": cut(&row.name, MAX_NAME_CHARS),
            "yours": version(&row.yours),
            "theirs": version(&row.theirs),
            "difference": match row.difference {
                Difference::Same => "same",
                Difference::OtherVersion => "other_version",
                Difference::Needed => "needed",
                Difference::TurnOn => "turn_on",
                Difference::OnlyYours => "only_yours",
            },
            "to_do": snapshot.to_do(row),
        })
    });
    listed.collect()
}

pub fn run(session: &Session, command: Command, warnings: &mut Vec<String>) -> Output {
    let game_dir = session.config.game_dir.as_deref();
    let game_dir = game_dir.ok_or(Error::GameNotFound)?;
    let installed = game::installed_version(game_dir);
    let game_version = installed.as_deref().unwrap_or_default();
    let reference = multiplayer::reference(game_dir, installed.as_deref())
        .map_err(|why| unavailable(why, game_version))?;
    let running = session
        .game_running()
        .then(|| text::mp_running().to_owned());
    match command {
        Command::List => {
            let snapshot = snapshot(session, &reference, installed.as_deref(), warnings)?;
            let printed = list(&snapshot, game_version);
            warnings.extend(running);
            warnings.extend(snapshot.warnings);
            warnings.extend(snapshot.own_warnings);
            Ok(printed)
        }
        Command::Compare { file } => {
            let theirs = List::read(&file)?.ok_or_else(|| Failure::new(text::mp_not_a_list()))?;
            let snapshot = snapshot(session, &reference, installed.as_deref(), warnings)?;
            let compared = snapshot.compare(&theirs, game_version);
            let differ = |r: &&Row| r.difference != Difference::Same;
            let printed = json!({
                "rows": rows(&snapshot, &compared.rows),
                "differences": compared.rows.iter().filter(differ).count(),
                "game_version": { "yours": installed, "theirs": theirs.game_version },
            });
            warnings.extend(compared.warnings);
            warnings.extend(running);
            warnings.extend(snapshot.warnings);
            warnings.push(text::mp_no_guarantee().to_owned());
            Ok(printed)
        }
    }
}
