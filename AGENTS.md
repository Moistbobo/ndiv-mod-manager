# NDIV Mod Manager

- **Packaging or fixing a mod that runs scripts through `override.cfg`:** read
  [docs/packaging-code-mods.md](docs/packaging-code-mods.md) and follow it.
- **Packaging any other mod:** see [docs/mod-format.md](docs/mod-format.md).
- **Updating the illustrated user guide:** read
  [.claude/skills/user-guide/SKILL.md](.claude/skills/user-guide/SKILL.md) and follow it.
- **Changing the manager itself:** see [docs/developing.md](docs/developing.md). Run `.\check.ps1` before
  you report that a change works.
- **Writing or running end-to-end tests:** they run on NTFS and on a drive without links. Follow
  "Drives without links" in [docs/developing.md](docs/developing.md).

## Cloud sessions (Linux)

This section applies only when you run on Linux. The program is made for Windows, so
`check.ps1` cannot run there and `cargo test` does not compile. Run these instead:

```bash
cargo fmt --check
cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings
cargo test --lib
```

- The clippy command needs `gcc-mingw-w64-x86-64` and the `x86_64-pc-windows-gnu` target.
- Some library tests need Windows and fail on Linux. Run them on `master` too, and report
  any test that fails only on your branch.
- Say in your report and in the pull request that the Windows tests did not run. After you
  open the pull request, watch its checks and fix what fails.
- `gh issue` and `gh pr` are refused. Use `gh api`.
- Do not merge a pull request or turn on auto-merge.
