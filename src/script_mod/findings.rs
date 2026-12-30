//! What a package's files reach for, found by searching them for words. A warning aid: it parses
//! no script, so it can't tell what code does, and finding nothing does not clear a mod.

use std::collections::{HashMap, HashSet};
use std::io::{self, Cursor, Read};

use sha2::{Digest, Sha256};

use super::has_extension;
use crate::{archive, bounded, import};

/// How much of one file is read.
const MAX_FILE: u64 = 64 << 20;
/// How much of a package is read in all.
const READ_BUDGET: u64 = 256 << 20;
/// How much of the files that are not searched is read to tell one version of them from another.
const HASH_BUDGET: u64 = 512 << 20;
const MAX_FINDINGS: usize = 4000;
/// Of one group in one file.
const MAX_PER_FILE: usize = 100;

const TEXT: [&str; 4] = ["gd", "gdshader", "tscn", "tres"];
const BINARY: [&str; 2] = ["scn", "res"];
/// A file with one of these is a finding by itself.
const NATIVE: [&str; 5] = ["gdextension", "dll", "exe", "com", "ps1"];

const PROGRAM_WORDS: [&str; 4] = [
    "execute_with_pipe",
    "create_process",
    "create_instance",
    "shell_open",
];
const NATIVE_WORDS: [&str; 2] = ["GDExtensionManager", "load_extension"];
const NETWORK_WORDS: [&str; 23] = [
    "HTTPRequest",
    "HTTPClient",
    "StreamPeerTCP",
    "StreamPeerTLS",
    "StreamPeerUDS",
    "TCPServer",
    "UDPServer",
    "UDSServer",
    "PacketPeerUDP",
    "PacketPeerDTLS",
    "DTLSServer",
    "WebSocketPeer",
    "WebSocketMultiplayerPeer",
    "ENetConnection",
    "ENetMultiplayerPeer",
    "ENetPacketPeer",
    "WebRTCPeerConnection",
    "WebRTCMultiplayerPeer",
    "WebRTCDataChannel",
    "UPNP",
    "resolve_hostname",
    "resolve_hostname_addresses",
    "resolve_hostname_queue_item",
];
const DYNAMIC_WORDS: [&str; 4] = [
    "source_code",
    "Expression",
    "bytes_to_var_with_objects",
    "ClassDB",
];
const PACK_WORDS: [&str; 1] = ["load_resource_pack"];

/// What a finding is about, in the order the groups are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Programs,
    Native,
    Network,
    Dynamic,
    Packs,
    Unchecked,
}

