use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use zip::write::{SimpleFileOptions, ZipWriter};

use super::*;
use crate::script_mod::{Library, inspect};

const CFG: &str = "[autoload]\nBoot=\"*res://Pack/Boot.gd\"\n";

fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn package(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join(name);
    let mut all: Vec<(&str, &[u8])> = vec![("override.cfg", CFG.as_bytes())];
    all.extend_from_slice(files);
    fs::write(&path, zipped(&all)).unwrap();
    path
}

fn of(files: &[(&str, &[u8])]) -> Vec<Finding> {
    let t = tempfile::tempdir().unwrap();
    let path = package(t.path(), "Pack_v1.0.zip", files);
    inspect(&path).unwrap().contents().unwrap().findings.clone()
}

/// Group, file, line and word of each.
fn shown(findings: &[Finding]) -> Vec<(Group, &str, Option<u32>, Option<&str>)> {
    findings
        .iter()
        .map(|f| (f.group, f.file.as_str(), f.line, f.what.as_deref()))
        .collect()
}

/// A compiled script as `gdscript_tokenizer_buffer.cpp` writes it, not compressed.
fn gdc(version: u32, names: &[&str], rest: &[u8]) -> Vec<u8> {
    let mut body = (names.len() as u32).to_le_bytes().to_vec();
    body.resize(if version == 100 { 20 } else { 16 }, 0);
    for name in names {
        body.extend((name.len() as u32).to_le_bytes());
        for letter in name.chars() {
            body.extend((u32::from(letter) ^ 0xb6b6_b6b6).to_le_bytes());
        }
    }
    body.extend_from_slice(rest);
    let mut file = b"GDSC".to_vec();
    file.extend(version.to_le_bytes());
    file.extend(0u32.to_le_bytes());
    file.extend(body);
    file
}

/// The same, compressed: a zstd frame that holds its contents as one raw block.
fn packed_gdc(plain: &[u8]) -> Vec<u8> {
    let body = &plain[12..];
    let mut file = plain[..8].to_vec();
    file.extend((body.len() as u32).to_le_bytes());
    file.extend([0x28, 0xb5, 0x2f, 0xfd, 0xa0]);
    file.extend((body.len() as u32).to_le_bytes());
    let block = (body.len() as u32) << 3 | 1;
    file.extend(&block.to_le_bytes()[..3]);
    file.extend_from_slice(body);
    file
}

#[test]
fn a_call_is_reported_with_its_file_and_line() {
    let script = b"extends Node\n\nfunc _ready():\n\tvar o := OS\n\to.execute(\"ffmpeg\", [])\n";
    assert_eq!(
        shown(&of(&[("Pack/Boot.gd", script)])),
        [(Group::Programs, "Pack/Boot.gd", Some(5), Some("execute"))]
    );
}

#[test]
fn every_group_is_reported_in_order() {
    let script = b"ProjectSettings.load_resource_pack(p)\nvar c := ClassDB\n\
                   var h := HTTPRequest.new()\nGDExtensionManager.load_extension(p)\n\
                   OS.shell_open(u)\nOS.call(\"exe\" + \"cute\")\n";
    let found = of(&[("Pack/Boot.gd", script), ("Pack/data.pck", b"x")]);
    let groups: Vec<Group> = found.iter().map(|f| f.group).collect();
    assert_eq!(
        groups,
        [
            Group::Programs,
            Group::Native,
            Group::Network,
            Group::Dynamic,
            Group::Dynamic,
            Group::Packs,
            Group::Unchecked,
        ]
    );
}

#[test]
fn ordinary_code_has_no_finding() {
    let script = b"func execute():\n\tMarshalls.base64_to_raw(s)\n\tFileAccess.open(p, 2)\n\
                   \tcallable.call()\n\tvar url := \"https://example.com\"\n\tHTTPRequester.new()\n";
    assert_eq!(of(&[("Pack/Boot.gd", script)]), []);
}

