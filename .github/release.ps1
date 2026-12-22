# Publishes the built exe as release v<version from Cargo.toml>, with the commits since the last
# release as its notes. A version that is already released is left alone, so raise it in
# Cargo.toml to release. Needs the whole history and tags. -DryRun prints and publishes nothing.
param(
    [string]$Exe = "target/release/ndiv_mod_manager.exe",
    # The VirusTotal report of the exe, when it was scanned.
    [string]$ScanUrl = "",
    # The saved VirusTotal verdicts, attached to the release when the file exists.
    [string]$Report = "target/release/virustotal-report.json",
    # The CycloneDX SBOM of the build, attached to the release.
    [string]$Sbom = "ndiv_mod_manager.cdx.json",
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

if (-not (Test-Path $Sbom)) { throw "SBOM not found: $Sbom" }

$assets = @($Exe) + @($Sbom) + @($Report | Where-Object { $ScanUrl -and (Test-Path $_) })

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

$title = if ($previous) { "## Changes since $previous" } else { "## Changes" }
$verify = @("", "## Verify this download", "")
if (Test-Path $Exe) { $verify += "- SHA-256: ``$((Get-FileHash $Exe -Algorithm SHA256).Hash.ToLowerInvariant())``" }
if ($ScanUrl) {
    $verify += "- [VirusTotal report]($ScanUrl), also saved here as ``virustotal-report.json``"
}
$verify += "- CycloneDX SBOM: ``ndiv_mod_manager.cdx.json``"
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
