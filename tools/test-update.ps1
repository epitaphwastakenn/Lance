param(
    [string]$work = '',
    [string]$dist = '',
    [string]$newDist = '',
    [ValidateSet('all', 'success', 'startup', 'fail', 'hash', 'resume', 'ratelimit', 'portable', 'legacy', 'portablelegacy', 'choices', 'redirect', 'nosums', 'tamper', 'ui', 'disabled', 'manual', 'downgrade', 'recording', 'mislabeled', 'reinstall', 'canned', 'race')][string[]]$scenario = @('all'),
    [switch]$keep,
    [string]$failStep = 'trocar',
    [string]$cargoTarget = '',
    [switch]$skipBuild
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot

function full([string]$path) { [IO.Path]::GetFullPath($path).TrimEnd('\') }

function isUnder([string]$child, [string]$parent) {
    if (-not $child -or -not $parent) { return $false }
    $c = (full $child) + '\'
    $p = (full $parent) + '\'
    $c.StartsWith($p, [StringComparison]::OrdinalIgnoreCase)
}

function info([string]$text) { Write-Host "== $text" }

function sha([string]$path) { if (Test-Path -LiteralPath $path -PathType Leaf) { (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() } else { 'absent' } }

function randHex([int]$bytes) { $b = New-Object byte[] $bytes; [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b); ($b | ForEach-Object { $_.ToString('x2') }) -join '' }

function versionOf([string]$exe) {
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { return '' }
    $v = (Get-Item -LiteralPath $exe).VersionInfo.FileVersion
    if ($v -match '^(\d+)\.(\d+)\.(\d+)') { '{0}.{1}.{2}' -f [int]$Matches[1], [int]$Matches[2], [int]$Matches[3] } else { '' }
}

if (-not $dist) { $dist = Join-Path $repo 'dist' }
$dist = full $dist
if ($newDist) { $newDist = full $newDist }
if (-not $work) { $work = Join-Path ([IO.Path]::GetTempPath()) ('lance-upd-' + (randHex 4)) }
$work = full $work
if (-not $cargoTarget) { $cargoTarget = Join-Path $work 'target' }
$cargoTarget = full $cargoTarget

$realPrograms = Join-Path $env:LOCALAPPDATA 'Programs\Lance'
$realRoaming = Join-Path $env:APPDATA 'Lance'
$realLocal = Join-Path $env:LOCALAPPDATA 'Lance'
$realVideos = Join-Path ([Environment]::GetFolderPath('MyVideos')) 'Lance'
foreach ($p in @($realPrograms, $realRoaming, $realLocal, $realVideos, $dist, $newDist, $repo, $env:USERPROFILE) | Where-Object { $_ }) {
    if ((isUnder $p $work) -or (full $p) -eq $work) { throw "refusing to use ${work}: it contains or equals $p" }
}
foreach ($p in @($realPrograms, $realRoaming, $realLocal, $realVideos, $dist, $newDist) | Where-Object { $_ }) { if (isUnder $work $p) { throw "refusing to use ${work}: it is inside $p" } }
if ($work.Length -lt 8) { throw "work folder path too short: $work" }

$marker = Join-Path $work 'lance-update-test.txt'
if ((Test-Path -LiteralPath $work) -and -not (Test-Path -LiteralPath $marker) -and (Get-ChildItem -LiteralPath $work -Force | Select-Object -First 1)) { throw "$work exists, is not empty and was not made by this script" }
New-Item -ItemType Directory -Force $work | Out-Null
$previousTag = if (Test-Path -LiteralPath $marker) { ([IO.File]::ReadAllText($marker)).Trim() } else { '' }
$tag = if ($previousTag -match '^upd[0-9a-f]{6}$') { $previousTag } else { 'upd' + (randHex 3) }
[IO.File]::WriteAllText($marker, $tag)

$testHome = Join-Path $work 'home'
$installDir = Join-Path $testHome 'Programas\Lance'
$portableDir = Join-Path $testHome 'Portatil\Lance'
$updatesDir = Join-Path $testHome 'Local\updates'
$linksDir = Join-Path $testHome 'Atalhos'
$assetsDir = Join-Path $work 'assets'
$oldAssetsDir = Join-Path $work 'assets-old'
$tmpDir = Join-Path $work 'tmp'
$setupCopy = Join-Path $work 'Lance-Setup.exe'
$portFile = Join-Path $work 'port.txt'
$clipFile = Join-Path $testHome 'Videos\Lance\fake.mp4'
$configFile = Join-Path $testHome 'Roaming\config.json'
$coreLog = Join-Path $testHome 'Local\logs\core.log'
$setupLog = Join-Path $tmpDir 'Lance-Setup.log'
$lancectl = Join-Path $cargoTarget 'release\examples\lancectl.exe'
$fakerelease = Join-Path $cargoTarget 'release\examples\fakerelease.exe'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$uninstallRoot = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$testRegName = "LanceTest-$tag"
$uninstallerNames = @('Uninstall Lance.exe', 'Desinstalar Lance.exe')
$portableScripts = @('Uninstall.cmd', 'Desinstalar.cmd')
$desktopName = "LanceTest-$tag"

$envNames = @('LANCE_HOME', 'LANCE_DATA', 'LANCE_SETUP_TEST', 'LANCE_PIPE', 'TEMP', 'TMP', 'LANCE_TEST_OUT', 'LANCE_UPDATE_URL', 'LANCE_UPDATE_DELAY', 'LANCE_UPDATE_INTERVAL', 'LANCE_VERSION_OVERRIDE', 'LANCE_UI_EXE', 'LANCE_SETUP_LAUNCH', 'LANCE_SETUP_FAIL', 'LANCE_SETUP_WAIT')
$savedEnv = @{}
foreach ($n in $envNames) { $savedEnv[$n] = [Environment]::GetEnvironmentVariable($n, 'Process') }

$failures = New-Object 'Collections.Generic.List[string]'
$server = $null
$serverLog = $null

if (-not ('LanceTestDesktop' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;

public static class LanceTestDesktop
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct StartupInfo { public int cb; public string reserved; public string desktop; public string title; public int x, y, width, height, columns, rows, fill, flags; public short show, reserved2; public IntPtr reserved3, stdIn, stdOut, stdErr; }

    [StructLayout(LayoutKind.Sequential)]
    struct ProcessInfo { public IntPtr process, thread; public int pid, tid; }

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "CreateDesktopW")]
    static extern IntPtr createDesktop(string name, IntPtr device, IntPtr mode, int flags, uint access, IntPtr attributes);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true, EntryPoint = "CreateProcessW")]
    static extern bool createProcess(string app, StringBuilder command, IntPtr processAttributes, IntPtr threadAttributes, bool inherit, uint flags, IntPtr env, string cwd, ref StartupInfo si, out ProcessInfo pi);

    [DllImport("kernel32.dll", EntryPoint = "CloseHandle")]
    static extern bool closeHandle(IntPtr handle);

    static IntPtr desk;

    public static int start(string name, string exe, string args, string cwd)
    {
        if (desk == IntPtr.Zero) desk = createDesktop(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
        if (desk == IntPtr.Zero) throw new Win32Exception();
        var si = new StartupInfo { cb = Marshal.SizeOf(typeof(StartupInfo)), desktop = "WinSta0\\" + name };
        ProcessInfo pi;
        if (!createProcess(exe, new StringBuilder("\"" + exe + "\" " + args), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, cwd, ref si, out pi)) throw new Win32Exception();
        closeHandle(pi.thread);
        closeHandle(pi.process);
        return pi.pid;
    }
}
'@
}

function check([bool]$ok, [string]$what, [string]$detail = '') {
    if ($ok) { Write-Host "   ok   $what" }
    else { $line = "$what$(if ($detail) { ": $detail" })"; Write-Host "   FAIL $line" -ForegroundColor Red; $script:failures.Add("[$script:current] $line") }
}

function regText([string]$path, [string]$name = '') {
    if (-not (Test-Path -LiteralPath $path)) { return 'absent' }
    $item = Get-ItemProperty -LiteralPath $path
    if ($name) { $v = $item.PSObject.Properties[$name]; if ($v) { return [string]$v.Value } else { return 'absent' } }
    (@($item.PSObject.Properties | Where-Object { $_.Name -notlike 'PS*' } | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join "`n")
}

function workProcs() { @(Get-Process -ErrorAction SilentlyContinue | Where-Object { try { $_.Path -and (isUnder $_.Path $work) } catch { $false } }) }

function devBuild([string]$path) { @('ui', 'out', 'crates', 'target', 'installer') | Where-Object { isUnder $path (Join-Path $repo $_) } }

function realProcs() { @(Get-Process lance-core, Lance -ErrorAction SilentlyContinue | Where-Object { -not ($_.Path -and ((isUnder $_.Path $work) -or (devBuild $_.Path))) } | ForEach-Object { "$($_.Id) $($_.Path)" } | Sort-Object) }

function snapshot() {
    [ordered]@{
        run = regText $runKey 'Lance'
        uninstall = regText (Join-Path $uninstallRoot 'Lance')
        config = sha (Join-Path $realRoaming 'config.json')
        core = $(if (Test-Path -LiteralPath (Join-Path $realPrograms 'lance-core.exe')) { $i = Get-Item -LiteralPath (Join-Path $realPrograms 'lance-core.exe'); "$(sha $i.FullName) $($i.Length) $($i.LastWriteTimeUtc.Ticks)" } else { 'absent' })
        procs = (realProcs) -join '; '
    }
}

function native([scriptblock]$block) { $saved = $ErrorActionPreference; $ErrorActionPreference = 'Continue'; try { & $block } finally { $ErrorActionPreference = $saved } }

function ctl([string[]]$a) {
    if (-not (Test-Path -LiteralPath $lancectl)) { return [pscustomobject]@{ ok = $false; result = $null; error = 'no lancectl'; code = -1 } }
    $out = native { & $lancectl @a 2>$null }
    $code = $LASTEXITCODE
    $text = @($out | Where-Object { $_ -match '^\s*\{' }) | Select-Object -Last 1
    $obj = $null
    if ($text) { try { $obj = $text | ConvertFrom-Json } catch { $obj = $null } }
    [pscustomobject]@{ ok = [bool]($obj -and $obj.ok -eq $true); result = $(if ($obj) { $obj.result } else { $null }); error = $(if ($obj) { $obj.error } else { $null }); code = $code }
}

function show($value) { if ($null -eq $value) { 'null' } else { $value | ConvertTo-Json -Compress -Depth 6 } }

function waitUpdate([scriptblock]$cond, [int]$seconds, [string]$what) {
    $deadline = (Get-Date).AddSeconds($seconds)
    $last = $null
    while ((Get-Date) -lt $deadline) {
        $r = ctl @('call', 'getUpdate')
        if ($r.ok) { $last = $r.result; if (& $cond $last) { return $last } }
        Start-Sleep -Seconds 1
    }
    throw "timed out after $seconds s waiting for $what; last getUpdate: $(show $last)"
}

function waitPipe([int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $deadline) { if ((ctl @('call', 'getStatus')).ok) { return }; Start-Sleep -Seconds 1 }
    throw "the test core did not answer on $env:LANCE_PIPE within $seconds s"
}

function resultFiles() { @(if (Test-Path -LiteralPath $updatesDir) { Get-ChildItem -LiteralPath $updatesDir -Filter 'result-*.json' -File }) }

function resultNames() { @(resultFiles | ForEach-Object { $_.Name }) }

function newResults([string[]]$known) { @(resultFiles | Where-Object { $known -notcontains $_.Name }) }

function waitResult([string[]]$known, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $deadline) {
        $new = newResults $known
        if ($new) { Start-Sleep -Milliseconds 300; return ([IO.File]::ReadAllText($new[0].FullName) | ConvertFrom-Json) }
        Start-Sleep -Seconds 1
    }
    throw "no new result-*.json in $updatesDir within $seconds s"
}

function fileText([string]$path) {
    if (-not (Test-Path -LiteralPath $path)) { return '' }
    $fs = [IO.File]::Open($path, 'Open', 'Read', 'ReadWrite, Delete')
    try { (New-Object IO.StreamReader($fs)).ReadToEnd() } finally { $fs.Dispose() }
}

function setupRuns() { [regex]::Matches((fileText $setupLog), '==== Lance-Setup \S+ \(/UPDATE').Count }

function coreLogSince([int]$from) { $t = fileText $coreLog; if ($from -le $t.Length) { $t.Substring($from) } else { $t } }

function coreVersion([string]$dir) { $out = native { & (Join-Path $dir 'lance-core.exe') --version 2>$null | Out-String }; ([string]$out).Trim() -replace '^lance-core\s+', '' }

function startHidden([string]$exe, [string]$arguments, [string]$dir) { [LanceTestDesktop]::start($desktopName, $exe, $arguments, $dir) }

function startCore([string]$dir) {
    $exe = Join-Path $dir 'lance-core.exe'
    if (-not (Test-Path -LiteralPath $exe)) { throw "missing $exe" }
    startHidden $exe '--background' $dir | Out-Null
}

function stopCore() {
    if (-not @(workProcs | Where-Object { $_.ProcessName -eq 'lance-core' })) { return }
    ctl @('call', 'shutdown') | Out-Null
    $deadline = (Get-Date).AddSeconds(15)
    while ((Get-Date) -lt $deadline -and @(workProcs | Where-Object { $_.ProcessName -eq 'lance-core' })) { Start-Sleep -Milliseconds 500 }
    $left = @(workProcs | Where-Object { $_.ProcessName -eq 'lance-core' })
    if ($left) { Write-Host "   stopping leftover test cores: $($left.Id -join ', ')"; $left | Stop-Process -Force }
}

function uiProcs([string]$dir) { @(workProcs | Where-Object { $_.ProcessName -eq 'Lance' -and (Split-Path -Parent $_.Path) -eq $dir }) }

function stopUi() {
    $name = 'Local\LanceUiExit-' + ($env:LANCE_PIPE -replace '^\\\\\.\\pipe\\', '' -replace '[^A-Za-z0-9_-]', '_')
    try { $e = [Threading.EventWaitHandle]::OpenExisting($name); [void]$e.Set(); $e.Dispose() } catch { }
    $deadline = (Get-Date).AddSeconds(10)
    while ((Get-Date) -lt $deadline -and @(workProcs | Where-Object { $_.ProcessName -eq 'Lance' })) { Start-Sleep -Milliseconds 500 }
    $left = @(workProcs | Where-Object { $_.ProcessName -eq 'Lance' })
    if ($left) { Write-Host "   stopping leftover test UIs: $($left.Id -join ', ')"; $left | Stop-Process -Force }
}

function waitInstallers([int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $deadline -and @(workProcs | Where-Object { $_.ProcessName -like 'Lance-Setup*' -or $_.ProcessName -like 'Lance-Update*' })) { Start-Sleep -Milliseconds 500 }
}

function startServer([string]$mode, [string]$assets = $assetsDir, [string]$version = $script:target) {
    stopServer
    if (Test-Path -LiteralPath $portFile) { Remove-Item -LiteralPath $portFile -Force }
    $name = if ($mode) { $mode } else { 'normal' }
    $script:serverLog = Join-Path $work "server-$($script:current)-$name.log"
    $a = @('--dir', "`"$assets`"", '--tag', "v$version", '--port', '0', '--portfile', "`"$portFile`"")
    if ($mode) { $a += @('--fail', $mode) }
    $script:server = Start-Process -FilePath $fakerelease -ArgumentList $a -NoNewWindow -PassThru -RedirectStandardOutput $script:serverLog -RedirectStandardError "$($script:serverLog).err"
    $deadline = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $deadline -and -not ((Test-Path -LiteralPath $portFile) -and ([IO.File]::ReadAllText($portFile).Trim() -match '^\d+$'))) { Start-Sleep -Milliseconds 200 }
    $port = if (Test-Path -LiteralPath $portFile) { [IO.File]::ReadAllText($portFile).Trim() } else { '' }
    if ($port -notmatch '^\d+$') { throw 'fakerelease did not write its port' }
    $env:LANCE_UPDATE_URL = "http://127.0.0.1:$port/repos/epitaphwastakenn/Lance"
}

function stopServer() {
    if ($script:server -and -not $script:server.HasExited) { $script:server | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 300 }
    $script:server = $null
    stopCanned
}

$cannedLoop = {
    param($listener, $routes, $log)
    while ($true) {
        try { $client = $listener.AcceptTcpClient() } catch { break }
        try {
            $stream = $client.GetStream()
            $reader = New-Object IO.StreamReader($stream, [Text.Encoding]::ASCII, $false, 4096, $true)
            $parts = "$($reader.ReadLine())" -split ' '
            while ($reader.ReadLine()) { }
            $path = if ($parts.Count -ge 2) { $parts[1] } else { '' }
            [IO.File]::AppendAllText($log, "$($parts[0]) $path`r`n")
            $found = $routes.ContainsKey($path)
            $body = [Text.Encoding]::UTF8.GetBytes($(if ($found) { $routes[$path] } else { '{"message":"Not Found"}' }))
            $head = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 $(if ($found) { '200 OK' } else { '404 Not Found' })`r`nContent-Type: application/json`r`nContent-Length: $($body.Length)`r`nConnection: close`r`n`r`n")
            $stream.Write($head, 0, $head.Length)
            $stream.Write($body, 0, $body.Length)
            $stream.Flush()
        }
        catch { }
        finally { $client.Close() }
    }
}

function startCanned([string]$name) {
    stopServer
    $listener = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    $routes = [hashtable]::Synchronized(@{})
    $script:serverLog = Join-Path $work "server-$($script:current)-$name.log"
    $ps = [PowerShell]::Create()
    [void]$ps.AddScript($cannedLoop).AddArgument($listener).AddArgument($routes).AddArgument($script:serverLog)
    $script:canned = @{ ps = $ps; listener = $listener; async = $ps.BeginInvoke(); routes = $routes }
    $base = "http://127.0.0.1:$($listener.LocalEndpoint.Port)"
    $env:LANCE_UPDATE_URL = "$base/repos/epitaphwastakenn/Lance"
    $base
}

function stopCanned() {
    if (-not $script:canned) { return }
    try { $script:canned.listener.Stop() } catch { }
    try { [void]$script:canned.async.AsyncWaitHandle.WaitOne(3000); $script:canned.ps.Dispose() } catch { }
    $script:canned = $null
}

function serverLines([string]$pattern) { if ($script:serverLog -and (Test-Path -LiteralPath $script:serverLog)) { @(Select-String -LiteralPath $script:serverLog -Pattern $pattern) } else { @() } }

function setupDownloads() { @(serverLines 'GET /cdn/Lance-Setup\.exe').Count }

function linkSet() {
    $sh = New-Object -ComObject WScript.Shell
    @(if (Test-Path -LiteralPath $linksDir) { Get-ChildItem -LiteralPath $linksDir -Recurse -Filter '*.lnk' -File | Sort-Object FullName | ForEach-Object { "$($_.FullName.Substring($linksDir.Length)) -> $($sh.CreateShortcut($_.FullName).TargetPath)" } })
}

function installBaseline([string[]]$extra) {
    $a = @('/S', '/NOLAUNCH') + $extra + @("/D=`"$installDir`"")
    $p = Start-Process -FilePath $setupCopy -ArgumentList $a -PassThru -Wait
    if ($p.ExitCode -ne 0) { throw "baseline install ($($a -join ' ')) failed with code $($p.ExitCode); see $setupLog" }
}

function baselineOk() {
    if ((versionOf (Join-Path $installDir 'Lance.exe')) -ne $script:built) { return $false }
    if (-not (Test-Path -LiteralPath (Join-Path $installDir $uninstallerNames[0]))) { return $false }
    if (Test-Path -LiteralPath (Join-Path $installDir $uninstallerNames[1])) { return $false }
    if ((regText $runKey $testRegName) -ne 'absent') { return $false }
    if ((regText (Join-Path $uninstallRoot $testRegName) 'DisplayVersion') -ne $script:built) { return $false }
    @(linkSet).Count -eq 2
}

function writeConfig([hashtable]$updates = @{ check = $true; auto = $true }, [hashtable]$buffer = @{ enabled = $false }) {
    $cfg = [ordered]@{ version = 2; video = @{ monitorId = '\\.\DISPLAY2' }; buffer = $buffer; audio = @{ tracks = @() }; voice = @{ enabled = $false }; hotkeys = @(); general = @{ startWithWindows = $false; playSounds = $false; language = 'en' }; updates = $updates }
    [IO.File]::WriteAllText($configFile, ($cfg | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
    $script:bufferOn = [bool]$buffer.enabled
}

function resetState() {
    stopUi
    stopCore
    waitInstallers 30
    Remove-Item Env:LANCE_SETUP_FAIL -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $updatesDir) { Remove-Item -LiteralPath $updatesDir -Recurse -Force }
    if (-not (baselineOk)) { info "restoring the $script:built baseline in $installDir"; installBaseline @('/NOAUTOSTART') }
    writeConfig
}

function treeHashes([string]$dir) {
    $map = @{}
    Get-ChildItem -LiteralPath $dir -Recurse -File -Force | ForEach-Object { $map[$_.FullName.Substring($dir.Length)] = sha $_.FullName }
    $map
}

function treeDiff($a, $b) {
    @(@($a.Keys) + @($b.Keys) | Select-Object -Unique | Where-Object { $a[$_] -ne $b[$_] })
}

function configIntact() {
    try { $c = [IO.File]::ReadAllText($configFile) | ConvertFrom-Json } catch { return "unreadable: $($_.Exception.Message)" }
    $bad = @()
    if ($c.buffer.enabled -ne $script:bufferOn) { $bad += 'buffer.enabled' }
    if ($c.voice.enabled -ne $false) { $bad += 'voice.enabled' }
    if (@($c.hotkeys).Count -ne 0) { $bad += 'hotkeys' }
    if ($c.general.startWithWindows -ne $false) { $bad += 'general.startWithWindows' }
    if ($c.general.playSounds -ne $false) { $bad += 'general.playSounds' }
    if ($c.general.language -ne 'en') { $bad += 'general.language' }
    if ($c.video.monitorId -ne '\\.\DISPLAY2') { $bad += 'video.monitorId' }
    if ($c.updates.check -ne $true -or $c.updates.auto -ne $true) { $bad += 'updates' }
    $bad -join ', '
}

function choices() { [pscustomobject]@{ links = linkSet; run = regText $runKey $testRegName; uninstall = regText (Join-Path $uninstallRoot $testRegName) } }

function commonAsserts([string]$dir, [bool]$installed, $before) {
    $links = linkSet
    check ((($links -join "`n") -eq ($before.links -join "`n"))) 'shortcuts unchanged' "before: $($before.links -join ' | '); after: $($links -join ' | ')"
    check (@($links | Where-Object { $_ -notmatch [regex]::Escape($testHome) }).Count -eq 0) 'shortcuts point into the test home' ($links -join ' | ')
    $run = regText $runKey $testRegName
    check ($run -eq $before.run) "Run\$testRegName unchanged ($(if ($run -eq 'absent') { 'absent' } else { 'present' }))" "before: $($before.run); after: $run"
    $key = Join-Path $uninstallRoot $testRegName
    if ($installed) {
        check ((regText $key 'DisplayVersion') -eq $script:target) "Uninstall\$testRegName DisplayVersion is $script:target" (regText $key 'DisplayVersion')
        $u = Join-Path $dir $uninstallerNames[0]
        check (Test-Path -LiteralPath $u) "$($uninstallerNames[0]) present"
        check (-not (Test-Path -LiteralPath (Join-Path $dir $uninstallerNames[1]))) "legacy $($uninstallerNames[1]) absent"
        check ((regText $key 'UninstallString') -eq "`"$u`" /uninstall") 'UninstallString points at the new uninstaller' (regText $key 'UninstallString')
        check ((regText $key 'InstallLocation') -eq $dir) 'InstallLocation unchanged' (regText $key 'InstallLocation')
    }
    else { check ((regText $key) -eq $before.uninstall) "Uninstall\$testRegName unchanged" }
    check (@(if (Test-Path -LiteralPath $updatesDir) { Get-ChildItem -LiteralPath $updatesDir -Filter 'Lance-Setup-*' }).Count -eq 0) 'no Lance-Setup-* left in updates'
    $leftovers = @(Get-ChildItem -LiteralPath (Split-Path -Parent $dir) -Directory -Force | Where-Object { $_.Name -like 'Lance.*' })
    check ($leftovers.Count -eq 0) 'no Lance.* leftovers beside the program folder' ($leftovers.Name -join ', ')
    check (@(Get-ChildItem -LiteralPath $tmpDir -Filter 'Lance-Update-*' -ErrorAction SilentlyContinue).Count -eq 0) 'no Lance-Update-*.exe left in TEMP'
    check ((sha $clipFile) -eq $script:clipHash) 'fake clip unchanged'
    $cfg = configIntact
    check (-not $cfg) 'seeded config sections unchanged' $cfg
}

function expectUpdated([string]$dir) {
    $u = waitUpdate { param($u) $u.current -eq $script:target -and $u.state -ne 'installing' } 90 "the updated core to report $script:target"
    check ($u.current -eq $script:target) "current is $script:target" (show $u)
    check ($u.justUpdatedFrom -eq $script:from) "justUpdatedFrom is $script:from" (show $u)
    check ($u.state -eq 'idle') 'state idle' (show $u)
    $cv = coreVersion $dir
    check ($cv -eq $script:target) "lance-core.exe --version is $script:target" $cv
    $uv = versionOf (Join-Path $dir 'Lance.exe')
    check ($uv -eq $script:target) "Lance.exe FileVersion is $script:target" $uv
}

function installNow([string]$what = 'installUpdate accepted') {
    $known = resultNames
    $r = ctl @('call', 'installUpdate')
    check ($r.ok -and $r.result.accepted -eq $true) $what (show $r)
    waitResult $known 240
}

function scenarioSuccess([string]$dir, [bool]$installed) {
    $before = choices
    startServer ''
    startCore $dir
    $u = waitUpdate { param($u) $u.state -eq 'ready' } 180 'state ready'
    check ($u.latest -eq $script:target) "latest is $script:target" (show $u)
    check ($u.mode -eq $(if ($installed) { 'installed' } else { 'portable' })) 'mode detected' (show $u)
    $res = installNow
    check ($res.code -eq 0) 'installer result code 0' (show $res)
    check ($res.version -eq $script:target -and $res.from -eq $script:built) "result says $script:built -> $script:target" (show $res)
    waitPipe 90
    expectUpdated $dir
    commonAsserts $dir $installed $before
    stopCore
}

function scenarioStartup() {
    writeConfig @{ check = $true; auto = $true } @{ enabled = $true; seconds = 20 }
    $before = choices
    startServer ''
    startCore $installDir
    waitUpdate { param($u) $u.state -eq 'ready' } 180 'state ready' | Out-Null
    stopCore
    $known = resultNames
    $mark = (fileText $coreLog).Length
    startCore $installDir
    $res = waitResult $known 240
    check ($res.code -eq 0) 'startup install result code 0' (show $res)
    waitPipe 90
    expectUpdated $installDir
    $log = coreLogSince $mark
    $applied = $log.IndexOf('this core exits before capture starts')
    $engine = $log.IndexOf('iniciando')
    check ($applied -ge 0) 'core.log names the startup install'
    check ($applied -ge 0 -and $log.Substring(0, $applied) -notmatch 'capture of|wgc on|NVENC|buffer') 'nothing was captured before the startup install (buffer on)' $log.Substring(0, [Math]::Max(0, $applied))
    check ($applied -ge 0 -and $engine -gt $applied -and $log.Substring($applied, $engine - $applied) -notmatch 'bandeja criada|captura|buffer') 'the old core exited before the engine, tray or capture started' $log.Substring(0, [Math]::Min(600, $log.Length))
    commonAsserts $installDir $true $before
    stopCore
}

function scenarioFail() {
    $before = treeHashes $installDir
    $env:LANCE_SETUP_FAIL = $failStep
    startServer ''
    startCore $installDir
    waitUpdate { param($u) $u.state -eq 'ready' } 180 'state ready' | Out-Null
    $res = installNow
    check ($res.code -eq 1) 'installer result code 1' (show $res)
    waitPipe 90
    $u = waitUpdate { param($u) $u.errorCode -eq 'installFailed' -or $u.state -eq 'failed' } 60 'the failure to be reported'
    check ($u.state -eq 'failed') 'state failed' (show $u)
    check ($u.errorCode -eq 'installFailed') 'errorCode installFailed' (show $u)
    check ($u.attempts -eq 1) 'attempts 1' (show $u)
    check ($u.current -eq $script:built) "the old core $script:built is running again" (show $u)
    $diff = @(treeDiff $before (treeHashes $installDir))
    check ($diff.Count -eq 0) 'program folder byte-identical after the failed install' ($diff -join ', ')
    $runs = setupRuns
    $downloads = setupDownloads
    $known = resultNames
    Start-Sleep -Seconds 25
    check ((setupRuns) -eq $runs -and (newResults $known).Count -eq 0) 'no new install attempt in 25 s'
    check ((setupDownloads) -eq $downloads) 'no new download in 25 s' "$downloads -> $(setupDownloads)"

    stopCore
    waitInstallers 30
    $known = resultNames
    startCore $installDir
    waitPipe 60
    Start-Sleep -Seconds 15
    check ((newResults $known).Count -eq 0) 'no startup install within 24 h of a failed one'
    $u = (ctl @('call', 'getUpdate')).result
    check ($u.state -eq 'failed') 'state still failed after restart' (show $u)

    $res = installNow 'manual retry accepted'
    check ($res.code -eq 1) 'manual retry result code 1' (show $res)
    waitPipe 90
    $u = waitUpdate { param($u) $u.errorCode -eq 'installFailed' -or $u.state -eq 'failed' } 60 'the second failure'
    check ($u.attempts -eq 1) 'manual retry resets then counts (attempts 1)' (show $u)

    stopCore
    waitInstallers 30
    Remove-Item Env:LANCE_SETUP_FAIL -ErrorAction SilentlyContinue
    startCore $installDir
    waitPipe 60
    waitUpdate { param($u) $u.canInstall -eq $true } 120 'canInstall' | Out-Null
    $res = installNow 'installUpdate accepted without the simulated failure'
    check ($res.code -eq 0) 'install succeeds once the failure is cleared' (show $res)
    waitPipe 90
    expectUpdated $installDir
    stopCore
}

function scenarioHash() {
    $runs = setupRuns
    startServer 'hash'
    startCore $installDir
    $u = waitUpdate { param($u) $u.errorCode -eq 'checksum' } 240 'errorCode checksum'
    check ($u.state -eq 'failed') 'state failed' (show $u)
    $left = @(if (Test-Path -LiteralPath $updatesDir) { Get-ChildItem -LiteralPath $updatesDir -File | Where-Object { $_.Name -like 'Lance-Setup-*' } })
    check ($left.Count -eq 0) 'no installer or .part left' ($left.Name -join ', ')
    $r = ctl @('call', 'installUpdate')
    Start-Sleep -Seconds 3
    check ((setupRuns) -eq $runs) 'the installer did not run' (show $r)
    stopCore
}

function scenarioResume() {
    startServer 'truncate'
    startCore $installDir
    $u = waitUpdate { param($u) $u.state -eq 'ready' } 240 'state ready after a truncated download'
    check ($u.state -eq 'ready') 'ready after resume'
    $ranges = serverLines '(?i)range:?\s*bytes='
    check ($ranges.Count -eq 1) 'exactly one Range request' "found $($ranges.Count) in $script:serverLog"
    stopCore
}

function scenarioRateLimit() {
    startServer 'ratelimit'
    startCore $installDir
    $u = waitUpdate { param($u) $u.errorCode -eq 'rateLimited' } 60 'errorCode rateLimited'
    check ($u.errorCode -eq 'rateLimited') 'errorCode rateLimited'
    Start-Sleep -Seconds 30
    $hits = serverLines 'releases/latest'
    check ($hits.Count -le 2) 'at most 2 releases/latest requests in 30 s' "found $($hits.Count) in $script:serverLog"
    stopCore
}

function scenarioPortable([bool]$legacy) {
    if (Test-Path -LiteralPath $portableDir) { Remove-Item -LiteralPath $portableDir -Recurse -Force }
    New-Item -ItemType Directory -Force (Split-Path -Parent $portableDir) | Out-Null
    Copy-Item -LiteralPath (Join-Path $dist 'Lance') $portableDir -Recurse
    if ($legacy) {
        Rename-Item -LiteralPath (Join-Path $portableDir 'Uninstall.cmd') 'Desinstalar.cmd'
        Rename-Item -LiteralPath (Join-Path $portableDir 'uninstall.ps1') 'desinstalar.ps1'
    }
    $scripts = @($portableScripts | Where-Object { Test-Path -LiteralPath (Join-Path $portableDir $_) })
    check ($scripts.Count -gt 0) "portable copy has $($scripts -join ', ')"
    scenarioSuccess $portableDir $false
    check (Test-Path -LiteralPath (Join-Path $portableDir 'Uninstall.cmd')) 'Uninstall.cmd present after the update'
    $exes = @($uninstallerNames | Where-Object { Test-Path -LiteralPath (Join-Path $portableDir $_) })
    check ($exes.Count -eq 0) 'no uninstaller exe in the portable copy' ($exes -join ', ')
}

function scenarioLegacy() {
    $key = Join-Path $uninstallRoot $testRegName
    Rename-Item -LiteralPath (Join-Path $installDir $uninstallerNames[0]) $uninstallerNames[1]
    foreach ($n in 'UninstallString', 'QuietUninstallString') { Set-ItemProperty -LiteralPath $key -Name $n -Value ((regText $key $n).Replace($uninstallerNames[0], $uninstallerNames[1])) }
    check ((regText $key 'UninstallString') -match [regex]::Escape($uninstallerNames[1])) 'baseline now looks like a copy with the legacy uninstaller'
    scenarioSuccess $installDir $true
}

function scenarioChoices() {
    installBaseline @('/NODESKTOP')
    $run = regText $runKey $testRegName
    check ($run -ne 'absent' -and $run -match [regex]::Escape((Join-Path $installDir 'lance-core.exe'))) "Run\$testRegName points at the test core" $run
    check (@(linkSet | Where-Object { $_ -match 'Trabalho' }).Count -eq 0) 'no desktop shortcut in the baseline' ((linkSet) -join ' | ')
    scenarioSuccess $installDir $true
}

function scenarioRedirect() {
    $runs = setupRuns
    startServer 'redirect-evil'
    $mark = (fileText $coreLog).Length
    startCore $installDir
    $u = waitUpdate { param($u) $u.errorCode -eq 'network' } 120 'errorCode network'
    check ($u.state -ne 'ready') 'not ready after a blocked redirect' (show $u)
    $log = coreLogSince $mark
    check ($log -match 'blocked redirect to example\.invalid') 'core.log: blocked redirect to example.invalid'
    check (@(serverLines 'GET /cdn/Lance-Setup').Count -eq 0) 'no asset bytes were requested'
    check (@(if (Test-Path -LiteralPath $updatesDir) { Get-ChildItem -LiteralPath $updatesDir -Filter 'Lance-Setup-*' }).Count -eq 0) 'nothing downloaded'
    check ((setupRuns) -eq $runs) 'the installer did not run'
    stopCore
}

function scenarioNoSums() {
    startServer 'missing-sums'
    startCore $installDir
    Start-Sleep -Seconds 12
    $u = (ctl @('call', 'getUpdate')).result
    check ($u.state -eq 'idle' -and -not $u.latest) 'a release without SHA256SUMS.txt is ignored' (show $u)
    check (@(serverLines 'GET /dl/').Count -eq 0) 'no asset was requested'
    stopCore
}

function cannedRelease([bool]$draft, [bool]$prerelease, [string]$setupUrl, [string]$sumsUrl) {
    $setup = Join-Path $assetsDir 'Lance-Setup.exe'
    $assets = @(
        [ordered]@{ name = 'Lance-Setup.exe'; size = (Get-Item -LiteralPath $setup).Length; state = 'uploaded'; browser_download_url = $setupUrl; digest = "sha256:$script:assetSha" },
        [ordered]@{ name = 'SHA256SUMS.txt'; size = 82; state = 'uploaded'; browser_download_url = $sumsUrl; digest = $null }
    )
    $release = [ordered]@{ tag_name = "v$script:target"; name = "Lance $script:target"; draft = $draft; prerelease = $prerelease; body = 'canned'; html_url = "https://github.com/epitaphwastakenn/Lance/releases/tag/v$script:target"; published_at = '2026-12-10T12:00:00Z'; assets = $assets }
    $release | ConvertTo-Json -Depth 5
}

function cannedCase([string]$name, [bool]$draft, [bool]$prerelease, [bool]$evilSetup, [bool]$evilSums) {
    $runs = setupRuns
    $base = startCanned $name
    $evil = 'https://example.invalid/dl'
    $setupUrl = "$(if ($evilSetup) { $evil } else { "$base/dl" })/Lance-Setup.exe"
    $sumsUrl = "$(if ($evilSums) { $evil } else { "$base/dl" })/SHA256SUMS.txt"
    $script:canned.routes['/repos/epitaphwastakenn/Lance/releases/latest'] = cannedRelease $draft $prerelease $setupUrl $sumsUrl
    $script:canned.routes['/dl/SHA256SUMS.txt'] = "$script:assetSha  Lance-Setup.exe`n"
    $mark = (fileText $coreLog).Length
    startCore $installDir
    waitUpdate { param($u) $u.lastCheck -and $u.state -ne 'checking' } 60 "the first check ($name)" | Out-Null
    Start-Sleep -Seconds 12
    $u = (ctl @('call', 'getUpdate')).result
    $log = coreLogSince $mark
    $files = @(if (Test-Path -LiteralPath $updatesDir) { Get-ChildItem -LiteralPath $updatesDir -Filter 'Lance-Setup-*' | ForEach-Object { $_.Name } })
    stopCore
    stopServer
    if (Test-Path -LiteralPath $updatesDir) { Remove-Item -LiteralPath $updatesDir -Recurse -Force }
    check ((setupRuns) -eq $runs) "${name}: the installer did not run"
    check ($files.Count -eq 0) "${name}: nothing downloaded" ($files -join ', ')
    [pscustomobject]@{ update = $u; log = $log }
}

function scenarioCanned() {
    $script:assetSha = sha (Join-Path $assetsDir 'Lance-Setup.exe')
    foreach ($kind in @('prerelease', 'draft')) {
        $c = cannedCase $kind ($kind -eq 'draft') ($kind -eq 'prerelease') $false $false
        check ($c.update.state -eq 'idle' -and -not $c.update.latest) "${kind}: a newer $kind release is ignored" (show $c.update)
        check ($c.log -match "no update \($kind, current $([regex]::Escape($script:from))\)") "${kind}: core.log says why" (($c.log -split "`n" | Where-Object { $_ -match 'check' }) -join ' | ')
        check (@(serverLines 'GET /dl/').Count -eq 0) "${kind}: no asset was requested"
    }
    $c = cannedCase 'evilsetup' $false $false $true $false
    check ($c.update.latest -eq $script:target -and $c.update.state -ne 'ready' -and -not $c.update.downloaded) 'evilsetup: release seen, download refused' (show $c.update)
    check ($c.log -match 'host example\.invalid not allowed') 'evilsetup: core.log: host example.invalid not allowed' (($c.log -split "`n" | Where-Object { $_ -match 'download|blocked' }) -join ' | ')
    $c = cannedCase 'evilsums' $false $false $false $true
    check (-not $c.update.latest -and $c.update.errorCode -eq 'network') 'evilsums: a SHA256SUMS.txt on another host is refused' (show $c.update)
    check ($c.log -match 'host example\.invalid not allowed') 'evilsums: core.log: host example.invalid not allowed' (($c.log -split "`n" | Where-Object { $_ -match 'check' }) -join ' | ')
}

function scenarioRace() {
    startServer ''
    startCore $installDir
    waitUpdate { param($u) $u.state -eq 'ready' } 180 'state ready' | Out-Null
    $known = resultNames
    $setupMark = (fileText $setupLog).Length
    $r = ctl @('call', 'installUpdate')
    check ($r.ok) 'installUpdate accepted' (show $r)
    $deadline = (Get-Date).AddSeconds(60)
    while ((Get-Date) -lt $deadline -and (fileText $setupLog).Substring($setupMark) -notmatch 'pacote verificado') { Start-Sleep -Milliseconds 200 }
    Start-Sleep -Seconds 1
    startCore $installDir
    $res = waitResult $known 240
    waitPipe 90
    Start-Sleep -Seconds 8
    $u = (ctl @('call', 'getUpdate')).result
    check ($u.state -ne 'installing') 'a core started during the install is not stuck in installing' (show $u)
    check ($res.code -eq 0 -and $u.current -eq $script:target) 'the install still succeeds when Lance is started during it' "result $(show $res); $(show $u)"
    $setup = (fileText $setupLog).Substring($setupMark)
    Write-Host "   setup log: $((($setup -split "`n") | Where-Object { $_ -match 'ERRO|tentando|desfeita|resultado|relan' } | Select-Object -First 6) -join ' | ')"
    stopCore
}

function scenarioTamper() {
    $runs = setupRuns
    startServer ''
    $mark = (fileText $coreLog).Length
    startCore $installDir
    waitUpdate { param($u) $u.state -eq 'ready' } 180 'state ready' | Out-Null
    $file = Join-Path $updatesDir "Lance-Setup-$script:target.exe"
    check (Test-Path -LiteralPath $file) "downloaded $file"
    $downloads = setupDownloads
    $fs = [IO.File]::Open($file, 'Open', 'ReadWrite', 'ReadWrite')
    try { $fs.Position = 1MB; $b = $fs.ReadByte(); $fs.Position = 1MB; $fs.WriteByte($b -bxor 0xff) } finally { $fs.Dispose() }
    $known = resultNames
    $r = ctl @('call', 'installUpdate')
    check ($r.ok) 'installUpdate on the tampered file answered' (show $r)
    $u = waitUpdate { param($u) $u.state -eq 'ready' -and (setupDownloads) -gt $downloads } 240 'a fresh download after the tampered file was rejected'
    check ((coreLogSince $mark) -match 'failed verification') 'core.log: the tampered installer failed verification'
    check ((setupRuns) -eq $runs -and (newResults $known).Count -eq 0) 'the tampered installer never ran'
    $res = installNow 'installUpdate accepted after the fresh download'
    check ($res.code -eq 0) 'installer result code 0' (show $res)
    waitPipe 90
    expectUpdated $installDir
    stopCore
}

function scenarioUi() {
    Remove-Item Env:LANCE_UI_EXE -ErrorAction SilentlyContinue
    try {
        $before = choices
        startServer ''
        startCore $installDir
        waitUpdate { param($u) $u.state -eq 'ready' } 180 'state ready' | Out-Null
        stopCore
        $known = resultNames
        $mark = (fileText $coreLog).Length
        $setupMark = (fileText $setupLog).Length
        $uiPid = startHidden (Join-Path $installDir 'Lance.exe') '' $installDir
        waitPipe 60
        Start-Sleep -Seconds 10
        check (@(uiProcs $installDir).Count -eq 1) 'the UI runs from the program folder' "pid $uiPid"
        $u = (ctl @('call', 'getUpdate')).result
        check ((newResults $known).Count -eq 0 -and $u.state -eq 'ready') 'a core started by the UI does not install at startup' (show $u)
        $res = installNow
        check ($res.code -eq 0) 'installer result code 0' (show $res)
        check ((coreLogSince $mark) -match 'relaunch ui: true') 'core.log: relaunch ui: true'
        waitPipe 90
        expectUpdated $installDir
        $deadline = (Get-Date).AddSeconds(30)
        while ((Get-Date) -lt $deadline -and -not @(uiProcs $installDir | Where-Object { $_.Id -ne $uiPid })) { Start-Sleep -Seconds 1 }
        $ui = @(uiProcs $installDir | Where-Object { $_.Id -ne $uiPid })
        check ($ui.Count -eq 1) 'the UI was reopened from the program folder' (($ui | ForEach-Object { "$($_.Id) $($_.Path)" }) -join ', ')
        check (-not (Get-Process -Id $uiPid -ErrorAction SilentlyContinue)) 'the old UI exited'
        $setup = (fileText $setupLog).Substring($setupMark)
        check ($setup -notmatch 'fechando a janela|encerrado \S+ \S+: pid') 'the UI closed by itself (no WM_CLOSE, no forced kill)' (($setup -split "`n" | Where-Object { $_ -match 'janela|encerrado|interface' }) -join ' | ')
        commonAsserts $installDir $true $before
    }
    finally {
        stopUi
        $env:LANCE_UI_EXE = Join-Path $env:WINDIR 'System32\rundll32.exe'
        stopCore
    }
}

