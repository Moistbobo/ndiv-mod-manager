#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::gltf_pack::pack;
use ndiv_mod_manager::model::parse_bytes;

// The input is the .gltf, then after the first zero byte what every file it names holds.
fuzz_target!(|data: &[u8]| {
    let split = data.iter().position(|&b| b == 0).unwrap_or(data.len());
    let (json, rest) = data.split_at(split);
    let file = rest.get(1..).unwrap_or_default();
    let mut read = |path: &str, max_bytes: u64| {
        // A path that leaves the model's folder never gets this far.
        assert!(!path.starts_with('/') && !path.contains(['\\', ':']));
        assert!(path.split('/').all(|part| part != ".."));
        if file.len() as u64 > max_bytes {
            return Err(String::new());
        }
        Ok(file.to_vec())
    };
    if let Ok(glb) = pack(json, &mut read) {
        let _ = parse_bytes(&glb);
    }
});
