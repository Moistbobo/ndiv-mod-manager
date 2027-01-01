//! `items` and `check` for the kinds of file beyond a whole gun or shield. Each kind has a module
//! that lists its fields: the key, what is allowed, and the `Document` call the window makes for
//! it. Showing, setting and checking all go by that one list.

mod beta;
mod fcs;
mod machine;
mod pilot_classes;
mod rack;
mod research;
mod strain;
mod tsf;

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use ndiv_mod_manager::equipment::{
    self, Backup, BetaRanges, Document, ItemRef, Kind, Lockable, Locks, PendingFiles, StrainKit,
    Tree,
};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::manifest::ManifestEdit;
use ndiv_mod_manager::reference::Reference;
use ndiv_mod_manager::session::{Locked, Session};
use ndiv_mod_manager::store::StoreMod;
use ndiv_mod_manager::tscn::Nose;
use serde_json::{Map, Value, json};

use crate::mods::scan;
use crate::{Failure, Output, items};

/// What is known beside the item's file.
pub struct Ctx<'a> {
    pub m: &'a StoreMod,
    pub game_dir: Option<PathBuf>,
    mods: &'a [StoreMod],
    pub limits: Option<Limits>,
    pub game_files: BTreeMap<String, Arc<Map<String, Value>>>,
    /// Every id that `requires_tech` can name.
    pub research: BTreeSet<String>,
    /// Every mod's aim profiles.
    pub profiles: BTreeSet<String>,
    pub beta_ranges: BetaRanges,
    pub strain: StrainKit,
    trees: OnceCell<Vec<Tree>>,
    lockables: OnceCell<BTreeMap<String, Vec<Lockable>>>,
    pub force: bool,
    pub nose: Option<Nose>,
}

impl<'a> Ctx<'a> {
    pub fn new(session: &Session, m: &'a StoreMod, mods: &'a [StoreMod]) -> Self {
        let game_dir = session.config.game_dir.as_deref();
        Self {
            m,
            game_dir: game_dir.map(Path::to_path_buf),
            mods,
            limits: items::limits(session),
            game_files: game_dir.map(equipment::game_files).unwrap_or_default(),
            research: mods.iter().flat_map(equipment::research_unlocks).collect(),
            profiles: mods.iter().flat_map(equipment::fcs_profiles).collect(),
            beta_ranges: game_dir
                .and_then(|dir| Reference::load(&game::modding_kit_reference(dir)))
                .map(|reference| equipment::beta_ranges(&reference))
                .unwrap_or_default(),
            strain: game_dir.map(StrainKit::load).unwrap_or_default(),
            trees: OnceCell::new(),
            lockables: OnceCell::new(),
            force: false,
            nose: None,
        }
    }

    /// Every mod's research trees. Read only for a tree's own page.
    pub fn trees(&self) -> &[Tree] {
        self.trees
            .get_or_init(|| self.mods.iter().flat_map(equipment::trees).collect())
    }

    /// What each mod can lock behind research, by mod id.
    pub fn lockables(&self) -> &BTreeMap<String, Vec<Lockable>> {
        self.lockables.get_or_init(|| {
            let found = |m: &StoreMod| {
                let found = equipment::lockables(m, &BTreeMap::new()).unwrap_or_default();
                (m.manifest.id.clone(), found)
            };
            self.mods.iter().map(found).collect()
        })
    }
}

/// A file with more entries than this lists only the fields it sets and the one being set, and
/// no long lists of choices, so that a mod made to be slow cannot hang a command.
pub const MANY: usize = 64;

/// The item's unsaved changes, as the window holds them.
pub struct Draft {
    pub doc: Document,
    pub files: PendingFiles,
    pub locks: Locks,
}

/// What a field takes. A range that is open on a side holds `f64::MIN` or `f64::MAX` there.
pub enum Rule {
    Number {
        min: f64,
        max: f64,
    },
    /// `len` numbers with one range, as `x,y,z`.
    Numbers {
        len: usize,
        min: f64,
        max: f64,
    },
    Flag,
    Word(Vec<String>),
    /// One word for both sides, or `left,right`.
    Pair(Vec<String>),
    /// Any number of these, as `a,b`. Its file's own check is elsewhere.
    List(Rc<[String]>),
    /// At most so many characters.
    Text(usize),
    /// Checked elsewhere.
    Any,
}

/// A value of the command line, read as its field's rule says.
pub enum Val {
    Number(f64),
    Numbers(Vec<f64>),
    Flag(bool),
    Word(String),
    Words(Vec<String>),
}

fn range_words(min: f64, max: f64) -> String {
    match (min > f64::MIN, max < f64::MAX) {
        (_, true) => format!("{min} to {max}"),
        _ => format!("at least {min}"),
    }
}