function scenarioRecording() {
    writeConfig @{ check = $true; auto = $true } @{ enabled = $true; seconds = 20 }
    $env:LANCE_UPDATE_DELAY = '20'
    try {
        $runs = setupRuns
        startServer ''
        startCore $installDir
        waitPipe 60
        $r = ctl @('call', 'startRecording')
        check ($r.ok) 'recording started on the test monitor' (show $r)
        Start-Sleep -Seconds 35
        $u = (ctl @('call', 'getUpdate')).result
        check ($u.blockedBy -eq 'recording' -and $u.state -eq 'available' -and -not $u.canInstall) 'download paused while recording (available, blockedBy recording)' (show $u)
        check (@(serverLines 'GET /cdn/Lance-Setup').Count -eq 0) 'no installer bytes downloaded while recording'
        $i = ctl @('call', 'installUpdate')
        check (-not $i.ok) 'installUpdate refused while recording' (show $i)
        $s = ctl @('call', 'stopRecording')
        check ($s.ok) 'recording stopped and saved' (show $s)
        waitUpdate { param($u) $u.state -eq 'ready' } 240 'state ready after the recording' | Out-Null
        $r = ctl @('call', 'startRecording')
        check ($r.ok) 'second recording started' (show $r)
        $i = ctl @('call', 'installUpdate')
        check (-not $i.ok) 'installUpdate refused while recording (ready)' (show $i)
        $u = (ctl @('call', 'getUpdate')).result
        check ($u.blockedBy -eq 'recording' -and -not $u.canInstall) 'ready but blocked by the recording' (show $u)
        check ((setupRuns) -eq $runs) 'the installer did not run while recording'
        $s = ctl @('call', 'stopRecording')
        check ($s.ok) 'second recording stopped and saved' (show $s)
        $res = installNow 'installUpdate accepted after the recording'
        check ($res.code -eq 0) 'installer result code 0' (show $res)
        waitPipe 90
        expectUpdated $installDir
        $saved = @(Get-ChildItem -LiteralPath (Join-Path $testHome 'Videos\Lance') -Recurse -File | Where-Object { $_.FullName -ne $clipFile })
        check ($saved.Count -ge 2) 'both recordings are still on disk after the update' (($saved.Name) -join ', ')
        stopCore
    }
    finally { $env:LANCE_UPDATE_DELAY = '1' }
}

