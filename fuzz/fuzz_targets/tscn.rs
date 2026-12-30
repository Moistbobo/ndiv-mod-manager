#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::model::parse_bytes;
use ndiv_mod_manager::tscn::{Layout, Nose, write};

fuzz_target!(|data: &[u8]| {
    let Ok(asset) = parse_bytes(data) else {
        return;
    };
    for layout in [Layout::Single, Layout::Rack] {
        let Ok(scene) = write(&asset.model, Nose::Right, layout) else {
            continue;
        };
        for line in scene.lines().filter(|line| line.starts_with('[')) {
            let kind = line.split([' ', ']']).next().unwrap_or_default();
            assert!(matches!(kind, "[gd_scene" | "[sub_resource" | "[node"), "{line}");
            assert!(!line.contains("Script"), "{line}");
        }
        assert!(!scene.contains("NaN") && !scene.contains(" inf"));
    }
});
