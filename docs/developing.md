# Developing

For contributors. Back to the [README](../README.md).

## Building

You need stable Rust with the MSVC toolchain, on Windows.

```powershell
cargo build --release          # target\release\ndiv_mod_manager.exe
.\check.ps1                    # fmt, clippy, tests
```

## End-to-end tests

```powershell
cargo test e2e               # a few seconds once built
```

They drive the whole window with no window: clicks, typing and dropped files go in, and the tests
read the screen and the files that result. Nothing takes your mouse or keyboard, so they also run
with the screen locked, and `check.ps1` and CI include them. Each runs against a throwaway folder
and a stand-in for the game, and never reads or writes your saves.

They do not cover the real window, the file pickers or how things look. They are in `src/e2e/`.

### Drives without links

Players also keep the game on exFAT and FAT32 drives. Those have no hard links or junctions, so
the manager copies instead. Each journey therefore runs twice: on the system's drive, and in the
folder that `NDIV_E2E_NON_NTFS` names. CI makes that drive itself. To make one here, in an
elevated PowerShell:

```powershell
.\tools\exfat-drive.ps1          # X:, 10 GB at most
$env:NDIV_E2E_NON_NTFS = "X:\tmp"
.\check.ps1
.\tools\exfat-drive.ps1 -Remove
```

Write a new test with `journey`, and it runs on both. `gui.without_links()` says which run it is.
Use `ntfs_journey` only for what such a drive turns off, such as mods with code.

One more, skipped by default, needs the game. It puts a small mod into the game folder, starts the
game with no window, checks that the game loaded the mod, and takes it out again:

```powershell
$env:NDIV_GAME_DIR = "C:\path\to\game"
cargo test the_game_loads -- --ignored
```

To look over the window itself, this saves a picture of each screen:

```powershell
$env:NDIV_SHOTS = "C:\path\for\pictures"
cargo test e2e::tour -- --ignored
```

`NDIV_SHOTS_CONTENT` can name a folder of real mods, pilots and user files to fill the window with.

The `ui-smoke` workflow runs the journeys and takes these pictures once a day. Download them from
the run's `ui-screens` artifact, or start a run by hand from the Actions tab.

Two tests read real mods and the installed modding kit. They are skipped by default. To run them:

```powershell
$env:NDIV_MODS_DIR = "C:\path\to\mods"
$env:NDIV_GAME_DIR = "C:\path\to\game"
cargo test -- --ignored
```

## Speed against the last release

```powershell
.\tools\perf-compare.ps1                  # this checkout against the newest release tag
.\tools\perf-compare.ps1 -Baseline HEAD   # against itself, to see how much the numbers move
```

It builds both in release and runs the journey in `src/e2e/perf.rs` on each in turn, on the same
machine. It fails when something got slower. The `perf` workflow does this every Monday, and GitHub
reports a failed run as it does any other. The table is on the run's summary page.

The older build gets this checkout's `perf.rs`, so use only what the harness of the last release
has. A change to what is measured needs no new baseline.

## Illustrated user guide