function scenarioMislabeled() {
    if (-not $newDist) { check $false 'mislabeled needs -newDist'; return }
    startServer '' $oldAssetsDir
    $mark = (fileText $coreLog).Length
    startCore $installDir
    waitUpdate { param($u) $u.state -eq 'ready' } 180 'state ready' | Out-Null
    $res = installNow
    check ($res.code -ne 0 -or $res.version -ne $script:target) "the installer reports what it installed ($($res.version))" (show $res)
    waitPipe 90
    $u = waitUpdate { param($u) $u.state -ne 'installing' -and $u.state -ne 'checking' } 60 'the reconcile'
    check ($u.current -eq $script:built) "still $script:built (the release payload is $script:built)" (show $u)
    check ($u.justUpdatedFrom -eq '') 'not reported as updated' (show $u)
    $line = @((coreLogSince $mark) -split "`n" | Where-Object { $_ -match 'reconcile' }) -join ' | '
    check ($line -notmatch "updated $([regex]::Escape($script:built)) -> $([regex]::Escape($script:target))") "core.log does not claim $script:built -> $script:target" $line
    $downloads = setupDownloads
    $deadline = (Get-Date).AddSeconds(120)
    while ((Get-Date) -lt $deadline -and (ctl @('call', 'getUpdate')).result.state -ne 'ready') { Start-Sleep -Seconds 2 }
    $u = (ctl @('call', 'getUpdate')).result
    check ($u.state -ne 'ready' -and (setupDownloads) -eq $downloads) 'the mislabeled release is not downloaded and offered again' "$((setupDownloads) - $downloads) new download(s); $(show $u)"
    stopCore
    $known = resultNames
    startCore $installDir
    Start-Sleep -Seconds 20
    check ((newResults $known).Count -eq 0) 'no reinstall of the same mislabeled release at the next start' ((newResults $known).Name -join ', ')
    waitInstallers 120
    waitPipe 90
    stopCore
}

