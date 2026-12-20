# Scans the built exe on VirusTotal and fails when any engine calls it malicious, except for the
# verdicts listed in $ignored below. Needs the
# VT_API_KEY environment variable. Prints the verdict counts and, under GitHub Actions, writes
# `sha256` and `url` to $GITHUB_OUTPUT. A clean scan means "no engine flagged it", not "safe".
# The file becomes public on VirusTotal.
param(
    [string]$Exe = "target/release/ndiv_mod_manager.exe",
    # Where to save the verdict of every engine, to attach to the release.
    [string]$Report = "target/release/virustotal-report.json",
    [int]$TimeoutMinutes = 15
)
$ErrorActionPreference = "Stop"

if (-not $env:VT_API_KEY) { throw "VT_API_KEY is not set" }
# "engine: result" pairs known to be false positives. Each matches that exact label only.
$ignored = @(
    # A low-confidence machine-learning score, set off by the update check's HTTPS code.
    "Trapmine: suspicious.low.ml.score"
)
$api = "https://www.virustotal.com/api/v3"
$headers = @{ "x-apikey" = $env:VT_API_KEY }

# The free API allows 4 requests a minute; wait and try again when it says so.
function Invoke-Vt {
    param([string]$Method, [string]$Uri, $Form)
    for ($attempt = 1; ; $attempt++) {
        try {
            if ($Form) {
                return Invoke-RestMethod -Method $Method -Uri $Uri -Headers $headers -Form $Form
            }
            return Invoke-RestMethod -Method $Method -Uri $Uri -Headers $headers
        } catch {
            $status = [int]$_.Exception.Response.StatusCode
            if ($status -ne 429 -or $attempt -ge 5) { throw }
            Write-Host "Rate limited, waiting 60 s"
            Start-Sleep -Seconds 60
        }
    }
}

$file = Get-Item $Exe
$sha256 = (Get-FileHash $file -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host "Uploading $($file.Name) ($sha256)"

# Uploads over 32 MB go to a one-time URL.
$target = "$api/files"
if ($file.Length -gt 32MB) { $target = (Invoke-Vt GET "$api/files/upload_url").data }
$analysisId = (Invoke-Vt POST $target @{ file = $file }).data.id

$deadline = (Get-Date).AddMinutes($TimeoutMinutes)
do {
    Start-Sleep -Seconds 20
    $analysis = (Invoke-Vt GET "$api/analyses/$analysisId").data.attributes
    Write-Host "Analysis: $($analysis.status)"
} while ($analysis.status -ne "completed" -and (Get-Date) -lt $deadline)
if ($analysis.status -ne "completed") { throw "VirusTotal did not finish within $TimeoutMinutes minutes" }

$stats = $analysis.stats
$url = "https://www.virustotal.com/gui/file/$sha256"
Write-Host ("malicious={0} suspicious={1} harmless={2} undetected={3}" -f
    $stats.malicious, $stats.suspicious, $stats.harmless, $stats.undetected)
Write-Host $url

[ordered]@{
    sha256  = $sha256
    url     = $url
    scanned = [DateTimeOffset]::FromUnixTimeSeconds($analysis.date).ToString("u")
    stats   = $stats
    engines = @($analysis.results.PSObject.Properties.Value | Sort-Object engine_name |
        Select-Object engine_name, engine_version, category, result)
} | ConvertTo-Json -Depth 5 | Set-Content -Path $Report -Encoding UTF8
Write-Host "Saved $Report"

if ($env:GITHUB_OUTPUT) {
    "sha256=$sha256" >> $env:GITHUB_OUTPUT
    "url=$url" >> $env:GITHUB_OUTPUT
}

$flagged = @($analysis.results.PSObject.Properties.Value |
    Where-Object { $_.category -eq "malicious" } |
    ForEach-Object { "$($_.engine_name): $($_.result)" })
foreach ($verdict in $flagged | Where-Object { $ignored -contains $_ }) {
    Write-Host "::warning::Ignored a known false positive: $verdict"
}
$blocking = @($flagged | Where-Object { $ignored -notcontains $_ })
if ($blocking) {
    throw "Flagged as malicious by $($blocking.Count) engine(s):`n$($blocking -join "`n")"
}
