[CmdletBinding()]
param(
    [string[]]$scenario = @(),
    [string[]]$name = @(),
    [int]$runs = 3,
    [double]$seconds = 20,
    [double]$warmup = 3,
    [string]$monitor = "",
    [string]$benchArgs = "",
    [string]$bench = "",
    [string]$outDir = "",
    [double]$settleSeconds = 2,
    [switch]$noGpuSampling
)

$ErrorActionPreference = "Stop"

function Find-Bench {
    if ($bench -ne "") { return (Resolve-Path $bench).Path }
    $candidates = @()
    if ($env:CARGO_TARGET_DIR) { $candidates += (Join-Path $env:CARGO_TARGET_DIR "release\lance-bench.exe") }
    $candidates += (Join-Path $PSScriptRoot "..\..\target\release\lance-bench.exe")
    foreach ($c in $candidates) { if (Test-Path $c) { return (Resolve-Path $c).Path } }
    throw "lance-bench.exe not found; pass -Bench or set CARGO_TARGET_DIR"
}

function Split-CommandLine([string]$line) {
    $line = $line.Trim()
    if ($line.StartsWith('"')) {
        $end = $line.IndexOf('"', 1)
        return @($line.Substring(1, $end - 1), $line.Substring($end + 1).Trim())
    }
    $space = $line.IndexOf(' ')
    if ($space -lt 0) { return @($line, "") }
    return @($line.Substring(0, $space), $line.Substring($space + 1).Trim())
}

function Stop-Tree([System.Diagnostics.Process]$proc) {
    if ($null -eq $proc) { return }
    if (-not $proc.HasExited) { & taskkill.exe /T /F /PID $proc.Id 2>$null | Out-Null }
    try { $proc.WaitForExit(5000) | Out-Null } catch { }
}

function Start-GpuSampler([string]$file) {
    if ($noGpuSampling) { return $null }
    $smi = Get-Command nvidia-smi.exe -ErrorAction SilentlyContinue
    if ($null -eq $smi) { return $null }
    return Start-Process -FilePath $smi.Source -ArgumentList "--query-gpu=utilization.gpu,utilization.encoder --format=csv,noheader,nounits -lms 500" -WindowStyle Hidden -PassThru -RedirectStandardOutput $file
}

function Read-GpuSamples([string]$file) {
    $gpu = @(); $enc = @()
    if (Test-Path $file) {
        foreach ($l in Get-Content $file) {
            $p = $l -split ','
            if ($p.Count -ge 2) {
                $g = 0; $e = 0
                if ([double]::TryParse($p[0].Trim(), [ref]$g) -and [double]::TryParse($p[1].Trim(), [ref]$e)) { $gpu += $g; $enc += $e }
            }
        }
    }
    return @{ gpu = $gpu; enc = $enc }
}

function Get-Mean($values) {
    $arr = @($values)
    if ($arr.Count -eq 0) { return $null }
    return ($arr | Measure-Object -Average).Average
}

function Invoke-Bench([string]$exe, [string]$tag, [int]$index) {
    $argList = "--seconds $seconds --warmup $warmup"
    if ($monitor -ne "") { $argList += " --monitor $monitor" }
    if ($benchArgs -ne "") { $argList += " $benchArgs" }
    $smiFile = Join-Path $outDir ("{0}-gpu-{1}.csv" -f $tag, $index)
    $outFile = Join-Path $outDir ("{0}-bench-{1}.json" -f $tag, $index)
    $errFile = Join-Path $outDir ("{0}-bench-{1}.err" -f $tag, $index)
    $sampler = Start-GpuSampler $smiFile
    $proc = Start-Process -FilePath $exe -ArgumentList $argList -PassThru -RedirectStandardOutput $outFile -RedirectStandardError $errFile
    $proc.WaitForExit()
    Stop-Tree $sampler
    $samples = Read-GpuSamples $smiFile
    $json = $null
    try { $json = Get-Content $outFile -Raw | ConvertFrom-Json } catch { }
    if ($null -eq $json -or $null -ne $json.error) {
        $msg = if ($null -ne $json) { $json.error } else { (Get-Content $errFile -Raw) }
        Write-Warning "bench run $tag #$index failed: $msg"
        return $null
    }
    Write-Host ("  {0} #{1}: avg {2:N1} fps, 1% low {3:N1}, 0.1% low {4:N1}, gpu {5:N0}%, enc {6:N0}%, overlay samples {7}/{8}" -f $tag, $index, $json.avgFps, $json.p1LowFps, $json.p01LowFps, (Get-Mean $samples.gpu), (Get-Mean $samples.enc), $json.presentModeSamples.overlay, $json.foregroundChecks)
    return [pscustomobject]@{ result = $json; gpu = (Get-Mean $samples.gpu); enc = (Get-Mean $samples.enc) }
}

function Get-RecorderFps([string]$logFile) {
    if (-not (Test-Path $logFile)) { return $null }
    $text = Get-Content $logFile -Raw
    if ($null -eq $text) { return $null }
    $m = [regex]::Matches($text, 'fps=\s*([0-9.]+)')
    if ($m.Count -eq 0) { return $null }
    return [double]$m[$m.Count - 1].Groups[1].Value
}

