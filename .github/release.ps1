# Publishes the built exe as release v<version from Cargo.toml>, with the commits since the last
# release as its notes. A version that is already released is left alone, so raise it in
# Cargo.toml to release. Needs the whole history and tags. -DryRun prints and publishes nothing.
# The release PR may be merged, squashed or rebased: a squash leaves one commit on `release`, so
# the notes then come from the PR's own commits.
param(
    [string]$Exe = "target/release/ndiv_mod_manager.exe",
    # The VirusTotal report of the exe, when it was scanned.
    [string]$ScanUrl = "",
    # The saved VirusTotal verdicts, attached to the release when the file exists.
    [string]$Report = "target/release/virustotal-report.json",
    [switch]$DryRun
)
$ErrorActionPreference = "Stop"
# git writes commit subjects in UTF-8
[Console]::OutputEncoding = [Text.Encoding]::UTF8

function Invoke-Checked {
    param([scriptblock]$Cmd)
    $out = & $Cmd
    if ($LASTEXITCODE -ne 0) { throw "failed (exit $LASTEXITCODE): $Cmd" }
    $out
}

$assets = @($Exe) + @($Report | Where-Object { $ScanUrl -and (Test-Path $_) })

$version = (Invoke-Checked { cargo metadata --no-deps --format-version 1 } | ConvertFrom-Json).packages[0].version
$tag = "v$version"
$head = Invoke-Checked { git rev-parse HEAD }

if (Invoke-Checked { git tag --list $tag }) {
    $released = Invoke-Checked { git rev-list -n 1 $tag }
    if ($released -ne $head) {
        Write-Host "$tag is already released. Raise the version in Cargo.toml to release again."
        exit 0
    }
    # A second run on the release's own commit: put the exe up again.
    Write-Host "$tag is this commit; uploading the exe again."
    if (-not $DryRun) { Invoke-Checked { gh release upload $tag $assets --clobber } }
    exit 0
}

# The last release before this commit. build-N are the releases from before versioning.
$previous = git tag --merged HEAD --list "v*" "build-*" --sort=-creatordate | Select-Object -First 1
$range = if ($previous) { "$previous..HEAD" } else { "HEAD" }
$commits = @(Invoke-Checked { git -c i18n.logOutputEncoding=utf-8 log $range --no-merges --reverse "--pretty=format:- %s (%h)" })

# A squash merge leaves a single one-parent commit named "... (#N)". The commits it stands for are
# the PR's, so list those, as the merge-commit route would have.
$parents = (Invoke-Checked { git rev-list --parents -n 1 HEAD }) -split "\s+"
$subject = Invoke-Checked { git log -1 --pretty=format:%s HEAD }
if ($parents.Count -eq 2 -and $subject -match '\(#(\d+)\)$') {
    $pr = $Matches[1]
    $json = gh pr view $pr --json commits
    if ($LASTEXITCODE -eq 0 -and $json) {
        $commits = @(($json | ConvertFrom-Json).commits | ForEach-Object { "- $($_.messageHeadline) ($($_.oid.Substring(0, 7)))" })
    } else {
        Write-Warning "Couldn't read PR #$pr; the notes list only the squashed commit."
    }
}

$title = if ($previous) { "## Changes since $previous" } else { "## Changes" }
$verify = @("", "## Verify this download", "")
if (Test-Path $Exe) { $verify += "- SHA-256: ``$((Get-FileHash $Exe -Algorithm SHA256).Hash.ToLowerInvariant())``" }
if ($ScanUrl) {
    $verify += "- [VirusTotal report]($ScanUrl), also saved here as ``virustotal-report.json``"
}
$verify += "- Built by GitHub Actions: ``gh attestation verify ndiv_mod_manager.exe --repo Moistbobo/ndiv-mod-manager``"
$notes = @($title, "") + $commits + $verify
$file = Join-Path ([IO.Path]::GetTempPath()) "release-notes-$version.md"
[IO.File]::WriteAllLines($file, [string[]]$notes)

if ($DryRun) {
    Write-Host "Would release $tag at $head with:"
    Get-Content $file -Encoding UTF8
    exit 0
}
Invoke-Checked { gh release create $tag $assets --target $head --title $version --notes-file $file }
