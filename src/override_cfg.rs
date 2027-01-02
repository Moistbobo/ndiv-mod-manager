//! The scripts `override.cfg` beside the game's executable loads from outside the `mods/` folder,
//! and the switch that turns one off and on.
//!
//! Godot runs those scripts, so the file is edited as bytes: switching a script off puts
//! `OFF_MARK` in front of its lines, switching it on takes exactly that away, and nothing else
//! moves. Godot's own reader has no lines and many quirks, so this does not imitate it. A box
//! works only when every line of the file has one of the few plain shapes of `strict_line`, which
//! Godot reads line by line. Any other file is scanned loosely, to list what it names, and
//! every box in it is locked.
//!
//! The game writes the file again without comments when some of its settings change, which loses
//! the lines that are switched off. So they are also kept in config.json, as `OffLines`.

pub mod block;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::agent::folder_key;
use crate::{Error, Result, bounded, game};

/// Godot reads this beside the executable and applies it on top of the game's project settings.
pub const OVERRIDE_FILE: &str = "override.cfg";
/// The start of a line the manager has switched off.
pub const OFF_MARK: &str = ";ndivmm-off ";

const BOM: &[u8] = b"\xef\xbb\xbf";
const MAX_OVERRIDE_BYTES: u64 = 1 << 20;
const MAX_SCRIPT_FOLDER_ENTRIES: usize = 10_000;
/// Godot loads the file this setting names on top, which the manager does not read.
const SECOND_FILE: &str = "application/config/project_settings_override";

/// One autoload name with a target outside `mods/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// The target of every such line of this name, in file order. Godot takes the last.
    pub targets: Vec<String>,
    /// Whether the game may load something under this name.
    pub on: bool,
    /// Whether commenting this name's lines out and back switches exactly this name.
    pub switchable: bool,
}

/// A line that is switched off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffLine {
    /// The header it stands under; empty above the first one.
    pub section: String,
    pub key: String,
    pub value: String,
}

/// The lines that are switched off, by autoload name.
pub type OffLines = BTreeMap<String, Vec<OffLine>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    pub hash: String,
    /// A target file does not exist.
    pub missing: bool,
}

pub fn read(game_dir: &Path) -> io::Result<Vec<u8>> {
    bounded::read_file(&game_dir.join(OVERRIDE_FILE), MAX_OVERRIDE_BYTES)
}

/// Reads a file of the player's manual overrides. Some editors put a byte order mark in front,
/// which means nothing there, as the file itself is never given to Godot.
pub fn read_overrides(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = bounded::read_file(path, MAX_OVERRIDE_BYTES)?;
    if bytes.starts_with(BOM) {
        bytes.drain(..BOM.len());
    }
    Ok(bytes)
}

enum Line<'a> {
    Header(&'a str),
    Set(&'a str, Value<'a>),
}

#[derive(Clone, Copy)]
enum Value<'a> {
    Text(&'a str),
    Null,
    /// A number or a boolean.
    Other,
}

fn trim(bytes: &[u8]) -> &[u8] {
    let blank = |b: &u8| matches!(b, b' ' | b'\t');
    let start = bytes.iter().position(|b| !blank(b)).unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !blank(b))
        .map_or(start, |i| i + 1);
    &bytes[start..end]
}

/// Nothing but blanks and a comment.
fn quiet(bytes: &[u8]) -> bool {
    matches!(trim(bytes).first(), None | Some(b';'))
}

fn is_number(text: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let text = text.strip_prefix('-').unwrap_or(text);
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (text, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (mantissa, None),
    };
    digits(whole)
        && fraction.is_none_or(digits)
        && exponent.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)))
}

/// A line of the only shapes a switch is trusted over: blank, a comment, `[section]`, or
/// `key=value` with a plain key and a one-line string without escapes, a number, a boolean or
/// `null`. `Some(None)` is a line that sets nothing. `None` is any other line.
fn strict_line(line: &[u8]) -> Option<Option<Line<'_>>> {
    let line = match line.strip_suffix(b"\n") {
        Some(line) => line.strip_suffix(b"\r").unwrap_or(line),
        None => line,
    };
    // Godot takes a lone `\r` as a blank, and stops in places at a NUL.
    if line.iter().any(|&b| matches!(b, b'\r' | 0)) {
        return None;
    }
    if quiet(line) {
        return Some(None);
    }
    let line = trim(line);
    if let Some(rest) = line.strip_prefix(b"[") {
        let end = rest.iter().position(|&b| b == b']')?;
        let name = &rest[..end];
        let plain = name
            .iter()
            .all(|&b| matches!(b, b' '..=b'~') && b != b'\\' && b != b'[');
        let name = std::str::from_utf8(trim(name)).ok()?;
        return (plain && !name.is_empty() && quiet(&rest[end + 1..]))
            .then_some(Some(Line::Header(name)));
    }
    let equals = line.iter().position(|&b| b == b'=')?;
    let key = trim(&line[..equals]);
    let plain = |b: &u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'/' | b'-');
    if key.is_empty() || !key.iter().all(plain) {
        return None;
    }
    let key = std::str::from_utf8(key).ok()?;
    let value = trim(&line[equals + 1..]);
    let value = if let Some(rest) = value.strip_prefix(b"\"") {
        let end = rest.iter().position(|&b| b == b'"')?;
        let text = std::str::from_utf8(&rest[..end]).ok()?;
        let plain = |c: char| c != '\\' && (c == '\t' || !c.is_control());
        if !text.chars().all(plain) || !quiet(&rest[end + 1..]) {
            return None;
        }
        Value::Text(text)
    } else {
        let end = value
            .iter()
            .position(|b| matches!(b, b' ' | b'\t' | b';'))
            .unwrap_or(value.len());
        if !quiet(&value[end..]) {
            return None;
        }
        match std::str::from_utf8(&value[..end]).ok()? {
            "null" => Value::Null,
            "true" | "false" => Value::Other,
            number if is_number(number) => Value::Other,
            _ => return None,
        }
    };
    Some(Some(Line::Set(key, value)))
}

