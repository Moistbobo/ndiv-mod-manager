//! The settings that script mods bring in their own `override.cfg`, and the player's manual
//! overrides, combined into one block at the end of the game's. Godot takes the last value of a
//! setting, so the block leaves out a mod's setting that a line placed by hand above it also sets.
//! A manual override is always in the block, and wins over both.
//!
//! The game drops every comment when it writes the file again, the block's markers included. So
//! `Written` records what the block set, and `players_part` goes by that when they are gone.

use serde::{Deserialize, Serialize};

use super::{BOM, Line, Scan, is_strict, lines, scan, strict_line, trim, with_line};

const BEGIN: &[u8] = b";ndivmm-begin";
/// Used when the player's part did not end its last line, so that taking the block out restores it.
const BEGIN_JOINED: &[u8] = b";ndivmm-begin-joined";
const END: &[u8] = b";ndivmm-end";

/// The autoloads of game 0.8.0 itself. Setting one replaces a part of the game.
pub const GAME_AUTOLOADS: [&str; 7] =
    ["Mods", "Crash", "Terrain", "Game", "Net", "Pilots", "Xinba"];

/// Whether an autoload of this name stands in for a part of the game.
pub fn replaces_game(name: &str) -> bool {
    GAME_AUTOLOADS
        .iter()
        .any(|own| own.eq_ignore_ascii_case(name))
}

/// What the game writes to `override.cfg` itself for RENDERER and RENDER THREAD, without the
/// feature a key can end in, such as `.windows`. `ndiv/` holds its notes on that choice.
const GAME_WRITES: [&str; 2] = [
    "rendering/rendering_device/driver",
    "rendering/driver/threads/thread_model",
];
const GAME_SECTION: &str = "ndiv/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setting {
    /// Section and key as Godot joins them, such as `autoload/Name`.
    pub path: String,
    /// As the file spells it, quotes included.
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModSettings {
    pub settings: Vec<Setting>,
    /// Paths of settings that are the player's or the game's to choose, so they are not used.
    pub left_out: Vec<String>,
}

/// Why an `override.cfg` can't be used. Lines count from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The line has a shape the manager does not read, such as a value over several lines.
    NotPlain { line: usize },
    /// It makes the game load a second settings file.
    SecondFile,
}

/// Several mods set `path` to different values. `mods` are their places in the list given to
/// `combine`, and the last one wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    pub path: String,
    pub mods: Vec<usize>,
}

/// Which part of the player's own settings set the value that is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winner {
    /// A line placed in `override.cfg` by hand.
    ByHand,
    /// The file of manual overrides.
    Manual,
}

/// A setting of mods that the player's own replaces. `mods` are the places, in the list given to
/// `lost`, of those that set another value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lost {
    pub path: String,
    pub mods: Vec<usize>,
    pub to: Winner,
}

/// What the block holds and hides.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    pub settings: Vec<Setting>,
    /// The player's own values of settings the block also sets.
    pub hidden: Vec<Setting>,
}

/// Reads the `override.cfg` that came with a mod, or the player's manual overrides.
pub fn read_mod(bytes: &[u8]) -> Result<ModSettings, Refusal> {
    followed(bytes)?;
    let mut read = ModSettings::default();
    for (_, setting) in settings(bytes) {
        if is_unusable(&setting.path) {
            if !read.left_out.contains(&setting.path) {
                read.left_out.push(setting.path);
            }
        } else {
            set(&mut read.settings, setting);
        }
    }
    Ok(read)
}

