//! Xinba's mod, which the game has had built in since `game::XINBA_BUILT_IN_SINCE`. His old
//! scripts run on top of the built-in copy, and any `ndiv_` mod that is on keeps that copy off.

use std::collections::BTreeSet;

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

/// Whether a ticked mod of the library keeps the built-in copy off. The game goes by the `ndiv_`
/// ID alone, and his package has mods under other authors. A library with none by him is taken
/// never to have had it.
pub fn pack_is_on<'a>(
    library: impl IntoIterator<Item = &'a ModManifest>,
    ticked: &BTreeSet<String>,
) -> bool {
    let (mut his, mut on) = (false, false);
    for manifest in library {
        if manifest.id.starts_with("ndiv_") {
            his |= manifest.author == "Xinba";
            on |= ticked.contains(&manifest.id);
        }
    }
    his && on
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
    fn any_ticked_ndiv_mod_counts_once_one_by_xinba_is_there() {
        let library = |mods: &[(&str, &str)]| -> Vec<ModManifest> {
            mods.iter()
                .map(|(id, author)| {
                    let json =
                        format!(r#"{{"id":"{id}","name":"N","version":"1","author":"{author}"}}"#);
                    ModManifest::parse(json.as_bytes()).unwrap()
                })
                .collect()
        };
        let check = |mods: &[(&str, &str)], ticked: &[&str], on: bool| {
            let ids = ticked.iter().map(|id| (*id).to_owned()).collect();
            assert_eq!(pack_is_on(&library(mods), &ids), on, "{mods:?} {ticked:?}");
        };
        let both = [("ndiv_tree", "Xinba"), ("ndiv_gun", "Ann")];
        check(&both, &["ndiv_tree"], true);
        check(&both, &["ndiv_gun"], true);
        check(&both, &[], false);
        check(&[("ndiv_gun", "Ann")], &["ndiv_gun"], false);
        check(&[("tree", "Xinba")], &["tree"], false);
        check(
            &[("tree", "Xinba"), ("ndiv_gun", "Ann")],
            &["ndiv_gun"],
            false,
        );
    }
}
