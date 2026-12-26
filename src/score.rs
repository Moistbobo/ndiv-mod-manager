//! How strong a mod's gun or shield is, from 0.0 to 10.0. The game's own item of the same class
//! scores 5.0: the Type 87 for a one-handed gun, the Type 87 Support for a two-handed one, and the
//! Type-92 or the Jian for a shield. The weights are judgement calls, not the game's.

use crate::equipment::{Document, Kind};
use crate::limits::Limits;
use crate::projectile::ProjectileKind;

const STOCK: f64 = 5.0;
/// Points for each doubling of a gun's weighted strength, and of a shield's plates.
const GUN_DOUBLING: f64 = 2.0;
const PLATE_DOUBLING: f64 = 2.5;
const STOCK_PLATES: f64 = 7.0;

/// What a gun with a 120 mm is worth over one without, in damage a second.
const CANNON: f64 = 1.15;
/// A round with `pen` does `dmg x pen`, and this much more for the targets behind the first. The
/// projectile's own `pierce` adds to it.
const PIERCE: f64 = 1.5;
/// The burst radius, in metres, at which a blast that loses nothing towards its edge is worth its
/// damage once more. Twice the radius catches four times the BETA and counts double, as a round
/// that hits four does.
const BLAST_BODY: f64 = 4.0;
/// The turn, in degrees a second, that makes a missile count as twice as accurate.
const HOMING_TURN: f64 = 30.0;
/// Keeps a cone of nothing from being infinitely accurate, in radians.
const CONE_FLOOR: f64 = 0.002;
/// Keeps a speed that a file gives as 0 or less from having no logarithm, in metres a second.
const SLOWEST: f64 = 1.0;

/// Damage a second, damage carried, damage a shot, accuracy, projectile speed, handling.
const WEIGHTS: [f64; 6] = [0.45, 0.20, 0.15, 0.10, 0.05, 0.05];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Weak,
    Stock,
    Strong,
    VeryStrong,
    Overpowered,
}

impl Band {
    pub fn of(score: f64) -> Self {
        match score {
            s if s < 4.0 => Self::Weak,
            s if s < 6.0 => Self::Stock,
            s if s < 7.5 => Self::Strong,
            s if s <= 9.0 => Self::VeryStrong,
            _ => Self::Overpowered,
        }
    }
}

/// To one decimal. `None` for anything but a gun or a shield: the game has no rack of its own to
/// compare with. Also `None` for a gun when the kit can't be read, as its stock numbers come from
/// it, when what it fires is unknown, and when neither the file nor the kit gives its blast a
/// radius and a damage.
pub fn score(doc: &Document, kind: Kind, limits: Option<&Limits>) -> Option<f64> {
    let raw = match kind {
        Kind::Gun => gun(doc, limits?)?,
        Kind::Shield => shield(doc, limits),
        Kind::Research
        | Kind::Rack
        | Kind::Machine
        | Kind::Fcs
        | Kind::Beta
        | Kind::Pilots
        | Kind::Strain
        | Kind::Other => {
            return None;
        }
    };
    Some((raw.clamp(0.0, 10.0) * 10.0).round() / 10.0)
}

fn gun(doc: &Document, limits: &Limits) -> Option<f64> {
    let two_hand = doc.two_hand();
    let mut stock = Document::parse(b"{}").ok()?;
    stock.set_two_hand(two_hand);
    let mine = axes(doc, limits, doc.has_cannon())?;
    // Of the two stock guns, only the one-handed Type 87 has the 120 mm.
    let theirs = axes(&stock, limits, !two_hand)?;
    let doublings: f64 = WEIGHTS
        .iter()
        .zip(mine.iter().zip(theirs))
        .map(|(weight, (mine, theirs))| weight * (mine / theirs).log2())
        .sum();
    Some(STOCK + GUN_DOUBLING * doublings)
}

/// One number for each of `WEIGHTS`, all of them better when larger.
fn axes(doc: &Document, limits: &Limits, cannon: bool) -> Option<[f64; 6]> {
    let value = |key| doc.effective(key, Some(limits));
    let (dmg, pen) = (value("dmg")?, value("pen")?);
    let (rate, mag) = (value("rate")?, value("mag")?);
    let bodies = (1.0 + fired(doc, "pierce", limits).unwrap_or(0.0)).sqrt();
    let direct = if pen > 0.0 {
        dmg * pen * (PIERCE - 1.0 + bodies)
    } else {
        dmg * bodies
    };
    let (burst, homing) = match doc.projectile_kind()? {
        ProjectileKind::Round | ProjectileKind::Beam => (0.0, 1.0),
        ProjectileKind::Explosive => (blast(doc, limits)?, 1.0),
        ProjectileKind::Missile => {
            let turn = fired(doc, "turn", limits).unwrap_or(0.0);
            (blast(doc, limits)?, 1.0 + turn / HOMING_TURN)
        }
    };
    let shot = value("pellets")? * (direct + burst);
    let firing = mag / rate;
    let per_second = shot * rate * firing / (firing + value("reload")?);
    // One gun in hand draws on the spares of both hips.
    let carried = shot * mag * (1.0 + 2.0 * value("spares")?);
    let cone = value("spread")? * (1.0 + value("bloom")?) / 2.0;
    Some([
        per_second * if cannon { CANNON } else { 1.0 },
        carried,
        shot,
        homing / (CONE_FLOOR + cone),
        doc.projectile_speed(limits)?.max(SLOWEST),
        1.0 / ((1.0 + value("kick")?) * (1.0 + value("sway")?)),
    ])
}

/// A number of the projectile's, none of which means anything below 0.
fn fired(doc: &Document, key: &str, limits: &Limits) -> Option<f64> {
    Some(doc.projectile_effective(key, limits)?.max(0.0))
}

/// What the burst of one projectile is worth, in damage.
fn blast(doc: &Document, limits: &Limits) -> Option<f64> {
    let (radius, damage) = (fired(doc, "radius", limits)?, fired(doc, "damage", limits)?);
    let falloff = fired(doc, "falloff", limits).unwrap_or(0.0).min(1.0);
    // The mean over a disc, if the loss grows evenly from the centre to the edge.
    let mean = damage * (1.0 - falloff * 2.0 / 3.0);
    Some(mean * radius / BLAST_BODY)
}

fn shield(doc: &Document, limits: Option<&Limits>) -> f64 {
    // The edged style has no plates, and nothing else in its file says how strong it is.
    if doc.text("style") == "edged" {
        return STOCK;
    }
    let plates = doc.integer("plates");
    let plates = match limits {
        Some(l) => plates
            .unwrap_or(l.plates_default)
            .clamp(*l.plates.start(), *l.plates.end()),
        None => plates.unwrap_or(0).max(0),
    };
    STOCK + PLATE_DOUBLING * (plates as f64 / STOCK_PLATES).log2()
}
