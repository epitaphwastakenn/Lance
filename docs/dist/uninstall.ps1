param([switch]$yes, [switch]$deleteClips, [switch]$keepConfig, [string]$language = '')

$ErrorActionPreference = 'Stop'
$appDir = [IO.Path]::GetFullPath($PSScriptRoot).TrimEnd('\')
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$runName = 'Lance'

$t = @{
    en = @{
        running = 'Lance is open. Close it from the tray icon (Exit) and run this script again.'
        readFailed = 'Warning: could not read {0} ({1}).'
        title = 'Remove Lance data'
        willDelete = 'Will be deleted:'
        runOurs = '   start with Windows (HKCU\...\Run\{0} = {1})'
        runOther = '   (start with Windows points to another copy and is kept: {0})'
        localData = '   replay buffer, logs, thumbnails, cache and downloaded updates: {0}'
        uiData = '   interface data: {0}'
        bufferChunks = '   buffer chunks (lance-*.chunk) in {0}'
        settings = 'Settings: {0}'
        clips = 'Clips: {0}'
        recordings = 'Recordings: {0}'
        proceed = 'Continue?'
        nothing = 'Nothing was deleted.'
        askConfig = 'Also delete the settings ({0})?'
        askClips = 'Also delete Lance clips, recordings and exports? They do not go to the Recycle Bin'
        runRemoved = '   removed: start with Windows'
        chunksDeleted = '   deleted {0} buffer chunks in {1}'
        clipsDeleted = '   deleted {0} clip, recording and export files'
        skipped = '   skipped (protected folder): {0}'
        deleted = '   deleted: {0}'
        emptyRemoved = '   empty folder removed: {0}'
        done = 'Done. To finish, delete the folder {0}'
        yesNo = '(Y/n)'
        noYes = '(y/N)'
    }
    'pt-BR' = @{
        running = 'O Lance está aberto. Feche-o pelo ícone na bandeja (Sair) e rode este script de novo.'
        readFailed = 'Aviso: não consegui ler {0} ({1}).'
        title = 'Remover os dados do Lance'
        willDelete = 'Será apagado:'
        runOurs = '   inicialização com o Windows (HKCU\...\Run\{0} = {1})'
        runOther = '   (a inicialização com o Windows aponta para outra cópia e fica: {0})'
        localData = '   buffer de replay, logs, miniaturas, cache e atualizações baixadas: {0}'
        uiData = '   dados da interface: {0}'
        bufferChunks = '   blocos do buffer (lance-*.chunk) em {0}'
        settings = 'Configurações: {0}'
        clips = 'Clipes: {0}'
        recordings = 'Gravações: {0}'
        proceed = 'Continuar?'
        nothing = 'Nada foi apagado.'
        askConfig = 'Apagar também as configurações ({0})?'
        askClips = 'Apagar também os clipes, gravações e exportações do Lance? Eles não vão para a Lixeira'
        runRemoved = '   removido: inicialização com o Windows'
        chunksDeleted = '   apagados {0} blocos do buffer em {1}'
        clipsDeleted = '   apagados {0} arquivos de clipes, gravações e exportações'
        skipped = '   ignorado (pasta protegida): {0}'
        deleted = '   apagado: {0}'
        emptyRemoved = '   pasta vazia removida: {0}'
        done = 'Pronto. Para terminar, apague a pasta {0}'
        yesNo = '(S/n)'
        noYes = '(s/N)'
    }
}

function envDir([string]$name) { $v = [Environment]::GetEnvironmentVariable($name); if ($v) { [IO.Path]::GetFullPath($v).TrimEnd('\') } else { $null } }

function say([string]$key) { $text = $script:msg[$key]; if ($args.Count) { $text -f $args } else { $text } }

function isSafeDir([string]$path) {
    if (-not $path) { return $false }
    $full = [IO.Path]::GetFullPath($path).TrimEnd('\')
    $blocked = @($env:USERPROFILE, $env:APPDATA, $env:LOCALAPPDATA, $env:SystemRoot, [Environment]::GetFolderPath('MyVideos'), [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('MyDocuments'), $appDir) | Where-Object { $_ } | ForEach-Object { [IO.Path]::GetFullPath($_).TrimEnd('\') }
    $full.Length -gt 3 -and $full -notin $blocked
}

function ask([string]$question, [bool]$default) {
    if ($yes) { return $default }
    $hint = if ($default) { say yesNo } else { say noYes }
    $answer = Read-Host "$question $hint"
    if (-not $answer) { return $default }
    $first = $answer.Trim().ToLowerInvariant()
    $first.StartsWith('y') -or $first.StartsWith('s')
}

function removeTree([string]$path) {
    if (-not (Test-Path -LiteralPath $path)) { return }
    if (-not (isSafeDir $path)) { Write-Host (say skipped $path); return }
    Remove-Item -LiteralPath $path -Recurse -Force
    Write-Host (say deleted $path)
}

function removeFiles([string]$dir, [string[]]$patterns) {
    if (-not $dir -or -not (Test-Path -LiteralPath $dir -PathType Container)) { return 0 }
    $files = foreach ($p in $patterns) { Get-ChildItem -LiteralPath $dir -File -Filter $p -Force -ErrorAction SilentlyContinue }
    $count = 0
    foreach ($f in $files | Sort-Object FullName -Unique) { Remove-Item -LiteralPath $f.FullName -Force; $count++ }
    $count
}

function removeIfEmpty([string]$dir) {
    if ($dir -and (Test-Path -LiteralPath $dir -PathType Container) -and -not (Get-ChildItem -LiteralPath $dir -Force | Select-Object -First 1)) { Remove-Item -LiteralPath $dir -Force; Write-Host (say emptyRemoved $dir) }
}

function runTarget([string]$command) {
    if (-not $command) { return $null }
    $m = [regex]::Match($command, '^\s*"([^"]+)"|^\s*(\S+)')
    if (-not $m.Success) { return $null }
    if ($m.Groups[1].Success) { $m.Groups[1].Value } else { $m.Groups[2].Value }
}

function pickLanguage($config) {
    if ($language) { return $(if ($language -like 'pt*') { 'pt-BR' } else { 'en' }) }
    $fileVersion = if ($config -and $config.version) { [int]$config.version } else { 1 }
    if ($fileVersion -ge 2 -and $config.general -and $config.general.language) { return $(if ([string]$config.general.language -like 'pt*') { 'pt-BR' } else { 'en' }) }
    if ((Get-UICulture).Name -like 'pt*') { 'pt-BR' } else { 'en' }
}

$lanceHome = envDir 'LANCE_HOME'
$roaming = if ($lanceHome) { Join-Path $lanceHome 'Roaming' } else { Join-Path $env:APPDATA 'Lance' }
$local = if ($lanceHome) { Join-Path $lanceHome 'Local' } else { Join-Path $env:LOCALAPPDATA 'Lance' }
$uiData = if (envDir 'LANCE_DATA') { envDir 'LANCE_DATA' } else { Join-Path $env:LOCALAPPDATA 'Lance' }
$videos = if ($lanceHome) { Join-Path $lanceHome 'Videos' } else { [Environment]::GetFolderPath('MyVideos') }
$configPath = Join-Path $roaming 'config.json'

$config = $null
$readError = $null
if (Test-Path -LiteralPath $configPath) { try { $config = Get-Content -LiteralPath $configPath -Raw -Encoding utf8 | ConvertFrom-Json } catch { $readError = $_.Exception.Message } }
$script:msg = $t[(pickLanguage $config)]

$mine = Get-Process lance-core, Lance -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($appDir + '\', [StringComparison]::OrdinalIgnoreCase) }
$cores = if ($lanceHome) { @() } else { Get-Process lance-core -ErrorAction SilentlyContinue }
$uis = if (envDir 'LANCE_DATA') { @() } else { Get-Process Lance -ErrorAction SilentlyContinue }
if ($mine -or $cores -or $uis) {
    Write-Host (say running) -ForegroundColor Yellow
    exit 1
}
if ($readError) { Write-Host (say readFailed $configPath $readError) }

function firstExisting([string]$base, [string[]]$names) {
    $dirs = @($names | ForEach-Object { Join-Path $base $_ })
    $found = @($dirs | Where-Object { Test-Path -LiteralPath $_ -PathType Container })
    if ($found) { $found } else { @($dirs[-1]) }
}

$bufferDir = if ($config -and $config.buffer -and $config.buffer.directory) { $config.buffer.directory } else { $null }
$clipsDir = if ($config -and $config.output -and $config.output.clipsDirectory) { $config.output.clipsDirectory } else { Join-Path $videos 'Lance' }
$recordingsDirs = if ($config -and $config.output -and $config.output.recordingsDirectory) { @($config.output.recordingsDirectory) } else { firstExisting $clipsDir @('Gravacoes', 'Recordings') }
$exportsDirs = firstExisting $clipsDir @('Exportados', 'Exports')

$testTag = ([string]$env:LANCE_SETUP_TEST).Trim() -replace '[^A-Za-z0-9_-]', ''
if ($testTag.Length -gt 32) { $testTag = $testTag.Substring(0, 32) }
if ($testTag) { $runName = "LanceTest-$testTag" }
$runValue = if ($lanceHome -and -not $testTag) { $null } else { (Get-ItemProperty -Path $runKey -Name $runName -ErrorAction SilentlyContinue).$runName }
$runExe = runTarget $runValue
$runIsOurs = $false
if ($runExe) {
    $runFull = try { [IO.Path]::GetFullPath($runExe) } catch { $runExe }
    $runIsOurs = $runFull.StartsWith($appDir + '\', [StringComparison]::OrdinalIgnoreCase) -or -not (Test-Path -LiteralPath $runFull -PathType Leaf)
}

Write-Host (say title)
Write-Host ''
Write-Host (say willDelete)
if ($runIsOurs) { Write-Host (say runOurs $runName $runValue) }
elseif ($runValue) { Write-Host (say runOther $runValue) }
Write-Host (say localData $local)
if ($uiData -ne $local) { Write-Host (say uiData $uiData) }
if ($bufferDir) { Write-Host (say bufferChunks $bufferDir) }
Write-Host ''
Write-Host (say settings $roaming)
Write-Host (say clips $clipsDir)
Write-Host (say recordings ($recordingsDirs -join ', '))
Write-Host ''

if (-not (ask (say proceed) $true)) { Write-Host (say nothing); exit 0 }
$removeConfig = -not $keepConfig -and (Test-Path -LiteralPath $roaming) -and (ask (say askConfig $roaming) $true)
$removeClips = $deleteClips -or ((-not $yes) -and (ask (say askClips) $false))

if ($runIsOurs) {
    Remove-ItemProperty -Path $runKey -Name $runName -ErrorAction SilentlyContinue
    Write-Host (say runRemoved)
}
if ($bufferDir) {
    $n = removeFiles $bufferDir @('lance-*.chunk')
    if ($n) { Write-Host (say chunksDeleted $n $bufferDir) }
    removeIfEmpty $bufferDir
}
removeTree $local
if ($uiData -ne $local) { removeTree $uiData }
if ($removeConfig) { removeTree $roaming }
if ($removeClips) {
    $n = 0
    foreach ($dir in @(@($clipsDir) + $recordingsDirs) | Select-Object -Unique) { $n += removeFiles $dir @('Lance_*.mkv', 'Lance_*.mp4', 'Lance_*.lance.json') }
    foreach ($dir in $exportsDirs) { $n += removeFiles $dir @('*.mp4', '*.mkv') }
    Write-Host (say clipsDeleted $n)
    foreach ($dir in $exportsDirs) { removeIfEmpty $dir }
    foreach ($dir in $recordingsDirs) { removeIfEmpty $dir }
    removeIfEmpty $clipsDir
}

Write-Host ''
Write-Host (say done $appDir)
exit 0
