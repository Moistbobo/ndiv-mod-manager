//! Contact sheets: nine views of a model and its statistics, as the window draws them.

use std::path::PathBuf;

use clap::Subcommand;
use ndiv_mod_manager::equipment;
use ndiv_mod_manager::item_name;
use ndiv_mod_manager::model::Source;
use ndiv_mod_manager::render::{self, Fingerprint, GenerateError, SheetKey, SheetRequest};
use ndiv_mod_manager::session::Session;
use serde_json::json;

use crate::{Failure, Output, items, pilots};

#[derive(Subcommand)]
pub enum Command {
    /// A custom pilot's model
    Pilot {
        name: String,
        /// Where to write the JPG
        #[arg(long)]
        out: PathBuf,
        /// Write over a file already there
        #[arg(long)]
        force: bool,
    },
    /// The model of a gun, shield, pauldron rack or custom machine
    Item {
        id: String,
        /// The item's file name without .json, or gun:, shield:, rack: or machine: and its name. A
        /// custom machine goes by its folder, and a patch also by its path in the mod
        item: String,
        #[arg(long)]
        out: PathBuf,
        /// Write over a file already there
        #[arg(long)]
        force: bool,
    },
}

/// Ends the path in `.jpg`, so that a slip cannot write over a model or a settings file.
fn jpg_path(mut path: PathBuf) -> PathBuf {
    let is_jpg = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    if !is_jpg {
        path.as_mut_os_string().push(".jpg");
    }
    path
}

fn draw(key: SheetKey, label: &str, source: Source, out: PathBuf, force: bool) -> Output {
    let out = jpg_path(out);
    if !force && out.symlink_metadata().is_ok() {
        return Err(Failure::new(format!(
            "{} is already there; --force writes over it",
            out.display()
        )));
    }
    let (device, queue) = render::headless_gpu()
        .ok_or_else(|| Failure::new("no graphics adapter can draw the sheet"))?;
    let request = SheetRequest {
        key,
        label: label.to_owned(),
        fingerprint: Fingerprint::of(&source),
        source,
    };
    let sheet = render::generate(device, queue, &request, |_| {}, || false).map_err(|e| {
        Failure::new(match e {
            GenerateError::Failed(why) => why,
            GenerateError::Cancelled => "cancelled".into(),
        })
    })?;
    std::fs::write(&out, sheet.jpg).map_err(|e| Failure::new(format!("{}: {e}", out.display())))?;
    Ok(json!({ "sheet": out }))
}

pub fn run(session: &Session, command: Command, warnings: &mut Vec<String>) -> Output {
    match command {
        Command::Pilot { name, out, force } => {
            let pilot = pilots::find(session, &[name])?.remove(0);
            let model = pilot
                .model()
                .ok_or_else(|| Failure::new("this pilot has no model file"))?;
            let key = SheetKey::Pilot(pilot.name.to_lowercase());
            draw(key, &pilot.name, Source::File(model), out, force)
        }
        Command::Item {
            id,
            item,
            out,
            force,
        } => {
            let m = items::the_mod(session, &id, warnings)?;
            let item = items::the_item_with_model(&m, &item)?;
            // A patch that the game's file cannot be laid under says why here.
            if item.is_patch() {
                items::open(&items::game_files(session), &m, &item)?;
            }
            let bytes = equipment::read(&m, &item.rel)?;
            let game_dir = session.config.game_dir.as_deref();
            let game_files = game_dir.map(equipment::game_files).unwrap_or_default();
            let doc = equipment::parse_item(&item, &bytes, &game_files).map_err(Failure::new)?;
            let source = equipment::item_model(&m, &item, &doc, game_dir)?.ok_or_else(|| {
                Failure::new("neither the mod nor the modding kit has this item's .glb")
            })?;
            let name = if item.is_patch() {
                item_name::names(&[item.target()], &[&m], game_dir).remove(0)
            } else {
                Some(doc.text("name").to_owned())
            };
            let label = name.filter(|name| !name.is_empty());
            let label = label.as_deref().unwrap_or(item.id());
            draw(SheetKey::item(&item), label, source, out, force)
        }
    }
}