impl Rule {
    fn parse(&self, key: &str, text: &str, force: bool) -> Result<Val, Failure> {
        let within = |value: f64, min: f64, max: f64| {
            if force || (min..=max).contains(&value) {
                Ok(())
            } else {
                Err(Failure::new(format!(
                    "{key} must be {}, not {value}; --force writes it anyway",
                    range_words(min, max)
                )))
            }
        };
        Ok(match self {
            Rule::Number { min, max } => {
                let value = items::number(text)?;
                within(value, *min, *max)?;
                Val::Number(value)
            }
            Rule::Numbers { len, min, max } => {
                let values = items::numbers(text)?;
                if values.len() != *len {
                    return Err(Failure::new(format!("{key} is {len} numbers, as 1,2")));
                }
                for value in &values {
                    within(*value, *min, *max)?;
                }
                Val::Numbers(values)
            }
            Rule::Flag => Val::Flag(
                text.parse()
                    .map_err(|_| Failure::new(format!("{key} is true or false")))?,
            ),
            Rule::Word(choices) => {
                if !force && !choices.iter().any(|c| c == text) {
                    return Err(Failure::new(format!("{key} is one of {choices:?}")));
                }
                Val::Word(text.to_owned())
            }
            Rule::Pair(choices) => {
                let sides: Vec<String> = text.split(',').map(|s| s.trim().to_owned()).collect();
                let known = sides.iter().all(|side| choices.contains(side));
                if sides.len() > 2 || (!force && !known) {
                    return Err(Failure::new(format!(
                        "{key} is one of {choices:?}, or two as left,right"
                    )));
                }
                Val::Words(sides)
            }
            Rule::List(choices) => {
                let named: Vec<String> = text.split(',').map(|s| s.trim().to_owned()).collect();
                if !force && let Some(bad) = named.iter().find(|one| !choices.contains(one)) {
                    return Err(Failure::new(format!(
                        "{key} takes {choices:?}, not {bad:?}"
                    )));
                }
                Val::Words(named)
            }
            Rule::Text(chars) => {
                if !force && text.chars().count() > *chars {
                    return Err(Failure::new(format!("{key} is at most {chars} characters")));
                }
                Val::Word(text.to_owned())
            }
            Rule::Any => Val::Word(text.to_owned()),
        })
    }

    /// What is wrong with what a file holds here.
    fn problem(&self, value: &Value) -> Option<String> {
        if value.is_null() {
            return None;
        }
        match self {
            Rule::Number { min, max } => match value.as_f64() {
                None => Some(format!("is {value}, not a number")),
                Some(v) => (!(*min..=*max).contains(&v))
                    .then(|| format!("is {v}, outside {}", range_words(*min, *max))),
            },
            Rule::Numbers { len, min, max } => {
                let numbers: Option<Vec<f64>> = value
                    .as_array()
                    .filter(|list| list.len() == *len)
                    .and_then(|list| list.iter().map(Value::as_f64).collect());
                match numbers {
                    None => Some(format!("is {value}, not {len} numbers")),
                    Some(list) => (!list.iter().all(|v| (*min..=*max).contains(v)))
                        .then(|| format!("is {value}, outside {}", range_words(*min, *max))),
                }
            }
            Rule::Flag => (!value.is_boolean()).then(|| format!("is {value}, not true or false")),
            Rule::Word(choices) => {
                let known = value
                    .as_str()
                    .is_some_and(|v| choices.iter().any(|c| c == v));
                (!known).then(|| format!("is {value}, not one of {choices:?}"))
            }
            Rule::Pair(choices) => {
                let known = |v: &Value| v.as_str().is_some_and(|v| choices.iter().any(|c| c == v));
                let fits = match value.as_array() {
                    Some(sides) => sides.len() == 2 && sides.iter().all(known),
                    None => known(value),
                };
                (!fits).then(|| format!("is {value}, not of {choices:?}"))
            }
            Rule::Text(chars) => value
                .as_str()
                .filter(|v| v.chars().count() > *chars)
                .map(|_| format!("is longer than {chars} characters")),
            Rule::Any | Rule::List(_) => None,
        }
    }
}

/// Makes a change to the draft; `None` is the window's reset.
type Write = Box<dyn FnOnce(&Ctx, &mut Draft, Option<Val>) -> Result<(), Failure>>;

/// One key of `items set`.
pub struct Field {
    pub key: String,
    /// What the file, or the patch, holds.
    pub in_file: Option<Value>,
    /// What applies without it, when that is known.
    pub game: Option<Value>,
    pub rule: Rule,
    /// `None` for a key that `items set` of a gun handles too.
    write: Option<Write>,
}

