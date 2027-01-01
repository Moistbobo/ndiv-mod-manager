//! A research tree, as the window's page has it: its points, what a sortie pays, and the nodes
//! with what each unlocks. An unlock is written into the unlocked item's `requires_tech`, and the
//! save writes it together with the tree.

use std::collections::BTreeSet;
use std::rc::Rc;

use ndiv_mod_manager::equipment::{
    DEFAULT_CAP, Document, EARN_KILLS, EARN_OUTCOMES, GRADES, ItemRef, Lockable, Locks,
    MISSION_IDS, PAY_DECIMALS, RESEARCH_DESC_CHARS, RESEARCH_MAX, RESEARCH_NAME_CHARS, Research,
    SHORT_NAME_CHARS, id_list, locked_by, number as written, research_number, set_lock,
};
use serde_json::{Map, Value, json};

use super::{Ctx, Field, MANY, Rule, Val, number, words};
use crate::Failure;

const POINTS: &str = "currencies";
const NODES: &str = "nodes";

/// The fields collected so far. A large tree keeps only what it sets and what is asked for.
struct Fields<'a> {
    asked: Option<&'a str>,
    all: bool,
    found: Vec<Field>,
}

impl Fields<'_> {
    fn push(&mut self, field: Field) {
        if self.all || field.in_file.is_some() || self.asked == Some(field.key.as_str()) {
            self.found.push(field);
        }
    }
}

pub fn fields(ctx: &Ctx, item: &ItemRef, doc: &Document, asked: Option<&str>) -> Vec<Field> {
    let few = doc.entries(POINTS).len() <= MANY && doc.entries(NODES).len() <= MANY;
    let mut fields = Fields {
        asked,
        all: few,
        found: vec![
            header(doc, "name", RESEARCH_NAME_CHARS),
            header(doc, "desc", RESEARCH_DESC_CHARS),
            add(&item.rel),
        ],
    };
    points(doc, &mut fields);
    earn(doc, &mut fields);
    nodes(ctx, item, doc, &mut fields);
    fields.found
}

/// What the mod can lock, by the name `nodes.ID.unlocks` takes, with what unlocks each now.
pub fn lockables(ctx: &Ctx) -> Value {
    let listed: Vec<Value> = own_lockables(ctx)
        .iter()
        .zip(names(own_lockables(ctx)))
        .map(|(lockable, name)| json!({ "name": name, "unlocked_by": lockable.tech }))
        .collect();
    json!(listed)
}

fn own_lockables<'a>(ctx: &'a Ctx) -> &'a [Lockable] {
    let own = ctx.lockables().get(&ctx.m.manifest.id);
    own.map_or(&[], Vec::as_slice)
}

/// `gun:NAME`, `shield:NAME`, `rack:NAME`, `tsf:NAME` or `machine:NAME`; a file's path where two
/// would be called the same.
fn names(lockables: &[Lockable]) -> Vec<String> {
    let short = |lockable: &Lockable| {
        if let [_, machine] = lockable.target.key.as_slice() {
            return format!("machine:{machine}");
        }
        let rel = lockable.target.rel.as_str();
        let mut parts = rel.rsplit('/');
        let file = parts.next().unwrap_or(rel);
        let folder = parts.next().unwrap_or_default();
        if file == "tsf.json" {
            return format!("tsf:{folder}");
        }
        let kind = folder.strip_suffix('s').unwrap_or(folder);
        format!("{kind}:{}", file.strip_suffix(".json").unwrap_or(file))
    };
    let all: Vec<String> = lockables.iter().map(short).collect();
    let twice = |name: &String| all.iter().filter(|n| *n == name).count() > 1;
    all.iter()
        .zip(lockables)
        .map(|(name, lockable)| {
            if twice(name) {
                lockable.target.rel.clone()
            } else {
                name.clone()
            }
        })
        .collect()
}

