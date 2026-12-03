$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$tp = Join-Path $root "third_party"
$dl = Join-Path $tp "_downloads"
New-Item -ItemType Directory -Force $tp, $dl | Out-Null
$ProgressPreference = "SilentlyContinue"

function Get-Dep($url, $file, $sha256) {
    $out = Join-Path $dl $file
    if (-not (Test-Path $out)) { Invoke-WebRequest -Uri $url -OutFile $out -UseBasicParsing }
    $actual = (Get-FileHash $out -Algorithm SHA256).Hash.ToLower()
    if ($actual -ne $sha256) { Remove-Item -Force $out; throw "SHA-256 de $file nao confere: esperado $sha256, obtido $actual" }
    return $out
}

$ff = Get-Dep "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-02-15-56/ffmpeg-n8.1.4-win64-lgpl-shared-8.1.zip" "ffmpeg.zip" "41db09c49929ba60c95196710cb223cf989c91d9af17bc42222d884847bb2b6d"
$vosk = Get-Dep "https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-win64-0.3.45.zip" "vosk.zip" "f1dcc9cca460630f81ea8f71794f69c80bed6556d2a4e6237b5785e1d2dff34b"
$model = Get-Dep "https://alphacephei.com/vosk/models/vosk-model-small-pt-0.3.zip" "vosk-model-small-pt.zip" "6e1ce909032e1afa7a88e68a3d628ecafff302bdf195befab308826c395e93b7"

foreach ($pair in @(@($ff, "ffmpeg"), @($vosk, "vosk"), @($model, "vosk-model"))) {
    $dest = Join-Path $tp $pair[1]
    if (-not (Test-Path $dest)) {
        $tmp = Join-Path $dl ("x_" + $pair[1])
        if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
        Expand-Archive -Path $pair[0] -DestinationPath $tmp
        $inner = Get-ChildItem $tmp
        if ($inner.Count -eq 1 -and $inner[0].PSIsContainer) { Move-Item $inner[0].FullName $dest } else { Move-Item $tmp $dest }
        if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
    }
}

Get-FileHash (Join-Path $dl "*.zip") -Algorithm SHA256 | Select-Object Path, Hash | Format-Table -AutoSize
Get-ChildItem $tp | Select-Object Name