/// What a line of any other file seems to set: a header, an assignment, or a header with an
/// assignment behind it. Only for listing.
fn loose_line(line: &str) -> [Option<Line<'_>>; 2] {
    let mut line = line.trim_start_matches('\u{feff}').trim();
    if line.starts_with([';', '#']) {
        return [None, None];
    }
    let mut header = None;
    if let Some((name, rest)) = line.strip_prefix('[').and_then(|r| r.split_once(']')) {
        header = Some(Line::Header(name.trim()));
        line = rest.trim();
    }
    let set = line.split_once('=').and_then(|(key, value)| {
        let key = key.trim().trim_matches('"');
        (!key.is_empty() && !key.starts_with([';', '#']))
            .then(|| Line::Set(key, loose_value(value.trim())))
    });
    [header, set]
}

/// The first quoted string, such as the one in `NodePath("res://a.gd")`, or else the bare word.
fn loose_value(value: &str) -> Value<'_> {
    let comment = value.find([';', '#']).unwrap_or(value.len());
    match value.find('"').filter(|&quote| quote < comment) {
        Some(quote) => {
            let rest = &value[quote + 1..];
            let mut escaped = false;
            let end = rest.find(|c| {
                let closes = c == '"' && !escaped;
                escaped = c == '\\' && !escaped;
                closes
            });
            Value::Text(&rest[..end.unwrap_or(rest.len())])
        }
        None => match value[..comment].trim() {
            "null" => Value::Null,
            word => Value::Text(word),
        },
    }
}

/// The script a value names, if it is outside `mods/`.
fn external_target(value: Value<'_>) -> Option<&str> {
    let Value::Text(text) = value else {
        return None;
    };
    let target = text.trim();
    let target = target.strip_prefix('*').unwrap_or(target).trim();
    (!target.is_empty() && !target_under_mods(target)).then_some(target)
}

/// What the lines so far say about one autoload name.
struct Name<'a> {
    name: &'a str,
    /// Some live line sets it to something.
    loads: bool,
    /// Some live line is not a script from outside `mods/`, so the name is not switched.
    mixed: bool,
}

impl Name<'_> {
    /// Some line that is not switched off sets it.
    fn live(&self) -> bool {
        self.loads || self.mixed
    }
}

/// A line that loads, or loaded before it was switched off, a script from outside `mods/`.
struct ScriptLine<'a> {
    /// Where the line starts. Only meaningful in a strict file.
    at: usize,
    name: usize,
    section: &'a str,
    key: &'a str,
    value: &'a str,
    target: &'a str,
    off: bool,
}

/// Where the settings below a header go, worked out once so that a long header costs nothing on
/// the lines under it.
#[derive(Clone, Copy)]
enum Section {
    Top,
    /// The key names the autoload.
    Autoloads,
    /// The header names the autoload: `[autoload/Name]`.
    One(usize),
    Other,
}

struct Scan<'a> {
    strict: bool,
    names: Vec<Name<'a>>,
    ids: HashMap<&'a str, usize>,
    lines: Vec<ScriptLine<'a>>,
    header: &'a str,
    section: Section,
    /// What is left of `SECOND_FILE` for a key to spell under the current header.
    second_file: Option<&'static str>,
    /// The file has Godot load another one.
    redirected: bool,
}

impl<'a> Scan<'a> {
    fn new(strict: bool) -> Self {
        Scan {
            strict,
            names: Vec::new(),
            ids: HashMap::new(),
            lines: Vec::new(),
            header: "",
            section: Section::Top,
            second_file: Some(SECOND_FILE),
            redirected: false,
        }
    }

    fn id(&mut self, name: &'a str) -> usize {
        *self.ids.entry(name).or_insert_with(|| {
            self.names.push(Name {
                name,
                loads: false,
                mixed: false,
            });
            self.names.len() - 1
        })
    }

    /// Godot's names are case-sensitive. A loose scan is not, so that it hides less.
    fn is_autoload(&self, part: &str) -> bool {
        ["autoload", "autoload_prepend"].iter().any(|word| {
            if self.strict {
                part == *word
            } else {
                part.eq_ignore_ascii_case(word)
            }
        })
    }

