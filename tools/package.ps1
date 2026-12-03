param([string]$output = '', [string]$targetDir = '', [switch]$skipBuild, [switch]$installer)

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
$packageNames = @('lance-core.exe', 'Lance.exe', 'ffmpeg', 'vosk', 'models', 'licenses', 'LEIA-ME.txt', 'Desinstalar.cmd', 'desinstalar.ps1')
$utf8Bom = New-Object Text.UTF8Encoding $true

function step([string]$text) { Write-Host "== $text" }

function fail([string]$text) { Write-Host "ERRO: $text" -ForegroundColor Red; exit 1 }

function need([string]$path) { if (-not (Test-Path $path)) { fail "não encontrado: $path" }; $path }

function readText([string]$path) { [IO.File]::ReadAllText((need $path)).Replace("`r`n", "`n").TrimEnd() }

function writeText([string]$path, [string]$text) { [IO.File]::WriteAllText($path, $text.Replace("`r`n", "`n").Replace("`n", "`r`n"), $utf8Bom) }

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
        if ($seen.ContainsKey($hash)) { [void]$sb.AppendLine("(mesmo texto de $($seen[$hash]))") }
        else { $seen[$hash] = "$title, $($f.label)"; [void]$sb.AppendLine($text) }
    }
    $sb.ToString()
}

function rustCrates() {
    $json = native { cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-pc-windows-msvc --manifest-path (Join-Path $repo 'Cargo.toml') }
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
    [void]$sb.AppendLine('Bibliotecas Rust compiladas dentro do lance-core.exe').AppendLine('Cada uma segue com a licença declarada e os arquivos de licença e aviso que o pacote publica em crates.io.')
    $missing = @()
    foreach ($c in rustCrates) {
        $dir = Split-Path $c.manifest_path
        $files = @(Get-ChildItem $dir -Recurse -Depth 2 -File | Where-Object { $_.Name -match '^(licen[cs]e|copying|notice|patents|copyright|unlicense|authors)([-._].*)?$' -and $_.FullName.Substring($dir.Length) -notmatch '\\(tests?|benches|examples|target)\\' } | Sort-Object FullName | ForEach-Object { @{ path = $_.FullName; label = $_.FullName.Substring($dir.Length + 1) } })
        if (-not $files) { $missing += "$($c.name) $($c.version)" }
        $lines = @("Licença: $($c.license)")
        if ($c.repository) { $lines += $c.repository }
        if (-not $files) { $lines += 'O pacote não traz arquivo de licença; os textos padrão estão em Apache-2.0.txt e em outros pacotes deste arquivo.' }
        [void]$sb.Append((licenseBlock "$($c.name) $($c.version)" $lines $files $seen))
    }
    if ($missing) { Write-Host "   aviso: crates sem arquivo de licença: $($missing -join ', ')" -ForegroundColor Yellow }
    $sb.ToString()
}

if ((Split-Path -Leaf $output) -ne 'Lance') { fail "a pasta de saída precisa se chamar Lance: $output" }
$busy = Get-Process lance-core, Lance -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($output, [StringComparison]::OrdinalIgnoreCase) }
if ($busy) { fail "feche o Lance que está rodando de $output (pid $($busy.Id -join ', '))" }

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
        [Environment]::SetEnvironmentVariable('CARGO_TARGET_DIR', $savedTarget, 'Process')
        [Environment]::SetEnvironmentVariable('CARGO_ENCODED_RUSTFLAGS', $savedFlags, 'Process')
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
    $unexpected = Get-ChildItem $output -Force | Where-Object { $_.Name -notin $packageNames -and $_.Extension -notin @('.dll', '.json', '.pdb', '.txt') }
    if ($unexpected) { fail "a pasta $output tem arquivos que não são do Lance: $($unexpected.Name -join ', ')" }
    Remove-Item $output -Recurse -Force
}
New-Item -ItemType Directory -Force $output | Out-Null
Copy-Item $coreExe $output
Get-ChildItem $uiDir -File | Where-Object { $_.Extension -ne '.pdb' } | Copy-Item -Destination $output
foreach ($name in 'LEIA-ME.txt', 'Desinstalar.cmd', 'desinstalar.ps1') { Copy-Item (need (Join-Path $distFiles $name)) $output }

$ffmpegOut = New-Item -ItemType Directory -Force (Join-Path $output 'ffmpeg')
Get-ChildItem $ffmpegBin -File | Where-Object { $_.Name -in @('ffmpeg.exe', 'ffprobe.exe') -or $_.Extension -eq '.dll' } | Copy-Item -Destination $ffmpegOut

