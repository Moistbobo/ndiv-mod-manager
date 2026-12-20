//! Asks GitHub for the newest release and compares it with the running version.
//! One GET to the public releases API, no token, no download and no install.

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use serde::Deserialize;

const LATEST_API: &str = "https://api.github.com/repos/Moistbobo/ndiv-mod-manager/releases/latest";
const RELEASES_PAGE: &str = "https://github.com/Moistbobo/ndiv-mod-manager/releases";
const TIMEOUT: Duration = Duration::from_secs(5);
/// The latest release document is a few KB; anything far larger is not it.
const MAX_BODY: u64 = 256 * 1024;

/// `major.minor.patch`, compared by number so `0.10.0` is newer than `0.9.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u64, u64, u64);

impl Version {
    /// Reads a release tag such as `v0.3.1`, or the crate version without the `v`.
    pub fn parse(tag: &str) -> Option<Self> {
        let tag = tag.strip_prefix('v').unwrap_or(tag);
        let mut parts = tag.split('.');
        let mut part = || parts.next()?.parse::<u64>().ok();
        let version = Self(part()?, part()?, part()?);
        parts.next().is_none().then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// The running build's version, parsed from `Cargo.toml`.
pub fn current() -> Option<Version> {
    Version::parse(env!("CARGO_PKG_VERSION"))
}

/// A newer release worth telling the user about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    pub tag: String,
}

impl Update {
    /// The release's page. Built from the parsed tag, never from a URL in the response:
    /// `Version::parse` has already limited the tag to an optional `v` and digits and dots.
    pub fn release_url(&self) -> String {
        format!("{RELEASES_PAGE}/tag/{}", self.tag)
    }
}

/// What the last check left behind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum State {
    /// Never checked, or the last check failed. Failures are logged, not shown.
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Update),
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

/// Reads the API's answer. A tag that is not `vX.Y.Z` is not a release this manager can compare.
fn parse_release(json: &str) -> Result<Update, String> {
    let release: Release = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let version = Version::parse(&release.tag_name)
        .ok_or_else(|| format!("unexpected release tag {:?}", release.tag_name))?;
    Ok(Update {
        version,
        tag: release.tag_name,
    })
}

fn fetch_latest() -> Result<Update, String> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .user_agent(format!("ndiv_mod_manager/{}", env!("CARGO_PKG_VERSION")))
        .build();
    let agent: ureq::Agent = config.into();
    let mut response = agent
        .get(LATEST_API)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(|e| e.to_string())?;
    if response.status() != 200 {
        return Err(format!("GitHub answered {}", response.status()));
    }
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    parse_release(&body)
}

/// Runs one check on a worker thread, sends its result, then calls `wake` so the UI redraws.
pub fn check(tx: Sender<Result<Update, String>>, wake: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        let _ = tx.send(fetch_latest());
        wake();
    });
}

/// Starts a check and returns the channel its result arrives on.
pub fn start(wake: impl FnOnce() + Send + 'static) -> Receiver<Result<Update, String>> {
    let (tx, rx) = mpsc::channel();
    check(tx, wake);
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tags_with_or_without_v() {
        assert_eq!(Version::parse("v0.3.1"), Some(Version(0, 3, 1)));
        assert_eq!(Version::parse("0.3.1"), Some(Version(0, 3, 1)));
        assert_eq!(Version::parse("v1.20.300"), Some(Version(1, 20, 300)));
        for bad in [
            "",
            "v",
            "v1",
            "v1.2",
            "v1.2.3.4",
            "v1.2.x",
            "build-12",
            "v1.2.3-rc1",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn compares_versions_by_number() {
        let v = |s: &str| Version::parse(s).unwrap();
        assert!(v("0.10.0") > v("0.9.0"));
        assert!(v("0.4.0") > v("0.3.1"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert!(v("v0.4.0") > v("0.3.1"));
        assert_eq!(v("v0.3.1"), v("0.3.1"));
    }

    #[test]
    fn crate_version_parses() {
        assert!(current().is_some());
    }

    #[test]
    fn reads_the_release_document() {
        let json = r###"{
            "url": "https://api.github.com/repos/Moistbobo/ndiv-mod-manager/releases/1",
            "tag_name": "v0.4.0",
            "name": "0.4.0",
            "draft": false,
            "prerelease": false,
            "body": "## Changes\n- something",
            "html_url": "https://github.com/Moistbobo/ndiv-mod-manager/releases/tag/v0.4.0",
            "assets": [{"name": "ndiv_mod_manager.exe", "size": 1234}]
        }"###;
        let update = parse_release(json).unwrap();
        assert_eq!(update.version, Version(0, 4, 0));
        assert_eq!(update.tag, "v0.4.0");
        assert_eq!(
            update.release_url(),
            "https://github.com/Moistbobo/ndiv-mod-manager/releases/tag/v0.4.0"
        );
    }

    #[test]
    fn rejects_a_document_without_a_usable_tag() {
        assert!(parse_release("{}").is_err());
        assert!(parse_release("not json").is_err());
        assert!(parse_release(r#"{"tag_name": "build-12"}"#).is_err());
    }

    /// The real endpoint, run by hand: `cargo test -- --ignored live_check`.
    #[test]
    #[ignore]
    fn live_check() {
        let update = fetch_latest().unwrap();
        assert!(update.version >= Version(0, 3, 1));
        assert!(update.release_url().starts_with(RELEASES_PAGE));
    }
}
