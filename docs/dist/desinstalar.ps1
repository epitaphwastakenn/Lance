param([switch]$yes, [switch]$deleteClips, [switch]$keepConfig)

$ErrorActionPreference = 'Stop'
$appDir = [IO.Path]::GetFullPath($PSScriptRoot).TrimEnd('\')
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$runName = 'Lance'

function envDir([string]$name) { $v = [Environment]::GetEnvironmentVariable($name); if ($v) { [IO.Path]::GetFullPath($v).TrimEnd('\') } else { $null } }

function isSafeDir([string]$path) {
    if (-not $path) { return $false }
    $full = [IO.Path]::GetFullPath($path).TrimEnd('\')
    $blocked = @($env:USERPROFILE, $env:APPDATA, $env:LOCALAPPDATA, $env:SystemRoot, [Environment]::GetFolderPath('MyVideos'), [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('MyDocuments'), $appDir) | Where-Object { $_ } | ForEach-Object { [IO.Path]::GetFullPath($_).TrimEnd('\') }
    $full.Length -gt 3 -and $full -notin $blocked
}

function ask([string]$question, [bool]$default) {
    if ($yes) { return $default }
    $hint = if ($default) { '(S/n)' } else { '(s/N)' }
    $answer = Read-Host "$question $hint"
    if (-not $answer) { return $default }
    $answer.Trim().ToLowerInvariant().StartsWith('s')
}

function removeTree([string]$path) {
    if (-not (Test-Path -LiteralPath $path)) { return }
    if (-not (isSafeDir $path)) { Write-Host "   ignorado (pasta protegida): $path"; return }
    Remove-Item -LiteralPath $path -Recurse -Force
    Write-Host "   apagado: $path"
}

function removeFiles([string]$dir, [string[]]$patterns) {
    if (-not $dir -or -not (Test-Path -LiteralPath $dir -PathType Container)) { return 0 }
    $files = foreach ($p in $patterns) { Get-ChildItem -LiteralPath $dir -File -Filter $p -Force -ErrorAction SilentlyContinue }
    $count = 0
    foreach ($f in $files | Sort-Object FullName -Unique) { Remove-Item -LiteralPath $f.FullName -Force; $count++ }
    $count
}

function removeIfEmpty([string]$dir) {
    if ($dir -and (Test-Path -LiteralPath $dir -PathType Container) -and -not (Get-ChildItem -LiteralPath $dir -Force | Select-Object -First 1)) { Remove-Item -LiteralPath $dir -Force; Write-Host "   pasta vazia removida: $dir" }
}

function runTarget([string]$command) {
    if (-not $command) { return $null }
    $m = [regex]::Match($command, '^\s*"([^"]+)"|^\s*(\S+)')
    if (-not $m.Success) { return $null }
    if ($m.Groups[1].Success) { $m.Groups[1].Value } else { $m.Groups[2].Value }
}

$lanceHome = envDir 'LANCE_HOME'
$roaming = if ($lanceHome) { Join-Path $lanceHome 'Roaming' } else { Join-Path $env:APPDATA 'Lance' }
$local = if ($lanceHome) { Join-Path $lanceHome 'Local' } else { Join-Path $env:LOCALAPPDATA 'Lance' }
$uiData = if (envDir 'LANCE_DATA') { envDir 'LANCE_DATA' } else { Join-Path $env:LOCALAPPDATA 'Lance' }
$videos = if ($lanceHome) { Join-Path $lanceHome 'Videos' } else { [Environment]::GetFolderPath('MyVideos') }
$configPath = Join-Path $roaming 'config.json'

$mine = Get-Process lance-core, Lance -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($appDir + '\', [StringComparison]::OrdinalIgnoreCase) }
$cores = if ($lanceHome) { @() } else { Get-Process lance-core -ErrorAction SilentlyContinue }
$uis = if (envDir 'LANCE_DATA') { @() } else { Get-Process Lance -ErrorAction SilentlyContinue }
if ($mine -or $cores -or $uis) {
    Write-Host 'O Lance está aberto. Feche-o pelo ícone na bandeja (Sair) e rode este script de novo.' -ForegroundColor Yellow
    exit 1
}

$config = $null
if (Test-Path -LiteralPath $configPath) { try { $config = Get-Content -LiteralPath $configPath -Raw -Encoding utf8 | ConvertFrom-Json } catch { Write-Host "Aviso: não consegui ler $configPath ($($_.Exception.Message))." } }
$bufferDir = if ($config -and $config.buffer -and $config.buffer.directory) { $config.buffer.directory } else { $null }
$clipsDir = if ($config -and $config.output -and $config.output.clipsDirectory) { $config.output.clipsDirectory } else { Join-Path $videos 'Lance' }
$recordingsDir = if ($config -and $config.output -and $config.output.recordingsDirectory) { $config.output.recordingsDirectory } else { Join-Path $videos 'Lance\Gravacoes' }
$exportsDir = Join-Path $clipsDir 'Exportados'

$runValue = (Get-ItemProperty -Path $runKey -Name $runName -ErrorAction SilentlyContinue).$runName
$runExe = runTarget $runValue
$runIsOurs = $false
if ($runExe) {
    $runFull = try { [IO.Path]::GetFullPath($runExe) } catch { $runExe }
    $runIsOurs = $runFull.StartsWith($appDir + '\', [StringComparison]::OrdinalIgnoreCase) -or -not (Test-Path -LiteralPath $runFull -PathType Leaf)
}

Write-Host 'Remover os dados do Lance'
Write-Host ''
Write-Host 'Será apagado:'
if ($runIsOurs) { Write-Host "   inicialização com o Windows (HKCU\...\Run\$runName = $runValue)" }
elseif ($runValue) { Write-Host "   (a inicialização com o Windows aponta para outra instalação e fica: $runValue)" }
Write-Host "   buffer de replay, logs, miniaturas e cache: $local"
if ($uiData -ne $local) { Write-Host "   dados da interface: $uiData" }
if ($bufferDir) { Write-Host "   blocos do buffer (lance-*.chunk) em $bufferDir" }
Write-Host ''
Write-Host "Configurações: $roaming"
Write-Host "Clipes: $clipsDir"
Write-Host "Gravações: $recordingsDir"
Write-Host ''

if (-not (ask 'Continuar?' $true)) { Write-Host 'Nada foi apagado.'; exit 0 }
$removeConfig = -not $keepConfig -and (Test-Path -LiteralPath $roaming) -and (ask "Apagar também as configurações ($roaming)?" $true)
$removeClips = $deleteClips -or ((-not $yes) -and (ask "Apagar também os clipes, gravações e exportações do Lance? Eles não vão para a Lixeira" $false))

if ($runIsOurs) {
    Remove-ItemProperty -Path $runKey -Name $runName -ErrorAction SilentlyContinue
    Write-Host "   removido: inicialização com o Windows"
}
if ($bufferDir) {
    $n = removeFiles $bufferDir @('lance-*.chunk')
    if ($n) { Write-Host "   apagados $n blocos do buffer em $bufferDir" }
    removeIfEmpty $bufferDir
}
removeTree $local
if ($uiData -ne $local) { removeTree $uiData }
if ($removeConfig) { removeTree $roaming }
if ($removeClips) {
    $n = 0
    foreach ($dir in @($clipsDir, $recordingsDir) | Select-Object -Unique) { $n += removeFiles $dir @('Lance_*.mkv', 'Lance_*.mp4', 'Lance_*.lance.json') }
    $n += removeFiles $exportsDir @('*.mp4', '*.mkv')
    Write-Host "   apagados $n arquivos de clipes, gravações e exportações"
    removeIfEmpty $exportsDir
    removeIfEmpty $recordingsDir
    removeIfEmpty $clipsDir
}

Write-Host ''
Write-Host "Pronto. Para terminar, apague a pasta $appDir"
exit 0