    fn line(&mut self, at: usize, line: Line<'a>, off: bool) {
        let (key, value) = match line {
            Line::Header(header) => {
                self.header = header;
                // Godot reads anything after a `.` as a feature of the setting.
                self.second_file = match header.strip_prefix(SECOND_FILE) {
                    Some(feature) if feature.starts_with('.') => Some(""),
                    _ => SECOND_FILE
                        .strip_prefix(header)
                        .and_then(|rest| rest.strip_prefix('/')),
                };
                let mut parts = header.split('/');
                let autoload = parts.next().is_some_and(|p| self.is_autoload(p));
                self.section = match parts.next() {
                    _ if !autoload => Section::Other,
                    Some(name) => Section::One(self.id(name)),
                    None => Section::Autoloads,
                };
                return;
            }
            Line::Set(key, value) => (key, value),
        };
        // A suffix such as `.windows` still names the setting.
        self.redirected |= !off
            && self.second_file.is_some_and(|rest| key.starts_with(rest))
            && !matches!(value, Value::Null | Value::Text(""));
        let mut parts = key.split('/');
        let name = match self.section {
            Section::Top if parts.next().is_some_and(|p| self.is_autoload(p)) => {
                parts.next().map(|name| self.id(name))
            }
            Section::Autoloads => parts.next().map(|name| self.id(name)),
            Section::One(name) => Some(name),
            Section::Top | Section::Other => None,
        };
        let Some(name) = name else {
            return;
        };
        let target = external_target(value);
        if !off {
            self.names[name].loads |= !matches!(value, Value::Null | Value::Text(""));
            self.names[name].mixed |= target.is_none();
        }
        if let (Some(target), Value::Text(value)) = (target, value) {
            self.lines.push(ScriptLine {
                at,
                name,
                section: self.header,
                key,
                value,
                target,
                off,
            });
        }
    }
}

/// Every line with its terminator, and the offset it starts at.
fn lines(bytes: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    bytes
        .split_inclusive(|&b| b == b'\n')
        .scan(0, |next, line| {
            let start = *next;
            *next += line.len();
            Some((start, line))
        })
}

fn is_strict(bytes: &[u8]) -> bool {
    !bytes.starts_with(BOM) && lines(bytes).all(|(_, line)| strict_line(line).is_some())
}

impl Scan<'_> {
    /// Whether what the game loads from this file is known.
    fn followed(&self) -> bool {
        self.strict && !self.redirected
    }
}

/// `text` is the file made UTF-8, which only a loose scan reads.
fn scan<'a>(bytes: &'a [u8], text: &'a str) -> Scan<'a> {
    let mut scan = Scan::new(is_strict(bytes));
    if scan.strict {
        for (at, line) in lines(bytes) {
            if let Some(rest) = line.strip_prefix(OFF_MARK.as_bytes()) {
                // Only a line holding a setting was ever switched off.
                if let Some(Some(set @ Line::Set(_, value))) = strict_line(rest)
                    && external_target(value).is_some()
                {
                    scan.line(at, set, true);
                }
            } else if let Some(Some(read)) = strict_line(line) {
                scan.line(at, read, false);
            }
        }
    } else {
        for line in text.split('\n') {
            let (line, off) = match line.strip_prefix(OFF_MARK) {
                Some(rest) => (rest, true),
                None => (line, false),
            };
            for read in loose_line(line).into_iter().flatten() {
                if !off || matches!(read, Line::Set(..)) {
                    scan.line(0, read, off);
                }
            }
        }
    }
    scan
}

/// The file with the lines starting at `starts`, which ascend, marked or unmarked.
fn marked(bytes: &[u8], starts: &[usize], mark: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + starts.len() * OFF_MARK.len());
    let mut copied = 0;
    for &start in starts {
        out.extend_from_slice(&bytes[copied..start]);
        copied = start;
        if mark {
            out.extend_from_slice(OFF_MARK.as_bytes());
        } else {
            copied += OFF_MARK.len();
        }
    }
    out.extend_from_slice(&bytes[copied..]);
    out
}

/// Is this `res://` (or relative) target inside the game's `mods/` folder? Absolute paths and
/// paths that climb out of the game folder are not.
fn target_under_mods(value: &str) -> bool {
    let path = match value.get(..6) {
        Some(scheme) if scheme.eq_ignore_ascii_case("res://") => &value[6..],
        _ => value,
    };
    if path.starts_with('/') || path.starts_with('\\') {
        return false;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return false;
                }
            }
            other => parts.push(other),
        }
    }
    parts
        .first()
        .is_some_and(|first| first.eq_ignore_ascii_case(game::MODS_DIR))
}

/// The scripts loaded from outside `mods/`, in the order their names first appear.
pub fn entries(bytes: &[u8]) -> Vec<Entry> {
    let text = String::from_utf8_lossy(bytes);
    let scan = scan(bytes, &text);
    let mut entries: Vec<Entry> = Vec::new();
    let mut places: Vec<Option<usize>> = vec![None; scan.names.len()];
    for line in &scan.lines {
        let name = &scan.names[line.name];
        let at = *places[line.name].get_or_insert_with(|| {
            entries.push(Entry {
                name: name.name.to_owned(),
                targets: Vec::new(),
                // Where the file can't be followed, no name is known to be off.
                on: !scan.followed() || name.loads,
                switchable: scan.followed() && !name.mixed,
            });
            entries.len() - 1
        });
        entries[at].targets.push(line.target.to_owned());
    }
    entries
}

/// The file with every line of `name` switched on or off. A name that cannot be switched leaves
/// the file as it is.
pub fn switched(bytes: &[u8], name: &str, on: bool) -> Vec<u8> {
    let text = String::from_utf8_lossy(bytes);
    let scan = scan(bytes, &text);
    let id = scan.ids.get(name).copied();
    let Some(id) = id.filter(|&id| scan.followed() && !scan.names[id].mixed) else {
        return bytes.to_vec();
    };
    // On takes the mark off the marked lines; off marks the live ones.
    let starts: Vec<usize> = scan
        .lines
        .iter()
        .filter(|l| l.name == id && l.off == on)
        .map(|l| l.at)
        .collect();
    marked(bytes, &starts, !on)
}

