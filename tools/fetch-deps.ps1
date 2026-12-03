param([string]$mirror = 'https://github.com/epitaphwastakenn/Lance/releases/download/deps-1', [switch]$noMirror, [string]$stage = '')

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path -Parent $PSScriptRoot
$tp = Join-Path $root 'third_party'
$dl = Join-Path $tp '_downloads'
New-Item -ItemType Directory -Force $tp, $dl | Out-Null
try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch { }

$deps = @(
    @{ file = 'ffmpeg.zip'; dest = 'ffmpeg'; url = 'https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-02-15-56/ffmpeg-n8.1.4-win64-lgpl-shared-8.1.zip'; sha256 = '41db09c49929ba60c95196710cb223cf989c91d9af17bc42222d884847bb2b6d' },
    @{ file = 'vosk.zip'; dest = 'vosk'; url = 'https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-win64-0.3.45.zip'; sha256 = 'f1dcc9cca460630f81ea8f71794f69c80bed6556d2a4e6237b5785e1d2dff34b' },
    @{ file = 'vosk-model-small-pt.zip'; dest = 'vosk-model'; url = 'https://alphacephei.com/vosk/models/vosk-model-small-pt-0.3.zip'; sha256 = '6e1ce909032e1afa7a88e68a3d628ecafff302bdf195befab308826c395e93b7' },
    @{ file = 'vosk-model-small-en-us.zip'; dest = 'vosk-model-en'; url = 'https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip'; sha256 = '30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498' }
)

function sha([string]$path) { (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() }

function mirrorName($dep) { $dep.url.Split('/')[-1] }

function getDep($dep) {
    $out = Join-Path $dl $dep.file
    if (Test-Path -LiteralPath $out) {
        if ((sha $out) -eq $dep.sha256) { return $out }
        Write-Host "   $($dep.file): cached file has the wrong SHA-256, downloading again"
        Remove-Item -LiteralPath $out -Force
    }
    $sources = @()
    if (-not $noMirror -and $mirror) { $sources += ($mirror.TrimEnd('/') + '/' + (mirrorName $dep)) }
    $sources += $dep.url
    $part = "$out.part"
    foreach ($url in $sources) {
        if (Test-Path -LiteralPath $part) { Remove-Item -LiteralPath $part -Force }
        try { Invoke-WebRequest -Uri $url -OutFile $part -UseBasicParsing }
        catch { Write-Host "   $($dep.file): $url failed ($($_.Exception.Message))"; continue }
        $actual = sha $part
        if ($actual -eq $dep.sha256) {
            Move-Item -LiteralPath $part $out -Force
            Write-Host "   $($dep.file): downloaded from $url"
            return $out
        }
        Write-Host "   $($dep.file): $url has SHA-256 $actual, expected $($dep.sha256); ignored"
        Remove-Item -LiteralPath $part -Force
    }
    throw "could not download $($dep.file) with SHA-256 $($dep.sha256) from: $($sources -join ', ')"
}

function expand([string]$zip, [string]$name) {
    $dest = Join-Path $tp $name
    if (Test-Path -LiteralPath $dest) { return }
    $tmp = Join-Path $dl ('x_' + $name)
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
    Expand-Archive -LiteralPath $zip -DestinationPath $tmp
    $inner = @(Get-ChildItem -LiteralPath $tmp)
    if ($inner.Count -eq 1 -and $inner[0].PSIsContainer) { Move-Item -LiteralPath $inner[0].FullName $dest } else { Move-Item -LiteralPath $tmp $dest }
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
    Write-Host "   third_party\$name extracted"
}

Write-Host '== dependencies (SHA-256 checked)'
foreach ($dep in $deps) { $dep.path = getDep $dep }
foreach ($dep in $deps) { expand $dep.path $dep.dest }

if ($stage) {
    New-Item -ItemType Directory -Force $stage | Out-Null
    foreach ($dep in $deps) { Copy-Item -LiteralPath $dep.path (Join-Path $stage (mirrorName $dep)) -Force }
    Write-Host "== mirror files staged in $stage"
}

foreach ($dep in $deps) { Write-Host ('   {0,-28} {1}  {2,8:N1} MB' -f $dep.file, $dep.sha256, ((Get-Item -LiteralPath $dep.path).Length / 1MB)) }
Get-ChildItem -LiteralPath $tp -Directory | ForEach-Object { Write-Host "   third_party\$($_.Name)" }
exit 0