function scenarioDowngrade() {
    if (-not $newDist) { check $false 'downgrade needs -newDist'; return }
    $p = Start-Process -FilePath (Join-Path $newDist 'Lance-Setup.exe') -ArgumentList '/S', '/NOLAUNCH', '/NOAUTOSTART', "/D=`"$installDir`"" -PassThru -Wait
    check ($p.ExitCode -eq 0) "$script:target installed by hand over the baseline" "code $($p.ExitCode)"
    $tree = treeHashes $installDir
    $env:LANCE_VERSION_OVERRIDE = '0.0.1'
    try {
        startServer '' $oldAssetsDir $script:built
        startCore $installDir
        waitUpdate { param($u) $u.state -eq 'ready' -and $u.latest -eq $script:built } 180 "state ready for $script:built" | Out-Null
        $res = installNow
        check ($res.code -eq 5) 'the installer refuses the downgrade (code 5)' (show $res)
        waitPipe 90
        $u = waitUpdate { param($u) $u.state -ne 'installing' } 60 'the reconcile'
        check ($u.current -eq $script:target -and $u.state -eq 'idle' -and -not $u.canInstall) "the $script:target core runs again and offers nothing" (show $u)
        $diff = @(treeDiff $tree (treeHashes $installDir))
        check ($diff.Count -eq 0) 'program folder unchanged' ($diff -join ', ')
        check ((regText (Join-Path $uninstallRoot $testRegName) 'DisplayVersion') -eq $script:target) "DisplayVersion still $script:target"
    }
    finally { Remove-Item Env:LANCE_VERSION_OVERRIDE -ErrorAction SilentlyContinue }
    stopCore
}

function scenarioReinstall() {
    if (-not $newDist) { check $false 'reinstall needs -newDist'; return }
    $env:LANCE_SETUP_FAIL = $failStep
    startServer ''
    startCore $installDir
    waitUpdate { param($u) $u.state -eq 'ready' } 180 'state ready' | Out-Null
    $res = installNow
    check ($res.code -eq 1) 'simulated failure (code 1)' (show $res)
    waitPipe 90
    waitUpdate { param($u) $u.errorCode -eq 'installFailed' } 60 'the failure' | Out-Null
    stopCore
    waitInstallers 30
    Remove-Item Env:LANCE_SETUP_FAIL -ErrorAction SilentlyContinue
    $p = Start-Process -FilePath (Join-Path $newDist 'Lance-Setup.exe') -ArgumentList '/S', '/NOLAUNCH', '/NOAUTOSTART', "/D=`"$installDir`"" -PassThru -Wait
    check ($p.ExitCode -eq 0) "$script:target installed by hand after the failed update" "code $($p.ExitCode)"
    $env:LANCE_UPDATE_DELAY = '30'
    try {
        startCore $installDir
        waitPipe 60
        $u = (ctl @('call', 'getUpdate')).result
        check ($u.current -eq $script:target) "the core is $script:target" (show $u)
        check ($u.state -eq 'idle' -and -not $u.canInstall) "nothing is offered for the installed $script:target" (show $u)
        $first = $u.lastCheck
        waitUpdate { param($u) $u.lastCheck -and $u.lastCheck -ne $first } 90 "a check by the $script:target core" | Out-Null
        Start-Sleep -Seconds 3
        $u = (ctl @('call', 'getUpdate')).result
        check ($u.state -eq 'idle' -and -not $u.canInstall) "idle after the first check by $script:target" (show $u)
        $left = @(Get-ChildItem -LiteralPath $updatesDir -Filter 'Lance-Setup-*' -ErrorAction SilentlyContinue)
        check ($left.Count -eq 0) 'the installer of the installed version is not kept after that check' ($left.Name -join ', ')
        stopCore
        startCore $installDir
        waitPipe 60
        Start-Sleep -Seconds 3
        $left = @(Get-ChildItem -LiteralPath $updatesDir -Filter 'Lance-Setup-*' -ErrorAction SilentlyContinue)
        check ($left.Count -eq 0) 'the installer of the installed version is not kept after a restart' ($left.Name -join ', ')
        $state = fileText (Join-Path $updatesDir 'state.json')
        check ($state -notmatch '"downloaded"\s*:\s*\{') 'state.json forgets the download of the installed version' (($state -split "`n" | Where-Object { $_ -match 'downloaded|"version"' }) -join ' ')
    }
    finally { $env:LANCE_UPDATE_DELAY = '1' }
    stopCore
}

