# Fails when the CycloneDX SBOM does not list every crate and version in Cargo.lock.
param(
    [string]$Sbom = "ndiv_mod_manager.cdx.json",
    [string]$Lock = "Cargo.lock"
)
$ErrorActionPreference = "Stop"

$lockText = Get-Content $Lock -Raw
$expected = [regex]::Matches($lockText, '(?ms)^\[\[package\]\]\r?\nname = "([^"]+)"\r?\nversion = "([^"]+)"') |
    ForEach-Object { "$($_.Groups[1].Value) $($_.Groups[2].Value)" }
if ($expected.Count -eq 0) { throw "No packages found in $Lock" }

$bom = Get-Content $Sbom -Raw | ConvertFrom-Json
$listed = @($bom.components) + @($bom.metadata.component)
$actual = $listed | ForEach-Object { "$($_.name) $($_.version)" }

$missing = @($expected | Where-Object { $_ -notin $actual })
if ($missing.Count -gt 0) {
    throw "SBOM $Sbom is missing Cargo.lock crates: $($missing -join ', ')"
}
Write-Host "SBOM lists all $($expected.Count) Cargo.lock crates."
