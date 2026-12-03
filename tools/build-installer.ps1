param([string]$dist = '', [string]$output = '', [string]$work = '')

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
$excluded = @('Desinstalar.cmd', 'desinstalar.ps1')
$magic = 'LANCEPKG'

function step([string]$text) { Write-Host "== $text" }

function fail([string]$text) { Write-Host "ERRO: $text" -ForegroundColor Red; exit 1 }

function native([scriptblock]$block) { $ErrorActionPreference = 'Continue'; & $block }

if (-not (Test-Path (Join-Path $dist 'lance-core.exe'))) {
    step "não achei o Lance empacotado em $dist; rodando package.ps1"
    & (Join-Path $PSScriptRoot 'package.ps1') -output $dist
    if ($LASTEXITCODE -ne 0) { fail 'package.ps1 falhou' }
}
foreach ($name in 'lance-core.exe', 'Lance.exe', 'LEIA-ME.txt', 'ffmpeg', 'vosk', 'models', 'licenses') { if (-not (Test-Path (Join-Path $dist $name))) { fail "falta $name em $dist" } }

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