[The guide](https://moistbobo.github.io/ndiv-mod-manager/) is built from `docs/user-guide`. The
`user-guide` workflow publishes it after each merge to `master` that changes it, `src/text.rs` or
`Cargo.toml`.

```powershell
python docs/user-guide/build.py    # writes target\user-guide; open index.html there
```

- `lang/<code>.txt` holds the words, one `name: text` line each. `{name}` is a label from
  `src/text.rs`, so the guide always uses the manager's own names for buttons.
- `lang/fr-CA.txt` starts with `@base fr` and holds only the lines that differ from French.
- `build.py` holds the layout. It stops if a language of the manager has no file, or if a file lacks a
  line, a label or a tag that the English one has.
- The main address shows the guide on `master`, under the version in `Cargo.toml`. When you raise that
  version, the last release's guide moves to `/<version>/`, built from its tag, and stays in the version
  menu. `build_all.py` does this. A later fix on `master` doesn't change an older version.
- To add a language to the manager, add its `lang/<code>.txt` too.

## Releasing

1. Raise `version` in `Cargo.toml`.
2. Build, so that `Cargo.lock` follows.
3. Add the version to the [Versions](../README.md#versions) table.
4. Push to `master`.
5. Run the **release PR** workflow from the Actions tab.
6. In the PR it opens, type the notes for players under `## Release notes`, or leave it empty for
   none. Keep the heading: without it the release fails before anything is published.
7. Merge the PR with a merge commit.

GitHub Actions checks and builds every push to `master` and `release`. Only a push to `release`
scans the exe on VirusTotal, attests the build, and publishes `v<version>`, with the typed notes and
the commits since the last release, if that version has no release yet.

The `notify` job then posts the version, the typed notes and the release page link to Discord. It
needs the secret `DISCORD_WEBHOOK_URL`. If it fails, use **Re-run failed jobs** on that
run. That posts the whole announcement again and makes no second release. **Re-run all jobs** posts
nothing, because the version is then already released.

A push to `release` also gives the exe the Sentry address and uploads its `.pdb`, so that crash
reports name functions and lines. This needs the secrets `SENTRY_DSN`, `SENTRY_ORG`,
`SENTRY_PROJECT` and `SENTRY_AUTH_TOKEN`. Without `SENTRY_DSN` the release asks nothing and sends
nothing.

On `release`, the `preflight` job runs before the build. It fails if a release setting is not set, or
if the app cannot get a token for this repository. It does not test the Sentry token or the Discord
webhook, only that they are set.

The release secrets belong to the `release` environment, which only the `release` branch may use.
`SENTRY_DSN` alone is a repository secret, as every released exe contains it. A GitHub App creates
the release: its client ID is the environment's `RELEASE_APP_CLIENT_ID` variable and its key the
`RELEASE_APP_PRIVATE_KEY` secret. A tag ruleset lets only that app create tags.

## Code layout

| Module | Role |
|---|---|
| `session.rs` | The operations the window and `ndivmm-cli` share, and the lock on changes |
| `agent.rs` | The permission for `ndivmm-cli`, kept in the registry |
| `bin/ndivmm-cli/` | The command line |
| `render/` | Drawing models and contact sheets |
| `game.rs` | Game rules: file names, ids, ignored files, launching |
| `reveal.rs` | Opening a folder in Explorer, with the item selected |
| `store.rs`, `manifest.rs` | Reading mods and `mod.json` |
| `collection.rs` | Which mods fold under which, and what a collection's tick changes |
| `package.rs` | Finding the mods in a dropped folder |
| `deploy.rs`, `link.rs` | Planning and making junctions, hard links, and copies |
| `pilots.rs` | Custom pilots |
| `pilot_style.rs` | The flying and fighting values of a custom pilot or a pilot class |
| `dropbox.rs` | Translations and music in the game's `user-dropbox` folder |
| `export.rs` | Writing all of the player's data into one zip |
| `import.rs` | Checking such a zip and adding what it holds to the library |
| `removal.rs` | Taking the manager out of the game, and deleting its data |
| `equipment.rs` | Reading and saving the files the Mod Editor edits, servo strain among them |
| `limits.rs` | Reading ranges and defaults from the modding kit |
| `reference.rs` | Reading the modding kit's `mod_reference.json` |
| `sound.rs` | Checking sound files |
| `requires.rs` | Mods that need other mods |
| `multiplayer.rs` | Which mods must match between players, the warnings about them, and comparing two lists |
| `script_mod/findings.rs` | Searching a mod with code for what its files reach for |
| `conflict.rs`, `patch.rs` | Files replaced, and keys patched, by more than one mod |
| `item_name.rs` | What a game file is called in the game |
| `watch.rs` | Noticing new builds |
| `config.rs`, `profiles.rs`, `added.rs` | Settings, profiles, and date added |
| `godot.rs` | Reading the static models Godot imported, for mods that ship no `.glb` |
| `model.rs` | Reading `.glb` files, model statistics, and embedded animation clips |
| `text.rs` | All interface text, in each language |
| `guarded.rs` | Running a parser that may panic on a damaged file |
| `telemetry.rs` | What is sent to Sentry, after the player agrees |
| `ui/` | The window |
