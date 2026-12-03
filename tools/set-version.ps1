param([Parameter(Mandatory = $true)][string]$version, [string]$date = '', [switch]$force, [string]$root = '')

$ErrorActionPreference = 'Stop'
if (-not $root) { $root = Split-Path -Parent $PSScriptRoot }
$root = [IO.Path]::GetFullPath($root)
$utf8 = New-Object Text.UTF8Encoding $false
$cargoToml = Join-Path $root 'Cargo.toml'
$cargoLock = Join-Path $root 'Cargo.lock'
$changelog = Join-Path $root 'CHANGELOG.md'

function fail([string]$text) { Write-Host "ERROR: $text" -ForegroundColor Red; exit 1 }

function readFile([string]$path) { if (-not (Test-Path -LiteralPath $path)) { fail "not found: $path" }; [IO.File]::ReadAllText($path) }

function eolOf([string]$text) { if ($text.Contains("`r`n")) { "`r`n" } else { "`n" } }

function cargoJson([string[]]$cargoArgs) {
    $saved = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { $out = & cargo @cargoArgs 2>$null; $code = $LASTEXITCODE } finally { $ErrorActionPreference = $saved }
    if ($code -ne 0) { return $null }
    ($out -join "`n") | ConvertFrom-Json
}

if ($version -notmatch '^\d+\.\d+\.\d+$') { fail "version must look like 1.2.3: $version" }
if (-not $date) { $date = (Get-Date).ToString('yyyy-MM-dd') }
if ($date -notmatch '^\d{4}-\d{2}-\d{2}$') { fail "date must look like 2026-12-31: $date" }

$tomlText = readFile $cargoToml
$lockText = readFile $cargoLock
$logText = readFile $changelog

$tomlMatch = [regex]::Match($tomlText, '(?ms)^\[workspace\.package\][^\[]*?^(version\s*=\s*")([^"]+)(")')
if (-not $tomlMatch.Success) { fail "no version in [workspace.package] of $cargoToml" }
$current = $tomlMatch.Groups[2].Value
if ($current -notmatch '^\d+\.\d+\.\d+$') { fail "current version is not X.Y.Z: $current" }
if (-not $force -and [version]$version -le [version]$current) { fail "new version $version is not greater than $current (use -force)" }
$firstMatch = [regex]::Match($tomlText, '(?m)^version\s*=\s*"[^"]+"')
if ($firstMatch.Index -ne $tomlMatch.Groups[1].Index) { fail "the first version line of $cargoToml is not the [workspace.package] one" }
$group = $tomlMatch.Groups[2]
$newToml = $tomlText.Substring(0, $group.Index) + $version + $tomlText.Substring($group.Index + $group.Length)

$meta = cargoJson @('metadata', '--format-version', '1', '--no-deps', '--offline', '--manifest-path', $cargoToml)
if (-not $meta) { fail 'cargo metadata --no-deps failed' }
$members = @($meta.packages | ForEach-Object { $_.name } | Sort-Object -Unique)
if (-not $members) { fail 'cargo metadata listed no workspace members' }
$newLock = $lockText
foreach ($m in $members) {
    $pattern = '(?m)^(name = "' + [regex]::Escape($m) + '"\r?\nversion = ")([^"]+)(")'
    $found = [regex]::Matches($newLock, $pattern)
    if ($found.Count -ne 1) { fail "expected one entry for $m in Cargo.lock, found $($found.Count)" }
    if ($found[0].Groups[2].Value -ne $current -and -not $force) { fail "Cargo.lock has $m $($found[0].Groups[2].Value), expected $current (use -force)" }
    $newLock = [regex]::Replace($newLock, $pattern, ('${1}' + $version + '${3}'))
}

$eol = eolOf $logText
if ([regex]::IsMatch($logText, '(?m)^## \[' + [regex]::Escape($version) + '\]')) { fail "CHANGELOG.md already has a section for $version" }
$unreleased = [regex]::Match($logText, '(?m)^## \[Unreleased\][ \t]*\r?$')
if (-not $unreleased.Success) { fail 'CHANGELOG.md has no "## [Unreleased]" heading' }
$afterHeading = $unreleased.Index + $unreleased.Length
$next = [regex]::Match($logText.Substring($afterHeading), '(?m)^## ')
$body = if ($next.Success) { $logText.Substring($afterHeading, $next.Index) } else { $logText.Substring($afterHeading) }
if (-not $body.Trim()) { fail 'the [Unreleased] section of CHANGELOG.md is empty; describe the changes first' }
$lineEnd = $logText.IndexOf("`n", $unreleased.Index)
$insertAt = if ($lineEnd -lt 0) { $logText.Length } else { $lineEnd + 1 }
$prefix = $logText.Substring(0, $insertAt)
if ($lineEnd -lt 0) { $prefix += $eol }
$newLog = $prefix + $eol + "## [$version] - $date" + $eol + $logText.Substring($insertAt)

$originals = @{ $cargoToml = $tomlText; $cargoLock = $lockText; $changelog = $logText }
[IO.File]::WriteAllText($cargoToml, $newToml, $utf8)
[IO.File]::WriteAllText($cargoLock, $newLock, $utf8)
[IO.File]::WriteAllText($changelog, $newLog, $utf8)

$check = cargoJson @('metadata', '--format-version', '1', '--locked', '--offline', '--filter-platform', 'x86_64-pc-windows-msvc', '--manifest-path', $cargoToml)
$bad = if (-not $check) { 'cargo metadata --locked failed' } else { @($check.packages | Where-Object { $_.name -in $members -and -not $_.source -and $_.version -ne $version } | ForEach-Object { "$($_.name) $($_.version)" }) -join ', ' }
if ($bad) {
    foreach ($k in $originals.Keys) { [IO.File]::WriteAllText($k, $originals[$k], $utf8) }
    fail "lock check failed after the change ($bad); files restored"
}

Write-Host "version $current -> $version ($date)"
Write-Host "   Cargo.toml [workspace.package]"
Write-Host "   Cargo.lock: $($members -join ', ')"
Write-Host "   CHANGELOG.md: [Unreleased] -> [$version] - $date"
Write-Host "next: review CHANGELOG.md, commit, then tag v$version"
exit 0
