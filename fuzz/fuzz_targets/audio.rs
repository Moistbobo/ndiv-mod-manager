#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::sound::{EXTENSIONS, check, check_music};

fuzz_target!(|data: &[u8]| {
    let dir = tempfile::tempdir().unwrap();
    for extension in EXTENSIONS {
        let name = format!("fuzz.{extension}");
        let _ = check(&name, data, None);
        // A dropped song is checked from its file, by another path.
        let path = dir.path().join(name);
        std::fs::write(&path, data).unwrap();
        let _ = check_music(&path, 100);
    }
});
