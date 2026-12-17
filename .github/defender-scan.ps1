# Scans the built exe with Microsoft Defender on the runner and fails on any detection.
param([string]$Exe = "target/release/ndiv_mod_manager.exe")
$ErrorActionPreference = "Stop"

$path = (Resolve-Path $Exe).Path

# Say what Defender is doing, so a scan that can't run is not mistaken for a clean one.
$status = Get-MpComputerStatus
Write-Host ("Defender: service={0} antivirus={1} signatures={2}" -f
    $status.AMServiceEnabled, $status.AntivirusEnabled, $status.AntivirusSignatureVersion)
if (-not $status.AMServiceEnabled) { throw "The Defender service is not running, so nothing was scanned" }

# The runner image's signatures are usually recent enough, so a failed update only warns.
try { Update-MpSignature } catch { Write-Warning "Signature update failed: $($_.Exception.Message)" }

Start-MpScan -ScanType CustomScan -ScanPath $path

# Defender quarantines what it detects, so a missing exe counts as a detection too.
$found = @(Get-MpThreatDetection | Where-Object { $_.Resources -like "*$([IO.Path]::GetFileName($path))*" })
if ($found.Count -gt 0 -or -not (Test-Path $path)) {
    $found | Format-List | Out-String | Write-Host
    throw "Microsoft Defender flagged $path"
}
Write-Host "Microsoft Defender: no threats found in $path"