/// The settings of mods in order of priority, and where they clash.
pub fn combine(mods: &[&[Setting]]) -> (Vec<Setting>, Vec<Clash>) {
    let mut combined: Vec<Setting> = Vec::new();
    let mut clashes = Vec::new();
    for setting in mods.iter().copied().flatten() {
        let known = combined
            .iter_mut()
            .find(|s| same_path(&s.path, &setting.path));
        match known {
            Some(known) => *known = setting.clone(),
            None => combined.push(setting.clone()),
        }
    }
    for Setting { path, .. } in &combined {
        let values: Vec<(usize, &str)> = mods
            .iter()
            .enumerate()
            .filter_map(|(at, settings)| {
                let found = settings.iter().find(|s| same_path(&s.path, path));
                Some((at, found?.value.as_str()))
            })
            .collect();
        if values.iter().any(|(_, v)| !same_value(v, values[0].1)) {
            clashes.push(Clash {
                path: path.clone(),
                mods: values.into_iter().map(|(at, _)| at).collect(),
            });
        }
    }
    (combined, clashes)
}

/// Where the player's own settings win over those of mods, which are in order of priority.
/// `players` is what `players_part` returned.
pub fn lost(mods: &[&[Setting]], players: &[u8], manual: &[Setting]) -> Result<Vec<Lost>, Refusal> {
    followed(players)?;
    let by_hand = last_values(players);
    let mut lost = Vec::new();
    for Setting { path, .. } in combine(mods).0 {
        let same = |s: &&Setting| same_path(&s.path, &path);
        let manual = manual.iter().rfind(same).map(|s| (s, Winner::Manual));
        let by_hand = || by_hand.iter().rfind(same).map(|s| (s, Winner::ByHand));
        let Some((winner, to)) = manual.or_else(by_hand) else {
            continue;
        };
        let loses = |settings: &&[Setting]| {
            let own = settings.iter().find(same);
            own.is_some_and(|own| !same_value(&own.value, &winner.value))
        };
        let places = mods.iter().enumerate().filter(|(_, m)| loses(m));
        let mods: Vec<usize> = places.map(|(at, _)| at).collect();
        if !mods.is_empty() {
            lost.push(Lost { path, mods, to });
        }
    }
    Ok(lost)
}

/// What the block is to set: the mods' settings that `by_hand` does not, and `manual` on top.
fn layered(by_hand: &[Setting], mods: &[Setting], manual: &[Setting]) -> Vec<Setting> {
    let find = |path: &str| by_hand.iter().rfind(|s| same_path(&s.path, path));
    let mut layered: Vec<Setting> = mods
        .iter()
        .filter(|s| find(&s.path).is_none())
        .cloned()
        .collect();
    for Setting { path, value } in manual {
        layered.retain(|s| !same_path(&s.path, path));
        // Spelled as the line it replaces, or Godot would take it for another setting.
        let path = find(path).map_or(path, |own| &own.path).clone();
        let value = value.clone();
        layered.push(Setting { path, value });
    }
    layered
}

