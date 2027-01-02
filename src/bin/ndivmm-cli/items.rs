//! A mod's guns and shields, and its patches of the game's: what is in them, what they score, and
//! changing them.

use std::collections::BTreeMap;
use std::sync::Arc;

use clap::Subcommand;
use ndiv_mod_manager::conflict::{self, ConflictKind, Outcome};
use ndiv_mod_manager::equipment::{
    self, Backup, CALIBRE_CHARS, Document, HOLD_POINTS, ItemRef, Kind, MODES, MUZZLE2,
    PendingFiles, STATS,
};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::manifest::ManifestEdit;
use ndiv_mod_manager::score;
use ndiv_mod_manager::session::{Locked, Session};
use ndiv_mod_manager::store::StoreMod;
use serde_json::{Map, Value, json};

use crate::forms;
use crate::mods::{find, scan};
use crate::settings::{NoseArg, Settings};
use crate::{Failure, MAX_NAME_CHARS, Output, cut, prepare};

#[derive(Subcommand)]
pub enum Command {
    /// The files of a mod that can be edited here, guns and shields with their balance scores.
    /// `not_editable` names the mod's other files, which these commands cannot edit. `remove`
    /// takes the `removable` ones, every patch and every research tree
    List { id: String },
    /// One item's file, the values the game will use, and the ranges the game allows. For a patch
    /// of a gun or shield, `changes` has each value it sets with the game's own beside it
    Show {
        id: String,
        /// The item's file name without .json (a custom TSF's folder), or KIND:NAME such as
        /// gun:rifle, or its path in the mod
        item: String,
    },
    /// Change values in an item's file, as KEY=VALUE. An empty VALUE leaves it to the game, and
    /// takes the change out of a patch.
    ///
    /// Keys: name, about; a gun's stats (see `show`), calibre, two_hand, modes (AUTO,SEMI,BURST),
    /// scope (2,4), point.two_palm, point.two_support, point.two_butt, point.muzzle2 (x,y,z),
    /// sound.fire and sound.reload (a game sound's name, a .ogg, .wav or .mp3 file, or a res://
    /// path to a sound the mod already has); a shield's style (plates or edged), plates,
    /// block_lift.
    ///
    /// A gun's projectile: projectile.kind (round, explosive, beam, missile), then by kind
    /// projectile.speed, .gravity, .pierce, .radius, .damage, .falloff (0 to 1), .range, .width,
    /// .accel, .launch_speed, .turn, .fuel, .arm, .smoke (true or false), .tracer.width,
    /// .tracer.length, .tracer.color (#rrggbb or r,g,b), .model (a .glb, .gltf or .tscn file, see
    /// --nose), .model_scale.
    ///
    /// A missile gun's lock-on: lock.time_s, lock.max_locks, lock.per_target, lock.drop_s,
    /// lock.tones, lock.priority (tsf,destroyer,grappler,laser,tank,warrior), projectile.lock_range,
    /// projectile.lock_cone.
    ///
    /// A gun's pylon mounting: pylon (true or false), then pylon.offset (x,y,z), pylon.rot
    /// (x,y,z), pylon.scale.
    ///
    /// A gun's or shield's place in the hangar: drag, issued (true or false), picker (one_handed,
    /// two_handed, blade, shield, other), requires_tech (a research id).
    ///
    /// The other kinds of file have their own keys, which `show` lists as "fields", with the
    /// range of each. A name can be given as KIND:NAME, such as rack:pod.
    ///
    /// A rack: name, about, missiles, salvo, salvo_gap, muzzle (x,y,z), model (a .glb, .gltf or
    /// .tscn file), and a gun's projectile, lock and hangar keys.
    ///
    /// A machine: armour.PART, move.NAME, flight.drag_fwd, flight.drag_side. pauldron_mounts.left
    /// and .right (true or false), with .offset and .rot (x,y,z). aux_pylons.left and .right (true
    /// or false), with .part (torso, hips), .offset, .rot, .reach, .stow_deg, .yaw and .pitch
    /// (low,high), .fcs. pylon_fcs (an aim profile, or left,right). An empty pauldron_mounts,
    /// aux_pylons or pylon_fcs takes the whole key out. A patch refuses an empty value for one
    /// side's key.
    ///
    /// A custom TSF (tsf:NAME): a machine's keys, nozzle.mirror (right, left, false),
    /// nozzle.r.NAME and nozzle.l.NAME, cockpit (hide), cockpit_offset (x,y,z), cockpit_voice,
    /// requires_tech. While one exhaust mirrors the other, either name changes the one in the file.
    ///
    /// Aim profiles (fcs:pylon_fcs): profiles.ID (true adds one, false removes it), then
    /// profiles.ID.NAME, profiles.ID.score.CLASS and profiles.ID.range.CLASS. ID can be standard.
    ///
    /// A patch of the BETA classes (beta:beta_kinds): kinds.CLASS.NAME, in the file's units.
    ///
    /// A patch of the pilot classes (pilots:pilot_ranks): CLASS.skill.NAME and CLASS.melee.NAME,
    /// such as VETERAN.melee.parry=0.5; a span is min,max.
    ///
    /// A patch of the servo strain (strain:servo_strain): the bar's NAME, moves.ID.strain and
    /// moves.ID.joints (arms, legs, both, none).
    ///
    /// A research tree (research:NAME): name, desc, add (points or node, which picks the id),
    /// currencies.ID (false removes), currencies.ID.NAME, earn.ID.NAME, nodes.ID (false removes),
    /// nodes.ID.name, .desc, .cost.POINTS, .requires (node ids) and .unlocks (such as
    /// gun:rifle,machine:f15; `show` lists them as "lockables"). An unlock is written to the
    /// item's requires_tech in the same save. `restore` puts back only the tree.
    #[command(verbatim_doc_comment)]
    Set {
        id: String,
        /// The item, as `show` takes it
        item: String,
        #[arg(required = true)]
        changes: Vec<String>,
        /// Also set the mod's author
        #[arg(long)]
        author: Option<String>,
        /// Write values outside the ranges the game allows
        #[arg(long)]
        force: bool,
        /// Which way the nose of the model given as projectile.model points [default: forward]
        #[arg(long)]
        nose: Option<NoseArg>,
    },
    /// Put an item back to what it was before the manager's edits
    Restore {
        id: String,
        /// The item, as `show` takes it
        item: String,
    },
    /// Delete a patch or a research tree from a mod
    Remove {
        id: String,
        /// The file's name without .json, or KIND:NAME with the kind from `list`, or its path in
        /// the mod
        item: String,
        #[arg(long)]
        yes: bool,
    },
    /// Make an edited item's present values the ones that `restore` goes back to
    OverwriteDefaults {
        id: String,
        item: String,
        #[arg(long)]
        yes: bool,
    },
    /// Add an empty patch of a game file to a mod
    Patch {
        id: String,
        /// The game file, such as data/equipment/guns/NAME.json
        target: String,
    },
    /// Add an empty research tree to a mod
    Tree { id: String },
}