fn header(doc: &Document, key: &'static str, chars: usize) -> Field {
    let field = Field::new(key, Rule::Text(chars), move |_, draft, value| {
        match value {
            Some(Val::Word(text)) => draft.doc.set_text(key, &text),
            _ => draft.doc.set_text(key, ""),
        }
        Ok(())
    });
    field.at(doc, &[key])
}

/// The page's two Add buttons, which name what they add themselves.
fn add(rel: &str) -> Field {
    let rel = rel.to_owned();
    let rule = words(["points", "node"]);
    Field::new("add", rule, move |ctx, draft, value| {
        let (list, word) = match value {
            Some(Val::Word(word)) if word == "points" => (POINTS, "points"),
            Some(Val::Word(word)) if word == "node" => (NODES, "node"),
            _ => return Err(Failure::new("add is points or node")),
        };
        let id = research(ctx, &rel, &draft.doc).fresh_id(&ctx.m.manifest.id, word);
        draft
            .doc
            .push_entry(list, Map::from_iter([("id".to_owned(), id.into())]));
        Ok(())
    })
}

/// Every mod's trees, with the open one as it is now.
fn research(ctx: &Ctx, rel: &str, doc: &Document) -> Research {
    let draft = (ctx.m.manifest.id.as_str(), rel, doc);
    let mut research = Research::of(ctx.trees(), Some(draft));
    let locked = ctx.lockables().values().flatten();
    research.reserve(locked.filter_map(|l| l.tech.as_deref()));
    research
}

/// The entries of a list that have an id, each id once.
fn records<'a>(doc: &'a Document, list: &str) -> Vec<(&'a str, &'a Value)> {
    let mut seen = BTreeSet::new();
    doc.entries(list)
        .iter()
        .filter_map(|e| Some((e.get("id")?.as_str()?, e)))
        .filter(|(id, _)| !id.is_empty() && seen.insert(*id))
        .collect()
}

/// Where the entry of this id is now, which an earlier change may have moved.
fn at(doc: &Document, list: &str, id: &str) -> Result<usize, Failure> {
    doc.entries(list)
        .iter()
        .position(|e| e.get("id").and_then(Value::as_str) == Some(id))
        .ok_or_else(|| Failure::new(format!("there is no {id} any more")))
}

/// Whether the entry is there: false removes it.
fn there(
    key: String,
    remove: impl FnOnce(&Ctx, &mut super::Draft) -> Result<(), Failure> + 'static,
) -> Field {
    let mut field = Field::new(key, Rule::Flag, move |ctx, draft, value| match value {
        Some(Val::Flag(true)) => Ok(()),
        _ => remove(ctx, draft),
    });
    field.in_file = Some(json!(true));
    field
}

/// A text of an entry; an empty one is left out.
fn entry_text(
    (id, entry): (&str, &Value),
    list: &'static str,
    key: &'static str,
    chars: usize,
) -> Field {
    let own = id.to_owned();
    let name = format!("{list}.{id}.{key}");
    let mut field = Field::new(name, Rule::Text(chars), move |_, draft, value| {
        let value = match value {
            Some(Val::Word(text)) => Some(text.into()),
            _ => None,
        };
        let at = at(&draft.doc, list, &own)?;
        draft.doc.set_record(list, at, key, value);
        Ok(())
    });
    field.in_file = entry.get(key).cloned();
    field
}

/// A whole number from 0, as the page's boxes hold it.
fn whole() -> Rule {
    number(0.0..=RESEARCH_MAX as f64)
}

fn points(doc: &Document, fields: &mut Fields) {
    for record in records(doc, POINTS) {
        let (id, entry) = record;
        let own = id.to_owned();
        fields.push(there(format!("{POINTS}.{id}"), move |_, draft| {
            let at = at(&draft.doc, POINTS, &own)?;
            draft.doc.remove_points(at);
            Ok(())
        }));
        fields.push(entry_text(record, POINTS, "name", RESEARCH_NAME_CHARS));
        fields.push(entry_text(record, POINTS, "short", SHORT_NAME_CHARS));
        for (key, unset) in [("start", 0), ("cap", DEFAULT_CAP)] {
            let own = id.to_owned();
            let name = format!("{POINTS}.{id}.{key}");
            let mut field = Field::new(name, whole(), move |_, draft, value| {
                let value = match value {
                    Some(Val::Number(n)) => Some(research_number(n.round())),
                    _ => None,
                };
                let at = at(&draft.doc, POINTS, &own)?;
                draft.doc.set_record(POINTS, at, key, value);
                Ok(())
            });
            field.in_file = entry.get(key).cloned();
            field.game = Some(json!(unset));
            fields.push(field);
        }
    }
}