/// What to keep of the lines that are switched off, now that the file reads `bytes`. A name the
/// file does not have stays as `known` has it, and a name that a live line sets is dropped.
pub fn off_lines(bytes: &[u8], known: &OffLines) -> OffLines {
    let text = String::from_utf8_lossy(bytes);
    let scan = scan(bytes, &text);
    let mut kept = known.clone();
    if !scan.followed() {
        return kept;
    }
    for name in &scan.names {
        kept.remove(name.name);
    }
    for line in &scan.lines {
        let name = &scan.names[line.name];
        if !name.live() {
            kept.entry(name.name.to_owned()).or_default().push(OffLine {
                section: line.section.to_owned(),
                key: line.key.to_owned(),
                value: line.value.to_owned(),
            });
        }
    }
    kept
}

/// The names in `known` that the file no longer has.
pub fn lost_entries(bytes: &[u8], known: &OffLines) -> Vec<Entry> {
    let text = String::from_utf8_lossy(bytes);
    let scan = scan(bytes, &text);
    known
        .iter()
        .filter(|(name, _)| !scan.ids.contains_key(name.as_str()))
        .map(|(name, lines)| Entry {
            name: name.clone(),
            targets: lines
                .iter()
                .filter_map(|l| external_target(Value::Text(&l.value)))
                .map(str::to_owned)
                .collect(),
            on: false,
            switchable: scan.followed(),
        })
        .collect()
}

/// The file with the lines of a lost name put back, each at the end of its section. The file is
/// left as it is when it still has the name or can't be followed.
pub fn restored(bytes: &[u8], name: &str, lines: &[OffLine]) -> Vec<u8> {
    let mut new = bytes.to_vec();
    for line in lines {
        let value = format!("\"{}\"", line.value);
        new = with_line(&new, &line.section, &line.key, &value);
    }
    // config.json can be edited by hand, so what it gave is read back before it is used.
    let before = String::from_utf8_lossy(bytes);
    let before = scan(bytes, &before);
    let after = String::from_utf8_lossy(&new);
    let after = scan(&new, &after);
    let fits = !before.ids.contains_key(name)
        && after.followed()
        && after.lines.len() == before.lines.len() + lines.len()
        && after
            .ids
            .get(name)
            .is_some_and(|&id| !after.names[id].mixed);
    if fits { new } else { bytes.to_vec() }
}

/// The file with `key=value` added at the end of the last `[into]`, which is made if there is none.
fn with_line(bytes: &[u8], into: &str, key: &str, value: &str) -> Vec<u8> {
    let newline = if bytes.windows(2).any(|w| w == b"\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut section = "";
    let mut end = into.is_empty().then_some(0);
    for (at, text) in lines(bytes) {
        let read = strict_line(text).flatten();
        if let Some(Line::Header(header)) = read {
            section = header;
        }
        if section == into && read.is_some() {
            end = Some(at + text.len());
        }
    }
    let header = match end {
        Some(_) => String::new(),
        None => format!("[{into}]{newline}"),
    };
    let (head, tail) = bytes.split_at(end.unwrap_or(bytes.len()));
    let gap = if head.is_empty() || head.ends_with(b"\n") {
        ""
    } else {
        newline
    };
    let added = format!("{gap}{header}{key}={value}{newline}");
    [head, added.as_bytes(), tail].concat()
}

/// Puts `new` in place of the file at `path`, if it still holds `expected`. Written beside it and
/// renamed over it, so every failure leaves the original whole.
pub fn replace(path: &Path, expected: &[u8], new: &[u8]) -> Result<()> {
    check_unchanged(path, expected)?;
    // A linked file is rewritten where it is, not turned into a plain one.
    let real = fs::canonicalize(path).map_err(Error::io(path))?;
    let metadata = fs::metadata(&real).map_err(Error::io(&real))?;
    if metadata.permissions().readonly() {
        return Err(Error::OverrideReadOnly);
    }
    let folder = real.parent().unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(folder).map_err(Error::io(folder))?;
    temp.write_all(new).map_err(Error::io(temp.path()))?;
    temp.as_file().sync_all().map_err(Error::io(temp.path()))?;
    check_unchanged(path, expected)?;
    temp.persist(&real).map_err(|e| Error::io(&real)(e.error))?;
    Ok(())
}

/// Writes the file at `path`, unless there is one.
pub fn create(path: &Path, bytes: &[u8]) -> Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(folder).map_err(Error::io(folder))?;
    temp.write_all(bytes).map_err(Error::io(temp.path()))?;
    temp.as_file().sync_all().map_err(Error::io(temp.path()))?;
    match temp.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => Err(Error::OverrideChanged),
        Err(e) => Err(Error::io(path)(e.error)),
    }
}

/// Deletes the file at `path`, if it still holds `expected`.
pub fn remove(path: &Path, expected: &[u8]) -> Result<()> {
    check_unchanged(path, expected)?;
    fs::remove_file(path).map_err(Error::io(path))
}