impl Group {
    pub const ALL: [Self; 6] = [
        Self::Programs,
        Self::Native,
        Self::Network,
        Self::Dynamic,
        Self::Packs,
        Self::Unchecked,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub group: Group,
    /// Its path in the package. A file in a zip reads `outer.zip → inner/path`.
    pub file: String,
    /// Only in a text file.
    pub line: Option<u32>,
    /// The word that was matched. `None` when the file is itself the finding.
    pub what: Option<String>,
    /// Stands for the group and what shows it: the line's text, the name in a compiled file, or
    /// the file's hash. Where it is in the package is not part of it.
    key: [u8; 32],
}

/// The findings of `new` that `base` has no match for, one flag for each.
pub(super) fn new_since(new: &[Finding], base: &[Finding]) -> Vec<bool> {
    let had: HashSet<[u8; 32]> = base.iter().map(|f| f.key).collect();
    new.iter().map(|f| !had.contains(&f.key)).collect()
}

/// Where the files to search come from.
pub(super) trait Files {
    /// Hands the file at `at` to `with`.
    fn open(&mut self, at: usize, with: &mut dyn FnMut(&mut dyn Read)) -> io::Result<()>;
}

/// A file to search: its place in `Files`, its path and its size.
pub(super) struct File {
    pub at: usize,
    pub path: String,
    pub size: u64,
}

pub(super) fn scan(source: &mut dyn Files, mut files: Vec<File>) -> Vec<Finding> {
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let mut search = Search {
        found: Vec::new(),
        in_file: HashMap::new(),
        budget: READ_BUDGET,
        hash_budget: HASH_BUDGET,
        full: false,
    };
    for file in &files {
        search.file(source, file);
    }
    search.found.sort_by_key(|f| f.group);
    search.found
}

struct Search {
    found: Vec<Finding>,
    /// How many of each group the file being searched has.
    in_file: HashMap<Group, usize>,
    budget: u64,
    hash_budget: u64,
    /// No more findings are taken.
    full: bool,
}

/// What a file is, going by its name.
enum Kind {
    Text,
    Compiled,
    Binary,
    Zip,
    Native,
    /// A `.pck`.
    Packed,
}

fn kind(path: &str) -> Option<Kind> {
    let is = |extensions: &[&str]| has_extension(path, extensions);
    Some(if is(&TEXT) {
        Kind::Text
    } else if is(&["gdc"]) {
        Kind::Compiled
    } else if is(&BINARY) {
        Kind::Binary
    } else if is(&["zip"]) {
        Kind::Zip
    } else if is(&NATIVE) {
        Kind::Native
    } else if is(&["pck"]) {
        Kind::Packed
    } else {
        return None;
    })
}

impl Search {
    fn file(&mut self, source: &mut dyn Files, file: &File) {
        let Some(kind) = kind(&file.path) else {
            return;
        };
        self.in_file.clear();
        match kind {
            Kind::Native => {
                let hash = self.hash_of(source, file);
                self.whole(Group::Native, &file.path, hash);
            }
            Kind::Packed => {
                let hash = self.hash_of(source, file);
                self.whole(Group::Unchecked, &file.path, hash);
            }
            kind => match self.read(source, file) {
                Some(bytes) => match kind {
                    Kind::Zip => self.zip(&file.path, &bytes),
                    kind => self.contents(&file.path, &kind, &bytes),
                },
                None => {
                    let hash = self.hash_of(source, file);
                    self.whole(Group::Unchecked, &file.path, hash);
                }
            },
        }
    }

    /// `None` when it can't be read, or is past a limit.
    fn read(&mut self, source: &mut dyn Files, file: &File) -> Option<Vec<u8>> {
        let size = self.charge(file.size)?;
        let mut read = None;
        let opened = source.open(file.at, &mut |reader| {
            read = bounded::read_entry(reader, size, size).ok();
        });
        read.filter(|_| opened.is_ok())
    }

    /// Takes a file's declared size from the budget before it is read, so that one which lies
    /// about its size costs no more than it declared. `None` when it is past a limit.
    fn charge(&mut self, size: u64) -> Option<u64> {
        if size > MAX_FILE {
            return None;
        }
        self.budget = self.budget.checked_sub(size)?;
        Some(size)
    }

    /// `None` when it can't be read, or is too much to hash.
    fn hash_of(&mut self, source: &mut dyn Files, file: &File) -> Option<[u8; 32]> {
        self.hash_budget = self.hash_budget.checked_sub(file.size)?;
        let mut hash = None;
        let opened = source.open(file.at, &mut |reader| hash = hash_all(reader, file.size));
        hash.filter(|_| opened.is_ok())
    }

