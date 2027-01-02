# Times this checkout against an older version, on this machine, and fails when it got slower.
#   .\tools\perf-compare.ps1                  # against the last release
#   .\tools\perf-compare.ps1 -Baseline HEAD   # against itself, to see how much the numbers move
param(
    # A tag, branch or commit. Empty: the newest release tag.
    [string]$Baseline = '',
    [ValidateRange(3, 50)][int]$Runs = 7,
    # A measurement is slower when its median grew by this factor and by this many milliseconds,
    # and its fastest new run is slower than its slowest old one.
    [double]$Factor = 1.1,
    [double]$MinMs = 30
)

$ErrorActionPreference = 'Stop'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

if (-not $Baseline) {
    $Baseline = git tag --list 'v*' --sort=-v:refname | Select-Object -First 1
    if (-not $Baseline) { throw 'No release tag. Fetch the tags, or pass -Baseline.' }
}
$work = Join-Path $root 'target\perf'
$old = Join-Path $work 'baseline'
if (Test-Path $old) {
    git worktree remove --force $old
    if ($LASTEXITCODE -ne 0) { throw "could not remove $old" }
}
git worktree add --quiet --detach $old $Baseline
if ($LASTEXITCODE -ne 0) { throw "could not check out $Baseline" }

# The older version does the same work as this one.
Copy-Item src\e2e\perf.rs "$old\src\e2e\perf.rs"
$mods = "$old\src\e2e\mod.rs"
$text = [IO.File]::ReadAllText($mods)
if ($text -notmatch '(?m)^mod perf;') { [IO.File]::WriteAllText($mods, "$text`nmod perf;`n") }

# Builds the window's tests in release and returns the path of the exe.
function Build([string]$dir, [string]$target) {
    Push-Location $dir
    try {
        $lines = cargo test --release --locked --bin ndiv_mod_manager --no-run `
            --target-dir $target --message-format json-render-diagnostics
        if ($LASTEXITCODE -ne 0) { throw "the build in $dir failed" }
    } finally { Pop-Location }
    $exe = $lines | ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.profile.test -and $_.executable } |
        Select-Object -Last 1 -ExpandProperty executable
    if (-not $exe) { throw "no test exe was built in $dir" }
    $exe
}

Write-Host "== building $Baseline and this checkout"
$exes = @{
    old = Build $old (Join-Path $work 'target-baseline')
    new = Build $root (Join-Path $root 'target')
}

$times = @{ old = [ordered]@{}; new = [ordered]@{} }
for ($run = 1; $run -le $Runs; $run++) {
    # Alternate which goes first, so that neither always has the warmer disk.
    $order = if ($run % 2) { 'old', 'new' } else { 'new', 'old' }
    foreach ($side in $order) {
        Write-Host "== run $run of $Runs, $side"
        $output = & $exes[$side] --exact e2e::perf::compare --ignored --nocapture
        if ($LASTEXITCODE -ne 0) { $output; throw "the $side build failed the journey" }
        $found = $output | Select-String '^PERF\|(.+)\|([\d.]+)$'
        if (-not $found) { $output; throw "the $side build printed no times" }
        foreach ($line in $found) {
            $name, $ms = $line.Matches[0].Groups[1, 2].Value
            if (-not $times[$side].Contains($name)) { $times[$side][$name] = @() }
            $times[$side][$name] += [double]::Parse($ms, [Globalization.CultureInfo]::InvariantCulture)
        }
    }
}

function Median([double[]]$values) {
    $sorted = @($values | Sort-Object)
    $half = [math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { $sorted[$half] } else { ($sorted[$half - 1] + $sorted[$half]) / 2 }
}

$slower = @()
$report = @(
    "Against $Baseline, median of $Runs runs, in milliseconds."
    ''
    '| What | Before | Now | Change | Before, range | Now, range | |'
    '|---|--:|--:|--:|--:|--:|---|'
)
foreach ($name in $times.new.Keys) {
    $before = $times.old[$name]
    $now = $times.new[$name]
    if ($before.Count -ne $Runs -or $now.Count -ne $Runs) { throw "runs are missing for '$name'" }
    $a = Median $before
    $b = Median $now
    $low = ($now | Measure-Object -Minimum).Minimum
    $high = ($before | Measure-Object -Maximum).Maximum
    $mark = ''
    if ($b -ge $a * $Factor -and $b - $a -ge $MinMs -and $low -gt $high) {
        $mark = 'SLOWER'
        $slower += $name
    }
    $range = { param($v) '{0:0}-{1:0}' -f ($v | Measure-Object -Minimum).Minimum, ($v | Measure-Object -Maximum).Maximum }
    $report += '| {0} | {1:0} | {2:0} | {3:+0;-0;0}% | {4} | {5} | {6} |' -f `
        $name, $a, $b, (($b / $a - 1) * 100), (& $range $before), (& $range $now), $mark
}
$report
if ($env:GITHUB_STEP_SUMMARY) { $report | Out-File $env:GITHUB_STEP_SUMMARY -Append -Encoding utf8 }

git worktree remove --force $old
if ($slower) {
    Write-Host "Slower than ${Baseline}: $($slower -join ', ')"
    exit 1
}
Write-Host "Nothing is slower than $Baseline."
exit 0