/// The player's part of the file with a block at its end, for the settings of `mods` and the
/// player's `manual` overrides. `players` is what `players_part` returned.
pub fn with_block(
    players: &[u8],
    mods: &[Setting],
    manual: &[Setting],
) -> Result<(Vec<u8>, Written), Refusal> {
    if mods.is_empty() && manual.is_empty() {
        return Ok((players.to_vec(), Written::default()));
    }
    followed(players)?;
    let by_hand = last_values(players);
    let settings = layered(&by_hand, mods, manual);
    if settings.is_empty() {
        return Ok((players.to_vec(), Written::default()));
    }
    let newline = if players.windows(2).any(|w| w == b"\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let hidden = by_hand
        .into_iter()
        .filter(|own| value_of(&settings, &own.path).is_some())
        .collect();
    let mut new = players.to_vec();
    let begin = if players.is_empty() || players.ends_with(b"\n") {
        BEGIN
    } else {
        new.extend_from_slice(newline.as_bytes());
        BEGIN_JOINED
    };
    new.extend_from_slice(begin);
    new.extend_from_slice(newline.as_bytes());
    let mut under = None;
    for Setting { path, value } in &settings {
        let (section, key) = split(path);
        if under != Some(section) {
            new.extend_from_slice(format!("[{section}]{newline}").as_bytes());
            under = Some(section);
        }
        new.extend_from_slice(format!("{key}={value}{newline}").as_bytes());
    }
    new.extend_from_slice(END);
    new.extend_from_slice(newline.as_bytes());
    Ok((new, Written { settings, hidden }))
}

/// The file without what the manager put in it. A setting whose value changed since is no longer
/// the manager's, and stays.
pub fn players_part(bytes: &[u8], written: &Written) -> Vec<u8> {
    if let Some(players) = without_block(bytes) {
        return players;
    }
    if !is_strict(bytes) {
        return bytes.to_vec();
    }
    let mut kept = Vec::with_capacity(bytes.len());
    let mut settings = self::settings(bytes).into_iter().peekable();
    for (at, line) in lines(bytes) {
        let ours = match settings.next_if(|(start, _)| *start == at) {
            Some((_, found)) => value_of(&written.settings, &found.path)
                .is_some_and(|value| same_value(value, &found.value)),
            None => marker(line).is_some(),
        };
        if !ours {
            kept.extend_from_slice(line);
        }
    }
    for Setting { path, value } in &written.hidden {
        if !self::settings(&kept).iter().any(|(_, s)| s.path == *path) {
            let (section, key) = split(path);
            kept = with_line(&kept, section, key, value);
        }
    }
    kept
}

/// Whether the file holds nothing but blank lines and section headers.
pub(crate) fn sets_nothing(bytes: &[u8]) -> bool {
    lines(bytes).all(|(_, line)| {
        line.trim_ascii().is_empty() || matches!(strict_line(line), Some(Some(Line::Header(_))))
    })
}

/// `None` unless the file has exactly one whole block.
fn without_block(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut markers = lines(bytes).filter_map(|(at, line)| Some((at, line, marker(line)?)));
    let (begin, _, first) = markers.next()?;
    let (end, last, second) = markers.next()?;
    if first == END || second != END || markers.next().is_some() {
        return None;
    }
    let mut head = &bytes[..begin];
    let tail = &bytes[end + last.len()..];
    if first == BEGIN_JOINED && tail.is_empty() {
        head = head.strip_suffix(b"\n").unwrap_or(head);
        head = head.strip_suffix(b"\r").unwrap_or(head);
    }
    let mut players = head.to_vec();
    // A line added below the block by hand stands under the block's last header.
    let first_read = lines(tail).find_map(|(_, line)| strict_line(line).flatten());
    if let Some(Line::Set(..)) = first_read
        && let Some(header) = last_header(&bytes[begin..end])
        && last_header(head) != Some(header)
    {
        players.extend_from_slice(format!("[{header}]\n").as_bytes());
    }
    players.extend_from_slice(tail);
    Some(players)
}

fn marker(line: &[u8]) -> Option<&'static [u8]> {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    [BEGIN, BEGIN_JOINED, END].into_iter().find(|m| *m == line)
}

fn last_header(bytes: &[u8]) -> Option<&str> {
    let headers = lines(bytes).filter_map(|(_, line)| match strict_line(line).flatten() {
        Some(Line::Header(header)) => Some(header),
        _ => None,
    });
    headers.last()
}

/// The file's scan, if all that the game loads from it is known.
fn followed(bytes: &[u8]) -> Result<Scan<'_>, Refusal> {
    let first_bad = if bytes.starts_with(BOM) {
        Some(0)
    } else {
        lines(bytes).position(|(_, line)| strict_line(line).is_none())
    };
    if let Some(at) = first_bad {
        return Err(Refusal::NotPlain { line: at + 1 });
    }
    let scan = scan(bytes, "");
    if scan.redirected {
        return Err(Refusal::SecondFile);
    }
    Ok(scan)
}

