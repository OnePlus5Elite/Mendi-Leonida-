param([string]$Game = '')

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'Main\leonida-x86_64.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "Put leonida-x86_64.exe from the v0.3.2 release into $root\Main first."
}

function Find-GameExe {
    param([Parameter(Mandatory)][string]$Folder)
    $Folder = $Folder.Trim().Trim('"')
    if (Test-Path -LiteralPath $Folder -PathType Leaf) {
        if ($Folder -match '\.exe$') { return (Resolve-Path -LiteralPath $Folder).Path }
        return ''
    }
    if (-not (Test-Path -LiteralPath $Folder -PathType Container)) { return '' }
    $root = (Resolve-Path -LiteralPath $Folder).Path
    $first = Join-Path $root 'game_scarlett_master.exe'
    if (Test-Path -LiteralPath $first -PathType Leaf) { return $first }
    $skip = @('unins000.exe', 'setup.exe', 'dxsetup.exe', 'steam.exe', 'vcredist*.exe', 'dotnet*.exe',
              'crashreport*.exe', 'crashhandler*.exe', 'launcher*.exe', 'uninstall*.exe',
              'epic*.exe', 'galaxy*.exe', 'unitycrashhandler*.exe')
    $files = @(Get-ChildItem -LiteralPath $root -Filter *.exe -File -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $name = $_.Name; -not ($skip | Where-Object { $name -like $_ }) })
    $manifests = @($files | Where-Object { Test-Path -LiteralPath (Join-Path $_.DirectoryName 'MicrosoftGame.config') -PathType Leaf })
    if ($manifests.Count) { $files = $manifests }
    $named = @($files | Where-Object { $_.Name -match 'scarlett|gta|game' })
    if ($named.Count) { $files = $named }
    $best = @($files | Sort-Object Length -Descending | Select-Object -First 1)[0]
    if ($best) { return $best.FullName }
    return ''
}

$store = Join-Path $root 'game-path.txt'
if (-not $Game -and (Test-Path -LiteralPath $store -PathType Leaf)) {
    $Game = (Get-Content -LiteralPath $store -Raw).Trim().Trim('"')
}
if (-not $Game) {
    $Game = Read-Host 'Path to your game folder (the one with game_scarlett_master.exe)'
}
$title = Find-GameExe -Folder $Game
if (-not $title) { throw "No launch executable found under: $Game" }
$gameDir = Split-Path -Parent $title
Set-Content -LiteralPath $store -Value $gameDir -Encoding utf8 -NoNewline

$core = Join-Path $root 'Main\D3D12\D3D12Core.dll'
if (-not (Test-Path -LiteralPath $core -PathType Leaf)) {
    Write-Host 'D3D12 Agility SDK not found beside Main\leonida-x86_64.exe.'
    Write-Host 'Windows 10 needs it; run Setup-SDKs.bat once.'
}

$data = Join-Path $env:LOCALAPPDATA 'Leonida\d3d12-easy'
New-Item -ItemType Directory -Force (Join-Path $data 'cache-2'), (Join-Path $data 'data') | Out-Null
$env:LEONIDA_GAME_DIR = $gameDir
$env:LEONIDA_CACHE_DIR = Join-Path $data 'cache-2'
$env:LEONIDA_DATA_DIR = Join-Path $data 'data'
$env:LEONIDA_TEXTURE_DROP_MIPS = '2'
$env:LEONIDA_COPY_PLAIN = '1'
$env:LEONIDA_INDIRECT_GATHER = '1'
$env:LEONIDA_HEAP_WORKER = '1'
$env:LEONIDA_ALIAS_ONCE = '1'
$env:LEONIDA_JOIN_PARTS = '1'
$env:LEONIDA_BACK_OWN_VIEW = '1'
$env:LEONIDA_INDIRECT_WINDOW_DRAWS = '1'
$env:LEONIDA_GUARD_HOLES_FRAME = '1'
$env:LEONIDA_COPY_CHANGED = '1'
$env:LEONIDA_CARD_WINDOWS_MB = '2048'
$env:LEONIDA_CARD_BUFFERS_MB = '1024'
$env:LEONIDA_CLAMP_WAITS = '0'
$env:LEONIDA_WIDE_MERGE = '1'
$env:LEONIDA_RELAY_OWN_QUEUE = '1'
$env:LEONIDA_RESOLUTION = '1920x1080'

Write-Host "game  $title"
& $exe run $title --execute --console series-x
exit $LASTEXITCODE
