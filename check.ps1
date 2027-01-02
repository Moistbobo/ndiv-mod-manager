# cargo writes progress to stderr; failures are detected through exit codes instead.
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
Set-Location $PSScriptRoot

function Invoke-Step {
    param([string]$Label, [scriptblock]$Cmd)
    Write-Host "== $Label"
    & $Cmd
    if ($LASTEXITCODE -ne 0) { throw "$Label failed (exit $LASTEXITCODE)" }
}

Invoke-Step "cargo fmt --check" { cargo fmt --check }
Invoke-Step "cargo clippy" { cargo clippy --all-targets -- -D warnings }
Invoke-Step "cargo test" { cargo test }
if (-not $env:NDIV_E2E_NON_NTFS) {
    Write-Warning "The end-to-end tests ran on NTFS only. See docs/developing.md."
}
Write-Host "check.ps1: all passed"

