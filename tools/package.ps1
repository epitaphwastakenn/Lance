param([string]$output = '', [string]$targetDir = '', [switch]$skipBuild, [switch]$installer, [switch]$force)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
if (-not $output) { $output = Join-Path $repo 'dist\Lance' }
if (-not $targetDir) { $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $env:TEMP 'lance-target' } }
$output = [IO.Path]::GetFullPath($output)
$targetDir = [IO.Path]::GetFullPath($targetDir)
$third = Join-Path $repo 'third_party'
$licenseSrc = Join-Path $third 'licenses'
$distFiles = Join-Path $repo 'docs\dist'
$stage = Join-Path $targetDir 'lance-package'
$packageNames = @('lance-core.exe', 'Lance.exe', 'ffmpeg', 'vosk', 'models', 'licenses', 'CHANGELOG.md', 'README.txt', 'LEIA-ME.txt', 'Uninstall.cmd', 'uninstall.ps1')
$legacyNames = @('Desinstalar.cmd', 'desinstalar.ps1')
$utf8Bom = New-Object Text.UTF8Encoding $true

function step([string]$text) { Write-Host "== $text" }

function fail([string]$text) { Write-Host "ERRO: $text" -ForegroundColor Red; exit 1 }

function need([string]$path) { if (-not (Test-Path $path)) { fail "não encontrado: $path" }; $path }

function readText([string]$path) { [IO.File]::ReadAllText((need $path)).Replace("`r`n", "`n").TrimEnd() }

function writeText([string]$path, [string]$text) { [IO.File]::WriteAllText($path, ($text.Replace("`r`n", "`n").TrimEnd("`n") + "`n").Replace("`n", "`r`n"), $utf8Bom) }