impl Field {
    pub fn new(
        key: impl Into<String>,
        rule: Rule,
        write: impl FnOnce(&Ctx, &mut Draft, Option<Val>) -> Result<(), Failure> + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            in_file: None,
            game: None,
            rule,
            write: Some(Box::new(write)),
        }
    }

    /// A field that is only shown and checked here.
    pub fn shown(key: impl Into<String>, rule: Rule) -> Self {
        Self {
            key: key.into(),
            in_file: None,
            game: None,
            rule,
            write: None,
        }
    }

    /// Takes what the document says at `path`.
    pub fn at(mut self, doc: &Document, path: &[&str]) -> Self {
        self.in_file = doc
            .is_set(path)
            .then(|| doc.value_at(path).cloned())
            .flatten();
        self.game = doc.game_value(path).cloned();
        self
    }
}

/// A range the window keeps a number in.
pub fn number(range: std::ops::RangeInclusive<f64>) -> Rule {
    let (min, max) = range.into_inner();
    Rule::Number { min, max }
}

pub fn numbers(len: usize, range: std::ops::RangeInclusive<f64>) -> Rule {
    let (min, max) = range.into_inner();
    Rule::Numbers { len, min, max }
}

pub fn words<'a>(words: impl IntoIterator<Item = &'a str>) -> Rule {
    Rule::Word(words.into_iter().map(str::to_owned).collect())
}

/// One kind of file.
struct Form {
    /// What `items` calls it, as in `rack:NAME`.
    word: &'static str,
    /// The fields of the file as it is now. `asked` is the key being set, for one that is only a
    /// field once it is named.
    fields: fn(&Ctx, &ItemRef, &Document, asked: Option<&str>) -> Vec<Field>,
}

fn form(item: &ItemRef) -> Option<Form> {
    let form = |word, fields| Some(Form { word, fields });
    match item.kind {
        Kind::Research => form("research", research::fields),
        Kind::Rack => form("rack", rack::fields),
        Kind::Machine if item.custom_tsf().is_none() => form("machine", machine::fields),
        Kind::Machine => form("tsf", tsf::fields),
        Kind::Fcs => form("fcs", fcs::fields),
        Kind::Beta => form("beta", beta::fields),
        Kind::Pilots => form("pilots", pilot_classes::fields),
        Kind::Strain => form("strain", strain::fields),
        _ => None,
    }
}

/// Whether `items` works on the file through this module.
pub fn handles(item: &ItemRef) -> bool {
    equipment::may_have_form(item) && form(item).is_some()
}

pub fn word(item: &ItemRef) -> &'static str {
    form(item).map_or("other", |f| f.word)
}

/// The item read as its page reads it, whether or not the window has a form for it.
fn read_doc(ctx: &Ctx, item: &ItemRef, bytes: &[u8]) -> Result<Document, String> {
    let mut doc = equipment::parse_item(item, bytes, &ctx.game_files)?;
    doc.inherit(equipment::inherited_blocks(
        ctx.m,
        item,
        &doc,
        &ctx.game_files,
    ));
    Ok(doc)
}

/// The item as the window opens it, refusing what it has no form for.
fn open(ctx: &Ctx, item: &ItemRef) -> Result<(Vec<u8>, Document), Failure> {
    let bytes = equipment::read(ctx.m, &item.rel)?;
    let doc =
        read_doc(ctx, item, &bytes).map_err(|e| Failure::new(format!("{}: {e}", item.rel)))?;
    if !equipment::has_form(item, &doc) {
        return Err(Failure::new(format!(
            "{}: the window has no form for it: the modding kit has no copy of the file it \
             patches, or it is not laid out as the editor reads it",
            item.rel
        )));
    }
    Ok((bytes, doc))
}

/// What is outside what the window allows, among what the file or the patch holds. `None` when
/// the window has no form for the file.
pub fn problems(ctx: &Ctx, item: &ItemRef, bytes: &[u8]) -> Option<Vec<String>> {
    let form = form(item)?;
    let doc = read_doc(ctx, item, bytes).ok()?;
    if !equipment::has_form(item, &doc) {
        return None;
    }
    let fields = (form.fields)(ctx, item, &doc, None);
    let found = fields.iter().filter_map(|field| {
        let wrong = field.rule.problem(field.in_file.as_ref()?)?;
        Some(format!("{}: {} {wrong}", item.rel, field.key))
    });
    Some(found.collect())
}

/// The name `items list` gives the item.
pub fn summary(m: &StoreMod, item: &ItemRef) -> Value {
    let name = equipment::read(m, &item.rel)
        .ok()
        .and_then(|bytes| Document::parse(&bytes).ok());
    let name = name.as_ref().map_or("", |doc| doc.text("name"));
    json!({
        "item": item.id(),
        "kind": word(item),
        "path": item.rel,
        "patch": item.is_patch(),
        "name": crate::cut(name, crate::MAX_NAME_CHARS),
    })
}

