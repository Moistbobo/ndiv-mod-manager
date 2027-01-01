//! Makes the game's mods/ folder match the set of mods the user switched on.
//!
//! `plan` is pure: desired state + journal + a listing of mods/ in, actions out. `Deployment`
//! does the IO. The journal (deployed.json) is written before a link is created and marked done
//! afterwards, so a crash leaves a `pending` entry that `recover` rolls back.
//!
//! The journal records the identity of what was deployed (`link::Identity`). An entry in mods/ is
//! ours when it matches that record, and current when the store item still has that identity.
//! A build script that replaces `<id>.zip` makes the entry ours-but-outdated: it is replaced.

use crate::text;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};

use crate::config::{self, Versioned};
use crate::error::{Error, Result};
use crate::game;
use crate::link::{self, Identity, LinkKind, Progress};
use crate::store::StoreMod;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryState {
    Pending,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub kind: LinkKind,
    pub src: PathBuf,
    pub state: EntryState,
    /// What was deployed. Missing in version 1 journals; `Deployment::load_journal` fills it in
    /// when the entry in mods/ still matches the store, and an entry without one is not ours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<Identity>,
}

/// What the manager has put into mods/, keyed by entry name. Nothing else is ours to remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Journal {
    pub version: u32,
    pub entries: BTreeMap<String, JournalEntry>,
}

impl Default for Journal {
    fn default() -> Self {
        Self {
            version: Journal::VERSION,
            entries: BTreeMap::new(),
        }
    }
}

/// Version 2 added `JournalEntry::identity`. The 1 -> 2 step needs the disk, so it is done by
/// `Deployment::load_journal`; the JSON itself is compatible (the field defaults to none).
impl Versioned for Journal {
    const VERSION: u32 = 2;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesiredLink {
    pub name: String,
    pub src: PathBuf,
    pub kind: LinkKind,
}

/// One entry found in mods/.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskEntry {
    /// It is in the journal and matches the identity recorded there: ours to remove.
    pub verified: bool,
    /// Verified, and the store item still has the recorded identity: nothing newer to deploy.
    pub current: bool,
}

pub type OnDisk = BTreeMap<String, DiskEntry>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Create(DesiredLink),
    Remove {
        name: String,
    },
    /// Drop a journal entry whose link is gone or no longer ours.
    Forget {
        name: String,
    },
    MarkDone {
        name: String,
    },
    /// Something not ours is in the way; reported, never touched.
    Refuse {
        name: String,
        reason: String,
    },
    /// An enabled mod is not in the mods folder right now (a build may be mid-write); its
    /// existing link is left alone.
    SourceMissing {
        name: String,
    },
}

/// `missing`: ids of enabled mods that the mods folder does not currently have.
pub fn plan(
    desired: &[DesiredLink],
    missing: &BTreeSet<String>,
    journal: &Journal,
    on_disk: &OnDisk,
) -> Vec<Action> {
    let want: BTreeMap<&str, &DesiredLink> = desired.iter().map(|d| (d.name.as_str(), d)).collect();
    let names: BTreeSet<&str> = want
        .keys()
        .copied()
        .chain(journal.entries.keys().map(String::as_str))
        .collect();

    let mut actions = Vec::new();
    for name in names {
        let entry = journal.entries.get(name);
        let disk = on_disk.get(name);
        let owned = |n: &str| n.to_string();
        let refuse = |reason: &str| Action::Refuse {
            name: owned(name),
            reason: reason.to_string(),
        };
        if !link::is_plain_name(name) {
            if want.contains_key(name) {
                actions.push(refuse(text::refuse_unsafe_name()));
            } else if journal.entries.contains_key(name) {
                actions.push(Action::Forget { name: owned(name) });
            }
            continue;
        }
        match (want.get(name), entry, disk) {
            (Some(_), _, _) if game::is_reserved_entry(name) => {
                actions.push(refuse(text::refuse_reserved()));
            }
            (Some(d), None, None) | (Some(d), Some(_), None) => {
                actions.push(Action::Create((*d).clone()));
            }
            (Some(_), None, Some(_)) => {
                actions.push(refuse(text::refuse_name_taken()));
            }
            (Some(_), Some(_), Some(disk)) if !disk.verified => {
                actions.push(Action::Forget { name: owned(name) });
                actions.push(refuse(text::refuse_replaced()));
            }
            (Some(d), Some(e), Some(disk)) => {
                if e.kind != d.kind || e.src != d.src || !disk.current {
                    actions.push(Action::Remove { name: owned(name) });
                    actions.push(Action::Create((*d).clone()));
                } else if e.state == EntryState::Pending {
                    actions.push(Action::MarkDone { name: owned(name) });
                }
            }
            (None, Some(_), Some(disk))
                if disk.verified && missing.contains(game::entry_id(name)) =>
            {
                actions.push(Action::SourceMissing { name: owned(name) });
            }
            (None, Some(_), Some(disk)) if disk.verified => {
                actions.push(Action::Remove { name: owned(name) });
            }
            (None, Some(_), _) => actions.push(Action::Forget { name: owned(name) }),
            (None, None, _) => {}
        }
    }
    actions
}

