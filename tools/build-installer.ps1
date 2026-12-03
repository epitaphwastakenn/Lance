param([string]$dist = '', [string]$output = '', [string]$work = '', [switch]$force)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
if (-not $dist) { $dist = Join-Path $repo 'dist\Lance' }
$dist = [IO.Path]::GetFullPath($dist).TrimEnd('\')
if (-not $output) { $output = Join-Path (Split-Path -Parent $dist) 'Lance-Setup.exe' }
$output = [IO.Path]::GetFullPath($output)
$project = Join-Path $repo 'installer\LanceSetup\LanceSetup.csproj'
if (-not $work) {
    $scratch = if ($env:LanceScratch) { $env:LanceScratch } else { Join-Path $repo 'out\installer' }
    $work = Join-Path $scratch 'setup-build'
}
$work = [IO.Path]::GetFullPath($work)
$excluded = @('Desinstalar.cmd', 'desinstalar.ps1', 'Desinstalar Lance.exe', 'Uninstall Lance.exe')
$required = @('lance-core.exe', 'Lance.exe', 'README.txt', 'LEIA-ME.txt', 'Uninstall.cmd', 'uninstall.ps1', 'ffmpeg', 'vosk', 'models', 'licenses')
$magic = 'LANCEPKG'

function step([string]$text) { Write-Host "== $text" }

function fail([string]$text) { Write-Host "ERRO: $text" -ForegroundColor Red; exit 1 }

function native([scriptblock]$block) { $ErrorActionPreference = 'Continue'; & $block }

function runningFrom([string]$root) { $prefix = $root.TrimEnd('\') + '\'; @(Get-Process lance-core, Lance -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) }) }

$liveDist = Join-Path $repo 'dist'
if (-not $force -and $output.StartsWith($liveDist + '\', [StringComparison]::OrdinalIgnoreCase)) {
    $live = runningFrom $liveDist
    if ($live) { fail "o Lance está rodando de $liveDist (pid $($live.Id -join ', ')); gere o instalador em outra pasta com -output ou passe -force" }
}

function readStrings([string]$path) {
    $xml = New-Object Xml.XmlDocument
    $xml.Load($path)
    $map = [ordered]@{}
    foreach ($e in $xml.DocumentElement.ChildNodes) {
        if ($e -isnot [Xml.XmlElement]) { continue }
        $key = $e.GetAttribute('Key', 'http://schemas.microsoft.com/winfx/2006/xaml')
        if (-not $key) { fail "elemento sem x:Key em $path" }
        if ($map.Contains($key)) { fail "chave repetida em ${path}: $key" }
        $map[$key] = $e.InnerText
    }
    $map
}

function placeholders([string]$text) { (@([regex]::Matches($text, '\{(\d+)\}') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique) -join ',') }

function checkStrings([string]$source) {
    $en = readStrings (Join-Path $source 'Strings.en.xaml')
    $pt = readStrings (Join-Path $source 'Strings.pt-BR.xaml')
    $problems = New-Object Collections.Generic.List[string]
    foreach ($k in $en.Keys) { if (-not $pt.Contains($k)) { $problems.Add("falta em pt-BR: $k") } }
    foreach ($k in $pt.Keys) { if (-not $en.Contains($k)) { $problems.Add("falta em en: $k") } }
    foreach ($k in $en.Keys) {
        if (-not $pt.Contains($k)) { continue }
        if (-not $en[$k].Trim() -or -not $pt[$k].Trim()) { $problems.Add("texto vazio: $k") }
        if ($en[$k].StartsWith('{') -or $pt[$k].StartsWith('{')) { $problems.Add("texto começa com chave: $k") }
        $a = placeholders $en[$k]
        $b = placeholders $pt[$k]
        if ($a -ne $b) { $problems.Add("marcadores diferentes em ${k}: en [$a], pt-BR [$b]") }
    }
    $used = New-Object Collections.Generic.HashSet[string]
    foreach ($f in Get-ChildItem $source -Filter *.cs) { foreach ($m in [regex]::Matches([IO.File]::ReadAllText($f.FullName), '"(setup\.[A-Za-z0-9_.]+)"')) { [void]$used.Add($m.Groups[1].Value) } }
    foreach ($f in Get-ChildItem $source -Filter *.xaml | Where-Object { $_.Name -notlike 'Strings.*' }) { foreach ($m in [regex]::Matches([IO.File]::ReadAllText($f.FullName), 'DynamicResource\s+([A-Za-z0-9_.]+)')) { [void]$used.Add($m.Groups[1].Value) } }
    foreach ($k in $used) { if (-not $en.Contains($k)) { $problems.Add("chave usada e não definida: $k") } }
    foreach ($k in $en.Keys) { if (-not $used.Contains($k)) { Write-Host "   aviso: texto sem uso: $k" } }
    if ($problems.Count) { fail ("textos do instalador:`n  " + ($problems -join "`n  ")) }
    step ('textos do instalador: {0} chaves em en e pt-BR, {1} usadas' -f $en.Count, $used.Count)
}

if (-not (Test-Path (Join-Path $dist 'lance-core.exe'))) {
    step "não achei o Lance empacotado em $dist; rodando package.ps1"
    & (Join-Path $PSScriptRoot 'package.ps1') -output $dist -force:$force
    if ($LASTEXITCODE -ne 0) { fail 'package.ps1 falhou' }
}
foreach ($name in $required) { if (-not (Test-Path (Join-Path $dist $name))) { fail "falta $name em $dist" } }
checkStrings (Join-Path $repo 'installer\LanceSetup')

$fileVersion = (Get-Item (Join-Path $dist 'Lance.exe')).VersionInfo.FileVersion
if (-not $fileVersion) { fail 'o Lance.exe não tem versão de arquivo' }
$numbers = @($fileVersion.Split('.') | ForEach-Object { [int]$_ })
while ($numbers.Count -lt 3) { $numbers += 0 }
$version = '{0}.{1}.{2}' -f $numbers[0], $numbers[1], $numbers[2]

New-Item -ItemType Directory -Force $work | Out-Null
$zipPath = Join-Path $work 'payload.zip'
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }

$files = @(Get-ChildItem $dist -Recurse -File | Where-Object { $_.DirectoryName -ne $dist -or $_.Name -notin $excluded } | Sort-Object FullName)
$size = [long]($files | Measure-Object Length -Sum).Sum
step ('pacote: {0} arquivos, {1:N1} MB de {2} (sem {3})' -f $files.Count, ($size / 1MB), $dist, ($excluded -join ', '))
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zipStream = [IO.File]::Open($zipPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
$zip = New-Object IO.Compression.ZipArchive($zipStream, [IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($f in $files) {
        $name = $f.FullName.Substring($dist.Length + 1).Replace('\', '/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $f.FullName, $name, [IO.Compression.CompressionLevel]::Optimal)
    }
}
finally {
    $zip.Dispose()
    $zipStream.Dispose()
}
$zipLength = (Get-Item $zipPath).Length
$sha = [Security.Cryptography.SHA256]::Create()
$read = [IO.File]::OpenRead($zipPath)
try { $hash = $sha.ComputeHash($read) } finally { $read.Dispose() }
step ('zip: {0:N1} MB, SHA-256 {1}' -f ($zipLength / 1MB), (($hash | ForEach-Object { $_.ToString('x2') }) -join ''))

step "Lance-Setup.exe (dotnet build, .NET Framework 4.8, versão $version)"
$bin = Join-Path $work 'bin'
if (Test-Path $bin) { Remove-Item $bin -Recurse -Force }
native { dotnet build $project -c Release -nologo -v q "-p:Version=$version" -o $bin }
if ($LASTEXITCODE -ne 0) { fail 'dotnet build do instalador falhou' }
$stub = Join-Path $bin 'Lance-Setup.exe'
if (-not (Test-Path $stub)) { fail "não achei $stub" }

$meta = [Text.Encoding]::UTF8.GetBytes("version=$version`nsize=$size`nfiles=$($files.Count)`n")
$trailer = New-Object byte[] 52
[BitConverter]::GetBytes([long]$zipLength).CopyTo($trailer, 0)
[BitConverter]::GetBytes([int]$meta.Length).CopyTo($trailer, 8)
$hash.CopyTo($trailer, 12)
[Text.Encoding]::ASCII.GetBytes($magic).CopyTo($trailer, 44)

$temp = "$output.tmp"
Copy-Item $stub $temp -Force
$out = [IO.File]::Open($temp, [IO.FileMode]::Append, [IO.FileAccess]::Write, [IO.FileShare]::None)
try {
    $in = [IO.File]::OpenRead($zipPath)
    try { $in.CopyTo($out, 1MB) } finally { $in.Dispose() }
    $out.Write($meta, 0, $meta.Length)
    $out.Write($trailer, 0, $trailer.Length)
}
finally {
    $out.Dispose()
}
Move-Item $temp $output -Force
Remove-Item $zipPath -Force

step 'conferindo o pacote embutido (Lance-Setup.exe /VERIFY)'
$check = Start-Process -FilePath $output -ArgumentList '/VERIFY' -Wait -PassThru
if ($check.ExitCode -ne 0) { fail "o instalador não passou na verificação (código $($check.ExitCode)); veja $([IO.Path]::GetTempPath())Lance-Setup.log" }

$total = (Get-Item $output).Length
step ('pronto: {0} ({1:N1} MB; instalador {2:N0} KB + pacote {3:N1} MB; instala {4:N1} MB)' -f $output, ($total / 1MB), ((Get-Item $stub).Length / 1KB), ($zipLength / 1MB), ($size / 1MB))

exit 0
