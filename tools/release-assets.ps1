param([Parameter(Mandatory = $true)][string]$version, [Parameter(Mandatory = $true)][string]$out, [string]$dist = '')

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
if (-not $dist) { $dist = Join-Path $repo 'dist' }
$dist = [IO.Path]::GetFullPath($dist).TrimEnd('\')
$out = [IO.Path]::GetFullPath($out).TrimEnd('\')
$utf8 = New-Object Text.UTF8Encoding $false
$setupName = 'Lance-Setup.exe'
$zipName = "Lance-$version-portable.zip"
$sumsName = 'SHA256SUMS.txt'

function step([string]$text) { Write-Host "== $text" }

function fail([string]$text) { Write-Host "ERROR: $text" -ForegroundColor Red; exit 1 }

function need([string]$path) { if (-not (Test-Path -LiteralPath $path)) { fail "not found: $path" }; $path }

function sameVersion([string]$text) {
    if (-not $text) { return $false }
    $m = [regex]::Match($text.Trim(), '^(\d+)\.(\d+)(?:\.(\d+))?')
    if (-not $m.Success) { return $false }
    $patch = if ($m.Groups[3].Success) { $m.Groups[3].Value } else { '0' }
    ('{0}.{1}.{2}' -f [int]$m.Groups[1].Value, [int]$m.Groups[2].Value, [int]$patch) -eq $version
}

if ($version -notmatch '^\d+\.\d+\.\d+$') { fail "version must look like 1.2.3: $version" }
$setup = need (Join-Path $dist $setupName)
$folder = need (Join-Path $dist 'Lance')
$uiExe = need (Join-Path $folder 'Lance.exe')
need (Join-Path $folder 'lance-core.exe') | Out-Null
foreach ($name in 'CHANGELOG.md', 'Uninstall.cmd', 'uninstall.ps1', 'README.txt', 'LEIA-ME.txt', 'models\vosk-en', 'models\vosk-pt') { need (Join-Path $folder $name) | Out-Null }

$uiInfo = (Get-Item -LiteralPath $uiExe).VersionInfo
if (-not (sameVersion $uiInfo.FileVersion)) { fail "Lance.exe FileVersion is '$($uiInfo.FileVersion)', expected $version" }
$setupInfo = (Get-Item -LiteralPath $setup).VersionInfo
if (-not (sameVersion $setupInfo.ProductVersion)) { fail "Lance-Setup.exe ProductVersion is '$($setupInfo.ProductVersion)', expected $version" }

if (Test-Path -LiteralPath $out) {
    $other = @(Get-ChildItem -LiteralPath $out -Force | Where-Object { $_.Name -notin @($setupName, $zipName, $sumsName) })
    if ($other) { fail "$out has other files ($($other.Name -join ', ')); every file there is uploaded, so use an empty folder" }
    Get-ChildItem -LiteralPath $out -File | Remove-Item -Force
}
else { New-Item -ItemType Directory -Force $out | Out-Null }

step "$setupName ($('{0:N1}' -f ((Get-Item -LiteralPath $setup).Length / 1MB)) MB)"
Copy-Item -LiteralPath $setup (Join-Path $out $setupName)

step "$zipName (root folder Lance\)"
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zipPath = Join-Path $out $zipName
$files = @(Get-ChildItem -LiteralPath $folder -Recurse -File -Force | Sort-Object FullName)
$zipStream = [IO.File]::Open($zipPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
$zip = New-Object IO.Compression.ZipArchive($zipStream, [IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($f in $files) {
        $name = 'Lance/' + $f.FullName.Substring($folder.Length + 1).Replace('\', '/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $f.FullName, $name, [IO.Compression.CompressionLevel]::Optimal)
    }
}
finally {
    $zip.Dispose()
    $zipStream.Dispose()
}
Write-Host ('   {0} files, {1:N1} MB' -f $files.Count, ((Get-Item -LiteralPath $zipPath).Length / 1MB))

step $sumsName
$names = [string[]]@(Get-ChildItem -LiteralPath $out -File | Where-Object { $_.Name -ne $sumsName } | ForEach-Object { $_.Name })
[Array]::Sort($names, [StringComparer]::Ordinal)
$lines = foreach ($n in $names) { '{0}  {1}' -f (Get-FileHash -LiteralPath (Join-Path $out $n) -Algorithm SHA256).Hash.ToLowerInvariant(), $n }
$sums = ($lines -join "`n") + "`n"
[IO.File]::WriteAllText((Join-Path $out $sumsName), $sums, $utf8)
Write-Host $sums.TrimEnd()

step "ready: $out"
Get-ChildItem -LiteralPath $out -File | ForEach-Object { Write-Host ('   {0,-32} {1,10:N1} MB' -f $_.Name, ($_.Length / 1MB)) }
exit 0
