//! The ranges and defaults of a mod's guns and shields, read from the modding kit's README in
//! the game folder (section 4d), so that the kit is the only place they are written down.
//!
//! Up to 0.7.6 the README names the game's sounds itself. From 0.7.7 they are listed in
//! `reference/gun_sounds.txt` beside it, and section 4f says how large a sound may be.

use std::collections::BTreeMap;
use std::fs;
use std::ops::RangeInclusive;
use std::path::Path;

use crate::equipment::STATS;

/// One row of the kit's table of a gun's numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatLimit {
    pub min: f64,
    pub max: f64,
    /// The game's own value for a one-handed gun.
    pub one_hand: f64,
    /// And for a two-handed one.
    pub two_hand: f64,
}

impl StatLimit {
    pub fn default_for(&self, two_hand: bool) -> f64 {
        if two_hand {
            self.two_hand
        } else {
            self.one_hand
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Limits {
    stats: BTreeMap<&'static str, StatLimit>,
    /// Pellets times rate.
    pub projectiles_per_second: f64,
    pub plates: RangeInclusive<i64>,
    pub name_chars: usize,
    pub scope_levels: usize,
    pub scope: RangeInclusive<f64>,
    /// The game's own sounds, by name.
    pub sounds: Vec<String>,
    pub sound_megabytes: u64,
}

impl Limits {
    /// `None` when the file isn't there or doesn't say all of it in the words known here.
    pub fn load(readme: &Path) -> Option<Self> {
        let read = |path: &Path| Some(String::from_utf8_lossy(&fs::read(path).ok()?).into_owned());
        let gun_sounds = read(&readme.with_file_name("reference").join("gun_sounds.txt"));
        Self::parse(&read(readme)?, gun_sounds.as_deref())
    }

    pub fn parse(readme: &str, gun_sounds: Option<&str>) -> Option<Self> {
        let table = &readme[readme.find("A gun's numbers (\"stats\"). ")?..];
        let stats = STATS
            .iter()
            .map(|spec| Some((spec.key, row(table, spec.key)?)))
            .collect::<Option<_>>()?;
        let (low, high) = after(readme, "charges (")?.split_once('-')?;
        let (levels, scope) =
            before(readme, " zoom levels, ").zip(after(readme, " zoom levels, "))?;
        let (from, to) = scope.split_once(" to ")?;
        let sounds = match after(readme, "by name: ") {
            Some(list) => listed_names(list),
            None => file_names(gun_sounds?),
        };
        if sounds.is_empty() {
            return None;
        }
        let megabytes = after(readme, ".mp3, up to ").or_else(|| after(readme, ".mp3 up to "))?;
        Some(Self {
            stats,
            projectiles_per_second: number(after(readme, "Pellets x rate can't be more than ")?)?,
            plates: number(low)?..=number(high)?,
            name_chars: number(before(readme, " characters at most")?)?,
            scope_levels: number(levels.rsplit(" to ").next()?)?,
            scope: number(from)?..=number(to)?,
            sounds,
            sound_megabytes: number(megabytes)?,
        })
    }

    /// The range and defaults of a gun's stat. Every key of `STATS` has one.
    pub fn stat(&self, key: &str) -> StatLimit {
        self.stats[key]
    }
}

/// `key  min - max  one hand  two hands`, the first such line.
fn row(table: &str, key: &str) -> Option<StatLimit> {
    table.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if words.next()? != key {
            return None;
        }
        let min = words.next()?.parse().ok()?;
        if words.next()? != "-" {
            return None;
        }
        let max = words.next()?.parse().ok()?;
        let one_hand = words.next()?.parse().ok()?;
        let two_hand = words.next()?.parse().ok()?;
        (min <= max).then_some(StatLimit {
            min,
            max,
            one_hand,
            two_hand,
        })
    })
}

/// The names in a `bang, boom ...` list.
fn listed_names(list: &str) -> Vec<String> {
    let list = list.split("...").next().unwrap_or(list);
    list.split(',')
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// The names of the sound files that start a line of `gun_sounds.txt`, once each and without the
/// number and the ending: `ac57_1.wav` is `ac57`.
fn file_names(gun_sounds: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in gun_sounds.lines() {
        let Some((stem, ending)) = line
            .split_whitespace()
            .next()
            .and_then(|file| file.rsplit_once('.'))
        else {
            continue;
        };
        if !matches!(ending, "wav" | "ogg" | "mp3") {
            continue;
        }
        let name = match stem.rsplit_once('_') {
            Some((name, n)) if n.parse::<u32>().is_ok() => name,
            _ => stem,
        };
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// The rest of the line that follows `words`.
fn after<'a>(text: &'a str, words: &str) -> Option<&'a str> {
    text.split_once(words)?.1.lines().next()
}

/// The start of the line that leads up to `words`.
fn before<'a>(text: &'a str, words: &str) -> Option<&'a str> {
    text.split_once(words)?.0.lines().next_back()
}

/// The number `text` starts with, or else the one it ends with.
fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    let digit = |c: char| c.is_ascii_digit() || c == '.';
    let text = text.trim();
    let start: String = text.chars().take_while(|c| digit(*c)).collect();
    let found = if start.is_empty() {
        let from = text.trim_end_matches(digit).len();
        text[from..].to_owned()
    } else {
        start
    };
    found.trim_end_matches('.').parse().ok()
}