pub fn limits(session: &Session) -> Option<Limits> {
    Limits::for_game(session.config.game_dir.as_deref()?)
}

/// The kind as `items` names it, in `list` and in KIND:NAME.
fn word(item: &ItemRef) -> &'static str {
    match item.kind {
        Kind::Gun => "gun",
        Kind::Shield => "shield",
        _ => forms::word(item),
    }
}

/// The items this command can edit, guns and shields whole or patched and what `forms` handles,
/// and then the mod's others.
fn split_items(m: &StoreMod) -> Result<(Vec<ItemRef>, Vec<ItemRef>), Failure> {
    let items = equipment::items(m)?;
    Ok(items
        .into_iter()
        .partition(|i| matches!(i.kind, Kind::Gun | Kind::Shield) || forms::handles(i)))
}

pub fn the_mod(
    session: &Session,
    id: &str,
    warnings: &mut Vec<String>,
) -> Result<StoreMod, Failure> {
    let mods = scan(session, warnings)?;
    Ok(find(&mods, &[id.to_owned()])?[0].clone())
}

pub fn the_item(m: &StoreMod, name: &str) -> Result<ItemRef, Failure> {
    one_of(&split_items(m)?.0, name)
}

/// As `the_item`, but of everything in the Mod Editor that may have a model.
pub fn the_item_with_model(m: &StoreMod, name: &str) -> Result<ItemRef, Failure> {
    let mut items = equipment::items(m)?;
    items.retain(ItemRef::may_have_model);
    one_of(&items, name)
}

