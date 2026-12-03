param([Parameter(Mandatory = $true)][string]$tag, [Parameter(Mandatory = $true)][string]$out, [string]$root = '')

$ErrorActionPreference = 'Stop'
if (-not $root) { $root = Split-Path -Parent $PSScriptRoot }
$root = [IO.Path]::GetFullPath($root)
$utf8 = New-Object Text.UTF8Encoding $false

function fail([string]$text) { Write-Host "ERROR: $text" -ForegroundColor Red; exit 1 }

function readFile([string]$path) { if (-not (Test-Path -LiteralPath $path)) { fail "not found: $path" }; [IO.File]::ReadAllText($path).Replace("`r`n", "`n") }

if ($tag -notmatch '^v(\d+\.\d+\.\d+)$') { fail "tag must look like v1.2.3: $tag" }
$version = $Matches[1]

$toml = readFile (Join-Path $root 'Cargo.toml')
$tomlMatch = [regex]::Match($toml, '(?ms)^\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"')
if (-not $tomlMatch.Success) { fail 'no version in [workspace.package] of Cargo.toml' }
if ($tomlMatch.Groups[1].Value -ne $version) { fail "Cargo.toml has version $($tomlMatch.Groups[1].Value), tag is $tag (run tools/set-version.ps1 -version $version and commit before tagging)" }

$membersMatch = [regex]::Match($toml, '(?ms)^\[workspace\][^\[]*?^members\s*=\s*\[([^\]]*)\]')
if (-not $membersMatch.Success) { fail 'no members list in [workspace] of Cargo.toml' }
$memberDirs = @([regex]::Matches($membersMatch.Groups[1].Value, '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
if (-not $memberDirs) { fail 'empty members list in Cargo.toml' }
$lock = readFile (Join-Path $root 'Cargo.lock')
$checked = @()
foreach ($dir in $memberDirs) {
    $manifest = readFile (Join-Path (Join-Path $root $dir) 'Cargo.toml')
    $nameMatch = [regex]::Match($manifest, '(?ms)^\[package\][^\[]*?^name\s*=\s*"([^"]+)"')
    if (-not $nameMatch.Success) { fail "no package name in $dir/Cargo.toml" }
    $name = $nameMatch.Groups[1].Value
    $own = [regex]::Match($manifest, '(?ms)^\[package\][^\[]*?^version\s*=\s*"([^"]+)"')
    if ($own.Success -and $own.Groups[1].Value -ne $version) { fail "$dir/Cargo.toml sets version $($own.Groups[1].Value) instead of the workspace version" }
    $entries = [regex]::Matches($lock, '(?m)^name = "' + [regex]::Escape($name) + '"\nversion = "([^"]+)"')
    if ($entries.Count -ne 1) { fail "expected one Cargo.lock entry for $name, found $($entries.Count)" }
    if ($entries[0].Groups[1].Value -ne $version) { fail "Cargo.lock has $name $($entries[0].Groups[1].Value), tag is $tag (run tools/set-version.ps1)" }
    $checked += $name
}

$csproj = readFile (Join-Path $root 'ui\Lance\Lance.csproj')
$hard = [regex]::Match($csproj, '<Version(\s[^>]*)?>\s*\d[^<]*</Version>')
if ($hard.Success) { fail "ui/Lance/Lance.csproj hard-codes $($hard.Value); it must read the version from Cargo.toml" }

$log = readFile (Join-Path $root 'CHANGELOG.md')
$section = [regex]::Match($log, '(?ms)^## \[' + [regex]::Escape($version) + '\][^\n]*\n(.*?)(?=^## |\z)')
if (-not $section.Success) { fail "CHANGELOG.md has no section for $version" }
$body = $section.Groups[1].Value.Trim()
if (-not $body) { fail "the CHANGELOG.md section for $version is empty" }
if ($body -notmatch '(?m)^\s*[-*]\s+\S') { fail "the CHANGELOG.md section for $version has no bullet points" }

$footer = @(
    '---',
    '',
    "Download Lance-Setup.exe to install or update, or Lance-$version-portable.zip for a portable folder. Lance 1.0.0 and later update themselves; older copies need one manual install.",
    '',
    'SHA-256 checksums: SHA256SUMS.txt'
) -join "`n"
$text = $body + "`n`n" + $footer + "`n"
$outPath = [IO.Path]::GetFullPath($out)
$outDir = Split-Path -Parent $outPath
if ($outDir -and -not (Test-Path -LiteralPath $outDir)) { New-Item -ItemType Directory -Force $outDir | Out-Null }
[IO.File]::WriteAllText($outPath, $text, $utf8)

Write-Host "release notes for $tag written to $outPath"
Write-Host "   versions checked: Cargo.toml, Cargo.lock ($($checked -join ', ')), Lance.csproj"
exit 0