$voskOut = New-Item -ItemType Directory -Force (Join-Path $output 'vosk')
foreach ($name in 'libvosk.dll', 'libgcc_s_seh-1.dll', 'libstdc++-6.dll', 'libwinpthread-1.dll') { Copy-Item (need (Join-Path $third "vosk\$name")) $voskOut }

$modelOut = Join-Path $output 'models\vosk-pt'
New-Item -ItemType Directory -Force (Split-Path $modelOut) | Out-Null
Copy-Item (need (Join-Path $third 'vosk-model')) $modelOut -Recurse

$licenses = New-Item -ItemType Directory -Force (Join-Path $output 'licenses')
Copy-Item (need (Join-Path $third 'ffmpeg\LICENSE.txt')) (Join-Path $licenses 'FFmpeg-LGPL-3.0.txt')
foreach ($name in 'GPL-3.0.txt', 'LGPL-2.1.txt', 'GCC-Runtime-Library-Exception.txt') { Copy-Item (need (Join-Path $licenseSrc $name)) $licenses }

writeText (Join-Path $licenses 'FFmpeg.txt') @"
FFmpeg
$ffmpegVersion
https://ffmpeg.org

O Lance usa o FFmpeg (ffmpeg.exe, ffprobe.exe e as DLLs da pasta ffmpeg) sem modificações, como programas separados, para a prévia e a exportação de clipes.
Licença: GNU LGPL versão 3 (configurada com --enable-version3, sem --enable-gpl e sem --enable-nonfree). O texto está em FFmpeg-LGPL-3.0.txt. A LGPL 3 completa a GPL 3, cujo texto está em GPL-3.0.txt.
As DLLs do FFmpeg trazem, ligadas estaticamente, as bibliotecas listadas em FFmpeg-bibliotecas.txt, cada uma com a sua licença e o seu aviso de copyright.

Código-fonte correspondente desta compilação exata:
- FFmpeg $($ffBuild.ffmpegSource.Split('/')[-1]): $($ffBuild.ffmpegSource) (também $($ffBuild.ffmpegTarball))
- Receita de compilação FFmpeg-Builds, commit $($ffBuild.buildsCommit): $($ffBuild.buildsSource)
  Os scripts em scripts.d fixam o repositório e o commit de cada biblioteca (repetidos em FFmpeg-bibliotecas.txt) e a pasta patches tem as alterações aplicadas antes de compilar.
- Binário original: $($ffBuild.release) ($($ffBuild.asset), SHA-256 do zip $($ffBuild.zipSha256))

Configuração:
$($ffBuild.configuration)
"@

$seenTexts = @{}
$ffText = New-Object Text.StringBuilder
[void]$ffText.AppendLine("Bibliotecas ligadas estaticamente nas DLLs do FFmpeg $($ffBuild.version) ($($ffBuild.variant))").AppendLine("Lista tirada da receita FFmpeg-Builds $($ffBuild.buildsCommit), para as opções --enable da configuração desta compilação e as suas dependências.").AppendLine('Cada bloco traz o repositório e a revisão exata usados na compilação e os arquivos de licença dessa revisão.')
foreach ($c in $ffBuild.components) {
    $lines = @("Fonte: $($c.repo) @ $($c.revision)")
    if ($c.script) { $lines += "Receita: $($c.script)" }
    $files = @($c.files | ForEach-Object { @{ path = (Join-Path (Join-Path $licenseSrc 'ffmpeg') $_.file); label = $_.source } })
    [void]$ffText.Append((licenseBlock $c.name $lines $files $seenTexts))
}
writeText (Join-Path $licenses 'FFmpeg-bibliotecas.txt') $ffText.ToString()

$apache = Get-ChildItem (Join-Path $env:USERPROFILE '.cargo\registry\src') -Recurse -Depth 2 -File -Include 'license-apache-2.0', 'LICENSE-APACHE' -ErrorAction SilentlyContinue | Where-Object { (Get-Content $_.FullName -TotalCount 3) -match 'Apache License' } | Select-Object -First 1
if ($apache) { Copy-Item $apache.FullName (Join-Path $licenses 'Apache-2.0.txt') }
else { 'Apache License, Version 2.0: https://www.apache.org/licenses/LICENSE-2.0' | Set-Content (Join-Path $licenses 'Apache-2.0.txt') -Encoding utf8 }

writeText (Join-Path $licenses 'Rust-crates.txt') (rustNotice)