pub fn show(session: &Session, m: &StoreMod, item: &ItemRef) -> Output {
    let mods = scan(session, &mut Vec::new())?;
    let ctx = Ctx::new(session, m, &mods);
    let (bytes, doc) = open(&ctx, item)?;
    let form = form(item).ok_or_else(|| Failure::new("items cannot edit this file"))?;
    let fields: Map<String, Value> = (form.fields)(&ctx, item, &doc, None)
        .into_iter()
        .map(|field| {
            let mut shown = json!({ "in_file": field.in_file, "game": field.game });
            match &field.rule {
                Rule::Number { min, max } | Rule::Numbers { min, max, .. } => {
                    shown["min"] = json!((*min > f64::MIN).then_some(min));
                    shown["max"] = json!((*max < f64::MAX).then_some(max));
                }
                Rule::Word(choices) | Rule::Pair(choices) => shown["choices"] = json!(choices),
                Rule::List(choices) => {
                    let short = (choices.len() <= MANY).then_some(&choices[..]);
                    shown["choices"] = json!(short);
                }
                Rule::Text(chars) => {
                    shown["max_chars"] = json!((*chars < usize::MAX).then_some(chars))
                }
                Rule::Flag | Rule::Any => {}
            }
            (field.key, shown)
        })
        .collect();
    let file: Value = serde_json::from_slice(&doc.to_bytes()).map_err(Failure::new)?;
    let mut shown = json!({
        "mod": m.manifest.id,
        "item": item.id(),
        "kind": form.word,
        "path": item.rel,
        "edited": matches!(session.backups().state(item, &bytes), Backup::Edited { .. }),
        "fields": fields,
        "file": file,
    });
    if item.kind == Kind::Research {
        shown["lockables"] = research::lockables(&ctx);
    }
    Ok(shown)
}

fn change(ctx: &Ctx, item: &ItemRef, draft: &mut Draft, change: &str) -> Result<(), Failure> {
    let (key, text) = change
        .split_once('=')
        .ok_or_else(|| Failure::new(format!("{change:?} is not KEY=VALUE")))?;
    let text = text.trim();
    let form = form(item).ok_or_else(|| Failure::new("items cannot edit this file"))?;
    let found = (form.fields)(ctx, item, &draft.doc, Some(key))
        .into_iter()
        .find(|field| field.key == key);
    if let Some(Field {
        rule,
        write: Some(write),
        ..
    }) = found
    {
        let value = (!text.is_empty()).then(|| rule.parse(key, text, ctx.force));
        return write(ctx, draft, value.transpose()?);
    }
    if item.kind == Kind::Rack && rack::shared_setting(ctx, draft, key, text)? {
        return Ok(());
    }
    Err(Failure::new(format!(
        "a {} has no setting {key:?}; `items show` lists them",
        form.word
    )))
}

pub struct Changes<'a> {
    pub changes: &'a [String],
    pub author: Option<String>,
    pub force: bool,
    pub nose: Option<Nose>,
}

/// Makes the changes and saves as the window's Save does.
pub fn set(
    locked: &Locked,
    m: &StoreMod,
    item: &ItemRef,
    asked: Changes,
    warnings: &mut Vec<String>,
) -> Output {
    let mods = scan(locked, &mut Vec::new())?;
    let mut ctx = Ctx::new(locked, m, &mods);
    ctx.force = asked.force;
    ctx.nose = asked.nose;
    if ctx.limits.is_none() {
        warnings.push("the modding kit could not be read, so ranges are not checked".into());
    }
    let takes_nose = |c: &String| {
        (c.starts_with("model=") || c.starts_with("projectile.model=")) && !c.ends_with('=')
    };
    if ctx.nose.is_some() && !asked.changes.iter().any(takes_nose) {
        return Err(Failure::new("--nose goes with a model=FILE"));
    }
    let (opened, doc) = open(&ctx, item)?;
    let disk = doc.clone();
    let mut draft = Draft {
        doc,
        files: PendingFiles::new(),
        locks: Locks::new(),
    };
    for one in asked.changes {
        change(&ctx, item, &mut draft, one)?;
    }
    // Saving an unchanged file would still lay it out again, so only a changed one is written.
    let dirty = draft.doc != disk || !draft.locks.is_empty();
    let new = draft.doc.to_bytes();
    let edit = asked.author.map(|author| ManifestEdit {
        author: Some(author),
        requires: None,
    });
    if item.kind == Kind::Research && dirty {
        let bytes = (opened.as_slice(), new.as_slice());
        locked.write_tree(m, item, bytes, &draft.locks, edit.as_ref())?;
    } else {
        let file = dirty.then_some((opened.as_slice(), new.as_slice(), &draft.files));
        locked.write_item(m, item, file, edit.as_ref())?;
    }
    show(locked, m, item)
}
