#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::sound::check;

fuzz_target!(|data: &[u8]| {
    let _ = check("fuzz.ogg", data, None);
    let _ = check("fuzz.wav", data, None);
    let _ = check("fuzz.mp3", data, None);
});