/// Link kind per enabled mod: junction/hardlink where `mods_dir` can take one, copy elsewhere.
pub fn desired_for(
    mods: &[StoreMod],
    enabled: &BTreeSet<String>,
    mods_dir: &Path,
) -> Vec<DesiredLink> {
    mods.iter()
        .filter(|m| enabled.contains(&m.manifest.id))
        .map(|m| DesiredLink {
            name: m.entry_name(),
            kind: LinkKind::into_dir(m.is_dir(), &m.path, mods_dir),
            src: m.path.clone(),
        })
        .collect()
}

/// Ids that are switched on but have no mod in the mods folder.
pub fn missing_for(mods: &[StoreMod], enabled: &BTreeSet<String>) -> BTreeSet<String> {
    let present: BTreeSet<&str> = mods.iter().map(|m| m.manifest.id.as_str()).collect();
    enabled
        .iter()
        .filter(|id| !present.contains(id.as_str()))
        .cloned()
        .collect()
}

#[derive(Debug, Default)]
pub struct ApplyReport {
    pub refused: Vec<(String, String)>,
    pub failed: Vec<(String, String)>,
    /// Entry names left alone because their source is missing.
    pub source_missing: Vec<String>,
}

#[derive(Debug, Default)]
pub struct SyncReport {
    pub rolled_back: Vec<String>,
    pub planned: Vec<Action>,
    pub apply: ApplyReport,
}

