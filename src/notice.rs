//! A neutral notice for game folders that contain mods installed outside the MODS folder.
//!
//! Detection only reads `override.cfg` beside the game's executable. It executes or changes
//! nothing.

use std::path::Path;

use crate::game;

/// Godot reads this beside the executable and applies it on top of the game's project settings.
pub const OVERRIDE_FILE: &str = "override.cfg";

/// Whether `override.cfg` registers an autoload whose target is outside the game's `mods/`
/// folder. That is how some mods install themselves outside MODS. A file with only unrelated
/// settings, or whose autoloads all live inside `mods/`, returns `false`.
pub fn external_install_notice(game_dir: &Path) -> bool {
    match std::fs::read_to_string(game_dir.join(OVERRIDE_FILE)) {
        Ok(text) => has_external_autoload(&text),
        Err(_) => false,
    }
}

fn has_external_autoload(text: &str) -> bool {
    autoload_targets(text).any(|target| !target_under_mods(target))
}

/// Every value in the file's `[autoload]` section, with the optional `*` singleton prefix removed.
fn autoload_targets(text: &str) -> impl Iterator<Item = &str> {
    let mut in_autoload = false;
    text.lines().filter_map(move |raw| {
        let line = raw.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            return None;
        }
        if let Some((name, _)) = line.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
            in_autoload = name.trim().eq_ignore_ascii_case("autoload");
            return None;
        }
        if !in_autoload {
            return None;
        }
        let (key, value) = line.split_once('=')?;
        if key.trim().is_empty() {
            return None;
        }
        let value = value.trim();
        let value = if value.starts_with('"') {
            closed_quoted(value)
        } else {
            let end = value.find([';', '#']).unwrap_or(value.len());
            value[..end].trim()
        };
        let value = value.strip_prefix('*').unwrap_or(value).trim();
        (!value.is_empty()).then_some(value)
    })
}

/// The text inside a leading quoted value, up to its closing quote. An unterminated quote counts
/// as the rest of the line so that a broken file still gets a notice if it names a path.
fn closed_quoted(value: &str) -> &str {
    let rest = &value[1..];
    let mut escaped = false;
    for (i, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return &rest[..i];
        }
    }
    rest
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn research_style_autoloads_are_outside_mods() {
        let text = "[autoload]\nXinbaResearch=\"res://NDIV_Research/Pilot.gd\"\nFrameStats=\"res://NDIV_Performance/Flight.gd\"\n";
        assert!(has_external_autoload(text));
    }

    #[test]
    fn missing_file_or_other_settings_are_not_a_notice() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!external_install_notice(dir.path()));
        std::fs::write(
            dir.path().join(OVERRIDE_FILE),
            "[display]\nwindow/size/mode=2\n",
        )
        .unwrap();
        assert!(!external_install_notice(dir.path()));
    }

    #[test]
    fn only_an_external_autoload_triggers_the_notice() {
        for inside in [
            "[autoload]\nPlugin=\"*res://mods/my_mod/plugin.gd\"\n",
            "[Autoload]\r\nPlugin=\"res://Mods/my_mod/plugin.gd\" ; comment\r\n",
            "[autoload]\nPlugin=\"res://other/../mods/my_mod/plugin.gd\"\n",
            "[autoload]\nNothing=\"\"\n",
            "[other]\nNotAnAutoload=\"res://outside.gd\"\n",
        ] {
            assert!(!has_external_autoload(inside), "{inside}");
        }
        for outside in [
            "\u{feff}[autoload]\r\nXinbaResearch=\"res://NDIV_Research/Pilot.gd\"\r\n",
            "[AUTOLOAD]\nPlugin=\"*res://plugins/code.gd\" # comment\n",
            "[autoload]\nPlugin=\"res://../outside.gd\"\n",
            "[autoload]\nPlugin=res://NDIV_Research/Pilot.gd\n",
            "[autoload]\nPlugin=\"user://plugins/code.gd\"\n",
            "[autoload]\nPlugin=\"C:/elsewhere/code.gd\"\n",
            "[autoload]\nMissing=\"res://deleted/plugin.gd\"\n",
        ] {
            assert!(has_external_autoload(outside), "{outside}");
        }
    }

    #[test]
    fn reads_override_cfg_beside_the_game() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(OVERRIDE_FILE),
            "[autoload]\nXinbaResearch=\"res://NDIV_Research/Pilot.gd\"\n",
        )
        .unwrap();
        assert!(external_install_notice(dir.path()));
    }
}
