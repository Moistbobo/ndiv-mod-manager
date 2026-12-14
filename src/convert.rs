//! Turns a VRM avatar into a pilot folder the game can animate, by running `converter/vrm.py`
//! in Blender.
//!
//! The model is built in a temporary folder and copied into the library only once it has passed
//! the script's checks. `converted.json` marks the folders built here: those are rebuilt in place,
//! and any other pilot of the same name is left alone.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::game;

pub const RECORD: &str = "converted.json";

/// The scripts travel inside the exe, so there is nothing to install beside it.
const SCRIPTS: [(&str, &str); 2] = [
    ("vrm.py", include_str!("../converter/vrm.py")),
    ("fit.py", include_str!("../converter/fit.py")),
];

pub struct Job {
    pub blender: PathBuf,
    pub game_dir: PathBuf,
    pub vrm: PathBuf,
    /// The pilots folder.
    pub library: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Converted {
    pub name: String,
    pub triangles: u64,
    /// Metres.
    pub height: f32,
    pub bytes: u64,
}

struct Report {
    triangles: u64,
    height: f32,
    blender: String,
}

fn refuse(message: impl Into<String>) -> Error {
    Error::Pilot(message.into())
}

/// The newest `Blender X.Y\blender.exe` under `<program files>\Blender Foundation`.
pub fn newest_blender(program_files: &Path) -> Option<PathBuf> {
    fs::read_dir(program_files.join("Blender Foundation"))
        .ok()?
        .filter_map(|e| {
            let dir = e.ok()?.path();
            let name = dir.file_name()?.to_str()?;
            let (major, minor) = name.strip_prefix("Blender ")?.split_once('.')?;
            let version: (u32, u32) = (major.parse().ok()?, minor.parse().ok()?);
            let exe = dir.join("blender.exe");
            exe.is_file().then_some((version, exe))
        })
        .max()
        .map(|(_, exe)| exe)
}

/// The pilot's name for a model file: lower case, spaces to `_`.
fn base_name(vrm: &Path) -> String {
    vrm.file_stem()
        .map(|s| s.to_string_lossy().trim().to_lowercase().replace(' ', "_"))
        .unwrap_or_default()
}

/// Whether `name` is free in the library, or holds a pilot built here.
fn can_build(library: &Path, name: &str) -> bool {
    let loose = game::PILOT_MODEL_EXTENSIONS
        .iter()
        .any(|ext| library.join(format!("{name}.{ext}")).exists());
    let folder = library.join(name);
    !loose && (!folder.exists() || folder.join(RECORD).is_file())
}

/// Where a conversion of `vrm` goes. The raw model often holds the plain name already.
pub fn target_name(library: &Path, vrm: &Path) -> Result<String> {
    let base = base_name(vrm);
    if base.is_empty() {
        return Err(refuse(format!("{}: has no file name", vrm.display())));
    }
    [base.clone(), format!("{base}_ndiv")]
        .into_iter()
        .find(|name| can_build(library, name))
        .ok_or_else(|| {
            refuse(format!(
                "{base} and {base}_ndiv are pilots this manager did not convert; rename the file"
            ))
        })
}

/// The script's last word: `@@ ok <triangles> <height> <blender>` or `@@ error <why>`.
fn parse_report(output: &str) -> Result<Report> {
    let last = output.lines().rev().find_map(|l| l.strip_prefix("@@ "));
    let stopped = || refuse("Blender stopped without finishing; the log has its output");
    let (word, rest) = last.and_then(|l| l.split_once(' ')).ok_or_else(stopped)?;
    if word == "error" {
        return Err(refuse(rest));
    }
    let mut fields = rest.splitn(3, ' ');
    let mut next = || fields.next().ok_or_else(stopped);
    Ok(Report {
        triangles: next()?.parse().map_err(|_| stopped())?,
        height: next()?.parse().map_err(|_| stopped())?,
        blender: next()?.to_owned(),
    })
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Puts a built model into `library/<name>/`, keeping the pilot's settings if it is a rebuild.
fn install(built: &Path, library: &Path, name: &str, record: &serde_json::Value) -> Result<u64> {
    let folder = library.join(name);
    fs::create_dir_all(&folder).map_err(Error::io(&folder))?;
    // First, so that a folder left half made is still known as ours.
    let marker = folder.join(RECORD);
    fs::write(&marker, format!("{record:#}")).map_err(Error::io(&marker))?;
    let model = folder.join(format!("{name}.glb"));
    let part = folder.join(format!("{name}.glb.part"));
    let bytes = fs::copy(built, &part).map_err(Error::io(&part))?;
    fs::rename(&part, &model).map_err(Error::io(&model))?;
    let settings = folder.join(game::PILOT_RECORD);
    if !settings.exists() {
        fs::write(&settings, game::new_pilot_record(name)).map_err(Error::io(&settings))?;
    }
    Ok(bytes)
}

/// Converts and installs. Takes tens of seconds, so run it off the UI thread.
pub fn run(job: &Job) -> Result<Converted> {
    let name = target_name(&job.library, &job.vrm)?;
    let body = game::pilot_base_body(&job.game_dir);
    if !body.is_file() {
        return Err(refuse(format!(
            "{}: the game's modding kit is missing",
            body.display()
        )));
    }
    let source = fs::read(&job.vrm).map_err(Error::io(&job.vrm))?;

    let work = tempfile::tempdir().map_err(Error::io(std::env::temp_dir()))?;
    for (file, text) in SCRIPTS {
        let path = work.path().join(file);
        fs::write(&path, text).map_err(Error::io(&path))?;
    }
    let built = work.path().join(format!("{name}.glb"));
    let mut command = Command::new(&job.blender);
    command
        .args([
            "-b",
            "--factory-startup",
            // More threads sum a few vertex normals in a different order from run to run.
            "-t",
            "1",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(work.path().join(SCRIPTS[0].0))
        .arg("--")
        .args([&job.vrm, &body, &built]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().map_err(Error::io(&job.blender))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let report = parse_report(&text).inspect_err(|_| {
        log::warn!(
            "converter output:\n{text}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    })?;

    let record = serde_json::json!({
        "source": job.vrm,
        "source_sha256": sha256(&source),
        "converter_sha256": sha256(SCRIPTS.map(|(_, text)| text).concat().as_bytes()),
        "blender": report.blender,
    });
    let bytes = install(&built, &job.library, &name, &record)?;
    Ok(Converted {
        name,
        triangles: report.triangles,
        height: report.height,
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: PathBuf) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x").unwrap();
    }

    #[test]
    fn picks_the_newest_blender_by_number() {
        let t = tempfile::tempdir().unwrap();
        for v in ["4.4", "5.3", "10.0"] {
            touch(
                t.path()
                    .join(format!("Blender Foundation/Blender {v}/blender.exe")),
            );
        }
        let found = newest_blender(t.path()).unwrap();
        assert!(found.to_string_lossy().contains("Blender 10.0"));
        assert_eq!(newest_blender(&t.path().join("nowhere")), None);
    }

    #[test]
    fn never_builds_over_a_pilot_it_did_not_convert() {
        let t = tempfile::tempdir().unwrap();
        let lib = t.path();
        let vrm = Path::new("My Avatar.vrm");
        assert_eq!(target_name(lib, vrm).unwrap(), "my_avatar");

        touch(lib.join("my_avatar.vrm"));
        assert_eq!(target_name(lib, vrm).unwrap(), "my_avatar_ndiv");

        touch(lib.join("my_avatar_ndiv/my_avatar_ndiv.glb"));
        assert!(target_name(lib, vrm).is_err());

        touch(lib.join("my_avatar_ndiv").join(RECORD));
        assert_eq!(target_name(lib, vrm).unwrap(), "my_avatar_ndiv");
    }

    #[test]
    fn a_rebuild_replaces_the_model_and_keeps_the_settings() {
        let t = tempfile::tempdir().unwrap();
        let (built, lib) = (t.path().join("built.glb"), t.path().join("lib"));
        let settings = lib.join("a").join(game::PILOT_RECORD);
        fs::write(&built, "first").unwrap();
        install(&built, &lib, "a", &serde_json::json!({})).unwrap();
        fs::write(&settings, "edited").unwrap();

        fs::write(&built, "second").unwrap();
        assert_eq!(
            install(&built, &lib, "a", &serde_json::json!({})).unwrap(),
            6
        );
        assert_eq!(fs::read_to_string(lib.join("a/a.glb")).unwrap(), "second");
        assert_eq!(fs::read_to_string(settings).unwrap(), "edited");
    }

    #[test]
    #[ignore = "needs Blender; set NDIV_GAME_DIR and NDIV_TEST_VRM"]
    fn a_real_avatar_converts_to_the_same_bytes_twice() {
        let var = |name| PathBuf::from(std::env::var_os(name).expect(name));
        let t = tempfile::tempdir().unwrap();
        let program_files = var("ProgramFiles");
        let job = Job {
            blender: std::env::var_os("NDIV_BLENDER")
                .map(PathBuf::from)
                .or_else(|| newest_blender(&program_files))
                .expect("Blender"),
            game_dir: var("NDIV_GAME_DIR"),
            vrm: var("NDIV_TEST_VRM"),
            library: t.path().to_path_buf(),
        };
        let first = run(&job).unwrap();
        let model = t
            .path()
            .join(&first.name)
            .join(format!("{}.glb", first.name));
        let bytes = fs::read(&model).unwrap();
        assert_eq!(run(&job).unwrap(), first);
        assert!(fs::read(&model).unwrap() == bytes, "the two builds differ");
        println!("{first:?}");
    }

    #[test]
    fn the_scripts_last_line_is_the_result() {
        let ok = parse_report("noise\n@@ ok 94078 1.54 4.4.3\nBlender quit\n").unwrap();
        assert_eq!((ok.triangles, ok.blender.as_str()), (94078, "4.4.3"));
        let why = parse_report("@@ error export as VRM 0.x\n").err().unwrap();
        assert_eq!(why.to_string(), "export as VRM 0.x");
        assert!(parse_report("Traceback\n").is_err());
    }
}