function runningFrom([string]$root) { $prefix = $root.TrimEnd('\') + '\'; @(Get-Process lance-core, Lance -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) }) }

function native([scriptblock]$block) { $ErrorActionPreference = 'Continue'; & $block }

function fullDir([string]$path) { [IO.Path]::GetFullPath($path).TrimEnd('\') }

function findEmbeddedPaths([string]$file, [string[]]$roots) {
    $bytes = [IO.File]::ReadAllBytes($file)
    $texts = @([Text.Encoding]::GetEncoding(28591).GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1))
    foreach ($root in $roots) {
        foreach ($variant in @($root, $root.Replace('\', '/')) | Select-Object -Unique) {
            foreach ($text in $texts) {
                $at = $text.IndexOf($variant, [StringComparison]::OrdinalIgnoreCase)
                if ($at -ge 0) { $text.Substring($at, [Math]::Min(160, $text.Length - $at)) -replace '[^\x20-\x7e]', ' '; break }
            }
        }
    }
}

function rustRemapFlags() {
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
    $pairs = @(@($env:USERPROFILE, '~'), @($targetDir, 'target'), @($rustupHome, 'rustup'), @($cargoHome, 'cargo'), @($repo, 'lance'))
    $flags = @($pairs | ForEach-Object { '--remap-path-prefix={0}={1}' -f (fullDir $_[0]), $_[1] })
    $flags += '-Clink-arg=/PDBALTPATH:%_PDB%'
    $flags += '-Ctarget-feature=+crt-static'
    if ($env:RUSTFLAGS) { $flags += @($env:RUSTFLAGS -split '\s+' | Where-Object { $_ }) }
    $flags -join [char]0x1f
}

function licenseBlock([string]$title, [string[]]$lines, [object[]]$files, [hashtable]$seen) {
    $sb = New-Object Text.StringBuilder
    [void]$sb.AppendLine('').AppendLine(('=' * 72)).AppendLine($title)
    foreach ($l in $lines) { [void]$sb.AppendLine($l) }
    foreach ($f in $files) {
        $text = readText $f.path
        $hash = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($text)))
        [void]$sb.AppendLine('').AppendLine("----- $($f.label) -----")
        if ($seen.ContainsKey($hash)) { [void]$sb.AppendLine("(same text as $($seen[$hash]))") }
        else { $seen[$hash] = "$title, $($f.label)"; [void]$sb.AppendLine($text) }
    }
    $sb.ToString()
}

function rustCrates() {
    $json = native { cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc --manifest-path (Join-Path $repo 'Cargo.toml') }
    if ($LASTEXITCODE -ne 0) { fail 'cargo metadata falhou' }
    $meta = ($json -join "`n") | ConvertFrom-Json
    $packages = @{}
    foreach ($p in $meta.packages) { $packages[$p.id] = $p }
    $nodes = @{}
    foreach ($n in $meta.resolve.nodes) { $nodes[$n.id] = $n }
    $root = ($meta.packages | Where-Object { $_.name -eq 'lance-core' -and -not $_.source }).id
    $seen = @{}
    $queue = New-Object 'Collections.Generic.Queue[string]'
    $queue.Enqueue($root)
    while ($queue.Count) {
        $id = $queue.Dequeue()
        if ($seen.ContainsKey($id)) { continue }
        $seen[$id] = $true
        foreach ($d in $nodes[$id].deps) { if ($d.dep_kinds | Where-Object { -not $_.kind }) { $queue.Enqueue($d.pkg) } }
    }
    $seen.Keys | ForEach-Object { $packages[$_] } | Where-Object { $_.source } | Sort-Object name, version
}

function rustNotice() {
    $seen = @{}
    $sb = New-Object Text.StringBuilder
    [void]$sb.AppendLine('Rust libraries compiled into lance-core.exe').AppendLine('Each one is listed with its declared license and the license and notice files its package publishes on crates.io.')
    $missing = @()
    foreach ($c in rustCrates) {
        $dir = Split-Path $c.manifest_path
        $files = @(Get-ChildItem $dir -Recurse -Depth 2 -File | Where-Object { $_.Name -match '^(licen[cs]e|copying|notice|patents|copyright|unlicense|authors)([-._].*)?$' -and $_.FullName.Substring($dir.Length) -notmatch '\\(tests?|benches|examples|target)\\' } | Sort-Object FullName | ForEach-Object { @{ path = $_.FullName; label = $_.FullName.Substring($dir.Length + 1) } })
        if (-not $files) { $missing += "$($c.name) $($c.version)" }
        $lines = @("License: $($c.license)")
        if ($c.repository) { $lines += $c.repository }
        if (-not $files) { $lines += 'The package ships no license file; the standard texts are in Apache-2.0.txt and in other packages of this file.' }
        [void]$sb.Append((licenseBlock "$($c.name) $($c.version)" $lines $files $seen))
    }
    if ($missing) { Write-Host "   aviso: crates sem arquivo de licença: $($missing -join ', ')" -ForegroundColor Yellow }
    $sb.ToString()
}

if ((Split-Path -Leaf $output) -ne 'Lance') { fail "a pasta de saída precisa se chamar Lance: $output" }
$busy = runningFrom $output
if ($busy) { fail "feche o Lance que está rodando de $output (pid $($busy.Id -join ', '))" }
$liveDist = Join-Path $repo 'dist'
if (-not $force -and ($output + '\').StartsWith($liveDist + '\', [StringComparison]::OrdinalIgnoreCase)) {
    $live = runningFrom $liveDist
    if ($live) { fail "o Lance está rodando de $liveDist (pid $($live.Id -join ', ')); empacote em outra pasta com -output ou passe -force" }
}

function restoreEnv([string]$name, $value) { if ($value) { Set-Item "env:$name" $value } else { Remove-Item "env:$name" -ErrorAction SilentlyContinue } }

$coreExe = Join-Path $targetDir 'release\lance-core.exe'
if (-not $skipBuild) {
    step "lance-core (cargo, release, alvo $targetDir, sem caminhos locais no exe)"
    $savedTarget = $env:CARGO_TARGET_DIR
    $savedFlags = $env:CARGO_ENCODED_RUSTFLAGS
    $env:CARGO_TARGET_DIR = $targetDir
    $env:CARGO_ENCODED_RUSTFLAGS = rustRemapFlags
    Push-Location $repo
    try { native { cargo build --release --locked -p lance-core --bin lance-core } }
    finally {
        Pop-Location
        restoreEnv 'CARGO_TARGET_DIR' $savedTarget
        restoreEnv 'CARGO_ENCODED_RUSTFLAGS' $savedFlags
    }
    if ($LASTEXITCODE -ne 0) { fail 'cargo build falhou' }

    step 'Lance.exe (dotnet publish, Release, dependente do .NET 10)'
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    native { dotnet publish (Join-Path $repo 'ui\Lance\Lance.csproj') -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -p:LanceDevPaths=false -p:DebugType=none -p:GenerateDocumentationFile=false -o (Join-Path $stage 'ui') -nologo -v q }
    if ($LASTEXITCODE -ne 0) { fail 'dotnet publish falhou' }
}
need $coreExe | Out-Null
$uiDir = need (Join-Path $stage 'ui')
need (Join-Path $uiDir 'Lance.exe') | Out-Null

step 'procurando caminhos desta máquina dentro dos executáveis'
$privateRoots = @($repo, $env:USERPROFILE, $targetDir) | Where-Object { $_ } | ForEach-Object { fullDir $_ } | Select-Object -Unique
foreach ($exe in @($coreExe, (Join-Path $uiDir 'Lance.exe'))) {
    $hits = @(findEmbeddedPaths $exe $privateRoots)
    if ($hits) { fail ("$(Split-Path -Leaf $exe) contém caminhos desta máquina (repositório ou perfil do usuário). Código de desenvolvimento que usa env!(""CARGO_MANIFEST_DIR"") ou caminhos do repositório precisa ficar sob #[cfg(debug_assertions)]. Trechos:`n   " + ($hits -join "`n   ")) }
}

$ffBuild = (readText (Join-Path $licenseSrc 'ffmpeg\build.json')) | ConvertFrom-Json
$voskComponents = (readText (Join-Path $licenseSrc 'vosk\components.json')) | ConvertFrom-Json
$ffmpegBin = need (Join-Path $third 'ffmpeg\bin')
$ffmpegInfo = @(native { & (Join-Path $ffmpegBin 'ffmpeg.exe') -hide_banner -version })
$ffmpegVersion = $ffmpegInfo[0]
$ffmpegConfig = ($ffmpegInfo | Where-Object { $_ -like 'configuration:*' } | Select-Object -First 1) -replace '^configuration:\s*', ''
if ($ffmpegVersion -notlike "ffmpeg version $($ffBuild.version) *" -or $ffmpegConfig -ne $ffBuild.configuration) { fail "o FFmpeg em $ffmpegBin ('$ffmpegVersion') não é a compilação $($ffBuild.version) descrita em third_party\licenses\ffmpeg\build.json; atualize os avisos de licença (third_party\licenses\README.md) antes de empacotar" }

step "montando $output"
if (Test-Path $output) {
    $unexpected = Get-ChildItem $output -Force | Where-Object { $_.Name -notin ($packageNames + $legacyNames) -and $_.Extension -notin @('.dll', '.json', '.pdb', '.txt') }
    if ($unexpected) { fail "a pasta $output tem arquivos que não são do Lance: $($unexpected.Name -join ', ')" }
    Remove-Item $output -Recurse -Force
}
New-Item -ItemType Directory -Force $output | Out-Null
Copy-Item $coreExe $output
Get-ChildItem $uiDir -File | Where-Object { $_.Extension -ne '.pdb' } | Copy-Item -Destination $output
foreach ($name in 'README.txt', 'LEIA-ME.txt', 'Uninstall.cmd', 'uninstall.ps1') { Copy-Item (need (Join-Path $distFiles $name)) $output }
Copy-Item (need (Join-Path $repo 'CHANGELOG.md')) $output

$ffmpegOut = New-Item -ItemType Directory -Force (Join-Path $output 'ffmpeg')
Get-ChildItem $ffmpegBin -File | Where-Object { $_.Name -in @('ffmpeg.exe', 'ffprobe.exe') -or $_.Extension -eq '.dll' } | Copy-Item -Destination $ffmpegOut

$voskOut = New-Item -ItemType Directory -Force (Join-Path $output 'vosk')
foreach ($name in 'libvosk.dll', 'libgcc_s_seh-1.dll', 'libstdc++-6.dll', 'libwinpthread-1.dll') { Copy-Item (need (Join-Path $third "vosk\$name")) $voskOut }

$modelOut = Join-Path $output 'models\vosk-pt'
New-Item -ItemType Directory -Force (Split-Path $modelOut) | Out-Null
Copy-Item (need (Join-Path $third 'vosk-model')) $modelOut -Recurse
$modelEnOut = Join-Path $output 'models\vosk-en'
Copy-Item (need (Join-Path $third 'vosk-model-en')) $modelEnOut -Recurse
foreach ($m in $modelOut, $modelEnOut) { if (-not (Test-Path (Join-Path $m 'final.mdl')) -and -not (Test-Path (Join-Path $m 'am\final.mdl'))) { fail "modelo de voz sem final.mdl: $m" } }

$licenses = New-Item -ItemType Directory -Force (Join-Path $output 'licenses')
Copy-Item (need (Join-Path $third 'ffmpeg\LICENSE.txt')) (Join-Path $licenses 'FFmpeg-LGPL-3.0.txt')
foreach ($name in 'GPL-3.0.txt', 'LGPL-2.1.txt', 'GCC-Runtime-Library-Exception.txt') { Copy-Item (need (Join-Path $licenseSrc $name)) $licenses }

writeText (Join-Path $licenses 'FFmpeg.txt') @"
FFmpeg
$ffmpegVersion
https://ffmpeg.org

Lance uses FFmpeg (ffmpeg.exe, ffprobe.exe and the DLLs in the ffmpeg folder) unmodified, as separate programs, for clip preview and export.
License: GNU LGPL version 3 (configured with --enable-version3, without --enable-gpl and without --enable-nonfree). The text is in FFmpeg-LGPL-3.0.txt. LGPL 3 supplements GPL 3, whose text is in GPL-3.0.txt.
The FFmpeg DLLs statically link the libraries listed in FFmpeg-libraries.txt, each with its own license and copyright notice.

Corresponding source of this exact build:
- FFmpeg $($ffBuild.ffmpegSource.Split('/')[-1]): $($ffBuild.ffmpegSource) (also $($ffBuild.ffmpegTarball))
- FFmpeg-Builds build recipe, commit $($ffBuild.buildsCommit): $($ffBuild.buildsSource)
  The scripts in scripts.d pin the repository and commit of every library (repeated in FFmpeg-libraries.txt) and the patches folder holds the changes applied before building.
- Original binary: $($ffBuild.release) ($($ffBuild.asset), zip SHA-256 $($ffBuild.zipSha256))

Configuration:
$($ffBuild.configuration)
"@

$seenTexts = @{}
$ffText = New-Object Text.StringBuilder
[void]$ffText.AppendLine("Libraries statically linked into the FFmpeg $($ffBuild.version) DLLs ($($ffBuild.variant))").AppendLine("List taken from the FFmpeg-Builds recipe $($ffBuild.buildsCommit), for the --enable options of this build's configuration and their dependencies.").AppendLine('Each block names the repository and the exact revision used in the build and the license files of that revision.')
foreach ($c in $ffBuild.components) {
    $lines = @("Source: $($c.repo) @ $($c.revision)")
    if ($c.script) { $lines += "Recipe: $($c.script)" }
    $files = @($c.files | ForEach-Object { @{ path = (Join-Path (Join-Path $licenseSrc 'ffmpeg') $_.file); label = $_.source } })
    [void]$ffText.Append((licenseBlock $c.name $lines $files $seenTexts))
}
writeText (Join-Path $licenses 'FFmpeg-libraries.txt') $ffText.ToString()

$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$apache = Get-ChildItem (Join-Path $cargoHome 'registry\src') -Recurse -Depth 2 -File -Include 'license-apache-2.0', 'LICENSE-APACHE' -ErrorAction SilentlyContinue | Where-Object { (Get-Content $_.FullName -TotalCount 3) -match 'Apache License' } | Select-Object -First 1
if ($apache) { Copy-Item $apache.FullName (Join-Path $licenses 'Apache-2.0.txt') }
else { writeText (Join-Path $licenses 'Apache-2.0.txt') 'Apache License, Version 2.0: https://www.apache.org/licenses/LICENSE-2.0' }

writeText (Join-Path $licenses 'Rust-crates.txt') (rustNotice)

writeText (Join-Path $licenses 'Vosk.txt') @"
Vosk (libvosk.dll), version 0.3.45
Copyright Alpha Cephei Inc.
https://github.com/alphacep/vosk-api
License: Apache License 2.0 (text in Apache-2.0.txt).

libvosk.dll statically links Kaldi, OpenFst, OpenBLAS and CLAPACK. Their licenses are in Vosk-components.txt.
libgcc_s_seh-1.dll, libstdc++-6.dll and libwinpthread-1.dll come with the official Vosk distribution for Windows.
They are GCC/MinGW-w64 runtime parts: GPL 3 with the GCC Runtime Library Exception (GPL-3.0.txt and GCC-Runtime-Library-Exception.txt) and the winpthreads license (in Vosk-components.txt).
"@

$seenTexts = @{}
$voskText = New-Object Text.StringBuilder
[void]$voskText.AppendLine('Components of libvosk.dll and of the MinGW DLLs that come with Vosk 0.3.45').AppendLine("Build recipe: $($voskComponents.build)")
foreach ($c in $voskComponents.components) {
    $files = @(if ($c.file) { @{ path = (Join-Path (Join-Path $licenseSrc 'vosk') $c.file); label = $c.file } })
    $lines = @("Source: $($c.repo) @ $($c.revision)", "License: $($c.license)")
    if (-not $c.file) { $lines += 'Texts in GPL-3.0.txt and GCC-Runtime-Library-Exception.txt.' }
    [void]$voskText.Append((licenseBlock $c.name $lines $files $seenTexts))
}
writeText (Join-Path $licenses 'Vosk-components.txt') $voskText.ToString()

writeText (Join-Path $licenses 'Voice-models.txt') @"
Voice models
- vosk-model-small-pt-0.3 (folder models\vosk-pt), Brazilian Portuguese
- vosk-model-small-en-us-0.15 (folder models\vosk-en), US English
Source: https://alphacephei.com/vosk/models
Published by Alpha Cephei with Vosk under the Apache License 2.0 (text in Apache-2.0.txt).
Lance uses both models unmodified.
"@

$header = Get-Content (need (Join-Path $third 'nvenc\nvEncodeAPI.h')) -TotalCount 40
$end = [Array]::FindIndex($header, [Predicate[string]] { param($l) $l.Trim() -eq '*/' })
$notice = $header[1..($end - 1)] | ForEach-Object { $_ -replace '^ \* ?', '' -replace '^ \*$', '' }
writeText (Join-Path $licenses 'NVIDIA-nvEncodeAPI-MIT.txt') ((@('NVIDIA Video Codec SDK, header nvEncodeAPI.h (used to build lance-core)', '') + $notice) -join "`n")

$nuget = if ($env:NUGET_PACKAGES) { $env:NUGET_PACKAGES } else { Join-Path $env:USERPROFILE '.nuget\packages' }
$wpfui = Join-Path $nuget 'wpf-ui\4.3.0\LICENSE.md'
if (Test-Path $wpfui) { writeText (Join-Path $licenses 'WPF-UI-MIT.txt') ("WPF-UI 4.3.0, https://github.com/lepoco/wpfui`n`n" + (readText $wpfui)) }
else { fail "WPF-UI license not found in $wpfui" }

writeText (Join-Path $licenses 'NAudio-MIT.txt') @"
NAudio 3.3.0, https://github.com/naudio/NAudio

MIT License

Copyright (c) Mark Heath & Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"@

$files = Get-ChildItem $output -Recurse -File
$total = ($files | Measure-Object Length -Sum).Sum
step ('pronto: {0} arquivos, {1:N1} MB em {2}' -f $files.Count, ($total / 1MB), $output)
foreach ($part in 'lance-core.exe', 'Lance.exe', 'ffmpeg', 'vosk', 'models\vosk-pt', 'models\vosk-en', 'licenses') {
    $p = Join-Path $output $part
    $size = if (Test-Path $p -PathType Container) { (Get-ChildItem $p -Recurse -File | Measure-Object Length -Sum).Sum } else { (Get-Item $p).Length }
    Write-Host ('   {0,-16} {1,8:N1} MB' -f $part, ($size / 1MB))
}
Write-Host '   Requer o .NET Desktop Runtime 10 (x64) instalado.'

if ($installer) {
    step 'instalador (build-installer.ps1)'
    & (Join-Path $PSScriptRoot 'build-installer.ps1') -dist $output -force:$force
    if ($LASTEXITCODE -ne 0) { fail 'build-installer.ps1 falhou' }
}