#[test]
fn a_comment_and_a_file_that_is_not_utf8_are_searched() {
    let script = b"# \xff\xfe create_process\n";
    assert_eq!(
        shown(&of(&[("Pack/Boot.gd", script)])),
        [(
            Group::Programs,
            "Pack/Boot.gd",
            Some(1),
            Some("create_process")
        )]
    );
}

#[test]
fn only_what_would_be_installed_is_searched() {
    let call: &[u8] = b"OS.create_process(p)\n";
    let found = of(&[
        ("Pack/Boot.gd", b"extends Node\n"),
        ("loose.gd", call),
        ("loose.gdc", b"junk"),
        ("tool.exe", b"x"),
        ("Pack/run.bat", call),
        ("Pack/notes.md", call),
        ("extra/mod.json", b"{}"),
        ("extra/x.gd", call),
    ]);
    assert_eq!(
        shown(&found),
        [(Group::Programs, "loose.gd", Some(1), Some("create_process"))]
    );
}

#[test]
fn a_native_file_is_a_finding_and_its_name_in_text_is_not() {
    let found = of(&[
        ("Pack/Boot.gd", b"var u := \"a.com/b.dll\"\n"),
        ("Pack/x.dll", b"MZ"),
        ("Pack/x.gdextension", b"[libraries]\n"),
    ]);
    assert_eq!(
        shown(&found),
        [
            (Group::Native, "Pack/x.dll", None, None),
            (Group::Native, "Pack/x.gdextension", None, None),
        ]
    );
}

#[test]
fn compiled_code_and_a_nested_zip_are_searched() {
    let compiled = gdc(101, &["OS", "execute"], b"\0ffmpeg\0");
    let older = gdc(100, &["StreamPeerTCP"], b"");
    let strings = gdc(101, &[], b"\x04\0\0\0source_code\0");
    let inner = zipped(&[
        ("Tech/a.gdc", &packed_gdc(&compiled)),
        ("Tech/b.gdc", &older),
        ("Tech/c.gd", b"ClassDB.x()"),
        ("Tech/deeper.zip", b"x"),
    ]);
    let found = of(&[
        ("Pack/Boot.gd", b"extends Node"),
        ("Pack/Tech.zip", &inner),
        ("Pack/s.gdc", &strings),
    ]);
    assert_eq!(
        shown(&found),
        [
            (
                Group::Programs,
                "Pack/Tech.zip → Tech/a.gdc",
                None,
                Some("execute")
            ),
            (
                Group::Network,
                "Pack/Tech.zip → Tech/b.gdc",
                None,
                Some("StreamPeerTCP")
            ),
            (
                Group::Dynamic,
                "Pack/Tech.zip → Tech/c.gd",
                Some(1),
                Some("ClassDB")
            ),
            (Group::Dynamic, "Pack/s.gdc", None, Some("source_code")),
            (
                Group::Unchecked,
                "Pack/Tech.zip → Tech/deeper.zip",
                None,
                None
            ),
        ]
    );
}

#[test]
fn a_binary_resource_is_searched() {
    let found = of(&[
        ("Pack/Boot.gd", b"extends Node"),
        ("Pack/a.res", b"RSRC\0\0\0\0WebSocketPeer\0"),
    ]);
    assert_eq!(
        shown(&found),
        [(Group::Network, "Pack/a.res", None, Some("WebSocketPeer"))]
    );
}

#[test]
fn what_cannot_be_read_is_listed_as_unchecked() {
    let cut = &gdc(101, &["OS"], b"")[..30];
    let found = of(&[
        ("Pack/Boot.gd", b"extends Node"),
        ("Pack/cut.gdc", cut),
        ("Pack/new.gdc", &gdc(102, &[], b"")),
        ("Pack/broken.zip", b"not a zip"),
        ("Pack/broken.scn", b"junk"),
        ("Pack/sub/data.pck", b"x"),
    ]);
    let files: Vec<(Group, &str)> = found.iter().map(|f| (f.group, f.file.as_str())).collect();
    let unchecked = Group::Unchecked;
    assert_eq!(
        files,
        [
            (unchecked, "Pack/broken.scn"),
            (unchecked, "Pack/broken.zip"),
            (unchecked, "Pack/cut.gdc"),
            (unchecked, "Pack/new.gdc"),
            (unchecked, "Pack/sub/data.pck"),
        ]
    );
}

