//! Its own test binary, so no other test's allocations are counted. Keep it to one test.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use ndiv_mod_manager::dropbox::Dropbox;
use ndiv_mod_manager::store::read_manifest;

struct Counting;

static HELD: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let held = HELD.fetch_add(layout.size(), SeqCst) + layout.size();
        PEAK.fetch_max(held, SeqCst);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), SeqCst);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn large_inputs_are_not_held_in_memory() {
    adding_a_large_file_again_compares_it_without_holding_it();
    a_zip_with_too_many_entries_is_refused_before_its_list_is_read();
}

fn adding_a_large_file_again_compares_it_without_holding_it() {
    const SIZE: u64 = 64 * 1024 * 1024;
    let t = tempfile::tempdir().unwrap();
    let dropped = t.path().join("big.po");
    fs::File::create(&dropped).unwrap().set_len(SIZE).unwrap();
    let dropbox = Dropbox::new(
        t.path().join("library"),
        &t.path().join("game"),
        t.path().join("journal.json"),
    );
    dropbox.add(&dropped).unwrap();

    let before = HELD.load(SeqCst);
    PEAK.store(before, SeqCst);
    assert!(dropbox.add(&dropped).unwrap().existed);
    let used = PEAK.load(SeqCst) - before;
    assert!(used < 16 * 1024 * 1024, "{used} bytes");
}

fn a_zip_with_too_many_entries_is_refused_before_its_list_is_read() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("many.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("mod.json", options).unwrap();
    zip.write_all(br#"{"id":"many","name":"Many","version":"1"}"#)
        .unwrap();
    for i in 0..100_000 {
        zip.start_file(format!("{i}"), options).unwrap();
    }
    zip.finish().unwrap();

    let before = HELD.load(SeqCst);
    PEAK.store(before, SeqCst);
    let error = read_manifest(&path).unwrap_err().to_string();
    let used = PEAK.load(SeqCst) - before;
    assert!(error.contains("more than 10000 entries"), "{error}");
    assert!(used < 8 * 1024 * 1024, "{used} bytes");
}
