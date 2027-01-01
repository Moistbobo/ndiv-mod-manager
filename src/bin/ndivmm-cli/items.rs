//! A mod's guns and shields: what is in them, what they score, and changing them.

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
    /// The files of a mod that can be edited here, guns and shields with their balance scores
    List { id: String },
    /// One item's file, the values the game will use, and the ranges the game allows
    Show {
        id: String,
        /// The item's file name without .json (a custom TSF's folder), or KIND:NAME such as gun:rifle, or its path in the mod
        item: String,
    },
    /// Change values in an item's file, as KEY=VALUE. An empty VALUE leaves it to the game.
    ///
    /// Keys: name, about; a gun's stats (see `show`), calibre, two_hand, modes (AUTO,SEMI,BURST),
    /// scope (2,4), point.two_palm, point.two_support, point.two_butt, point.muzzle2 (x,y,z),
    /// sound.NAME; a shield's style (plates or edged), plates, block_lift.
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
    /// aux_pylons or pylon_fcs takes the whole key out.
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
    Restore { id: String, item: String },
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

fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Gun => "gun",
        Kind::Shield => "shield",
        _ => "other",
    }
}

fn word(item: &ItemRef) -> &'static str {
    match item.kind {
        Kind::Gun | Kind::Shield => kind(item.kind),
        _ => forms::word(item),
    }
}

/// The items this command works on: whole guns and shields, not their patches, and what `forms`
/// handles.
fn editable(m: &StoreMod) -> Result<Vec<ItemRef>, Failure> {
    let mut items = equipment::items(m)?;
    items.retain(|i| match i.kind {
        Kind::Gun | Kind::Shield => !i.is_patch(),
        _ => forms::handles(i),
    });
    Ok(items)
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
    let items = editable(m)?;
    let matching: Vec<&ItemRef> = items
        .iter()
        .filter(|i| i.rel == name || i.id() == name || format!("{}:{}", word(i), i.id()) == name)
        .collect();
    let named = |i: &ItemRef| format!("{}:{}", word(i), i.id());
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
            // A whole file and a patch of the same name are told apart by their paths.
            json!(
                many.iter()
                    .map(|i| {
                        let shared = many.iter().filter(|o| named(o) == named(i)).count() > 1;
                        if shared { i.rel.clone() } else { named(i) }
                    })
                    .collect::<Vec<_>>()
            ),
        )),
    }
}

fn read(m: &StoreMod, item: &ItemRef) -> Result<(Vec<u8>, Document), Failure> {
    let bytes = equipment::read(m, &item.rel)?;
    let doc = Document::parse(&bytes).map_err(|e| Failure::new(format!("{}: {e}", item.rel)))?;
    Ok((bytes, doc))
}

fn show(session: &Session, m: &StoreMod, item: &ItemRef) -> Output {
    if forms::handles(item) {
        return forms::show(session, m, item);
    }
    let (bytes, doc) = read(m, item)?;
    let limits = limits(session);
    let mut stats = Map::new();
    if item.kind == Kind::Gun {
        for spec in STATS {
            let range = limits.as_ref().map(|l| l.stat(spec.key));
            stats.insert(
                spec.key.into(),
                json!({
                    "in_file": doc.stat(spec.key),
                    "in_game": doc.effective(spec.key, limits.as_ref()),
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
        "kind": kind(item.kind),
        "path": item.rel,
        "score": score::score(&doc, item.kind, limits.as_ref()),
        "edited": matches!(session.backups().state(item, &bytes), Backup::Edited { .. }),
        "stats": (item.kind == Kind::Gun).then_some(stats),
        "plates_range": limits
            .as_ref()
            .filter(|_| item.kind == Kind::Shield)
            .map(|l| [*l.plates.start(), *l.plates.end()]),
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
            let modes: Option<Vec<String>> =
                set.map(|v| v.split(',').map(|m| m.trim().to_uppercase()).collect());
            if let Some(bad) = modes
                .iter()
                .flatten()
                .find(|m| !MODES.contains(&m.as_str()))
            {
                return Err(Failure::new(format!("{bad:?} is not one of {MODES:?}")));
            }
            doc.set_modes(modes);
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
        }
        "block_lift" if !gun => doc.set_float("block_lift", number(value)?),
        _ => {
            if let Some(point) = key.strip_prefix("point.").filter(|_| gun) {
                let known = point == MUZZLE2 || HOLD_POINTS.iter().any(|spec| spec.key == point);
                if !known {
                    return Err(Failure::new(format!("no such point: {point}")));
                }
                let at = match set.map(numbers).transpose()?.as_deref() {
                    None => None,
                    Some([x, y, z]) => Some([*x, *y, *z]),
                    Some(_) => return Err(Failure::new("a point is x,y,z")),
                };
                doc.set_point(point, at);
            } else if let Some(sound) = key.strip_prefix("sound.") {
                if !SOUND_KEYS.contains(&sound) && !force {
                    return Err(Failure::new(format!("a sound is one of {SOUND_KEYS:?}")));
                }
                doc.set_sound(sound, value);
            } else if let Some(spec) = STATS.iter().find(|s| s.key == key).filter(|_| gun) {
                let value = set.map(number).transpose()?;
                if let (Some(value), Some(l)) = (value, limits) {
                    let range = l.stat(spec.key);
                    within(key, value, range.min, range.max, force)?;
                }
                doc.set_stat(spec, value);
            } else {
                return Err(Failure::new(format!(
                    "a {} has no setting {key:?}; see `items set --help`",
                    kind(item_kind)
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
            let items: Vec<Value> = editable(&m)?
                .iter()
                .map(|item| match read(&m, item) {
                    _ if forms::handles(item) => forms::summary(&m, item),
                    Ok((_, doc)) => json!({
                        "item": item.id(),
                        "kind": kind(item.kind),
                        "name": cut(doc.text("name"), MAX_NAME_CHARS),
                        "score": score::score(&doc, item.kind, limits.as_ref()),
                    }),
                    Err(Failure(error)) => json!({
                        "item": item.id(),
                        "kind": kind(item.kind),
                        "error": error["error"],
                    }),
                })
                .collect();
            Ok(json!({ "mod": id, "items": items }))
        }
        Command::Show { id, item } => {
            let m = the_mod(session, &id, warnings)?;
            show(session, &m, &the_item(&m, &item)?)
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
            let (opened, mut doc) = read(&m, &item)?;
            let limits = limits(&locked);
            if limits.is_none() {
                warnings
                    .push("the modding kit could not be read, so ranges are not checked".into());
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
            show(&locked, &m, &item)
        }
        Command::Restore { id, item } => {
            let locked = prepare(session, warnings)?;
            let m = the_mod(&locked, &id, warnings)?;
            let item = the_item(&m, &item)?;
            let current = equipment::read(&m, &item.rel)?;
            let Backup::Edited { original } = locked.backups().state(&item, &current) else {
                return Err(Failure::new(
                    "there is no earlier version: the manager has not edited this file, or the mod has been rebuilt since",
                ));
            };
            let sounds = Default::default();
            let file = Some((current.as_slice(), original.as_slice(), &sounds));
            locked.write_item(&m, &item, file, None)?;
            show(&locked, &m, &item)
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
    let game_dir = locked.config.game_dir.as_deref();
    let game_files = game_dir.map(equipment::game_files).unwrap_or_default();
    let offered = equipment::patch_targets(&game_files);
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