function scenarioDisabled() {
    writeConfig @{ check = $false; auto = $true }
    startServer ''
    startCore $installDir
    waitPipe 60
    Start-Sleep -Seconds 15
    $u = (ctl @('call', 'getUpdate')).result
    check ($u.state -eq 'disabled') 'state disabled' (show $u)
    check (@(serverLines 'GET ').Count -eq 0) 'no request reached the server' "$(@(serverLines 'GET ').Count) requests"
    $r = ctl @('call', 'installUpdate')
    check (-not $r.ok) 'installUpdate refused while updates are off' (show $r)
    stopCore
}

function scenarioManual() {
    writeConfig @{ check = $true; auto = $false }
    startServer ''
    startCore $installDir
    $u = waitUpdate { param($u) $u.state -eq 'available' } 60 'state available'
    Start-Sleep -Seconds 12
    check (@(serverLines 'GET /cdn/Lance-Setup').Count -eq 0) 'no background download with auto off'
    check ($u.canInstall) 'canInstall while available' (show $u)
    $res = installNow 'installUpdate from available accepted'
    check ($res.code -eq 0) 'downloaded and installed on demand (code 0)' (show $res)
    waitPipe 90
    expectUpdated $installDir
    stopCore
}

function cleanup([bool]$final) {
    info 'cleanup'
    try { stopUi } catch { }
    if (@(workProcs | Where-Object { $_.ProcessName -eq 'lance-core' })) { try { ctl @('call', 'shutdown') | Out-Null } catch { } }
    $deadline = (Get-Date).AddSeconds(15)
    while ((Get-Date) -lt $deadline -and @(workProcs | Where-Object { $_.ProcessName -eq 'lance-core' -or $_.ProcessName -like 'Lance-Setup*' })) { Start-Sleep -Milliseconds 500 }
    stopServer
    $left = workProcs
    if ($left) { Write-Host "   killing test processes: $(($left | ForEach-Object { "$($_.ProcessName) $($_.Id)" }) -join ', ')"; $left | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Seconds 1 }
    foreach ($n in $uninstallerNames) {
        $u = Join-Path $installDir $n
        if (Test-Path -LiteralPath $u) {
            $p = Start-Process -FilePath $u -ArgumentList '/UNINSTALL', '/S', '/DELETECONFIG' -PassThru
            if (-not $p.WaitForExit(120000)) { $p | Stop-Process -Force; Write-Host '   the test uninstaller did not finish in 120 s' }
            $deadline = (Get-Date).AddSeconds(60)
            while ((Get-Date) -lt $deadline -and @(workProcs)) { Start-Sleep -Milliseconds 500 }
            break
        }
    }
    $left = workProcs
    if ($left) { $left | Stop-Process -Force -ErrorAction SilentlyContinue }
    if ($script:tag) {
        Remove-ItemProperty -Path $runKey -Name "LanceTest-$script:tag" -ErrorAction SilentlyContinue
        $k = Join-Path $uninstallRoot "LanceTest-$script:tag"
        if (Test-Path -LiteralPath $k) { Remove-Item -LiteralPath $k -Recurse -Force }
    }
    if ($final -and -not $keep) {
        foreach ($n in $envNames) { if ($script:savedEnv[$n]) { Set-Item "env:$n" $script:savedEnv[$n] } else { Remove-Item "env:$n" -ErrorAction SilentlyContinue } }
        Start-Sleep -Seconds 1
        if (Test-Path -LiteralPath $marker) { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }
        if (Test-Path -LiteralPath $work) { Write-Host "   could not delete all of $work" }
    }
}