/// The one of `items` that `name` stands for: its file name, its kind and file name, or its path.
fn one_of(items: &[ItemRef], name: &str) -> Result<ItemRef, Failure> {
    let with_kind = |i: &ItemRef| format!("{}:{}", word(i), i.id());
    let matching: Vec<&ItemRef> = items
        .iter()
        .filter(|i| i.id() == name || i.rel == name || with_kind(i) == name)
        .collect();
    // A name that stands for this item alone: a mod can hold a gun and a patch of its namesake.
    let named = |i: &ItemRef| {
        let name = with_kind(i);
        if items.iter().filter(|o| with_kind(o) == name).count() > 1 {
            i.rel.clone()
        } else {
            name
        }
    };
    match matching.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(Failure::with(
            format!("no such item: {name}"),
            "items",
            json!(items.iter().map(named).collect::<Vec<_>>()),
        )),
        many => Err(Failure::with(
            format!("more than one item is called {name}"),
            "items",
            json!(many.iter().map(|i| named(i)).collect::<Vec<_>>()),
        )),
    }
}

/// The modding kit's copies of the game's files, which a patch is read on.
type GameFiles = BTreeMap<String, Arc<Map<String, Value>>>;

pub fn game_files(session: &Session) -> GameFiles {
    let game_dir = session.config.game_dir.as_deref();
    game_dir.map(equipment::game_files).unwrap_or_default()
}

fn read(games: &GameFiles, m: &StoreMod, item: &ItemRef) -> Result<(Vec<u8>, Document), Failure> {
    let bytes = equipment::read(m, &item.rel)?;
    let game = games.get(item.target()).filter(|_| item.is_patch());
    let doc = match game {
        Some(game) => Document::patched(game.clone(), &bytes),
        None => Document::parse(&bytes),
    };
    let doc = doc.map_err(|e| Failure::new(format!("{}: {e}", item.rel)))?;
    Ok((bytes, doc))
}

/// An edited item's file, and what it was before the manager's edits.
fn edited(session: &Session, m: &StoreMod, item: &ItemRef) -> Result<(Vec<u8>, Vec<u8>), Failure> {
    let current = equipment::read(m, &item.rel)?;
    match session.backups().state(item, &current) {
        Backup::Edited { original } => Ok((current, original)),
        _ => Err(Failure::new(
            "there is no earlier version: the manager has not edited this file, or the mod has been rebuilt since",
        )),
    }
}

/// Why a patch could not be read on the game's file; `None` when it was. Without that file the
/// values it leaves alone are not known.
fn not_laid(games: &GameFiles, item: &ItemRef, doc: &Document) -> Option<String> {
    if item.is_patch() == doc.is_patch() {
        return None;
    }
    let why = if games.contains_key(item.target()) {
        "this patch merges records by id".to_owned()
    } else {
        format!("the modding kit has no copy of {}", item.target())
    };
    Some(format!(
        "{why}, so the patch can only be shown, restored or removed"
    ))
}

/// As `read`, but refuses a patch that could not be read on the game's file.
pub fn open(
    games: &GameFiles,
    m: &StoreMod,
    item: &ItemRef,
) -> Result<(Vec<u8>, Document), Failure> {
    let (bytes, doc) = read(games, m, item)?;
    match not_laid(games, item, &doc) {
        Some(why) => Err(Failure::new(why)),
        None => Ok((bytes, doc)),
    }
}

/// Every value in `patch`, by its path in the file, with the game's own beside it when `doc` was
/// read on the game's file. A `null` value is one the patch takes out, and a `null` of the game's
/// is one its file leaves out.
fn changes(doc: &Document, patch: &Value) -> Vec<Value> {
    fn walk<'a>(doc: &Document, value: &'a Value, path: &mut Vec<&'a str>, found: &mut Vec<Value>) {
        if let Value::Object(map) = value {
            for (key, value) in map {
                path.push(key);
                walk(doc, value, path, found);
                path.pop();
            }
            return;
        }
        let mut change = json!({ "key": path.join("."), "value": value });
        if doc.is_patch() {
            change["game"] = json!(doc.game_value(path));
        }
        found.push(change);
    }
    let mut found = Vec::new();
    walk(doc, patch, &mut Vec::new(), &mut found);
    found
}

