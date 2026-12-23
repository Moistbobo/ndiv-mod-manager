//! How strong a mod's gun or shield is, from 0.0 to 10.0. The game's own item of the same class
//! scores 5.0: the Type 87 for a one-handed gun, the Type 87 Support for a two-handed one, and the
//! Type-92 or the Jian for a shield. The weights are judgement calls, not the game's.

use crate::equipment::{Document, Kind};
use crate::limits::Limits;

const STOCK: f64 = 5.0;
/// Points for each doubling of a gun's weighted strength, and of a shield's plates.
const GUN_DOUBLING: f64 = 2.0;
const PLATE_DOUBLING: f64 = 2.5;
const STOCK_PLATES: f64 = 7.0;

/// What a gun with a 120 mm is worth over one without, in damage a second.
const CANNON: f64 = 1.15;
/// A piercing round does `dmg x pen`, and this much more for the targets behind the first.
const PIERCE: f64 = 1.5;
/// Keeps a cone of nothing from being infinitely accurate, in radians.
const CONE_FLOOR: f64 = 0.002;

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

/// To one decimal. `None` for anything but a gun or a shield, and for a gun when the kit can't be
/// read, as its stock numbers come from it.
pub fn score(doc: &Document, kind: Kind, limits: Option<&Limits>) -> Option<f64> {
    let raw = match kind {
        Kind::Gun => gun(doc, limits?)?,
        Kind::Shield => shield(doc, limits),
        Kind::Rack | Kind::Machine | Kind::Beta | Kind::Other => return None,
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
    let shot = value("pellets")? * if pen > 0.0 { dmg * pen * PIERCE } else { dmg };
    let firing = mag / rate;
    let per_second = shot * rate * firing / (firing + value("reload")?);
    // One gun in hand draws on the spares of both hips.
    let carried = shot * mag * (1.0 + 2.0 * value("spares")?);
    let cone = value("spread")? * (1.0 + value("bloom")?) / 2.0;
    Some([
        per_second * if cannon { CANNON } else { 1.0 },
        carried,
        shot,
        1.0 / (CONE_FLOOR + cone),
        value("speed")?,
        1.0 / ((1.0 + value("kick")?) * (1.0 + value("sway")?)),
    ])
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