/// Every live setting of a strict file and where its line starts, in file order.
fn settings(bytes: &[u8]) -> Vec<(usize, Setting)> {
    let mut found = Vec::new();
    let mut section = "";
    for (at, line) in lines(bytes) {
        match strict_line(line).flatten() {
            Some(Line::Header(header)) => section = header,
            Some(Line::Set(key, _)) => {
                let path = if section.is_empty() {
                    key.to_owned()
                } else {
                    format!("{section}/{key}")
                };
                let value = value_text(line).to_owned();
                found.push((at, Setting { path, value }));
            }
            None => {}
        }
    }
    found
}

/// The value that each setting of a strict file ends up with.
fn last_values(bytes: &[u8]) -> Vec<Setting> {
    let mut last = Vec::new();
    for (_, setting) in settings(bytes) {
        set(&mut last, setting);
    }
    last
}

/// The value of a strict line, as spelled and without the comment behind it, which may not be UTF-8.
fn value_text(line: &[u8]) -> &str {
    let equals = line.iter().position(|&b| b == b'=');
    let value = trim(equals.map_or(b"", |at| &line[at + 1..]));
    let end = match value.strip_prefix(b"\"") {
        Some(text) => text.iter().position(|&b| b == b'"').map(|quote| quote + 2),
        None => value.iter().position(|b| b" \t;\r\n".contains(b)),
    };
    std::str::from_utf8(&value[..end.unwrap_or(value.len())]).unwrap_or_default()
}

/// Section and key to write a path under. Godot joins them again, wherever the `/` is. The last
/// one, as only a section may hold characters such as a blank.
fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// Whether two mods' paths set one thing. The game's own autoloads go by their name in any case.
fn same_path(a: &str, b: &str) -> bool {
    a == b
        || a.eq_ignore_ascii_case(b)
            && a.split_once('/').is_some_and(|(section, key)| {
                let name = key.split('.').next().unwrap_or(key);
                matches!(section, "autoload" | "autoload_prepend") && replaces_game(name)
            })
}

fn value_of<'a>(settings: &'a [Setting], path: &str) -> Option<&'a str> {
    let found = settings.iter().find(|s| s.path == path);
    found.map(|s| s.value.as_str())
}

/// Replaces the value in place, as a later line does in Godot.
fn set(settings: &mut Vec<Setting>, new: Setting) {
    match settings.iter_mut().find(|s| s.path == new.path) {
        Some(known) => known.value = new.value,
        None => settings.push(new),
    }
}

/// The game may spell a number differently when it writes the file again.
pub(crate) fn same_value(a: &str, b: &str) -> bool {
    a == b || matches!((a.parse::<f64>(), b.parse::<f64>()), (Ok(a), Ok(b)) if a == b)
}

