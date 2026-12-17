# Scans the built exe with Microsoft Defender on the runner and fails on any detection.
param([string]$Exe = "target/release/ndiv_mod_manager.exe")
$ErrorActionPreference = "Stop"

$path = (Resolve-Path $Exe).Path
Update-MpSignature
Start-MpScan -ScanType CustomScan -ScanPath $path

# Defender quarantines what it detects, so a missing exe counts as a detection too.
$found = @(Get-MpThreatDetection | Where-Object { $_.Resources -like "*$([IO.Path]::GetFileName($path))*" })
if ($found.Count -gt 0 -or -not (Test-Path $path)) {
    $found | Format-List | Out-String | Write-Host
    throw "Microsoft Defender flagged $path"
}
Write-Host "Microsoft Defender: no threats found in $path"
