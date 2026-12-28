#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::import::inspect;

fuzz_target!(|data: &[u8]| {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), data).unwrap();
    let _ = inspect(file.path());
});