    /// Searches the files of a zip that is in the package.
    fn zip(&mut self, outer: &str, bytes: &[u8]) {
        let opened = archive::open_reader(Cursor::new(bytes), outer.as_ref());
        let Ok(mut zip) = opened else {
            return self.whole(Group::Unchecked, outer, Some(sha(bytes)));
        };
        for index in 0..zip.len() {
            if self.full {
                return;
            }
            // Read as it is stored first, which names a file that can't be unpacked.
            let Ok((name, size, folder)) = zip.by_index_raw(index).map(|entry| {
                let name = entry.name().map(|n| n.replace('\\', "/"));
                (name, entry.size(), entry.is_dir())
            }) else {
                self.whole(Group::Unchecked, outer, Some(sha(bytes)));
                continue;
            };
            let Ok(name) = name else {
                self.whole(Group::Unchecked, outer, Some(sha(bytes)));
                continue;
            };
            let Some(kind) = kind(&name).filter(|_| !folder) else {
                continue;
            };
            let path = format!("{outer} → {name}");
            self.in_file.clear();
            let read = self.charge(size).and_then(|size| {
                let entry = zip.by_index(index).ok()?;
                bounded::read_entry(entry, size, size).ok()
            });
            let hash = read.as_deref().map(sha);
            match (kind, read) {
                (Kind::Native, _) => self.whole(Group::Native, &path, hash),
                (Kind::Packed | Kind::Zip, _) | (_, None) => {
                    self.whole(Group::Unchecked, &path, hash);
                }
                (kind, Some(read)) => self.contents(&path, &kind, &read),
            }
        }
    }

    fn contents(&mut self, path: &str, kind: &Kind, bytes: &[u8]) {
        let searched = match kind {
            Kind::Text => {
                self.text(path, bytes);
                Some(())
            }
            Kind::Compiled => compiled(bytes).map(|words| self.names(path, &words)),
            Kind::Binary => crate::godot::unpack(bytes)
                .ok()
                .map(|(data, _)| self.names(path, &words(&data).collect::<Vec<_>>())),
            Kind::Zip | Kind::Native | Kind::Packed => None,
        };
        if searched.is_none() {
            self.whole(Group::Unchecked, path, Some(sha(bytes)));
        }
    }

    fn text(&mut self, path: &str, bytes: &[u8]) {
        let names_os = words(bytes).any(|word| word == b"OS");
        for (number, line) in (1..).zip(bytes.split(|&b| b == b'\n')) {
            let mut on_line: Vec<Group> = Vec::new();
            for word in words(line) {
                let Some(group) = group_of(word, names_os) else {
                    continue;
                };
                if !on_line.contains(&group) {
                    on_line.push(group);
                    self.add(group, path, Some(number), Some(word), line.trim_ascii());
                }
            }
        }
    }

    /// The findings among the words of a compiled file, which has no lines to show.
    fn names(&mut self, path: &str, names: &[impl AsRef<[u8]>]) {
        let names_os = names.iter().any(|name| name.as_ref() == b"OS");
        let mut seen = HashSet::new();
        for name in names {
            let name = name.as_ref();
            if let Some(group) = group_of(name, names_os)
                && seen.insert(name)
            {
                self.add(group, path, None, Some(name), name);
            }
        }
    }

    /// A file that is itself the finding. Without its hash, it matches no other.
    fn whole(&mut self, group: Group, path: &str, hash: Option<[u8; 32]>) {
        let unmatched;
        let evidence: &[u8] = match &hash {
            Some(hash) => hash,
            None => {
                unmatched = unique();
                &unmatched
            }
        };
        self.add(group, path, None, None, evidence);
    }