#[test]
fn a_file_with_many_matches_is_cut_short_and_says_so() {
    let script = "OS.create_process(p)\n".repeat(MAX_PER_FILE + 50);
    let found = of(&[("Pack/Boot.gd", script.as_bytes())]);
    assert_eq!(found.len(), MAX_PER_FILE + 1);
    assert_eq!(
        shown(&found[MAX_PER_FILE..]),
        [(Group::Unchecked, "Pack/Boot.gd", None, None)]
    );
}

#[test]
fn an_update_marks_what_the_version_in_use_did_not_have() {
    let t = tempfile::tempdir().unwrap();
    let library = Library::new(t.path().join("library"));
    let first = package(
        t.path(),
        "Pack_v1.0.zip",
        &[
            (
                "Pack/Boot.gd",
                b"OS.execute(\"ffmpeg\", [])\nOS.shell_open(u)\n",
            ),
            ("Pack/x.dll", b"one"),
            ("Pack/y.dll", b"same"),
        ],
    );
    let staged = inspect(&first)
        .unwrap()
        .stage(&library, |_| None, |_, _| true)
        .unwrap()
        .unwrap();
    let added = library.add(&staged, None, "2026-12-30").unwrap().0;
    let used = &added.versions[0];

    let second = package(
        t.path(),
        "Pack_v2.0.zip",
        &[
            (
                "Pack/Boot.gd",
                b"extends Node\n\tOS.shell_open(u)\nOS.execute(\"curl\", [])\n\
                  var h := HTTPRequest.new()\n",
            ),
            ("Pack/x.dll", b"two"),
            ("Pack/moved/y.dll", b"same"),
        ],
    );
    let found = inspect(&second)
        .unwrap()
        .contents()
        .unwrap()
        .findings
        .clone();
    let marked: Vec<(&str, Option<u32>, bool)> = found
        .iter()
        .zip(used.new_findings(&found))
        .map(|(f, new)| (f.file.as_str(), f.line, new))
        .collect();
    assert_eq!(
        marked,
        [
            ("Pack/Boot.gd", Some(2), false),
            ("Pack/Boot.gd", Some(3), true),
            ("Pack/moved/y.dll", None, false),
            ("Pack/x.dll", None, true),
            ("Pack/Boot.gd", Some(4), true),
        ]
    );

    // With the version in use changed, there is nothing to compare with.
    fs::write(
        used.files_dir().join("Pack/Boot.gd"),
        "OS.create_process(p)",
    )
    .unwrap();
    assert!(used.new_findings(&found).iter().all(|new| !new));
    let now = used.findings().unwrap();
    assert_eq!(now[0].what.as_deref(), Some("create_process"));
}

#[test]
fn what_godot_compiles_is_searched() {
    let found = of(&[
        ("Pack/Boot.gd", b"extends Node"),
        (
            "Pack/run.gdc",
            include_bytes!("../../../tests/fixtures/scripts/run.gdc"),
        ),
        (
            "Pack/scene.scn",
            include_bytes!("../../../tests/fixtures/scripts/scene.scn"),
        ),
    ]);
    assert_eq!(
        shown(&found),
        [
            (Group::Programs, "Pack/run.gdc", None, Some("execute")),
            (Group::Network, "Pack/run.gdc", None, Some("HTTPRequest")),
            (Group::Dynamic, "Pack/run.gdc", None, Some("call")),
            (
                Group::Packs,
                "Pack/scene.scn",
                None,
                Some("load_resource_pack")
            ),
        ]
    );
}
