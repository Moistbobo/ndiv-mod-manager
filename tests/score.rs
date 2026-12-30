use ndiv_mod_manager::equipment::{Document, Kind, STATS};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::reference::Reference;
use ndiv_mod_manager::score::{Band, score};

/// The 0.7.9 kit's numbers, so that the scores here are the ones players see.
fn limits() -> Limits {
    let mut readme = String::from(
        "(32 characters at most)\n\
         charges (0-20), \"plates\" style only\n\
         two-handed guns: 1 to 4 zoom levels, 2 to 30 (Z steps through)\n\
         A gun's numbers (\"stats\"). Give only the ones you want.\n",
    );
    for spec in STATS {
        let row = match spec.key {
            "rate" => "0.5 - 40 18 18",
            "dmg" => "0.1 - 50 1.5 2.5",
            "spread" => "0 - 0.05 0.004 0.0025",
            "mag" => "10 - 5000 2000 2000",
            "pellets" => "1 - 18 1 1",
            "speed" => "200 - 1600 1100 1400",
            "pen" => "0 - 1 0 0",
            "reload" => "0.8 - 18 2.8 2.8",
            "spares" => "0 - 3 1 1",
            "sway" => "0 - 3 0 0",
            "kick" => "0 - 6 1 1",
            "bloom_rounds" => "1 - 300 24 30",
            "bloom" => "1 - 15 4 2",
            other => panic!("no row for {other}"),
        };
        readme.push_str(&format!("  {} {row} words\n", spec.key));
    }
    readme.push_str(
        "Pellets x rate can't be more than 40 a second for one gun.\n\
         by name: bang ...\n\
         An .ogg, .wav or .mp3 up to 4 MB works.\n",
    );
    Limits::parse(&readme, None).unwrap()
}

