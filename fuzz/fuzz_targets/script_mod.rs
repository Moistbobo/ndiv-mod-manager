#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::script_mod::inspect;

fuzz_target!(|data: &[u8]| {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), data).unwrap();
    let Ok(package) = inspect(file.path()) else {
        return;
    };
    let Some(contents) = package.contents() else {
        return;
    };
    assert!(!contents.settings.is_empty());
    let names = contents.linked.folders.iter().chain(&contents.linked.files);
    for name in names {
        assert!(!name.is_empty() && name != ".." && !name.contains(['/', '\\', ':']));
        assert!(!name.eq_ignore_ascii_case("mods"));
    }
});