fn show(
    session: &Session,
    games: &GameFiles,
    m: &StoreMod,
    item: &ItemRef,
    warnings: &mut Vec<String>,
) -> Output {
    if forms::handles(item) {
        return forms::show(session, m, item);
    }
    let (bytes, doc) = read(games, m, item)?;
    let unknown = not_laid(games, item, &doc);
    let known = unknown.is_none();
    warnings.extend(unknown);
    let limits = limits(session);
    let mut stats = Map::new();
    if item.kind == Kind::Gun {
        for spec in STATS {
            let range = limits.as_ref().map(|l| l.stat(spec.key));
            stats.insert(
                spec.key.into(),
                json!({
                    "in_file": doc.stat(spec.key).filter(|_| doc.is_set(&["stats", spec.key])),
                    "in_game": known.then(|| doc.effective(spec.key, limits.as_ref())),
                    "min": range.map(|r| r.min),
                    "max": range.map(|r| r.max),
                }),
            );
        }
    }
    let file: Value = serde_json::from_slice(&doc.to_bytes()).map_err(Failure::new)?;
    Ok(json!({
        "mod": m.manifest.id,
        "item": item.id(),
        "kind": word(item),
        "path": item.rel,
        "patch": item.is_patch(),
        "score": known.then(|| score::score(&doc, item.kind, limits.as_ref())),
        "edited": matches!(session.backups().state(item, &bytes), Backup::Edited { .. }),
        "stats": (item.kind == Kind::Gun).then_some(stats),
        "plates_range": limits
            .as_ref()
            .filter(|_| item.kind == Kind::Shield)
            .map(|l| [*l.plates.start(), *l.plates.end()]),
        "changes": item.is_patch().then(|| changes(&doc, &file)),
        "file": file,
    }))
}

pub fn numbers(value: &str) -> Result<Vec<f64>, Failure> {
    value
        .split(',')
        .map(|v| {
            v.trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| Failure::new(format!("{v:?} is not a number")))
        })
        .collect()
}

pub fn number(value: &str) -> Result<f64, Failure> {
    match numbers(value)?.as_slice() {
        [one] => Ok(*one),
        _ => Err(Failure::new(format!("{value:?} is not one number"))),
    }
}

pub fn within(key: &str, value: f64, min: f64, max: f64, force: bool) -> Result<(), Failure> {
    if force || (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(Failure::new(format!(
            "{key} must be {min} to {max}, not {value}; --force writes it anyway"
        )))
    }
}

/// Where a key that `change` itself handles is in the file; `None` for one it refuses.
fn path_of(key: &str, gun: bool, force: bool) -> Option<Vec<&str>> {
    match key {
        "name" | "about" => Some(vec![key]),
        "calibre" | "modes" | "scope" if gun => Some(vec![key]),
        "two_hand" if gun => Some(vec!["points", key]),
        "style" | "plates" | "block_lift" if !gun => Some(vec![key]),
        _ => match key.split_once('.') {
            Some(("point", point)) => (gun && is_point(point)).then(|| vec!["points", point]),
            Some(("sound", sound)) => {
                (force || SOUND_KEYS.contains(&sound)).then(|| vec!["sounds", sound])
            }
            _ => (gun && STATS.iter().any(|s| s.key == key)).then(|| vec!["stats", key]),
        },
    }
}

fn is_point(key: &str) -> bool {
    key == MUZZLE2 || HOLD_POINTS.iter().any(|spec| spec.key == key)
}