fn check_unchanged(path: &Path, expected: &[u8]) -> Result<()> {
    match bounded::read_file(path, MAX_OVERRIDE_BYTES) {
        Ok(current) if current == expected => Ok(()),
        Ok(_) => Err(Error::OverrideChanged),
        Err(e) if e.kind() == io::ErrorKind::NotFound || bounded::is_too_large(&e) => {
            Err(Error::OverrideChanged)
        }
        Err(e) => Err(Error::io(path)(e)),
    }
}

type Digest256 = [u8; 32];

/// Takes the fingerprints of one reading of the file. A file can name one script, or one folder,
/// on every line, so each is read once.
pub struct Fingerprinter<'a> {
    game_dir: &'a Path,
    user_dir: Option<&'a Path>,
    /// The game folder, the user folder and every folder above them.
    held: HashSet<String>,
    /// How many more folder entries may be looked at.
    budget: usize,
    targets: HashMap<String, Option<(Digest256, bool)>>,
    folders: HashMap<PathBuf, Option<Digest256>>,
}

impl<'a> Fingerprinter<'a> {
    pub fn new(game_dir: &'a Path, user_dir: Option<&'a Path>) -> Self {
        let held = [Some(game_dir), user_dir]
            .into_iter()
            .flatten()
            .flat_map(Path::ancestors)
            .map(folder_key)
            .collect();
        Fingerprinter {
            game_dir,
            user_dir,
            held,
            budget: MAX_SCRIPT_FOLDER_ENTRIES,
            targets: HashMap::new(),
            folders: HashMap::new(),
        }
    }

    /// A hash of each target and every `.gd` under its folder, to notice that they changed.
    /// `None` when a target can't be found from here, such as `uid://`, or something can't be
    /// read.
    pub fn of(&mut self, targets: &[String]) -> Option<Fingerprint> {
        let mut hash = Sha256::new();
        let mut missing = false;
        let mut seen = HashSet::new();
        for target in targets {
            if !seen.insert(target) {
                continue;
            }
            let (digest, gone) = match self.targets.get(target) {
                Some(known) => *known,
                None => {
                    let read = self.target(target);
                    self.targets.insert(target.clone(), read);
                    read
                }
            }?;
            hash_part(&mut hash, target.as_bytes());
            hash.update(digest);
            missing |= gone;
        }
        let hash = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Some(Fingerprint { hash, missing })
    }

    /// The hash of one target with its folder, and whether its file is missing.
    fn target(&mut self, target: &str) -> Option<(Digest256, bool)> {
        let path = resolve(self.game_dir, self.user_dir, target)?;
        let folder = path.parent()?;
        let mut hash = Sha256::new();
        let missing = match File::open(&path) {
            Ok(file) => {
                hash_file(&mut hash, file)?;
                false
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => true,
            Err(_) => return None,
        };
        let scripts = match self.folders.get(folder) {
            Some(known) => *known,
            None => {
                let read = self.folder(folder);
                self.folders.insert(folder.to_path_buf(), read);
                read
            }
        }?;
        hash.update([u8::from(missing)]);
        hash.update(scripts);
        Some((hash.finalize().into(), missing))
    }

    fn folder(&mut self, folder: &Path) -> Option<Digest256> {
        // A folder that holds the game or its saves is not the script's own to walk.
        let shared = self.held.contains(&folder_key(folder));
        let mut scripts = Vec::new();
        find_scripts(folder, !shared, &mut self.budget, &mut scripts)?;
        scripts.sort();
        let mut hash = Sha256::new();
        for script in scripts {
            let name = script.strip_prefix(folder).ok()?.to_string_lossy();
            hash_part(&mut hash, name.replace('\\', "/").as_bytes());
            hash_file(&mut hash, File::open(&script).ok()?)?;
        }
        Some(hash.finalize().into())
    }
}

fn resolve(game_dir: &Path, user_dir: Option<&Path>, target: &str) -> Option<PathBuf> {
    match target.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("res") => Some(game_dir.join(rest)),
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("user") => Some(user_dir?.join(rest)),
        Some(_) => None,
        // `join` keeps an absolute target as it is.
        None => Some(game_dir.join(target)),
    }
}

/// Length first, so that bytes can't move from one part to the next unnoticed.
fn hash_part(hash: &mut Sha256, part: &[u8]) {
    hash.update((part.len() as u64).to_le_bytes());
    hash.update(part);
}

fn hash_file(hash: &mut Sha256, mut file: File) -> Option<()> {
    let mut buffer = [0; 8192];
    let mut length = 0u64;
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
        length += read as u64;
    }
    hash.update(length.to_le_bytes());
    Some(())
}

