#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::godot;
use ndiv_mod_manager::model::{parse_bytes, parse_library_bytes};

fuzz_target!(|data: &[u8]| {
    let _ = parse_bytes(data);
    let _ = parse_library_bytes(data);
    let mut none = |_: &str| Err(String::new());
    let _ = godot::load(data, &mut none, &|_| Some(Default::default()));
});