/// Makes one `KEY=VALUE` change to `doc`.
fn change(doc: &mut Document, change: &str, settings: &mut Settings) -> Result<(), Failure> {
    let (key, value) = change
        .split_once('=')
        .ok_or_else(|| Failure::new(format!("{change:?} is not KEY=VALUE")))?;
    let value = value.trim();
    if settings.change(doc, key, value)? {
        return Ok(());
    }
    let (item_kind, limits, force) = (settings.kind, settings.limits, settings.force);
    let set = (!value.is_empty()).then_some(value);
    let gun = item_kind == Kind::Gun;
    if set.is_none()
        && doc.is_patch()
        && let Some(path) = path_of(key, gun, force)
    {
        doc.reset(&path);
        return Ok(());
    }
    match key {
        "name" | "about" => doc.set_text(key, value),
        "calibre" if gun => {
            if value.chars().count() > CALIBRE_CHARS && !force {
                return Err(Failure::new(format!(
                    "calibre is at most {CALIBRE_CHARS} characters"
                )));
            }
            doc.set_calibre(value);
        }
        "two_hand" if gun => doc.set_two_hand(
            value
                .parse()
                .map_err(|_| Failure::new("two_hand is true or false"))?,
        ),
        "modes" if gun => {
            let mut modes: Option<Vec<String>> =
                set.map(|v| v.split(',').map(|m| m.trim().to_uppercase()).collect());
            if let Some(bad) = modes
                .iter()
                .flatten()
                .find(|m| !MODES.contains(&m.as_str()))
            {
                return Err(Failure::new(format!("{bad:?} is not one of {MODES:?}")));
            }
            // The window writes them in the kit's order.
            if let Some(modes) = modes.as_mut().filter(|_| doc.is_patch()) {
                let known =
                    limits.map_or_else(|| MODES.map(str::to_owned).to_vec(), |l| l.modes.clone());
                modes.sort_by_key(|mode| known.iter().position(|m| m == mode));
            }
            doc.set_modes(modes);
            doc.drop_default(&["modes"], |two_hand| {
                Document::default_modes_for(two_hand, limits)
            });
        }
        "scope" if gun => {
            let levels = set.map(numbers).transpose()?;
            if let (Some(levels), Some(l)) = (&levels, limits) {
                if levels.len() > l.scope_levels && !force {
                    return Err(Failure::new(format!(
                        "scope has at most {} levels",
                        l.scope_levels
                    )));
                }
                for level in levels {
                    within("scope", *level, *l.scope.start(), *l.scope.end(), force)?;
                }
            }
            doc.set_scope(levels);
        }
        "style" if !gun => {
            if !["plates", "edged"].contains(&value) && !force {
                return Err(Failure::new("style is plates or edged"));
            }
            doc.set_text("style", value);
        }
        "plates" if !gun => {
            let plates: i64 = value
                .parse()
                .map_err(|_| Failure::new("plates is a whole number"))?;
            if let Some(l) = limits {
                let (min, max) = (*l.plates.start(), *l.plates.end());
                within("plates", plates as f64, min as f64, max as f64, force)?;
            }
            doc.set_integer("plates", plates);
            if let Some(l) = limits {
                doc.drop_default(&["plates"], |_| l.plates_default);
            }
        }
        "block_lift" if !gun => doc.set_float("block_lift", number(value)?),
        _ => {
            if let Some(point) = key.strip_prefix("point.").filter(|_| gun) {
                if !is_point(point) {
                    return Err(Failure::new(format!("no such point: {point}")));
                }
                let at = match set.map(numbers).transpose()?.as_deref() {
                    None => None,
                    Some([x, y, z]) => Some([*x, *y, *z]),
                    Some(_) => return Err(Failure::new("a point is x,y,z")),
                };
                doc.set_point(point, at);
            } else if let Some(spec) = STATS.iter().find(|s| s.key == key).filter(|_| gun) {
                let value = set.map(number).transpose()?;
                if let (Some(value), Some(l)) = (value, limits) {
                    let range = l.stat(spec.key);
                    within(key, value, range.min, range.max, force)?;
                }
                doc.set_stat(spec, value);
                if let Some(l) = limits {
                    let limit = l.stat(spec.key);
                    doc.drop_default(&["stats", spec.key], |two_hand| limit.default_for(two_hand));
                }
            } else {
                return Err(Failure::new(format!(
                    "a {} has no setting {key:?}; see `items set --help`",
                    if gun { "gun" } else { "shield" }
                )));
            }
        }
    }
    Ok(())
}

