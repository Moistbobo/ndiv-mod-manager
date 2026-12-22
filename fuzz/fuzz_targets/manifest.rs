#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::manifest::ModManifest;
use ndiv_mod_manager::store::parse_zip_manifest;

fuzz_target!(|data: &[u8]| {
    let _ = ModManifest::parse(data);
    let _ = parse_zip_manifest(data);
});
