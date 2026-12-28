#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::equipment::{Document, MUZZLE2, STATS};
use ndiv_mod_manager::patch::Patch;

fuzz_target!(|data: &[u8]| {
    let _ = Patch::parse(data);
    let Ok(doc) = Document::parse(data) else {
        return;
    };
    let _ = doc.two_hand();
    let _ = doc.default_muzzle2();
    let _ = doc.has_cannon();
    let _ = doc.calibre();
    let _ = doc.point("muzzle");
    let _ = doc.point(MUZZLE2);
    let _ = doc.places_second_hand();
    let _ = doc.modes();
    let _ = doc.scope();
    let _ = doc.default_modes(None);
    let _ = doc.integer("plates");
    let _ = doc.text("style");
    for spec in STATS {
        let _ = doc.stat(spec.key);
    }
    let _ = doc.to_bytes();
});
