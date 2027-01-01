use std::path::PathBuf;

use clap::{Subcommand, ValueEnum};
use ndiv_mod_manager::dropbox::{AddOutcome, FileKind, FileState, UserFile};
use ndiv_mod_manager::game::MusicPlace;
use ndiv_mod_manager::session::Session;
use serde_json::{Value, json};

use crate::{Failure, Output, pilots, prepare};

#[derive(Subcommand)]
pub enum Command {
    /// Every translation, song and decal. `id` is what the other commands take
    List,
    /// Copy a .po translation, a song or a .png or .jpg decal in, replacing one of that name. A new
    /// song or decal is switched on
    Add { path: PathBuf },
    /// Put files into the game
    On {
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Take files out of the game
    Off {
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Choose where the game plays songs
    Move {
        #[arg(required = true)]
        ids: Vec<String>,
        #[arg(long)]
        to: Place,
    },
    /// Delete files for good
    Delete {
        #[arg(required = true)]
        ids: Vec<String>,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Place {
    Anywhere,
    Menu,
    Base,
    Combat,
}

impl From<Place> for MusicPlace {
    fn from(place: Place) -> Self {
        match place {
            Place::Anywhere => Self::Anywhere,
            Place::Menu => Self::Menu,
            Place::Base => Self::Base,
            Place::Combat => Self::Combat,
        }
    }
}

fn listed(session: &Session) -> Result<Vec<UserFile>, Failure> {
    let mut listed = Vec::new();
    if session.dropbox().is_none() {
        return Err(ndiv_mod_manager::Error::GameNotFound.into());
    }
    for shelf in session.shelves() {
        listed.extend(shelf.list()?);
    }
    Ok(listed)
}

/// The files of these ids, or an error naming the ones there are none of.
fn find(session: &Session, ids: &[String]) -> Result<Vec<UserFile>, Failure> {
    let listed = listed(session)?;
    ids.iter()
        .map(|id| {
            listed
                .iter()
                .find(|f| f.key() == id.to_lowercase())
                .cloned()
                .ok_or_else(|| {
                    let known: Vec<String> = listed.iter().map(UserFile::key).collect();
                    Failure::with(format!("no such file: {id}"), "files", json!(known))
                })
        })
        .collect()
}

fn kind(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Translation => "translation",
        FileKind::Music => "music",
        FileKind::Decal => "decal",
    }
}

fn state(state: FileState) -> &'static str {
    match state {
        FileState::Off => "off",
        FileState::Linked => "on",
        FileState::InGame => "not_ours",
    }
}

fn added(outcome: &AddOutcome) -> (&str, &'static str) {
    match outcome {
        AddOutcome::TranslationAdded(f) => (&f.name, "added_off"),
        AddOutcome::TranslationUpdated { file, relinked } => {
            let what = if *relinked {
                "updated"
            } else {
                "updated_link_waits_for_game_to_close"
            };
            (&file.name, what)
        }
        AddOutcome::AddedAndOn(f) => (&f.name, "added_on"),
        AddOutcome::AddedWaiting(f) => (&f.name, "added_off_game_running"),
        AddOutcome::UpdatedRelinked(f) => (&f.name, "updated"),
        AddOutcome::UpdatedWaiting(f) => (&f.name, "updated_link_waits_for_game_to_close"),
        AddOutcome::UpdatedOff(f) => (&f.name, "updated_off"),
    }
}

fn set(session: &mut Session, ids: &[String], on: bool, warnings: &mut Vec<String>) -> Output {
    let locked = prepare(session, warnings)?;
    let files = find(&locked, ids)?;
    Ok(pilots::result(
        "changed",
        locked.set_user_files(&files, on)?,
    ))
}

pub fn run(session: &mut Session, command: Command, warnings: &mut Vec<String>) -> Output {
    match command {
        Command::List => {
            let files: Vec<Value> = listed(session)?
                .iter()
                .map(|f| {
                    json!({
                        "id": f.key(),
                        "name": f.name,
                        "kind": kind(f.kind),
                        "plays": (f.kind == FileKind::Music)
                            .then(|| f.place.folder().unwrap_or("anywhere")),
                        "detail": f.detail,
                        "state": state(f.state),
                        "path": f.path,
                    })
                })
                .collect();
            Ok(json!({ "files": files }))
        }
        Command::Add { path } => {
            let locked = prepare(session, warnings)?;
            let songs: Vec<UserFile> = listed(&locked)?
                .into_iter()
                .filter(|f| f.kind == FileKind::Music)
                .collect();
            let (_, outcome) = locked.add_user_file(&songs, &path)?;
            let (name, result) = added(&outcome);
            Ok(json!({ "name": name, "result": result }))
        }
        Command::On { ids } => set(session, &ids, true, warnings),
        Command::Off { ids } => set(session, &ids, false, warnings),
        Command::Move { ids, to } => {
            let mut locked = prepare(session, warnings)?;
            let files = find(&locked, &ids)?;
            if files.iter().any(|f| f.kind != FileKind::Music) {
                return Err(Failure::new("only songs can be moved"));
            }
            Ok(pilots::result(
                "moved",
                locked.move_music(&files, to.into())?,
            ))
        }
        Command::Delete { ids, yes } => {
            let mut locked = prepare(session, warnings)?;
            let files = find(&locked, &ids)?;
            if !yes {
                let mut paths = Vec::new();
                for file in &files {
                    let dropbox = locked
                        .shelf(file.kind, file.place)
                        .ok_or(ndiv_mod_manager::Error::GameNotFound)?;
                    paths.extend(dropbox.files(&file.name)?);
                }
                return Err(Failure::with(
                    "this deletes files for good; pass --yes",
                    "would_delete",
                    json!(paths),
                ));
            }
            Ok(pilots::result("deleted", locked.delete_user_files(&files)?))
        }
    }
}
