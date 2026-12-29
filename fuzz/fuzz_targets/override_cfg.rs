#![no_main]

use libfuzzer_sys::fuzz_target;
use ndiv_mod_manager::override_cfg::{
    OFF_MARK, OffLines, entries, lost_entries, off_lines, restored, switched,
};

fuzz_target!(|data: &[u8]| {
    let rows = entries(data);
    // Each switch reads the whole file again.
    for (index, row) in rows.iter().enumerate().take(4) {
        let off = switched(data, &row.name, false);
        let on = switched(data, &row.name, true);
        if !row.switchable {
            assert!(off == data && on == data);
            continue;
        }
        let after = entries(&off);
        assert_eq!(after.len(), rows.len());
        for (other, (was, now)) in rows.iter().zip(&after).enumerate() {
            assert_eq!((&was.name, &was.targets), (&now.name, &now.targets));
            assert_eq!(now.on, was.on && other != index);
        }
        assert!(!after[index].on);
        // The game's own rewrite leaves no comments, and here nothing else either.
        let known = off_lines(&off, &OffLines::new());
        let lines = &known[&row.name];
        assert!(lost_entries(b"", &known).iter().any(|e| e.targets == row.targets));
        let put_back = entries(&restored(b"", &row.name, lines));
        assert_eq!(put_back.len(), 1);
        assert!(put_back[0].on && put_back[0].name == row.name);
        let back = switched(&off, &row.name, true);
        assert_eq!(back, on);
        if !data
            .windows(OFF_MARK.len())
            .any(|w| w == OFF_MARK.as_bytes())
        {
            assert!(back == data);
        }
    }
});
