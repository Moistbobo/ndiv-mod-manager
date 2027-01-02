//! Opening a folder in Explorer with one item selected, or a file in the player's program for it.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

/// The Explorer argument that opens `path`'s folder with `path` selected.
///
/// Explorer parses its own command line, so a path that cannot sit inside one quoted argument is
/// refused: one holding `"`, one ending in `\` (which would escape the closing quote), or one
/// that is not valid Unicode.
pub fn select_arg(path: &Path) -> io::Result<String> {
    Ok(format!("/select,{}", quoted(path)?))
}

fn quoted(path: &Path) -> io::Result<String> {
    // Explorer ignores a path with forward slashes.
    let normalized: PathBuf = path.components().collect();
    let Some(path) = normalized.to_str() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path is not valid Unicode",
        ));
    };
    if path.contains('"') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path contains a double quote",
        ));
    }
    if path.ends_with('\\') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path ends with a backslash",
        ));
    }
    Ok(format!("\"{path}\""))
}

/// Explorer from `%SystemRoot%` when known, so a dropped `explorer.exe` in the game or working
/// folder is not started instead; otherwise the bare name for Windows to resolve.
pub fn explorer_exe_in(system_root: Option<&OsStr>) -> PathBuf {
    match system_root {
        Some(root) if !root.is_empty() => Path::new(root).join("explorer.exe"),
        _ => PathBuf::from("explorer.exe"),
    }
}

/// Opens Explorer on the folder holding `path`, with it highlighted.
#[cfg(windows)]
pub fn reveal(path: &Path) -> io::Result<()> {
    explorer(&select_arg(path)?)
}

/// Opens a file as a double click on it does.
#[cfg(windows)]
pub fn open(file: &Path) -> io::Result<()> {
    explorer(&quoted(file)?)
}

#[cfg(windows)]
fn explorer(arg: &str) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(explorer_exe_in(std::env::var_os("SystemRoot").as_deref()))
        .raw_arg(arg)
        .spawn()
        .map(drop)
}

/// Opens Explorer on the folder holding `path`, with it highlighted.
#[cfg(not(windows))]
pub fn reveal(_: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "reveal is only supported on Windows",
    ))
}

/// Opens a file as a double click on it does.
#[cfg(not(windows))]
pub fn open(_: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "open is only supported on Windows",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;

    #[test]
    fn plain_path_is_a_quoted_select() {
        assert_eq!(
            select_arg(Path::new(r"C:\Games\NDIV\mods\mk57")).unwrap(),
            r#"/select,"C:\Games\NDIV\mods\mk57""#
        );
    }

    #[test]
    fn spaces_and_commas_stay_inside_the_quotes() {
        assert_eq!(
            select_arg(Path::new(r"C:\Games\My Mods\mk 57")).unwrap(),
            r#"/select,"C:\Games\My Mods\mk 57""#
        );
        assert_eq!(
            select_arg(Path::new(r"C:\a,b\c")).unwrap(),
            r#"/select,"C:\a,b\c""#
        );
    }

    #[test]
    fn path_with_dot_and_redundant_separators_is_normalized() {
        assert_eq!(
            select_arg(Path::new(r"C:\Games\.\NDIV\\mods\mk57")).unwrap(),
            r#"/select,"C:\Games\NDIV\mods\mk57""#
        );
    }

    #[test]
    fn quote_in_the_path_is_refused() {
        for bad in [r#"C:\Games\mod"s\mk57"#, r#"C:\Games\bad "name""#] {
            let err = select_arg(Path::new(bad)).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::InvalidInput, "{bad}");
            assert!(err.to_string().contains("quote"), "{bad}: {err}");
        }
    }

    #[test]
    fn path_ending_with_a_backslash_is_refused() {
        let err = select_arg(Path::new(r"C:\")).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert!(err.to_string().contains("backslash"), "{err}");
    }

    #[cfg(windows)]
    #[test]
    fn non_unicode_path_is_refused() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        let path = PathBuf::from(OsString::from_wide(&[0xD800]));
        let err = select_arg(&path).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
    }

    #[test]
    fn explorer_comes_from_the_system_root_when_set() {
        assert_eq!(
            explorer_exe_in(Some(OsStr::new(r"C:\Windows"))),
            PathBuf::from(r"C:\Windows\explorer.exe")
        );
        assert_eq!(explorer_exe_in(None), PathBuf::from("explorer.exe"));
        assert_eq!(
            explorer_exe_in(Some(OsStr::new(""))),
            PathBuf::from("explorer.exe")
        );
    }
}
