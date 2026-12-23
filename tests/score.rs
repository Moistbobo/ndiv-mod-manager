use ndiv_mod_manager::equipment::{Document, Kind, STATS};
use ndiv_mod_manager::limits::Limits;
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

#[test]
fn bands() {
    assert_eq!(Band::of(3.9), Band::Weak);
    assert_eq!(Band::of(5.0), Band::Stock);
    assert_eq!(Band::of(6.0), Band::Strong);
    assert_eq!(Band::of(9.0), Band::VeryStrong);
    assert_eq!(Band::of(9.1), Band::Overpowered);
}