function Measure-Set([string]$exe, [string]$tag, [string]$label, [string]$commandLine) {
    Write-Host ("[{0}] {1}" -f $tag, $label)
    $proc = $null
    $logFile = Join-Path $outDir ("{0}-scenario.log" -f $tag)
    if ($commandLine -ne "") {
        $parts = Split-CommandLine $commandLine
        $outFile = Join-Path $outDir ("{0}-scenario.out" -f $tag)
        $proc = Start-Process -FilePath $parts[0] -ArgumentList $parts[1] -WindowStyle Hidden -PassThru -RedirectStandardOutput $outFile -RedirectStandardError $logFile
        Start-Sleep -Milliseconds ([int]($settleSeconds * 1000))
        if ($proc.HasExited) {
            Write-Warning ("scenario exited early (code {0}): {1}" -f $proc.ExitCode, ((Get-Content $logFile -Tail 5) -join ' | '))
            return [pscustomobject]@{ tag = $tag; label = $label; runs = @(); failed = $true; recorderFps = $null }
        }
    }
    $runsOut = @()
    try {
        for ($i = 1; $i -le $runs; $i++) {
            if ($null -ne $proc -and $proc.HasExited) { Write-Warning "scenario process exited during measurement"; break }
            $r = Invoke-Bench $exe $tag $i
            if ($null -ne $r) { $runsOut += $r }
        }
    } finally {
        Stop-Tree $proc
    }
    $recorderFps = $null
    if ($commandLine -ne "") { $recorderFps = Get-RecorderFps $logFile }
    return [pscustomobject]@{ tag = $tag; label = $label; runs = $runsOut; failed = ($runsOut.Count -eq 0); recorderFps = $recorderFps }
}

$exe = Find-Bench
if ($outDir -eq "") { $outDir = Join-Path $env:TEMP ("lance-bench-" + (Get-Date -Format "yyyyMMdd-HHmmss")) }
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
Write-Host "bench: $exe"
Write-Host "logs:  $outDir"

$sets = @()
$sets += Measure-Set $exe "s0" "baseline" ""
for ($s = 0; $s -lt $scenario.Count; $s++) {
    $label = if ($s -lt $name.Count) { $name[$s] } else { $scenario[$s] }
    $sets += Measure-Set $exe ("s{0}" -f ($s + 1)) $label $scenario[$s]
}

$base = $sets[0]
$baseAvg = Get-Mean ($base.runs | ForEach-Object { $_.result.avgFps })
$baseLow = Get-Mean ($base.runs | ForEach-Object { $_.result.p1LowFps })
$table = foreach ($set in $sets) {
    $avg = Get-Mean ($set.runs | ForEach-Object { $_.result.avgFps })
    $low = Get-Mean ($set.runs | ForEach-Object { $_.result.p1LowFps })
    $low01 = Get-Mean ($set.runs | ForEach-Object { $_.result.p01LowFps })
    $gpu = Get-Mean ($set.runs | Where-Object { $null -ne $_.gpu } | ForEach-Object { $_.gpu })
    $enc = Get-Mean ($set.runs | Where-Object { $null -ne $_.enc } | ForEach-Object { $_.enc })
    $overlay = ($set.runs | ForEach-Object { $_.result.presentModeSamples.overlay } | Measure-Object -Sum).Sum
    $checks = ($set.runs | ForEach-Object { $_.result.foregroundChecks } | Measure-Object -Sum).Sum
    $dAvg = if ($null -ne $avg -and $baseAvg) { ($avg / $baseAvg - 1) * 100 } else { $null }
    $dLow = if ($null -ne $low -and $baseLow) { ($low / $baseLow - 1) * 100 } else { $null }
    [pscustomobject]@{
        Scenario = $set.label
        Runs = @($set.runs).Count
        IFlip = if ($checks) { "{0}/{1}" -f $overlay, $checks } else { "" }
        AvgFps = if ($null -ne $avg) { [math]::Round($avg, 1) } else { "n/a" }
        Low1 = if ($null -ne $low) { [math]::Round($low, 1) } else { "n/a" }
        Low01 = if ($null -ne $low01) { [math]::Round($low01, 1) } else { "n/a" }
        "dAvg%" = if ($null -ne $dAvg) { [math]::Round($dAvg, 1) } else { "" }
        "dLow1%" = if ($null -ne $dLow) { [math]::Round($dLow, 1) } else { "" }
        "Gpu%" = if ($null -ne $gpu) { [math]::Round($gpu, 0) } else { "" }
        "Enc%" = if ($null -ne $enc) { [math]::Round($enc, 0) } else { "" }
        RecFps = if ($null -ne $set.recorderFps) { $set.recorderFps } else { "" }
    }
}

$table | Format-Table -AutoSize | Out-String -Width 250 | Write-Host
$table | ConvertTo-Json -Depth 4 | Set-Content -Path (Join-Path $outDir "summary.json") -Encoding UTF8
$sets | ConvertTo-Json -Depth 6 | Set-Content -Path (Join-Path $outDir "raw.json") -Encoding UTF8
$table
