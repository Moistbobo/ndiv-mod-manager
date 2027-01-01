# Publishes the built exe as release v<version from Cargo.toml>, with the notes typed into the
# release PR and the commits since the last release as its notes. A version that is already released
# is left alone, so raise it in Cargo.toml to release. Needs the whole history and tags. Writes the
# Discord messages for notify-discord.ps1 and, under GitHub Actions, `created=true` to
# $GITHUB_OUTPUT when it created a release. -DryRun prints and publishes nothing.
param(
    [string]$Exe = "target/release/ndiv_mod_manager.exe",
    # The VirusTotal report of the exe, when it was scanned.
    [string]$ScanUrl = "",
    # The saved VirusTotal verdicts, attached to the release when the file exists.
    [string]$Report = "target/release/virustotal-report.json",
    # The CycloneDX SBOM of the build, attached to the release.
    [string]$Sbom = "ndiv_mod_manager.cdx.json",
    # Where to save the Discord messages, as a JSON array.
    [string]$Discord = "target/release/discord.json",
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

# The notes typed into the merged release PR of $Commit, or "" when it has no release PR.
function Get-TypedNotes {
    param([string]$Repo, [string]$Commit)
    try {
        $pulls = (Invoke-Checked { gh api "repos/$Repo/commits/$Commit/pulls" }) -join "`n" | ConvertFrom-Json
    } catch {
        if (-not $DryRun) { throw }
        Write-Warning "Could not look up the release PR, so there are no typed notes: $_"
        return ""
    }
    $pr = $pulls | Where-Object {
        $_.merged_at -and $_.base.ref -eq "release" -and $_.head.ref -eq "master" -and $_.merge_commit_sha -eq $Commit
    } | Select-Object -First 1
    if (-not $pr) { return "" }

    $body = $pr.body -replace "`r`n", "`n"
    if ($body -notmatch '(?ms)^## Release notes[ \t]*$(.*?)(^## Commits[ \t]*$|\z)') {
        throw "The description of $($pr.html_url) has no '## Release notes' line, so nothing was published. " +
            "Add the line above the notes (nothing under it means no notes), then re-run this job."
    }
    # The line release-pr.yml puts under the heading.
    $help = "_Type the notes for this release under this line, or leave it empty for none._"
    ($Matches[1].Replace($help, "") -replace '(?s)<!--.*?-->', "").Trim()
}

# Cuts $Text into messages of at most 2000 characters, Discord's limit: at a line end if possible,
# then at a space.
function Split-Message {
    param([string]$Text)
    $limit = 2000
    while ($Text.Length -gt $limit) {
        $cut = $Text.LastIndexOf([char]"`n", $limit)
        if ($cut -le 0) { $cut = $Text.LastIndexOf([char]" ", $limit) }
        if ($cut -le 0) { $cut = if ([char]::IsHighSurrogate($Text[$limit - 1])) { $limit - 1 } else { $limit } }
        $Text.Substring(0, $cut).TrimEnd()
        $Text = $Text.Substring($cut).TrimStart()
    }
    $Text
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

$repo = if ($env:GITHUB_REPOSITORY) { $env:GITHUB_REPOSITORY } else { "Moistbobo/ndiv-mod-manager" }
$typed = @(Get-TypedNotes $repo $head | Where-Object { $_ })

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
# The guide at this address is always the newest one, and its menu leads to those of older releases.
$guide = "How to use it: the [illustrated user guide](https://moistbobo.github.io/ndiv-mod-manager/), in 14 languages."
$notes = @($typed | ForEach-Object { $_, "" }) + @($guide, "", $title, "") + $commits + $verify
$file = Join-Path ([IO.Path]::GetTempPath()) "release-notes-$version.md"
[IO.File]::WriteAllLines($file, [string[]]$notes)

$url = "https://github.com/$repo/releases/tag/$tag"
$announcement = (@("# NDIV Mod Manager $version") + $typed + "**Download:** $url") -join "`n`n"
$messages = ConvertTo-Json @(Split-Message $announcement)

if ($DryRun) {
    Write-Host "Would release $tag at $head with:"
    Get-Content $file -Encoding UTF8
    Write-Host "Would post to Discord:"
    $messages
    exit 0
}
Set-Content -Path $Discord -Value $messages -Encoding UTF8
Invoke-Checked { gh release create $tag $assets --target $head --title $version --notes-file $file }
if ($env:GITHUB_OUTPUT) { "created=true" >> $env:GITHUB_OUTPUT }