/// The points a sortie can pay: the tree's own, and any other that `earn` names.
fn earn(doc: &Document, fields: &mut Fields) {
    let mut paid: Vec<String> = records(doc, POINTS)
        .iter()
        .map(|(id, _)| (*id).to_owned())
        .collect();
    if let Some(rows) = doc.value_at(&["earn"]).and_then(Value::as_object) {
        let own: BTreeSet<&str> = records(doc, POINTS).iter().map(|(id, _)| *id).collect();
        paid.extend(rows.keys().filter(|k| !own.contains(k.as_str())).cloned());
    }
    for id in paid {
        let mut rows: Vec<Vec<String>> = vec![vec!["sortie".into()]];
        let two = |a: &str, b: &str| vec![a.to_owned(), b.to_owned()];
        rows.extend(EARN_OUTCOMES.iter().map(|(word, _)| two("outcome", word)));
        rows.extend(GRADES.iter().map(|grade| two("grade", grade)));
        rows.push(vec!["kill".into()]);
        rows.push(vec!["max".into()]);
        rows.extend(EARN_KILLS.iter().map(|(word, _)| two("kills", word)));
        let mut missions: Vec<String> = MISSION_IDS.map(str::to_owned).into();
        let named = doc.value_at(&["earn", &id, "missions"]);
        if let Some(named) = named.and_then(Value::as_object) {
            let others = named.keys().filter(|k| !MISSION_IDS.contains(&k.as_str()));
            missions.extend(others.cloned());
        }
        rows.extend(missions.iter().map(|mission| two("missions", mission)));
        for row in rows {
            fields.push(pay(doc, &id, row));
        }
    }
}

fn pay(doc: &Document, id: &str, row: Vec<String>) -> Field {
    let path: Vec<String> = ["earn".to_owned(), id.to_owned()]
        .into_iter()
        .chain(row)
        .collect();
    let borrowed: Vec<&str> = path.iter().map(String::as_str).collect();
    let set = doc.value_at(&borrowed).cloned();
    let most = path.last().is_some_and(|key| key == "max");
    let mut field = Field::new(path.join("."), whole(), move |_, draft, value| {
        // Nothing paid is left out.
        let value = match value {
            Some(Val::Number(n)) => {
                let places = if most { 0 } else { PAY_DECIMALS };
                let paid = written(n, places).as_f64().unwrap_or(n);
                (paid != 0.0).then(|| research_number(paid))
            }
            _ => None,
        };
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        draft.doc.set_value(&path, value);
        Ok(())
    });
    field.in_file = set;
    field
}