$current = 'setup'
$before = $null
try {
    info "work folder $work (tag $tag)"
    $env:LANCE_HOME = $testHome
    $env:LANCE_DATA = Join-Path $testHome 'Local'
    $env:LANCE_SETUP_TEST = $tag
    $env:LANCE_PIPE = "\\.\pipe\lance-test-$tag"
    if ($previousTag) { cleanup $false }

    $before = snapshot
    $mine = workProcs
    if ($mine) { throw "processes already run from ${work}: $($mine.Id -join ', ')" }

    if (-not (Test-Path -LiteralPath (Join-Path $dist 'Lance-Setup.exe'))) { throw "missing $dist\Lance-Setup.exe (run tools/package.ps1 -installer)" }
    $built = versionOf (Join-Path $dist 'Lance\Lance.exe')
    if (-not $built) { throw "$dist\Lance\Lance.exe has no usable FileVersion" }
    if ($newDist) {
        if (-not (Test-Path -LiteralPath (Join-Path $newDist 'Lance-Setup.exe'))) { throw "missing $newDist\Lance-Setup.exe" }
        $target = versionOf (Join-Path $newDist 'Lance\Lance.exe')
        if (-not $target -or [version]$target -le [version]$built) { throw "the -newDist version ($target) must be greater than $built" }
        $from = $built
    }
    else {
        $target = $built
        $from = '0.0.1'
    }
    info "installed version $built, release version $target, reported as updated from $from"

    if (-not $skipBuild -or -not (Test-Path -LiteralPath $lancectl) -or -not (Test-Path -LiteralPath $fakerelease)) {
        info "building lancectl and fakerelease (CARGO_TARGET_DIR $cargoTarget)"
        $savedTarget = $env:CARGO_TARGET_DIR
        $env:CARGO_TARGET_DIR = $cargoTarget
        Push-Location $repo
        try { native { cargo build --release --locked -p lance-core --example lancectl --example fakerelease } } finally { Pop-Location; $env:CARGO_TARGET_DIR = $savedTarget }
        if ($LASTEXITCODE -ne 0) { throw 'cargo build of the test tools failed' }
    }

    New-Item -ItemType Directory -Force $tmpDir, $assetsDir, $oldAssetsDir, (Join-Path $work 'out'), (Split-Path -Parent $clipFile), (Split-Path -Parent $configFile) | Out-Null
    Copy-Item -LiteralPath (Join-Path $dist 'Lance-Setup.exe') $setupCopy -Force
    Copy-Item -LiteralPath (Join-Path $(if ($newDist) { $newDist } else { $dist }) 'Lance-Setup.exe') (Join-Path $assetsDir 'Lance-Setup.exe') -Force
    Copy-Item -LiteralPath (Join-Path $dist 'Lance-Setup.exe') (Join-Path $oldAssetsDir 'Lance-Setup.exe') -Force

    $env:TEMP = $tmpDir
    $env:TMP = $tmpDir
    $env:LANCE_TEST_OUT = Join-Path $work 'out'
    $env:LANCE_UPDATE_DELAY = '1'
    $env:LANCE_UPDATE_INTERVAL = '5'
    if ($newDist) { Remove-Item Env:LANCE_VERSION_OVERRIDE -ErrorAction SilentlyContinue } else { $env:LANCE_VERSION_OVERRIDE = '0.0.1' }
    $env:LANCE_UI_EXE = Join-Path $env:WINDIR 'System32\rundll32.exe'
    $env:LANCE_SETUP_LAUNCH = '1'
    Remove-Item Env:LANCE_SETUP_FAIL, Env:LANCE_SETUP_WAIT -ErrorAction SilentlyContinue

    if (-not (Test-Path -LiteralPath (Join-Path $installDir 'lance-core.exe'))) {
        info "baseline install into $installDir"
        installBaseline @('/NOAUTOSTART')
    }
    writeConfig
    if (-not (Test-Path -LiteralPath $clipFile)) { $b = New-Object byte[] 1MB; [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b); [IO.File]::WriteAllBytes($clipFile, $b) }
    $clipHash = sha $clipFile
    check ((regText $runKey $testRegName) -eq 'absent') "baseline has no Run\$testRegName"

    $list = if ($scenario -contains 'all') { @('success', 'startup', 'fail', 'hash', 'resume', 'ratelimit', 'portable', 'portablelegacy', 'legacy', 'choices', 'redirect', 'nosums', 'canned', 'tamper', 'ui', 'disabled', 'manual') + @(if ($newDist) { 'downgrade' }) } else { @($scenario) }
    foreach ($s in $list) {
        $current = $s
        info "scenario $s"
        try {
            resetState
            switch ($s) {
                'success' { scenarioSuccess $installDir $true }
                'startup' { scenarioStartup }
                'fail' { scenarioFail }
                'hash' { scenarioHash }
                'resume' { scenarioResume }
                'ratelimit' { scenarioRateLimit }
                'portable' { scenarioPortable $false }
                'portablelegacy' { scenarioPortable $true }
                'legacy' { scenarioLegacy }
                'choices' { scenarioChoices }
                'redirect' { scenarioRedirect }
                'nosums' { scenarioNoSums }
                'canned' { scenarioCanned }
                'race' { scenarioRace }
                'tamper' { scenarioTamper }
                'ui' { scenarioUi }
                'recording' { scenarioRecording }
                'mislabeled' { scenarioMislabeled }
                'downgrade' { scenarioDowngrade }
                'reinstall' { scenarioReinstall }
                'disabled' { scenarioDisabled }
                'manual' { scenarioManual }
            }
        }
        catch { check $false 'scenario finished' $_.Exception.Message }
        finally { try { stopUi; stopCore; stopServer } catch { } }
    }
}
catch {
    check $false 'test run' $_.Exception.Message
}
finally {
    $current = 'cleanup'
    try { cleanup $true } catch { check $false 'cleanup' $_.Exception.Message }
    if ($before) {
        $after = snapshot
        foreach ($k in $before.Keys) { check ($before[$k] -eq $after[$k]) "real $k untouched" "before: $($before[$k]); after: $($after[$k])" }
    }
}

Write-Host ''
if ($failures.Count) {
    Write-Host "FAILED: $($failures.Count) check(s)" -ForegroundColor Red
    $failures | ForEach-Object { Write-Host "   $_" -ForegroundColor Red }
    exit 1
}
Write-Host 'all checks passed'
exit 0
