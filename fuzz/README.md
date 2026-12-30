# Fuzzing the file parsers

This is a separate crate for [`cargo-fuzz`](https://github.com/rust-fuzz/cargo-fuzz). It is not
part of the root package or the release build (`[workspace] members = []` in `fuzz/Cargo.toml`).

| Target      | Parser entry points                                                                 |
| ----------- | ----------------------------------------------------------------------------------- |
| `manifest`  | `manifest::ModManifest::parse`, `store::parse_zip_manifest`                         |
| `model`     | `model::parse_bytes`, `model::parse_library_bytes`                                  |
| `image`     | `picture::decode` with PNG and JPEG formats, `picture::decode_within` with WebP      |
| `item_json` | `patch::Patch::parse`; `equipment::Document::parse`, its read accessors and `to_bytes` |
| `audio`     | `sound::check` and `sound::check_music` for `.ogg`, `.wav`, and `.mp3`              |
| `override_cfg` | `override_cfg::entries`, and `switched` off and on for the first rows            |
| `gltf`      | `gltf_pack::pack` with files held in memory, then `model::parse_bytes`              |
| `tscn`      | `model::parse_bytes`, then `tscn::write`, checking what the scene holds             |
| `export_archive` | `import::inspect`                                                               |
| `mod_list`  | `multiplayer::List::parse`                                                          |

[`docs/file-inputs.md`](../docs/file-inputs.md) lists every file the manager reads and which
target covers it.

## Setup

```sh
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --locked
```

## Build

```sh
cargo +nightly fuzz build
```

## Run a bounded pass

Checked-in seeds live in `fuzz/seeds/<target>/`. Copy them into the runtime corpus first so
libFuzzer does not mutate the checked-in seeds. `fuzz/corpus/`, `fuzz/artifacts/`, and
`fuzz/coverage/` are ignored.

```sh
target=manifest
mkdir -p "fuzz/corpus/$target"
cp -R "fuzz/seeds/$target/." "fuzz/corpus/$target/"
cargo +nightly fuzz run "$target" "fuzz/corpus/$target" -- \
  -max_total_time=20 -max_len=65536 -timeout=10
```

Run the same command for `manifest`, `model`, `image`, `item_json`, `audio`, `override_cfg`, `gltf`, `tscn`,
`export_archive`, and `mod_list`. The `fuzz` job
in `.github/workflows/checks.yml` runs this bounded pass on each pull request, and each merge to `master`, that
changes a file which can reach a parser. The job's first step lists the files that cannot.

## Handling a crash

`model::parse_bytes` and `model::parse_library_bytes` are intentionally unguarded for the fuzzer:
malformed input must return `Err`, not rely on `catch_unwind`. Accessor-shape crashes are fixed by
validating declared accessor shapes and layouts in the parser, with minimized regression tests.

1. Minimize the artifact:

   ```sh
   cargo +nightly fuzz tmin <target> fuzz/artifacts/<target>/<crash-file>
   ```

2. Add the minimized bytes as a regression test next to the parser (inline bytes when tiny).
3. Fix the root cause in the parser and rerun the regression test and the bounded target.
4. Rerun `cargo +nightly fuzz build` and the other targets before pushing.