impl SyncReport {
    /// Entry names that were (re)linked by this sync.
    pub fn created(&self) -> Vec<&str> {
        self.planned
            .iter()
            .filter_map(|a| match a {
                Action::Create(d) => Some(d.name.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Entry names whose link this sync replaced with a new one.
    pub fn redeployed(&self) -> Vec<&str> {
        let removed: BTreeSet<&str> = self
            .planned
            .iter()
            .filter_map(|a| match a {
                Action::Remove { name } => Some(game::entry_id(name)),
                _ => None,
            })
            .collect();
        let not_done = |name: &str| {
            let mut problems = self.apply.refused.iter().chain(&self.apply.failed);
            problems.any(|(n, _)| n == name)
        };
        self.created()
            .into_iter()
            .filter(|name| removed.contains(game::entry_id(name)) && !not_done(name))
            .collect()
    }
}

/// What `withdraw` did.
#[derive(Debug, Default)]
pub struct Withdrawn {
    pub removed: usize,
    /// Something that is not ours is under a journalled name; it stays.
    pub not_ours: Vec<PathBuf>,
    /// What could not be removed. Its journal entry stays, so that a later run can finish.
    pub left: Vec<(PathBuf, String)>,
}

/// Removes everything one journal records from each of `folders`. An entry is forgotten only once
/// no folder still holds it. Unlike `Deployment::unlink`, a link that cannot be read is kept.
pub fn withdraw(journal_path: &Path, folders: &[PathBuf]) -> Result<Withdrawn> {
    let mut journal: Journal = config::load(journal_path)?;
    for folder in folders {
        journal = Deployment::new(folder, journal_path).load_journal()?;
    }
    let mut out = Withdrawn::default();
    for (name, entry) in journal.entries.clone() {
        let stuck = out.left.len();
        if folders.is_empty() {
            let why = text::delete_no_game_folder().to_string();
            out.left.push((PathBuf::from(&name), why));
        }
        for folder in folders {
            if let Ok(dst) = link::child(folder, &name) {
                take_out(&entry, &dst, &mut out);
            }
        }
        if out.left.len() == stuck {
            journal.entries.remove(&name);
            config::save(journal_path, &journal)?;
        }
    }
    Ok(out)
}

fn take_out(entry: &JournalEntry, dst: &Path, out: &mut Withdrawn) {
    if entry.kind == LinkKind::Copy
        && let Err(e) = link::clear_part(dst)
    {
        log::warn!("withdraw: {e}");
    }
    let drive_there = dst.ancestors().last().is_some_and(Path::exists);
    if !drive_there {
        let why = text::delete_drive_away().to_string();
        return out.left.push((dst.to_path_buf(), why));
    }
    match fs::symlink_metadata(dst) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => return out.left.push((dst.to_path_buf(), e.to_string())),
    }
    let Some(recorded) = &entry.identity else {
        return out.not_ours.push(dst.to_path_buf());
    };
    let removed = match link::identity(entry.kind, dst) {
        Ok(now) if &now == recorded => link::remove(entry.kind, recorded, dst),
        Err(Error::Io { path, source }) if source.kind() != std::io::ErrorKind::NotFound => {
            Err(Error::Io { path, source })
        }
        _ => Err(Error::NotOurs {
            path: dst.to_path_buf(),
        }),
    };
    match removed {
        Ok(()) => out.removed += 1,
        Err(Error::NotOurs { .. }) => out.not_ours.push(dst.to_path_buf()),
        Err(Error::Io { source, .. }) => out.left.push((dst.to_path_buf(), source.to_string())),
        Err(e) => out.left.push((dst.to_path_buf(), e.to_string())),
    }
}

pub struct Deployment {
    pub mods_dir: PathBuf,
    pub journal_path: PathBuf,
    pub progress: Arc<Progress>,
}

impl Deployment {
    pub fn new(mods_dir: impl Into<PathBuf>, journal_path: impl Into<PathBuf>) -> Self {
        Self {
            mods_dir: mods_dir.into(),
            journal_path: journal_path.into(),
            progress: Arc::default(),
        }
    }

    /// Loads the journal, upgrading a version 1 file: an entry that still matches the store gets
    /// its identity recorded, and the upgraded file is written back. An entry that does not
    /// match keeps no identity, so it is not ours and is left alone.
    pub fn load_journal(&self) -> Result<Journal> {
        let mut journal: Journal = config::load(&self.journal_path)?;
        let invalid: Vec<String> = journal
            .entries
            .keys()
            .filter(|name| !link::is_plain_name(name))
            .cloned()
            .collect();
        let dropped = !invalid.is_empty();
        for name in invalid {
            log::warn!("journal: dropped entry with unsafe name {name}");
            journal.entries.remove(&name);
        }
        let mut adopted = false;
        for (name, e) in journal
            .entries
            .iter_mut()
            .filter(|(_, e)| e.identity.is_none())
        {
            let Ok(dst) = link::child(&self.mods_dir, name) else {
                continue;
            };
            let now = link::identity(e.kind, &dst);
            let source = link::identity(e.kind, &e.src);
            match (now, source) {
                (Ok(now), Ok(source)) if now == source => {
                    e.identity = Some(now);
                    adopted = true;
                    log::info!("journal: recorded the identity of {name}");
                }
                _ => log::warn!(
                    "journal: {name} has no recorded identity and does not match the store"
                ),
            }
        }
        if adopted || dropped {
            self.save(&journal)?;
        }
        Ok(journal)
    }

    /// Records what is under `name` now as what was deployed there.
    pub(crate) fn adopt(&self, name: &str) -> Result<()> {
        let mut journal = self.load_journal()?;
        let dst = link::child(&self.mods_dir, name)?;
        if let Some(e) = journal.entries.get_mut(name) {
            e.identity = Some(link::identity(e.kind, &dst)?);
            self.save(&journal)?;
        }
        Ok(())
    }

    fn save(&self, journal: &Journal) -> Result<()> {
        config::save(&self.journal_path, journal)
    }

    /// Rolls back links that were begun but never marked done.
    pub fn recover(&self, journal: &mut Journal) -> Result<Vec<String>> {
        let pending: Vec<String> = journal
            .entries
            .iter()
            .filter(|(_, e)| e.state == EntryState::Pending)
            .map(|(n, _)| n.clone())
            .collect();
        // A stopped copy or removal is not at its name, and may be of any entry.
        for (name, e) in &journal.entries {
            if e.kind == LinkKind::Copy
                && let Ok(dst) = link::child(&self.mods_dir, name)
                && let Err(err) = link::clear_part(&dst)
            {
                log::warn!("recover: {err}");
            }
        }
        for name in &pending {
            let Ok(dst) = link::child(&self.mods_dir, name) else {
                log::warn!("recover: dropped entry with unsafe name {name}");
                journal.entries.remove(name);
                self.save(journal)?;
                continue;
            };
            let e = &journal.entries[name];
            if dst.exists() || fs::symlink_metadata(&dst).is_ok() {
                let removed = match &e.identity {
                    Some(id) => link::remove(e.kind, id, &dst),
                    None => Err(Error::NotOurs { path: dst }),
                };
                match removed {
                    Ok(()) => log::info!("recover: rolled back {name}"),
                    Err(err) => log::warn!("recover: left {name} in place: {err}"),
                }
            }
            journal.entries.remove(name);
            self.save(journal)?;
        }
        Ok(pending)
    }

    pub fn scan_disk(&self, journal: &Journal) -> Result<OnDisk> {
        let mut out = OnDisk::new();
        if !self.mods_dir.is_dir() {
            return Ok(out);
        }
        for entry in fs::read_dir(&self.mods_dir).map_err(Error::io(&self.mods_dir))? {
            let entry = entry.map_err(Error::io(&self.mods_dir))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let recorded = journal
                .entries
                .get(&name)
                .and_then(|e| e.identity.as_ref().map(|id| (e, id)));
            let verified = recorded.is_some_and(|(e, id)| link::verify(e.kind, id, &entry.path()));
            let current = verified
                && recorded.is_some_and(|(e, id)| {
                    link::identity(e.kind, &e.src).is_ok_and(|now| &now == id)
                });
            out.insert(name, DiskEntry { verified, current });
        }
        Ok(out)
    }

    /// Performs the actions one at a time. Link failures are collected in the report; failing to
    /// write the journal stops everything, because the journal is what makes undoing possible.
    pub fn apply(&self, journal: &mut Journal, actions: &[Action]) -> Result<ApplyReport> {
        let mut report = ApplyReport::default();
        let copies = actions.iter().filter_map(|a| match a {
            Action::Create(d) if d.kind == LinkKind::Copy => Some(link::tree_size(&d.src)),
            _ => None,
        });
        self.progress
            .total
            .fetch_add(copies.sum(), Ordering::Relaxed);
        for action in actions {
            match action {
                Action::Refuse { name, reason } => {
                    log::warn!("refused {name}: {reason}");
                    report.refused.push((name.clone(), reason.clone()));
                }
                Action::SourceMissing { name } => {
                    log::warn!("source missing for {name}, left its link alone");
                    report.source_missing.push(name.clone());
                }
                Action::Forget { name } => {
                    journal.entries.remove(name);
                    self.save(journal)?;
                }
                Action::MarkDone { name } => {
                    if let Some(e) = journal.entries.get_mut(name) {
                        e.state = EntryState::Done;
                    }
                    self.save(journal)?;
                }
                Action::Remove { name } => self.apply_remove(journal, name, &mut report)?,
                Action::Create(d) => self.apply_create(journal, d, &mut report)?,
            }
        }
        Ok(report)
    }

    fn apply_remove(
        &self,
        journal: &mut Journal,
        name: &str,
        report: &mut ApplyReport,
    ) -> Result<()> {
        let Some(e) = journal.entries.get(name).cloned() else {
            return Ok(());
        };
        let Ok(dst) = link::child(&self.mods_dir, name) else {
            let err = link::unsafe_path(&self.mods_dir, name);
            log::warn!("remove {name}: {err}");
            report.refused.push((name.to_string(), err.to_string()));
            return Ok(());
        };
        let removed = match &e.identity {
            Some(id) => link::remove(e.kind, id, &dst),
            None => Err(Error::NotOurs { path: dst }),
        };
        match removed {
            Ok(()) => log::info!("removed {name}"),
            Err(Error::NotOurs { .. }) => {
                report
                    .refused
                    .push((name.to_string(), text::no_longer_ours().into()));
            }
            Err(err) => {
                log::error!("remove {name}: {err}");
                report.failed.push((name.to_string(), err.to_string()));
                return Ok(());
            }
        }
        journal.entries.remove(name);
        self.save(journal)
    }

    fn apply_create(
        &self,
        journal: &mut Journal,
        d: &DesiredLink,
        report: &mut ApplyReport,
    ) -> Result<()> {
        let dst = match link::child(&self.mods_dir, &d.name) {
            Ok(dst) => dst,
            Err(err) => {
                log::error!("link {}: {err}", d.name);
                report.failed.push((d.name.clone(), err.to_string()));
                return Ok(());
            }
        };
        if fs::symlink_metadata(&dst).is_ok() {
            report
                .refused
                .push((d.name.clone(), text::refuse_appeared().into()));
            return Ok(());
        }
        let expected = match link::identity(d.kind, &d.src) {
            Ok(id) => id,
            Err(err) => {
                log::error!("link {}: {err}", d.name);
                report.failed.push((d.name.clone(), err.to_string()));
                return Ok(());
            }
        };
        journal.entries.insert(
            d.name.clone(),
            JournalEntry {
                kind: d.kind,
                src: d.src.clone(),
                state: EntryState::Pending,
                identity: Some(expected.clone()),
            },
        );
        self.save(journal)?;
        let created = link::create_counted(d.kind, &d.src, &dst, &self.progress.done)
            .and_then(|()| link::identity(d.kind, &dst));
        match created {
            Ok(actual) => {
                log::info!("linked {} ({:?})", d.name, d.kind);
                if let Some(e) = journal.entries.get_mut(&d.name) {
                    e.state = EntryState::Done;
                    e.identity = Some(actual);
                }
                self.save(journal)
            }
            Err(err) => {
                log::error!("link {}: {err}", d.name);
                let _ = link::remove(d.kind, &expected, &dst);
                journal.entries.remove(&d.name);
                report.failed.push((d.name.clone(), err.to_string()));
                self.save(journal)
            }
        }
    }

    /// Takes these entries out of mods/ and changes nothing else. A name the journal does not
    /// have is not ours, and stays.
    pub fn unlink(&self, names: &BTreeSet<String>) -> Result<ApplyReport> {
        if let Some(name) = names.iter().find(|n| !link::is_plain_name(n)) {
            return Err(link::unsafe_path(&self.mods_dir, name));
        }
        let mut journal = self.load_journal()?;
        self.recover(&mut journal)?;
        let mut actions: Vec<Action> = Vec::new();
        for name in names {
            if !journal.entries.contains_key(name) {
                continue;
            }
            let dst = link::child(&self.mods_dir, name)?;
            if fs::symlink_metadata(&dst).is_ok() {
                actions.push(Action::Remove { name: name.clone() });
            } else {
                actions.push(Action::Forget { name: name.clone() });
            }
        }
        self.apply(&mut journal, &actions)
    }

    /// The entries in the journal that were made from these store paths.
    pub fn made_from(&self, sources: &[&Path]) -> Result<BTreeSet<String>> {
        let entries = self.load_journal()?.entries.into_iter();
        Ok(entries
            .filter(|(_, e)| sources.contains(&e.src.as_path()))
            .map(|(name, _)| name)
            .collect())
    }

    /// recover -> plan -> apply. Running it again straight away plans nothing.
    pub fn sync(&self, desired: &[DesiredLink], missing: &BTreeSet<String>) -> Result<SyncReport> {
        self.sync_with(desired, missing, false)
    }

    /// `sync`, but an entry with nothing in the folder and a source that cannot be reached stays
    /// in the journal, so it can be made once the source is back.
    pub fn sync_keeping_unreachable(
        &self,
        desired: &[DesiredLink],
        missing: &BTreeSet<String>,
    ) -> Result<SyncReport> {
        self.sync_with(desired, missing, true)
    }

    /// How many journal entries have nothing in the folder: those whose source is there, and
    /// those whose source cannot be reached.
    pub fn lacking(&self) -> Result<(usize, usize)> {
        let journal = self.load_journal()?;
        let (there, away): (Vec<_>, Vec<_>) = journal
            .entries
            .iter()
            .filter(|(name, _)| !self.holds(name))
            .partition(|(_, e)| e.src.exists());
        Ok((there.len(), away.len()))
    }

    /// Drops the entries with nothing in the folder whose source was renamed or deleted, and
    /// returns their names. A source whose own folder cannot be reached is kept.
    pub fn forget_gone(&self) -> Result<Vec<String>> {
        let mut journal = self.load_journal()?;
        let gone: Vec<String> = journal
            .entries
            .iter()
            .filter(|(name, e)| {
                !self.holds(name)
                    && matches!(e.src.try_exists(), Ok(false))
                    && e.src.parent().is_some_and(Path::is_dir)
            })
            .map(|(name, _)| name.clone())
            .collect();
        if !gone.is_empty() {
            journal.entries.retain(|name, _| !gone.contains(name));
            self.save(&journal)?;
        }
        Ok(gone)
    }

    fn holds(&self, name: &str) -> bool {
        fs::symlink_metadata(self.mods_dir.join(name)).is_ok()
    }

    fn sync_with(
        &self,
        desired: &[DesiredLink],
        missing: &BTreeSet<String>,
        keep_unreachable: bool,
    ) -> Result<SyncReport> {
        fs::create_dir_all(&self.mods_dir).map_err(Error::io(&self.mods_dir))?;
        let mut journal = self.load_journal()?;
        let rolled_back = self.recover(&mut journal)?;
        let on_disk = self.scan_disk(&journal)?;
        let mut planned = plan(desired, missing, &journal, &on_disk);
        if keep_unreachable {
            planned.retain(|a| match a {
                Action::Forget { name } => {
                    self.holds(name) || journal.entries.get(name).is_none_or(|e| e.src.exists())
                }
                _ => true,
            });
        }
        let apply = self.apply(&mut journal, &planned)?;
        Ok(SyncReport {
            rolled_back,
            planned,
            apply,
        })
    }

    /// `sync` for the mods the user switched on, out of what the mods folder holds right now.
    pub fn sync_enabled(
        &self,
        mods: &[StoreMod],
        enabled: &BTreeSet<String>,
    ) -> Result<SyncReport> {
        self.sync(
            &desired_for(mods, enabled, &self.mods_dir),
            &missing_for(mods, enabled),
        )
    }
}
#[cfg(test)]
mod plan_tests {
    use super::*;

    fn d(name: &str) -> DesiredLink {
        DesiredLink {
            name: name.into(),
            src: PathBuf::from("store").join(name),
            kind: LinkKind::Junction,
        }
    }

    fn entry(name: &str, state: EntryState) -> (String, JournalEntry) {
        (
            name.into(),
            JournalEntry {
                kind: LinkKind::Junction,
                src: PathBuf::from("store").join(name),
                state,
                identity: Some(Identity::Junction {
                    target: name.into(),
                }),
            },
        )
    }

    fn journal(entries: &[(String, JournalEntry)]) -> Journal {
        Journal {
            entries: entries.iter().cloned().collect(),
            ..Journal::default()
        }
    }

    /// (name, verified, current)
    fn disk(v: &[(&str, bool, bool)]) -> OnDisk {
        v.iter()
            .map(|(n, verified, current)| {
                (
                    n.to_string(),
                    DiskEntry {
                        verified: *verified,
                        current: *current,
                    },
                )
            })
            .collect()
    }

    fn name(n: &str) -> String {
        n.to_string()
    }

    fn none() -> BTreeSet<String> {
        BTreeSet::new()
    }

    #[test]
    fn wanted_and_nothing_there_creates() {
        let p = plan(&[d("a")], &none(), &Journal::default(), &disk(&[]));
        assert_eq!(p, vec![Action::Create(d("a"))]);
    }

    #[test]
    fn wanted_and_foreign_entry_is_refused() {
        let p = plan(
            &[d("a")],
            &none(),
            &Journal::default(),
            &disk(&[("a", false, false)]),
        );
        assert!(matches!(p.as_slice(), [Action::Refuse { name, .. }] if name == "a"));
    }

    #[test]
    fn wanted_and_already_deployed_is_a_no_op() {
        let j = journal(&[entry("a", EntryState::Done)]);
        assert!(plan(&[d("a")], &none(), &j, &disk(&[("a", true, true)])).is_empty());
    }

    #[test]
    fn wanted_with_stale_journal_recreates() {
        let j = journal(&[entry("a", EntryState::Done)]);
        assert_eq!(
            plan(&[d("a")], &none(), &j, &disk(&[])),
            vec![Action::Create(d("a"))]
        );
    }

    #[test]
    fn wanted_but_link_replaced_forgets_and_refuses() {
        let j = journal(&[entry("a", EntryState::Done)]);
        let p = plan(&[d("a")], &none(), &j, &disk(&[("a", false, false)]));
        assert_eq!(p[0], Action::Forget { name: name("a") });
        assert!(matches!(p[1], Action::Refuse { .. }));
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn wanted_pending_and_verified_is_marked_done() {
        let j = journal(&[entry("a", EntryState::Pending)]);
        let p = plan(&[d("a")], &none(), &j, &disk(&[("a", true, true)]));
        assert_eq!(p, vec![Action::MarkDone { name: name("a") }]);
    }

    #[test]
    fn wanted_with_changed_kind_is_replaced() {
        let mut j = journal(&[entry("a", EntryState::Done)]);
        j.entries.get_mut("a").unwrap().kind = LinkKind::Copy;
        let p = plan(&[d("a")], &none(), &j, &disk(&[("a", true, true)]));
        assert_eq!(
            p,
            vec![Action::Remove { name: name("a") }, Action::Create(d("a"))]
        );
    }

    #[test]
    fn ours_but_outdated_is_replaced() {
        let j = journal(&[entry("a.zip", EntryState::Done)]);
        let p = plan(&[d("a.zip")], &none(), &j, &disk(&[("a.zip", true, false)]));
        assert_eq!(
            p,
            vec![
                Action::Remove {
                    name: name("a.zip")
                },
                Action::Create(d("a.zip"))
            ]
        );
    }

    #[test]
    fn foreign_entry_is_refused_even_when_the_source_changed() {
        let j = journal(&[entry("a.zip", EntryState::Done)]);
        let p = plan(
            &[d("a.zip")],
            &none(),
            &j,
            &disk(&[("a.zip", false, false)]),
        );
        assert!(
            !p.iter()
                .any(|a| matches!(a, Action::Remove { .. } | Action::Create(_)))
        );
        assert!(p.iter().any(|a| matches!(a, Action::Refuse { .. })));
    }

    #[test]
    fn source_missing_keeps_the_link() {
        let j = journal(&[entry("a.zip", EntryState::Done)]);
        let missing: BTreeSet<String> = [name("a")].into();
        let p = plan(&[], &missing, &j, &disk(&[("a.zip", true, false)]));
        assert_eq!(
            p,
            vec![Action::SourceMissing {
                name: name("a.zip")
            }]
        );
    }

    #[test]
    fn unticked_mod_is_removed_even_if_its_source_is_gone() {
        let j = journal(&[entry("a.zip", EntryState::Done)]);
        let p = plan(&[], &none(), &j, &disk(&[("a.zip", true, false)]));
        assert_eq!(
            p,
            vec![Action::Remove {
                name: name("a.zip")
            }]
        );
    }

    #[test]
    fn unwanted_and_ours_is_removed() {
        let j = journal(&[entry("a", EntryState::Done)]);
        let p = plan(&[], &none(), &j, &disk(&[("a", true, true)]));
        assert_eq!(p, vec![Action::Remove { name: name("a") }]);
    }

    #[test]
    fn unwanted_and_gone_or_foreign_is_only_forgotten() {
        let j = journal(&[entry("a", EntryState::Done), entry("b", EntryState::Done)]);
        let p = plan(&[], &none(), &j, &disk(&[("b", false, false)]));
        assert_eq!(
            p,
            vec![
                Action::Forget { name: name("a") },
                Action::Forget { name: name("b") }
            ]
        );
    }

    #[test]
    fn unwanted_and_not_in_journal_is_left_alone() {
        assert!(
            plan(
                &[],
                &none(),
                &Journal::default(),
                &disk(&[("MODDING_KIT", false, false), ("x", false, false)])
            )
            .is_empty()
        );
    }

    #[test]
    fn reserved_names_are_refused() {
        let p = plan(
            &[d("MODDING_KIT")],
            &none(),
            &Journal::default(),
            &disk(&[]),
        );
        assert!(matches!(p.as_slice(), [Action::Refuse { .. }]));
    }
}