fn nodes(ctx: &Ctx, item: &ItemRef, doc: &Document, fields: &mut Fields) {
    let tree = research(ctx, &item.rel, doc);
    let points: BTreeSet<&str> = tree.points().map(|(id, ..)| id).collect();
    let known: Rc<[String]> = tree.nodes().map(|(id, _)| id.to_owned()).collect();
    let lockables = own_lockables(ctx);
    let names: Rc<[String]> = names(lockables).into();
    for record in records(doc, NODES) {
        let (id, node) = record;
        let own = id.to_owned();
        fields.push(there(format!("{NODES}.{id}"), move |ctx, draft| {
            let at = at(&draft.doc, NODES, &own)?;
            let lockables = own_lockables(ctx);
            draft.doc.remove_node(at, lockables, &mut draft.locks);
            Ok(())
        }));
        fields.push(entry_text(record, NODES, "name", RESEARCH_NAME_CHARS));
        fields.push(entry_text(record, NODES, "desc", RESEARCH_DESC_CHARS));

        let costs = node.get("cost").and_then(Value::as_object);
        for (currency, amount) in costs.into_iter().flatten() {
            let mut field = cost(id, currency);
            field.in_file = Some(amount.clone());
            fields.push(field);
        }
        // A cost the node does not have yet is a field once it is named.
        let prefix = format!("{NODES}.{id}.cost.");
        let added = fields.asked.and_then(|key| key.strip_prefix(&prefix));
        let added = added.filter(|c| points.contains(c));
        if let Some(currency) = added.filter(|c| costs.is_none_or(|all| !all.contains_key(*c))) {
            fields.push(cost(id, currency));
        }

        let own = id.to_owned();
        let name = format!("{NODES}.{id}.requires");
        let rule = Rule::List(Rc::clone(&known));
        let mut field = Field::new(name, rule, move |ctx, draft, value| {
            let requires = match value {
                Some(Val::Words(ids)) => ids,
                _ => Vec::new(),
            };
            if !ctx.force && requires.contains(&own) {
                return Err(Failure::new(format!("{own} cannot need itself")));
            }
            let at = at(&draft.doc, NODES, &own)?;
            draft.doc.set_node_requires(at, requires);
            Ok(())
        });
        field.in_file = node.get("requires").cloned();
        fields.push(field);

        let mut opens = id_list(node.get("unlocks"));
        opens.push(id.to_owned());
        let opened: Vec<&String> = lockables
            .iter()
            .zip(names.iter())
            .filter(|(l, _)| l.tech.as_ref().is_some_and(|t| opens.contains(t)))
            .map(|(_, name)| name)
            .collect();
        let name = format!("{NODES}.{id}.unlocks");
        let rule = Rule::List(Rc::clone(&names));
        let mut field = unlocks(name, rule, id.to_owned(), opens);
        field.in_file = (!opened.is_empty()).then(|| json!(opened));
        fields.push(field);
    }
}

/// What a node costs of one kind of points.
fn cost(node: &str, currency: &str) -> Field {
    let (node, currency) = (node.to_owned(), currency.to_owned());
    let name = format!("{NODES}.{node}.cost.{currency}");
    Field::new(name, whole(), move |_, draft, value| {
        let at = at(&draft.doc, NODES, &node)?;
        let cost = draft.doc.entries(NODES)[at].get("cost");
        let mut cost = cost.and_then(Value::as_object).cloned().unwrap_or_default();
        match value {
            Some(Val::Number(n)) => {
                cost.insert(currency, research_number(n.round()));
            }
            _ => {
                cost.shift_remove(&currency);
            }
        }
        let value = (!cost.is_empty()).then(|| cost.into());
        draft.doc.set_record(NODES, at, "cost", value);
        Ok(())
    })
}

/// Makes the named things the ones the node unlocks. One already unlocked through an id in the
/// node's `unlocks` stays as it is.
fn unlocks(key: String, rule: Rule, id: String, opens: Vec<String>) -> Field {
    Field::new(key, rule, move |ctx, draft, value| {
        let wanted = match value {
            Some(Val::Words(names)) => names,
            _ => Vec::new(),
        };
        let lockables = own_lockables(ctx);
        let names = names(lockables);
        if let Some(unknown) = wanted.iter().find(|w| !names.contains(w)) {
            return Err(Failure::new(format!(
                "the mod has no {unknown:?} to unlock"
            )));
        }
        let open = |locks: &Locks, l: &Lockable| {
            locked_by(locks, l).is_some_and(|t| opens.iter().any(|o| o == t))
        };
        for (lockable, name) in lockables.iter().zip(names) {
            match (wanted.contains(&name), open(&draft.locks, lockable)) {
                (true, false) => set_lock(&mut draft.locks, lockable, Some(id.clone())),
                (false, true) => set_lock(&mut draft.locks, lockable, None),
                _ => {}
            }
        }
        Ok(())
    })
}