pub fn run(session: &mut Session, command: Command, warnings: &mut Vec<String>) -> Output {
    match command {
        Command::List { id } => {
            let m = the_mod(session, &id, warnings)?;
            let limits = limits(session);
            let games = game_files(session);
            let (items, others) = split_items(&m)?;
            let items: Vec<Value> = items
                .iter()
                .map(|item| {
                    if forms::handles(item) {
                        return forms::summary(&m, item);
                    }
                    let mut listed = json!({
                        "item": item.id(),
                        "kind": word(item),
                        "path": item.rel,
                        "patch": item.is_patch(),
                    });
                    match open(&games, &m, item) {
                        Ok((_, doc)) => {
                            listed["name"] = json!(cut(doc.text("name"), MAX_NAME_CHARS));
                            listed["score"] = json!(score::score(&doc, item.kind, limits.as_ref()));
                        }
                        Err(Failure(error)) => listed["error"] = error["error"].clone(),
                    }
                    listed
                })
                .collect();
            let others: Vec<Value> = others
                .iter()
                .map(|item| {
                    json!({
                        "path": item.rel,
                        "kind": word(item),
                        "patch": item.is_patch(),
                        "removable": equipment::removable(item),
                    })
                })
                .collect();
            Ok(json!({ "mod": id, "items": items, "not_editable": others }))
        }
        Command::Show { id, item } => {
            let m = the_mod(session, &id, warnings)?;
            let item = the_item(&m, &item)?;
            show(session, &game_files(session), &m, &item, warnings)
        }
        Command::Set {
            id,
            item,
            changes,
            author,
            force,
            nose,
        } => {
            let locked = prepare(session, warnings)?;
            let m = the_mod(&locked, &id, warnings)?;
            let item = the_item(&m, &item)?;
            if forms::handles(&item) {
                let asked = forms::Changes {
                    changes: &changes,
                    author,
                    force,
                    nose: nose.map(Into::into),
                };
                return forms::set(&locked, &m, &item, asked, warnings);
            }
            let games = game_files(&locked);
            let (opened, mut doc) = open(&games, &m, &item)?;
            let limits = limits(&locked);
            if limits.is_none() {
                warnings.push(
                    "the modding kit could not be read, so ranges and sound names are not checked"
                        .into(),
                );
            }
            if nose.is_some()
                && !changes
                    .iter()
                    .any(|c| c.starts_with("projectile.model=") && !c.ends_with('='))
            {
                return Err(Failure::new("--nose goes with projectile.model=FILE"));
            }
            let mods = scan(&locked, &mut Vec::new())?;
            let mut settings = Settings {
                m: &m,
                kind: item.kind,
                limits: limits.as_ref(),
                game_dir: locked.config.game_dir.as_deref(),
                research: mods.iter().flat_map(equipment::research_unlocks).collect(),
                nose: nose.map(Into::into),
                force,
                files: PendingFiles::new(),
            };
            for one in &changes {
                change(&mut doc, one, &mut settings)?;
            }
            let new = doc.to_bytes();
            let file = Some((opened.as_slice(), new.as_slice(), &settings.files));
            let edit = author.map(|author| ManifestEdit {
                author: Some(author),
                requires: None,
            });
            locked.write_item(&m, &item, file, edit.as_ref())?;
            show(&locked, &games, &m, &item, warnings)
        }
        Command::Restore { id, item } => {
            let locked = prepare(session, warnings)?;
            let m = the_mod(&locked, &id, warnings)?;
            let item = the_item(&m, &item)?;
            let (current, original) = edited(&locked, &m, &item)?;
            let sounds = Default::default();
            let file = Some((current.as_slice(), original.as_slice(), &sounds));
            locked.write_item(&m, &item, file, None)?;
            show(&locked, &game_files(&locked), &m, &item, warnings)
        }
        Command::Remove { id, item, yes } => {
            let locked = prepare(session, warnings)?;
            let m = the_mod(&locked, &id, warnings)?;
            let item = one_of(&equipment::items(&m)?, &item)?;
            if !equipment::removable(&item) {
                return Err(Failure::new(format!(
                    "{} is the mod's own; only a patch or a research tree can be removed",
                    item.rel
                )));
            }
            if !yes {
                return Err(Failure::with(
                    "this deletes the file for good; pass --yes",
                    "would_delete",
                    json!([item.rel]),
                ));
            }
            locked.remove_item(&m, &item)?;
            Ok(json!({ "mod": id, "removed": item.rel }))
        }
        Command::OverwriteDefaults { id, item, yes } => {
            let locked = prepare(session, warnings)?;
            let m = the_mod(&locked, &id, warnings)?;
            let item = the_item(&m, &item)?;
            edited(&locked, &m, &item)?;
            if !yes {
                return Err(Failure::new(
                    "this forgets what the item was before the manager's edits; pass --yes",
                ));
            }
            locked.backups().make_default(&item)?;
            show(&locked, &game_files(&locked), &m, &item, warnings)
        }
        Command::Patch { id, target } => {
            let locked = prepare(session, warnings)?;
            add_patch(&locked, &id, &target, warnings)
        }
        Command::Tree { id } => {
            let locked = prepare(session, warnings)?;
            add_tree(&locked, &id, warnings)
        }
    }
}