/// Adds the `.gd` files in `folder`, and below it if `deep`. Links to folders are not followed.
fn find_scripts(
    folder: &Path,
    deep: bool,
    budget: &mut usize,
    found: &mut Vec<PathBuf>,
) -> Option<()> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Some(()),
        Err(_) => return None,
    };
    for entry in entries {
        let entry = entry.ok()?;
        *budget = budget.checked_sub(1)?;
        let path = entry.path();
        if entry.file_type().ok()?.is_dir() {
            if deep {
                find_scripts(&path, deep, budget, found)?;
            }
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("gd"))
            && path.is_file()
        {
            found.push(path);
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGETS: [&str; 1] = ["res://NDIV_Research/Pilot.gd"];

    /// Every kind of byte a switch has to leave alone: mixed line endings, blanks, comments, a
    /// byte that is not UTF-8, other sections, duplicate names and no final newline.
    fn fixture() -> Vec<u8> {
        let mut bytes =
            b"[application]\r\nx=1\r\n[autoload]\r\nA=\"*res://pkg/a.gd\" ; keep\r\n".to_vec();
        bytes.extend_from_slice(b"; \xd6\xd0 comment\n; # \"comment\r\n");
        bytes.extend_from_slice(b"  B = \"res://pkg/b.gd\"\n;B=\"res://pkg/hand.gd\"\r\n");
        bytes.extend_from_slice(b"Inside=\"res://mods/x/x.gd\"\n\n[display]\r\nA=-1.5e3\r\n");
        bytes.extend_from_slice(b"[autoload_prepend]\nb=false\nA=\"res://pkg/a2.gd\"");
        bytes
    }

    fn entry<'a>(entries: &'a [Entry], name: &str) -> &'a Entry {
        entries.iter().find(|e| e.name == name).unwrap()
    }

    /// The names listed, whether each may be loading, and whether it can be switched.
    fn rows(bytes: &[u8]) -> Vec<(String, bool, bool)> {
        entries(bytes)
            .into_iter()
            .map(|e| (e.name, e.on, e.switchable))
            .collect()
    }

    fn row(name: &str, on: bool, switchable: bool) -> (String, bool, bool) {
        (name.to_owned(), on, switchable)
    }

    fn untouched(bytes: &[u8], name: &str) {
        for on in [false, true] {
            assert_eq!(switched(bytes, name, on), bytes, "{name} {on}");
        }
    }

    #[test]
    fn off_marks_only_the_names_lines_and_on_gives_back_every_byte() {
        let before = fixture();
        let off = switched(&before, "A", false);
        let expected = String::from_utf8_lossy(&before)
            .replace("A=\"*res", ";ndivmm-off A=\"*res")
            .replace("A=\"res://pkg/a2", ";ndivmm-off A=\"res://pkg/a2");
        assert_eq!(String::from_utf8_lossy(&off), expected);
        assert_eq!(off.len(), before.len() + 2 * OFF_MARK.len());
        assert_eq!(rows(&off), [row("A", false, true), row("B", true, true)]);
        assert_eq!(switched(&off, "A", false), off);
        assert_eq!(switched(&off, "A", true), before);
        assert_eq!(switched(&before, "A", true), before);
    }

    #[test]
    fn duplicate_names_are_one_entry_that_shows_the_last_target() {
        let found = entries(&fixture());
        assert_eq!(
            rows(&fixture()),
            [row("A", true, true), row("B", true, true)]
        );
        assert_eq!(
            entry(&found, "A").targets,
            ["res://pkg/a.gd", "res://pkg/a2.gd"]
        );
        assert_eq!(entry(&found, "B").targets, ["res://pkg/b.gd"]);
    }

    #[test]
    fn every_way_of_naming_an_autoload_is_one_name() {
        let text = concat!(
            "autoload/A=\"res://a.gd\"\n[autoload_prepend]\nA=\"res://b.gd\"\n",
            "[autoload/A]\nx=\"res://c.gd\"\n[autoload]\nA/y=\"res://d.gd\"\n",
        );
        let found = entries(text.as_bytes());
        assert_eq!(rows(text.as_bytes()), [row("A", true, true)]);
        assert_eq!(found[0].targets.len(), 4);
        let off = switched(text.as_bytes(), "A", false);
        assert_eq!(rows(&off), [row("A", false, true)]);
        assert_eq!(switched(&off, "A", true), text.as_bytes());
        // Godot's names are case-sensitive.
        assert!(entries(b"[AutoLoad]\nA=\"res://a.gd\"\n").is_empty());
    }

    /// Another live line would still load, or would cancel the script, so the box stays locked.
    #[test]
    fn a_name_with_any_other_kind_of_line_is_locked() {
        const ONE: &str = "One=\"res://pkg/one.gd\"";
        for other in [
            "One=\"res://mods/m/m.gd\"",
            "One=null",
            "One=\"\"",
            "One=5",
            "One/x=true",
        ] {
            for body in [format!("{ONE}\n{other}\n"), format!("{other}\n{ONE}\n")] {
                let text = format!("[autoload]\n{body}");
                assert_eq!(rows(text.as_bytes()), [row("One", true, false)], "{text:?}");
                untouched(text.as_bytes(), "One");
            }
        }
        let cancelled = b"[autoload]\n;ndivmm-off One=\"res://one.gd\"\nOne=null\n";
        assert_eq!(rows(cancelled), [row("One", false, false)]);
        let moved = b"[autoload]\n;ndivmm-off One=\"res://one.gd\"\nOne=\"res://mods/m.gd\"\n";
        assert_eq!(rows(moved), [row("One", true, false)]);
    }

    /// Outside the plain shapes Godot's reading is not known, so what is named is listed as
    /// running, a switched-off line included, and nothing is switched.
    #[test]
    fn any_other_shape_of_line_locks_every_row_and_reads_none_as_off() {
        for odd in [
            &b"m=\"two\nlines\""[..],
            b"ui={\n}",
            b"B=\"res://b.gd",
            b"B=res://b.gd",
            b"B=\"res://b.gd\" C=\"res://c.gd\"",
            b"B=",
            b"junk",
            b"# note",
            b"B =x",
            b"a b=1",
            b"\"B\"=1",
            b"B=\"\\u0041\"",
            b"B=\"\xff\"",
            b"B=nil",
            b"B=.5",
            b"B=1x",
            b"[]",
            b"[a] x=1",
            b"[a\\]",
            b"\xc3\xa9=1",
            b"a=1\r\r",
            b"; \0",
            b"; \r x",
            b"\x0ca=1",
        ] {
            let mut text = b"[autoload]\n;ndivmm-off A=\"res://a.gd\"\n".to_vec();
            text.extend_from_slice(odd);
            text.push(b'\n');
            let shown = String::from_utf8_lossy(odd);
            let found = entries(&text);
            assert!(found.iter().any(|e| e.name == "A"), "{shown}");
            assert!(found.iter().all(|e| e.on && !e.switchable), "{shown}");
            untouched(&text, "A");
        }
        let bom = [BOM, b"[autoload]\nA=\"res://a.gd\"\n"].concat();
        assert_eq!(rows(&bom), [row("A", true, false)]);
    }

    #[test]
    fn a_setting_that_loads_a_second_file_locks_every_row() {
        for setting in [
            "application/config/project_settings_override=\"res://x.cfg\"",
            "[application]\nconfig/project_settings_override=\"res://x.cfg\"",
            "[application/config]\nproject_settings_override.windows=\"res://x.cfg\"",
            "[application/config/project_settings_override.z]\ny=\"res://x.cfg\"",
            "[application/config/project_settings_override.windows.z]\ny=\"res://x.cfg\"",
        ] {
            let text = format!(";ndivmm-off autoload/A=\"res://a.gd\"\n{setting}\n");
            assert_eq!(rows(text.as_bytes()), [row("A", true, false)], "{setting}");
            untouched(text.as_bytes(), "A");
        }
        let empty = b";ndivmm-off autoload/A=\"res://a.gd\"\n[application]\nconfig/project_settings_override=\"\"\n";
        assert_eq!(rows(empty), [row("A", false, true)]);
    }

    #[test]
    fn a_locked_file_still_lists_what_it_names() {
        for (body, target) in [
            ("A=NodePath(\"res://pkg/a.gd\")", "res://pkg/a.gd"),
            ("A=&\"res://pkg/a.gd\"", "res://pkg/a.gd"),
            ("A=String(\"*res://pkg/a.gd\")", "res://pkg/a.gd"),
            ("A=res://pkg/a.gd ; c", "res://pkg/a.gd"),
            ("\"A\"=\"res://pkg/a.gd\"", "res://pkg/a.gd"),
            ("A=\"res://pkg/a.gd\nB=1", "res://pkg/a.gd"),
        ] {
            let found = entries(format!("[autoload]\n{body}\n").as_bytes());
            assert_eq!(found[0].name, "A", "{body}");
            assert_eq!(found[0].targets, [target], "{body}");
        }
        assert_eq!(
            rows(b"[AutoLoad] A=\"res://a.gd\"\n"),
            [row("A", true, false)]
        );
        assert!(entries(b"x={\n}\n[autoload]\n;A=\"res://a.gd\"\nB=null\n").is_empty());
    }

    #[test]
    fn a_line_commented_out_by_hand_is_not_listed() {
        for text in [
            "[autoload]\n;A=\"res://a.gd\"\n",
            "[autoload]\n;ndivmm-off;A=\"res://a.gd\"\n",
            "[autoload]\n ;ndivmm-off A=\"res://a.gd\"\n",
            "[other]\n;ndivmm-off A=\"res://a.gd\"\n",
            "[autoload]\n;ndivmm-off [autoload]\n",
        ] {
            assert!(entries(text.as_bytes()).is_empty(), "{text}");
        }
    }

    /// A header or a section name copied or rescanned for each line below it would not finish.
    #[test]
    fn a_long_header_costs_nothing_on_the_lines_below_it() {
        let long = "s".repeat(1 << 19);
        for header in [format!("[{long}]"), format!("[autoload/{long}]")] {
            let text = format!("{header}\n{}", "a=1\n".repeat(1 << 17));
            assert!(entries(text.as_bytes()).is_empty());
        }
    }

    fn off(bytes: &[u8]) -> OffLines {
        off_lines(bytes, &OffLines::new())
    }

    #[test]
    fn lost_lines_go_back_to_the_end_of_their_own_sections() {
        let known = off(concat!(
            ";ndivmm-off autoload/A=\"res://a.gd\"\n[autoload_prepend]\n",
            ";ndivmm-off A=\"res://a1.gd\"\n[autoload]\n;ndivmm-off A=\"*res://a2.gd\" ; note\n",
        )
        .as_bytes());
        let rewritten = b"[autoload]\r\n\r\nB=\"res://b.gd\"\r\n\r\n[ndiv]\r\nx=1";
        let lost = lost_entries(rewritten, &known);
        assert_eq!(
            lost[0].targets,
            ["res://a.gd", "res://a1.gd", "res://a2.gd"]
        );
        let back = restored(rewritten, "A", &known["A"]);
        assert_eq!(
            String::from_utf8_lossy(&back),
            concat!(
                "autoload/A=\"res://a.gd\"\r\n[autoload]\r\n\r\nB=\"res://b.gd\"\r\n",
                "A=\"*res://a2.gd\"\r\n\r\n[ndiv]\r\nx=1\r\n",
                "[autoload_prepend]\r\nA=\"res://a1.gd\"\r\n",
            )
        );
        assert_eq!(rows(&back), [row("A", true, true), row("B", true, true)]);
        assert!(off_lines(&back, &known).is_empty());
    }

    #[test]
    fn nothing_is_put_back_that_would_not_be_exactly_the_script() {
        let line = |section: &str, key: &str, value: &str| OffLine {
            section: section.into(),
            key: key.into(),
            value: value.into(),
        };
        let file = b"[autoload]\nB=\"res://b.gd\"\n";
        for bad in [
            line("autoload", "A", "res://a.gd\"\nC=\"res://c.gd"),
            line("autoload", "A", "res://mods/a.gd"),
            line("autoload", "C", "res://c.gd"),
            line("autoload]\n[x", "A", "res://a.gd"),
            line("display", "A", "res://a.gd"),
        ] {
            assert_eq!(
                restored(file, "A", std::slice::from_ref(&bad)),
                file,
                "{bad:?}"
            );
        }
        let good = [line("autoload", "A", "res://a.gd")];
        for keeps in [
            &b"[autoload]\nA=null\n"[..],
            b"[autoload]\nm=\"two\nlines\"\n",
        ] {
            assert_eq!(restored(keeps, "A", &good), keeps);
        }
        assert_ne!(restored(file, "A", &good), file);
    }

    #[test]
    fn a_file_that_cannot_be_followed_changes_nothing_that_is_known() {
        let known = off(b"[autoload]\n;ndivmm-off A=\"res://a.gd\"\n");
        assert_eq!(
            off_lines(b"[autoload]\nA=\"res://a.gd\"\nx={\n}\n", &known),
            known
        );
        assert!(!lost_entries(b"x={\n}\n", &known)[0].switchable);
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn replace_writes_only_over_what_was_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(OVERRIDE_FILE);
        assert!(matches!(
            replace(&path, b"one", b"two"),
            Err(Error::OverrideChanged)
        ));
        assert!(listing(dir.path()).is_empty());

        fs::write(&path, b"one").unwrap();
        assert!(matches!(
            replace(&path, b"old", b"two"),
            Err(Error::OverrideChanged)
        ));
        assert_eq!(fs::read(&path).unwrap(), b"one");

        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions.clone()).unwrap();
        assert!(matches!(
            replace(&path, b"one", b"two"),
            Err(Error::OverrideReadOnly)
        ));
        assert_eq!(fs::read(&path).unwrap(), b"one");
        assert_eq!(listing(dir.path()), [OVERRIDE_FILE]);

        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&path, permissions).unwrap();
        replace(&path, b"one", b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(listing(dir.path()), [OVERRIDE_FILE]);
    }

    fn write(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn print(game: &Path, targets: &[&str]) -> Fingerprint {
        let targets: Vec<String> = targets.iter().map(|t| (*t).to_owned()).collect();
        Fingerprinter::new(game, None).of(&targets).unwrap()
    }

    #[test]
    fn a_fingerprint_follows_every_script_under_the_targets_folder() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path();
        let package = game.join("NDIV_Research");
        write(&package.join("Pilot.gd"), b"a");
        let mut seen = vec![print(game, &TARGETS).hash];
        let mut changed = |what: &str| {
            let now = print(game, &TARGETS);
            assert!(!seen.contains(&now.hash), "{what}");
            assert!(!now.missing, "{what}");
            seen.push(now.hash);
        };
        write(&package.join("Pilot.gd"), b"b");
        changed("edit");
        write(&package.join("lib/deep/Util.gd"), b"u");
        changed("add nested");
        write(&package.join("lib/deep/Util.gd"), b"v");
        changed("edit nested");
        fs::rename(
            package.join("lib/deep/Util.gd"),
            package.join("lib/deep/Other.gd"),
        )
        .unwrap();
        changed("rename");

        let before = print(game, &TARGETS);
        write(&package.join("notes.txt"), b"not a script");
        write(&game.join("mods/m/m.gd"), b"not in the folder");
        assert_eq!(print(game, &TARGETS), before);

        fs::remove_file(package.join("Pilot.gd")).unwrap();
        assert!(print(game, &TARGETS).missing);
        assert_ne!(print(game, &TARGETS).hash, before.hash);
    }

    #[test]
    fn a_script_beside_the_game_does_not_take_in_the_folders_below() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("game");
        write(&game.join("root.gd"), b"a");
        let before = print(&game, &["res://root.gd"]);
        write(&game.join("mods/m/m.gd"), b"m");
        assert_eq!(print(&game, &["res://root.gd"]), before);
        write(&dir.path().join("out.gd"), b"o");
        let above = print(&game, &["res://../out.gd"]);
        write(&game.join("mods/m/m.gd"), b"n");
        assert_eq!(print(&game, &["res://../out.gd"]), above);
    }

    #[test]
    fn a_target_that_cannot_be_found_from_here_has_no_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        for target in ["uid://abc", "user://a.gd"] {
            assert_eq!(
                Fingerprinter::new(dir.path(), None).of(&[target.to_owned()]),
                None,
                "{target}"
            );
        }
    }

    #[test]
    fn an_oversized_override_file_is_not_read() {
        let t = tempfile::tempdir().unwrap();
        let file = std::fs::File::create(t.path().join(OVERRIDE_FILE)).unwrap();
        file.set_len(MAX_OVERRIDE_BYTES + 1).unwrap();
        assert!(read(t.path()).is_err());
    }
}
