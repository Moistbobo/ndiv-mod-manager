//! Xinba's mod, which the game has had built in since `game::XINBA_BUILT_IN_SINCE`. His old
//! scripts run on top of the built-in copy, and any mod of his package keeps that copy off.

use crate::manifest::ModManifest;

const RESEARCH: &str = "NDIV_Research/Pilot.gd";
const FLEET: &str = "NDIV_Research/fleet.json";
const PERFORMANCE: &str = "NDIV_Performance/Flight.gd";
/// The loader of 4.1.8, which his other modules use too.
const LOADER: &str = "XinbaModules.gd";

/// Whether these autoload targets start Xinba's own scripts. `has` says whether a path, relative
/// to the game folder, is there.
pub fn starts_scripts<'a>(
    targets: impl IntoIterator<Item = &'a str>,
    has: impl Fn(&str) -> bool,
) -> bool {
    targets.into_iter().any(|target| {
        let target = target.strip_prefix('*').unwrap_or(target);
        let path = target.strip_prefix("res://").unwrap_or(target);
        let is = |script: &str| path.eq_ignore_ascii_case(script);
        if is(LOADER) {
            has(PERFORMANCE) || has(RESEARCH) && has(FLEET)
        } else {
            [RESEARCH, PERFORMANCE]
                .into_iter()
                .any(|script| is(script) && has(script))
        }
    })
}

/// Whether this is one of the ordinary mods of his package.
pub fn is_pack(manifest: &ModManifest) -> bool {
    manifest.id.starts_with("ndiv_") && manifest.author == "Xinba"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loads_that_start_his_scripts_count() {
        let old = [RESEARCH, FLEET, PERFORMANCE];
        let optics = ["NDIV_Optics/Optics.gd", LOADER];
        let cases: [(&str, &[&str], bool); 11] = [
            ("res://NDIV_Research/Pilot.gd", &old, true),
            ("res://NDIV_Performance/Flight.gd", &old, true),
            ("*res://ndiv_research/pilot.gd", &old, true),
            ("res://XinbaModules.gd", &old, true),
            ("res://XinbaModules.gd", &[RESEARCH, FLEET], true),
            ("res://XinbaModules.gd", &[PERFORMANCE], true),
            ("res://XinbaModules.gd", &[RESEARCH], false),
            ("res://XinbaModules.gd", &optics, false),
            ("res://NDIV_Research/Pilot.gd", &[], false),
            ("res://mods/NDIV_Research/Pilot.gd", &old, false),
            ("res://scripts/xinba/xinba_boot.gd", &old, false),
        ];
        for (target, there, starts) in cases {
            let has = |file: &str| there.iter().any(|f| f.eq_ignore_ascii_case(file));
            assert_eq!(starts_scripts([target], has), starts, "{target} {there:?}");
        }
    }

    #[test]
    fn a_pack_is_an_ndiv_mod_by_xinba() {
        for (id, author, pack) in [
            ("ndiv_tree", "Xinba", true),
            ("ndiv_tree", "Ann", false),
            ("tree", "Xinba", false),
        ] {
            let json = format!(r#"{{"id":"{id}","name":"N","version":"1","author":"{author}"}}"#);
            let manifest = ModManifest::parse(json.as_bytes()).unwrap();
            assert_eq!(is_pack(&manifest), pack, "{id} by {author}");
        }
    }
}
