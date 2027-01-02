# Makes an exFAT virtual disk, so that the end-to-end tests can also run on a drive without links.
# Needs an elevated shell. Remove the disk again with -Remove.
param(
    [string]$File = (Join-Path $env:TEMP "ndiv-exfat.vhd"),
    [string]$Letter = "X",
    # The disk file grows only as it is filled.
    [int]$SizeGB = 10,
    [switch]$Remove
)

$ErrorActionPreference = "Stop"

function Invoke-DiskPart {
    param([string[]]$Lines)
    $script = New-TemporaryFile
    Set-Content -Path $script -Value $Lines -Encoding ascii
    diskpart /s $script
    $code = $LASTEXITCODE
    Remove-Item $script
    if ($code -ne 0) { throw "diskpart failed (exit $code)" }
}

if ($Remove) {
    Invoke-DiskPart "select vdisk file=`"$File`"", "detach vdisk"
    Remove-Item $File
    return
}

if (Test-Path "${Letter}:\") { throw "${Letter}: is in use. Pass another -Letter." }
Invoke-DiskPart @(
    "create vdisk file=`"$File`" maximum=$($SizeGB * 1024) type=expandable",
    "attach vdisk",
    "create partition primary",
    "format fs=exfat label=NDIVTEST quick",
    "assign letter=$Letter"
)
New-Item -ItemType Directory -Force "${Letter}:\tmp" | Out-Null
Write-Host "Set `$env:NDIV_E2E_NON_NTFS = '${Letter}:\tmp'"