@"
Vosk (libvosk.dll), versão 0.3.45
Copyright Alpha Cephei Inc.
https://github.com/alphacep/vosk-api
Licença: Apache License 2.0 (texto em Apache-2.0.txt).

A libvosk.dll traz, ligados estaticamente, o Kaldi, o OpenFst, o OpenBLAS e o CLAPACK. As licenças deles estão em Vosk-componentes.txt.
libgcc_s_seh-1.dll, libstdc++-6.dll e libwinpthread-1.dll acompanham a distribuição oficial do Vosk para Windows.
São partes de tempo de execução do GCC/MinGW-w64: GPL 3 com a GCC Runtime Library Exception (GPL-3.0.txt e GCC-Runtime-Library-Exception.txt) e a licença do winpthreads (em Vosk-componentes.txt).
"@ | Set-Content (Join-Path $licenses 'Vosk.txt') -Encoding utf8

$seenTexts = @{}
$voskText = New-Object Text.StringBuilder
[void]$voskText.AppendLine('Componentes da libvosk.dll e das DLLs do MinGW que acompanham o Vosk 0.3.45').AppendLine("Receita de compilação: $($voskComponents.build)")
foreach ($c in $voskComponents.components) {
    $files = @(if ($c.file) { @{ path = (Join-Path (Join-Path $licenseSrc 'vosk') $c.file); label = $c.file } })
    $lines = @("Fonte: $($c.repo) @ $($c.revision)", "Licença: $($c.license)")
    if (-not $c.file) { $lines += 'Textos em GPL-3.0.txt e GCC-Runtime-Library-Exception.txt.' }
    [void]$voskText.Append((licenseBlock $c.name $lines $files $seenTexts))
}
writeText (Join-Path $licenses 'Vosk-componentes.txt') $voskText.ToString()

@"
Modelo de voz: vosk-model-small-pt-0.3 (pasta models\vosk-pt)
Origem: https://alphacephei.com/vosk/models
Publicado pela Alpha Cephei junto com o Vosk, sob a Apache License 2.0 (texto em Apache-2.0.txt).
O Lance usa o modelo sem modificações.
"@ | Set-Content (Join-Path $licenses 'Modelo-de-voz.txt') -Encoding utf8

$header = Get-Content (need (Join-Path $third 'nvenc\nvEncodeAPI.h')) -TotalCount 40
$end = [Array]::FindIndex($header, [Predicate[string]] { param($l) $l.Trim() -eq '*/' })
$notice = $header[1..($end - 1)] | ForEach-Object { $_ -replace '^ \* ?', '' -replace '^ \*$', '' }
(@('NVIDIA Video Codec SDK, cabeçalho nvEncodeAPI.h (usado na compilação do lance-core)', '') + $notice) | Set-Content (Join-Path $licenses 'NVIDIA-nvEncodeAPI-MIT.txt') -Encoding utf8

$nuget = if ($env:NUGET_PACKAGES) { $env:NUGET_PACKAGES } else { Join-Path $env:USERPROFILE '.nuget\packages' }
$wpfui = Join-Path $nuget 'wpf-ui\4.3.0\LICENSE.md'
if (Test-Path $wpfui) { (@('WPF-UI 4.3.0, https://github.com/lepoco/wpfui', '') + (Get-Content $wpfui)) | Set-Content (Join-Path $licenses 'WPF-UI-MIT.txt') -Encoding utf8 }
else { fail "licença do WPF-UI não encontrada em $wpfui" }

@"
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
"@ | Set-Content (Join-Path $licenses 'NAudio-MIT.txt') -Encoding utf8

$files = Get-ChildItem $output -Recurse -File
$total = ($files | Measure-Object Length -Sum).Sum
step ('pronto: {0} arquivos, {1:N1} MB em {2}' -f $files.Count, ($total / 1MB), $output)
foreach ($part in 'lance-core.exe', 'Lance.exe', 'ffmpeg', 'vosk', 'models', 'licenses') {
    $p = Join-Path $output $part
    $size = if (Test-Path $p -PathType Container) { (Get-ChildItem $p -Recurse -File | Measure-Object Length -Sum).Sum } else { (Get-Item $p).Length }
    Write-Host ('   {0,-16} {1,8:N1} MB' -f $part, ($size / 1MB))
}
Write-Host '   Requer o .NET Desktop Runtime 10 (x64) instalado.'

if ($installer) {
    step 'instalador (build-installer.ps1)'
    & (Join-Path $PSScriptRoot 'build-installer.ps1') -dist $output
    if ($LASTEXITCODE -ne 0) { fail 'build-installer.ps1 falhou' }
}