fn is_unusable(path: &str) -> bool {
    // Without a section, or with an empty part, it is no setting of the game's.
    !path.contains('/')
        || path.split('/').any(str::is_empty)
        || path.starts_with(GAME_SECTION)
        || GAME_WRITES.iter().any(|own| {
            path.strip_prefix(own)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(path: &str, value: &str) -> Setting {
        Setting {
            path: path.into(),
            value: value.into(),
        }
    }

    fn read(text: &str) -> Vec<Setting> {
        read_mod(text.as_bytes()).unwrap().settings
    }

    fn text(bytes: &[u8]) -> &str {
        std::str::from_utf8(bytes).unwrap()
    }

    const ONE: &str = "[autoload]\nOne=\"*res://one/one.gd\" ; it\n[display]\nwindow/vsync=1\n";
    const TWO: &str =
        "[autoload/Two]\n[display/window]\nvsync=2\n[autoload]\nTwo=\"res://two.gd\"\n";

    #[test]
    fn a_mods_settings_are_read_by_the_path_godot_gives_them() {
        let one = [
            setting("autoload/One", "\"*res://one/one.gd\""),
            setting("display/window/vsync", "1"),
        ];
        assert_eq!(read(ONE), one);
        assert_eq!(
            read("autoload/One=\"res://a.gd\"\n[autoload]\nOne=null")[0].value,
            "null"
        );
    }

    #[test]
    fn a_mod_that_is_unclear_is_refused_but_not_one_that_replaces_part_of_the_game() {
        let refusal = |text: &str| read_mod(text.as_bytes()).unwrap_err();
        assert_eq!(
            refusal("[input]\nfire={\n\"deadzone\": 0.5\n}\n"),
            Refusal::NotPlain { line: 2 }
        );
        assert_eq!(refusal("\u{feff}[a]\n"), Refusal::NotPlain { line: 1 });
        assert_eq!(
            refusal("[application]\nconfig/project_settings_override=\"res://b.cfg\"\n"),
            Refusal::SecondFile
        );
        for text in [
            "[autoload]\nMods=\"*res://x/mods.gd\"\n",
            "autoload_prepend/mods=\"*res://x/mods.gd\"\n",
            "[autoload]\nMods=null\n",
        ] {
            assert_eq!(read(text).len(), 1, "{text}");
        }
    }

    #[test]
    fn what_the_player_picks_in_the_game_is_left_out() {
        let mod_file = concat!(
            "config_version=5\n[rendering]\nrendering_device/driver.windows=\"vulkan\"\n",
            "driver/threads/thread_model=1\nquality/shadows=2\n[ndiv]\nrenderer_set=\"vulkan\"\n",
        );
        let read = read_mod(mod_file.as_bytes()).unwrap();
        assert_eq!(read.settings, [setting("rendering/quality/shadows", "2")]);
        assert_eq!(
            read.left_out,
            [
                "config_version",
                "rendering/rendering_device/driver.windows",
                "rendering/driver/threads/thread_model",
                "ndiv/renderer_set"
            ]
        );
    }

    #[test]
    fn the_mod_turned_on_last_wins_and_only_different_values_clash() {
        let (one, two) = (read(ONE), read(TWO));
        let same = [setting("display/window/vsync", "1.0")];
        let (combined, clashes) = combine(&[&one, &same]);
        assert_eq!(combined.len(), 2);
        assert!(clashes.is_empty());

        let (combined, clashes) = combine(&[&one, &same, &two]);
        assert_eq!(value_of(&combined, "display/window/vsync"), Some("2"));
        assert_eq!(
            value_of(&combined, "autoload/Two"),
            Some("\"res://two.gd\"")
        );
        assert_eq!(
            clashes,
            [Clash {
                path: "display/window/vsync".into(),
                mods: vec![0, 1, 2],
            }]
        );
    }

    #[test]
    fn the_block_goes_in_at_the_end_and_comes_out_without_a_trace() {
        let settings = read(ONE);
        for players in [
            "",
            "; mine\r\n[autoload]\r\nMine=\"res://m.gd\"\r\n",
            "[display]\nwindow/vsync=0",
        ] {
            let (new, written) = with_block(players.as_bytes(), &[], &settings).unwrap();
            assert!(new.starts_with(players.as_bytes()));
            assert_eq!(players_part(&new, &written), players.as_bytes());
            // The markers are enough while they last.
            assert_eq!(players_part(&new, &Written::default()), players.as_bytes());
            let all: Vec<Setting> = super::settings(&new).into_iter().map(|(_, s)| s).collect();
            assert!(all.ends_with(&settings));
        }
        let (new, _) = with_block(b"[a]\nb=1\n", &settings, &[]).unwrap();
        assert_eq!(
            text(&new),
            concat!(
                "[a]\nb=1\n;ndivmm-begin\n[autoload]\nOne=\"*res://one/one.gd\"\n",
                "[display/window]\nvsync=1\n;ndivmm-end\n"
            )
        );
        assert_eq!(with_block(b"x={\n}\n", &[], &[]).unwrap().0, b"x={\n}\n");
        assert_eq!(
            with_block(b"x={\n}\n", &settings, &[]).unwrap_err(),
            Refusal::NotPlain { line: 1 }
        );
    }

    /// What Godot ends up with.
    fn in_effect(file: &[u8], path: &str) -> Option<String> {
        value_of(&last_values(file), path).map(str::to_owned)
    }

    #[test]
    fn a_line_placed_by_hand_wins_over_a_mod_and_a_manual_override_over_both() {
        let players = b"[display]\nwindow/vsync=0 ; mine\n";
        let (mods, manual) = (read(ONE), read("[display]\nwindow/vsync=3\n"));
        let vsync = "display/window/vsync";

        let (new, written) = with_block(players, &mods, &[]).unwrap();
        assert!(new.starts_with(players));
        assert_eq!(in_effect(&new, vsync).as_deref(), Some("0"));
        assert_eq!(
            in_effect(&new, "autoload/One").as_deref(),
            Some("\"*res://one/one.gd\"")
        );
        assert_eq!(written.hidden, []);

        let (new, written) = with_block(players, &mods, &manual).unwrap();
        assert!(new.starts_with(players));
        assert_eq!(in_effect(&new, vsync).as_deref(), Some("3"));
        assert_eq!(written.hidden, [setting(vsync, "0")]);

        // A mod is on that sets nothing the player's part does not.
        let same = read("[display]\nwindow/vsync=1\n");
        let (new, written) = with_block(players, &same, &[]).unwrap();
        assert_eq!((&new[..], written), (&players[..], Written::default()));
        assert!(with_block(b"x={\n}\n", &[], &manual).is_err());
    }

    #[test]
    fn the_games_own_autoloads_are_matched_in_any_case() {
        let players = b"[autoload]\nNet=\"res://hand.gd\"\n";
        let mods = read("[autoload]\nnet=\"res://mod.gd\"\n");
        let manual = read("[autoload]\nNET=\"res://manual.gd\"\n");
        let (new, _) = with_block(players, &mods, &[]).unwrap();
        assert_eq!(new, players);
        let (new, _) = with_block(players, &mods, &manual).unwrap();
        assert_eq!(
            last_values(&new),
            [setting("autoload/Net", "\"res://manual.gd\"")]
        );
    }

    #[test]
    fn a_mod_loses_only_where_the_value_in_use_is_another() {
        let players = b"[a]\nhand=1\nboth=1\nsame=1.0\n";
        let one = read("[a]\nhand=2\nboth=2\nsame=1\nown=2\n");
        let two = read("[a]\nhand=1\nmanual=2\n");
        let manual = read("[a]\nboth=3\nmanual=3\n");
        let lost = |manual: &[Setting]| -> Vec<(String, Vec<usize>, Winner)> {
            let lost = lost(&[&one, &two], players, manual).unwrap();
            lost.into_iter().map(|l| (l.path, l.mods, l.to)).collect()
        };
        assert_eq!(
            lost(&manual),
            [
                ("a/hand".into(), vec![0], Winner::ByHand),
                ("a/both".into(), vec![0], Winner::Manual),
                ("a/manual".into(), vec![1], Winner::Manual),
            ]
        );
        assert_eq!(
            lost(&read("[a]\nhand=2\n")),
            [
                ("a/hand".into(), vec![1], Winner::Manual),
                ("a/both".into(), vec![0], Winner::ByHand),
            ]
        );
    }

    /// As the game writes the file again: no comments, and the last value of each setting.
    #[test]
    fn manual_overrides_come_out_again_after_the_game_has_written_the_file() {
        let players = b"[p196]\nval=\"hand\"\nkept=1\n";
        let mods = read("[p196]\nval=\"mod\"\nkept=2\nn=2\n");
        let manual = read("[p196]\nval=\"manual\"\nn=3\n");
        let (new, written) = with_block(players, &mods, &manual).unwrap();
        let again: String = last_values(&new)
            .iter()
            .map(|s| format!("{}={}\n", s.path, s.value))
            .collect();

        let mut left = last_values(&players_part(again.as_bytes(), &written));
        left.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(
            left,
            [setting("p196/kept", "1"), setting("p196/val", "\"hand\"")]
        );
        let back = players_part(again.as_bytes(), &written);
        let (next, _) = with_block(&back, &mods, &manual).unwrap();
        for (path, value) in [("val", "\"manual\""), ("kept", "1"), ("n", "3")] {
            let path = format!("p196/{path}");
            assert_eq!(in_effect(&next, &path).as_deref(), Some(value));
        }
    }

    #[test]
    fn a_comment_that_is_not_utf8_does_not_lose_the_value() {
        let read = read_mod(b"[a]\nb=\"x\" ; \x83\x81\nc=2;\x97\n").unwrap();
        assert_eq!(
            read.settings,
            [setting("a/b", "\"x\""), setting("a/c", "2")]
        );
    }

    #[test]
    fn odd_section_names_survive_the_block() {
        let read = read_mod(b"[a/b c]\nd=1\ne/f=2\n[/x]\ny=3\n[z]\nw/=4\n").unwrap();
        assert_eq!(
            read.settings,
            [setting("a/b c/d", "1"), setting("a/b c/e/f", "2")]
        );
        assert_eq!(read.left_out, ["/x/y", "z/w/"]);
        let (new, _) = with_block(b"", &read.settings, &[]).unwrap();
        assert_eq!(read_mod(&new).unwrap().settings, read.settings);
    }

    #[test]
    fn a_line_added_below_the_block_keeps_its_section() {
        let (mut new, written) = with_block(b"[a]\nb=1\n", &read(ONE), &[]).unwrap();
        new.extend_from_slice(b"mode=3\n");
        assert_eq!(
            text(&players_part(&new, &written)),
            "[a]\nb=1\n[display/window]\nmode=3\n"
        );
    }

    /// What game 0.7.13 left of such a file when RENDERER was changed.
    #[test]
    fn the_record_is_enough_once_the_game_has_written_the_file_again() {
        let players = "; notes\n[autoload]\nHand=\"*res://hand.gd\"\n[p196]\nval=\"hand\"\n";
        let overrides =
            read("[autoload]\nBlock=\"*res://block.gd\"\n[p196]\nval=\"block\"\nn=2.0\n");
        let (_, written) = with_block(players.as_bytes(), &[], &overrides).unwrap();
        assert_eq!(written.hidden, [setting("p196/val", "\"hand\"")]);
        let rewritten = concat!(
            "[autoload]\n\nHand=\"*res://hand.gd\"\nBlock=\"*res://block.gd\"\n\n",
            "[p196]\n\nval=\"block\"\nn=2\n\n[ndiv]\n\nrenderer_set=\"vulkan\"\n",
        );
        let cleaned = concat!(
            "[autoload]\n\nHand=\"*res://hand.gd\"\n\n",
            "[p196]\nval=\"hand\"\n\n\n[ndiv]\n\nrenderer_set=\"vulkan\"\n",
        );
        assert_eq!(text(&players_part(rewritten.as_bytes(), &written)), cleaned);
        assert_eq!(
            players_part(cleaned.as_bytes(), &written),
            cleaned.as_bytes()
        );

        let changed = rewritten.replace("val=\"block\"", "val=\"new\"");
        let kept = players_part(changed.as_bytes(), &written);
        assert!(text(&kept).contains("val=\"new\"") && !text(&kept).contains("hand\"\nn"));
        assert!(!text(&kept).contains("val=\"hand\""));
    }

    #[test]
    fn a_broken_pair_of_markers_falls_back_to_the_record() {
        let players = "[a]\nb=1\n";
        let (new, written) = with_block(players.as_bytes(), &read(ONE), &[]).unwrap();
        for lost in [";ndivmm-begin\n", ";ndivmm-end\n"] {
            let broken = text(&new).replace(lost, "");
            let left = players_part(broken.as_bytes(), &written);
            assert_eq!(super::settings(&left), super::settings(players.as_bytes()));
            assert!(!text(&left).contains("ndivmm"));
        }
    }
}