fn gun(stats: &str, points: &str) -> f64 {
    let json = format!(r#"{{"stats":{{{stats}}},"points":{{{points}}}}}"#);
    let doc = Document::parse(json.as_bytes()).unwrap();
    score(&doc, Kind::Gun, Some(&limits())).unwrap()
}

fn shield(json: &str) -> f64 {
    let doc = Document::parse(json.as_bytes()).unwrap();
    score(&doc, Kind::Shield, Some(&limits())).unwrap()
}

const ONE_STOCK: &str = r#""muzzle2":[0,0,0]"#;
const TWO: &str = r#""two_hand":true"#;

#[test]
fn the_games_own_guns_are_the_anchor() {
    assert_eq!(gun("", ONE_STOCK), 5.0);
    assert_eq!(gun("", TWO), 5.0);
    // AMWS-21 Support: two hands and a 120 mm.
    assert_eq!(gun("", r#""two_hand":true,"muzzle2":[0,0,0]"#), 5.2);
}

#[test]
fn the_kits_examples() {
    assert_eq!(
        gun(r#""rate":24,"dmg":1.2,"spread":0.006,"mag":600"#, ""),
        3.8
    );
    let shotgun = r#""pellets":8,"dmg":0.9,"rate":2.5,"spread":0.02,"speed":900,"mag":120,
        "spares":2,"reload":3.6,"kick":2.5,"bloom_rounds":6,"bloom":1.5"#;
    assert_eq!(gun(shotgun, ""), 4.1);
    assert_eq!(shield(r#"{"style":"plates","plates":9}"#), 5.9);
}

#[test]
fn mod_guns() {
    let eml = r#""rate":60,"dmg":4.0,"spread":0.002,"mag":5000"#;
    assert_eq!(gun(eml, TWO), 7.7);
    let mk57 = r#""rate":2,"dmg":15,"spread":0.002,"mag":200,"speed":1600,"pen":0.3,"reload":3,
        "spares":3,"kick":1.5,"bloom_rounds":30,"bloom":2"#;
    assert_eq!(gun(mk57, TWO), 3.6);
    let buckshot = r#""rate":2,"dmg":8,"spread":0.01,"mag":100,"pellets":10,"speed":1200,
        "pen":0.2,"reload":2,"spares":2,"kick":1.5,"bloom_rounds":30,"bloom":1"#;
    assert_eq!(gun(buckshot, TWO), 5.6);
}

#[test]
fn numbers_past_the_games_limits_score_as_the_limit() {
    let hailstorm = r#""rate":1000,"dmg":1000,"spread":0.01,"mag":1000000"#;
    let clamped = r#""rate":40,"dmg":50,"spread":0.01,"mag":5000"#;
    assert_eq!(gun(hailstorm, ONE_STOCK), 10.0);
    assert_eq!(gun(hailstorm, ""), gun(clamped, ""));
    assert_eq!(gun(r#""dmg":0.1,"mag":10,"rate":0.5"#, ""), 0.0);
}

#[test]
fn shields() {
    assert_eq!(shield(r#"{"style":"plates","plates":7}"#), 5.0);
    assert_eq!(shield(r#"{"style":"plates","plates":500}"#), 8.8);
    assert_eq!(shield(r#"{"style":"plates","plates":0}"#), 0.0);
    assert_eq!(shield(r#"{"style":"edged"}"#), 5.0);
}

#[test]
fn a_gun_has_no_score_without_the_kit() {
    let doc = Document::parse(b"{}").unwrap();
    assert_eq!(score(&doc, Kind::Gun, None), None);
    assert_eq!(score(&doc, Kind::Shield, None), Some(0.0));
}

/// The score of a gun with these stats and this "projectile", as JSON.
fn fires(stats: &str, projectile: &str, limits: &Limits) -> Option<f64> {
    let json = format!(r#"{{"stats":{{{stats}}},"projectile":{projectile}}}"#);
    let doc = Document::parse(json.as_bytes()).unwrap();
    score(&doc, Kind::Gun, Some(limits))
}

/// `limits` with what a `mod_reference.json` says of the gun keys.
fn limits_with(keys: &str) -> Limits {
    let json = format!(
        r#"{{"format":1,"files":[{{"path":"data/equipment/guns/<id>.json","title":"Hand guns","keys":[{keys}]}}]}}"#
    );
    let mut limits = limits();
    limits.apply(&Reference::parse(json.as_bytes()).unwrap());
    limits
}

fn assert_rises(scores: &[Option<f64>]) {
    assert!(scores.iter().all(Option::is_some), "{scores:?}");
    assert!(scores.is_sorted_by(|a, b| a < b), "{scores:?}");
}

/// Slow enough that a strong missile stays below 10.
const LAUNCHER: &str = r#""rate":1,"mag":10"#;

#[test]
fn guns_with_a_projectile() {
    for (stats, projectile, expected) in [
        ("", r#"{"kind":"round","pierce":3}"#, 6.4),
        ("", r#"{"kind":"beam","pierce":3}"#, 6.5),
        (
            "",
            r#"{"kind":"explosive","radius":9,"damage":3,"falloff":0.5,"speed":450}"#,
            7.9,
        ),
        (r#""pen":0.3"#, r#"{"pierce":3}"#, 4.2),
        (
            LAUNCHER,
            r#"{"kind":"missile","radius":8,"damage":10,"falloff":0.5,"turn":120}"#,
            3.3,
        ),
    ] {
        assert_eq!(
            fires(stats, projectile, &limits()),
            Some(expected),
            "{projectile}"
        );
    }
    assert_eq!(gun("", ""), 4.8);
}

#[test]
fn a_larger_blast_scores_higher() {
    let stated = limits_with(
        r#"{"key":"projectile.damage","default":3},{"key":"projectile.falloff","default":0.5}"#,
    );
    for kind in ["explosive", "missile"] {
        assert_rises(&[5, 9, 20].map(|radius| {
            let projectile =
                format!(r#"{{"kind":"{kind}","radius":{radius},"damage":3,"falloff":0.5}}"#);
            fires(LAUNCHER, &projectile, &limits())
        }));
        assert_rises(&[5, 9, 20].map(|radius| {
            let projectile = format!(r#"{{"kind":"{kind}","radius":{radius}}}"#);
            fires(LAUNCHER, &projectile, &stated)
        }));
    }
}

#[test]
fn more_pierce_scores_higher() {
    for (stats, kind) in [("", "round"), ("", "beam"), (r#""pen":0.3"#, "round")] {
        assert_rises(&[0, 1, 3, 20].map(|pierce| {
            let projectile = format!(r#"{{"kind":"{kind}","pierce":{pierce}}}"#);
            fires(stats, &projectile, &limits())
        }));
    }
}

#[test]
fn a_missile_that_turns_faster_scores_higher() {
    assert_rises(&[10, 120, 720].map(|turn| {
        let projectile = format!(r#"{{"kind":"missile","radius":8,"damage":10,"turn":{turn}}}"#);
        fires(LAUNCHER, &projectile, &limits())
    }));
}

#[test]
fn a_projectile_that_changes_nothing_leaves_the_score() {
    for stats in ["", r#""pen":0.3"#] {
        for projectile in [
            "{}",
            r#"{"tracer":{"width":3,"color":[1,0,0]}}"#,
            r#"{"kind":"round"}"#,
            r#"{"pierce":0}"#,
            r#"{"kind":"round","speed":1100}"#,
            r#"{"kind":"round","radius":20,"damage":100,"turn":300}"#,
        ] {
            assert_eq!(
                fires(stats, projectile, &limits()),
                Some(gun(stats, "")),
                "{projectile}"
            );
        }
    }
}

#[test]
fn a_gun_that_fires_something_unknown_has_no_score() {
    for projectile in [
        r#"{"kind":"plasma"}"#,
        "5",
        r#"{"kind":"explosive"}"#,
        r#"{"kind":"explosive","damage":3}"#,
        r#"{"kind":"missile","radius":9}"#,
    ] {
        assert_eq!(fires("", projectile, &limits()), None, "{projectile}");
    }
}

#[test]
fn projectile_numbers_past_the_limits_score_as_the_limit() {
    let stated = limits_with(r#"{"key":"projectile.radius","min":1,"max":60}"#);
    let blast = |radius: f64| {
        let projectile = format!(r#"{{"kind":"explosive","radius":{radius},"damage":1}}"#);
        fires(LAUNCHER, &projectile, &stated)
    };
    assert_eq!(blast(500.0), blast(60.0));
    assert_eq!(blast(-5.0), blast(1.0));
    assert!(blast(1.0) < blast(60.0));
    for number in ["-1e300", "-1", "0", "1e300"] {
        for kind in ["round", "explosive", "beam", "missile"] {
            let projectile = format!(
                r#"{{"kind":"{kind}","speed":{number},"pierce":{number},"radius":{number},
                    "damage":{number},"falloff":{number},"turn":{number}}}"#
            );
            let score = fires("", &projectile, &limits()).unwrap();
            assert!((0.0..=10.0).contains(&score), "{projectile}: {score}");
        }
    }
}

#[test]
fn a_rack_has_no_score() {
    for json in ["{}", r#"{"projectile":{"kind":"round","pierce":3}}"#] {
        let doc = Document::parse(json.as_bytes()).unwrap();
        assert_eq!(score(&doc, Kind::Rack, Some(&limits())), None);
    }
}

#[test]
fn bands() {
    assert_eq!(Band::of(3.9), Band::Weak);
    assert_eq!(Band::of(5.0), Band::Stock);
    assert_eq!(Band::of(6.0), Band::Strong);
    assert_eq!(Band::of(9.0), Band::VeryStrong);
    assert_eq!(Band::of(9.1), Band::Overpowered);
}