    fn add(
        &mut self,
        group: Group,
        path: &str,
        line: Option<u32>,
        what: Option<&[u8]>,
        evidence: &[u8],
    ) {
        if self.full {
            return;
        }
        let in_file = self.in_file.entry(group).or_default();
        *in_file += 1;
        let in_file = *in_file;
        // What is skipped is named once, as something that could not be checked.
        let skipped = if self.found.len() + 1 >= MAX_FINDINGS {
            self.full = true;
            true
        } else if group != Group::Unchecked && in_file > MAX_PER_FILE {
            if in_file > MAX_PER_FILE + 1 {
                return;
            }
            true
        } else {
            false
        };
        let (group, line, what) = if skipped {
            (Group::Unchecked, None, None)
        } else {
            (group, line, what)
        };
        let mut key = Sha256::new();
        key.update([group as u8]);
        if skipped {
            key.update(unique());
        } else {
            key.update(evidence);
        }
        self.found.push(Finding {
            group,
            file: path.chars().filter(|c| !c.is_control()).collect(),
            line,
            what: what.map(|w| String::from_utf8_lossy(w).into_owned()),
            key: key.finalize().into(),
        });
    }
}

/// Bytes that no other call gives, so what has them as evidence always counts as new.
fn unique() -> [u8; 16] {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut bytes = [0xff; 16];
    bytes[..8].copy_from_slice(&NEXT.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    bytes
}

fn sha(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// `None` when it can't be read, or is larger than it says.
fn hash_all(reader: &mut dyn Read, size: u64) -> Option<[u8; 32]> {
    let mut reader = reader.take(size.saturating_add(1));
    let mut hash = Sha256::new();
    let mut buffer = vec![0; import::CHUNK];
    let mut total = 0;
    loop {
        let read = reader.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
        total += read as u64;
    }
    (total <= size).then(|| hash.finalize().into())
}

/// The runs of letters, digits and `_`.
fn words(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes
        .split(|b| !(b.is_ascii_alphanumeric() || *b == b'_'))
        .filter(|word| !word.is_empty())
}

/// `execute` and `call` are too common to count unless the file also names `OS`.
fn group_of(word: &[u8], names_os: bool) -> Option<Group> {
    let among = |list: &[&str]| list.iter().any(|w| w.as_bytes() == word);
    Some(
        if among(&PROGRAM_WORDS) || (names_os && word == b"execute") {
            Group::Programs
        } else if among(&NATIVE_WORDS) {
            Group::Native
        } else if among(&NETWORK_WORDS) {
            Group::Network
        } else if among(&DYNAMIC_WORDS) || (names_os && (word == b"call" || word == b"callv")) {
            Group::Dynamic
        } else if among(&PACK_WORDS) {
            Group::Packs
        } else {
            return None;
        },
    )
}

/// The names in a compiled script, and the words of the rest of it, which holds its strings.
/// Godot's `gdscript_tokenizer_buffer.cpp` writes the format: version 100 up to Godot 4.4, and
/// 101 since 4.5. `None` for any other, and for a damaged one.
fn compiled(file: &[u8]) -> Option<Vec<Vec<u8>>> {
    let number = |bytes: &[u8], at: usize| {
        let four = bytes.get(at..at + 4)?;
        Some(u32::from_le_bytes(four.try_into().ok()?))
    };
    if !file.starts_with(b"GDSC") {
        return None;
    }
    let header = match number(file, 4)? {
        100 => 20,
        101 => 16,
        _ => return None,
    };
    let size = u64::from(number(file, 8)?);
    let packed = file.get(12..)?;
    let unpacked;
    let body = if size == 0 {
        packed
    } else {
        let decoder = ruzstd::decoding::StreamingDecoder::new(packed).ok()?;
        unpacked = bounded::read_entry(decoder, size, MAX_FILE).ok()?;
        if unpacked.len() as u64 != size {
            return None;
        }
        &unpacked
    };
    let count = number(body, 0)?;
    let mut at = header;
    body.get(..at)?;
    let mut found = Vec::new();
    for _ in 0..count {
        let len = usize::try_from(number(body, at)?).ok()?;
        at += 4;
        let end = len.checked_mul(4).and_then(|len| at.checked_add(len))?;
        // Four bytes to a letter, each hidden with 0xb6. A name past ASCII matches no word.
        let letters = body.get(at..end)?.as_chunks::<4>().0.iter();
        let name = letters.map(|&letter| {
            let letter = u32::from_le_bytes(letter) ^ 0xb6b6_b6b6;
            u8::try_from(letter).unwrap_or(b'?')
        });
        found.push(name.collect());
        at = end;
    }
    found.extend(words(&body[at..]).map(<[u8]>::to_vec));
    Some(found)
}

#[cfg(test)]
mod tests;