fn add_patch(locked: &Locked, id: &str, target: &str, warnings: &mut Vec<String>) -> Output {
    let m = the_mod(locked, id, warnings)?;
    let offered = equipment::patch_targets(&game_files(locked));
    if !offered.contains(target) {
        return Err(Failure::with(
            format!("the game has no file to patch at {target}"),
            "targets",
            json!(offered),
        ));
    }
    let has_it = equipment::items(&m)?
        .iter()
        .any(|i| i.target().eq_ignore_ascii_case(target));
    if has_it {
        return Err(Failure::new(format!(
            "{id} already has a file for {target}"
        )));
    }
    let item = locked.add_patch(&m, target)?;
    Ok(json!({ "mod": id, "path": item.rel }))
}

fn add_tree(locked: &Locked, id: &str, warnings: &mut Vec<String>) -> Output {
    let m = the_mod(locked, id, warnings)?;
    let has_tree = equipment::items(&m)?
        .iter()
        .any(|i| i.kind == Kind::Research);
    if has_tree {
        return Err(Failure::new(format!("{id} already has a research tree")));
    }
    let item = locked.add_tree(&m)?;
    Ok(json!({ "mod": id, "path": item.rel }))
}

pub fn conflicts(session: &Session, warnings: &mut Vec<String>) -> Output {
    let mods = scan(session, warnings)?;
    let on: Vec<&StoreMod> = mods
        .iter()
        .filter(|m| session.enabled().contains(&m.manifest.id))
        .collect();
    let switches = game::mod_switches(&game::settings_text());
    let mut found = conflict::analyze(&on, &switches)?;
    conflict::name_items(&mut found, &on, session.config.game_dir.as_deref());
    let order = session.load_order(&mods);
    let outcome = |o: Option<Outcome>| {
        o.map(|o| match o {
            Outcome::Used => "used",
            Outcome::Overwritten => "overwritten",
            Outcome::PartlyOverwritten => "partly_overwritten",
        })
    };
    let listed: Vec<Value> = found
        .iter()
        .map(|c| {
            let whole = c.mod_ids.iter().map(|id| (id.as_str(), None));
            let sides: Vec<Value> = conflict::outcomes(whole, &order)
                .into_iter()
                .map(|(id, _, o)| json!({ "mod": id, "outcome": outcome(o) }))
                .collect();
            let keys: Vec<Value> = c
                .keys
                .iter()
                .map(|k| {
                    let changes = k.changes.iter().map(|(id, c)| (id.as_str(), Some(c)));
                    let sides: Vec<Value> = conflict::outcomes(changes, &order)
                        .into_iter()
                        .map(|(id, _, o)| json!({ "mod": id, "outcome": outcome(o) }))
                        .collect();
                    json!({ "key": k.key, "entry": k.entry, "mods": sides })
                })
                .collect();
            json!({
                "path": c.path,
                "name": c.name,
                "kind": match c.kind {
                    ConflictKind::GameFile => "game_file",
                    ConflictKind::ImportCache => "import_cache",
                    ConflictKind::Patch => "patch",
                },
                "mods": sides,
                "keys": keys,
            })
        })
        .collect();
    Ok(json!({ "conflicts": listed }))
}

/// The sounds the game reads from an item.
pub const SOUND_KEYS: [&str; 2] = ["fire", "reload"];
