# Starts the title on Leonida's D3D12 runtime (d3d12/, from trustno1-coder/VIctory-NVIDIA) on Windows.
# The Vulkan renderer stays scripts\play.ps1; Linux uses scripts\play-linux.sh (docs/linux.md).
#
#   powershell -ExecutionPolicy Bypass -File scripts\play-d3d12.ps1 [-Game <folder with game_scarlett_master.exe>]
#
# By default the game runs as on an Xbox Series X with a 2560x1440 output and its own dynamic resolution and temporal
# upscaler: it renders between 1080 and 1440 lines by how long its frames take (-Lowest 1080); -SeriesS runs the
# lighter Series S profile instead, where the game renders its own 720p picture and DLSS takes it to 1080p.
# -Resolution holds one rendered height instead (Series X: 1080 or 1440), -Lowest sets the lowest one. DLSS and DLSS
# frame generation need a few of NVIDIA's own files that no repository may carry: d3d12\Get-NVIDIA-DLSS.cmd fetches
# them from NVIDIA's GitHub once (about 70 MB). Without them the picture is stretched to the screen instead.
# In the game: F1 = settings (frame generation, frame-rate cap, DLSS preset ...), F3 = the numbers panel.
#
# -SmoothMotion  starts leonida_sm.exe, the copy NVIDIA's Smooth Motion profile is set for (scripts\smooth-motion.ps1
#                -State on sets it): the driver shows twice the frames the game renders (RTX 40 and 50). Not the
#                default: the one start made that way on 2026-11-27 ended 2.4 s in with the title's own breakpoint
#                (0x80000003 in its main loop), and the next start without it ran. Not looked into yet.
# -NoDlss        the picture is stretched instead of going through DLSS
# -Dlss          DLSS makes the output, on Series X too: quality (rendered at 1440 lines of the 2160), balanced
#                (1296), performance (1080) or ultra (720). Leave -Resolution out with it.
# -FrameGen      DLSS frame generation: 2 shows twice the frames rendered (up to 6 where the card does more). On
#                Series X it needs the DLSS upscale and turns -Dlss quality on unless a mode is given. Without it, on
#                RTX 40 and 50 cards with NVIDIA's files there, d3d12\scripts\play-nvidia.ps1 turns 2x on by itself
#                on the title's own upscaler, held to 28 shown frames a second.
# -NoFrameGen    no DLSS frame generation at all, the frames the game renders only
# -MotionBlur    the game's own motion blur (left out by default: at this frame rate it smears in blocks on turns)
# -Aspect        the window's shape: 21:9, 32:9, 16:9, W:H or auto (the screen's). The game still draws 16:9, shown
#                centred with black bars (-PresentScale fit, the default with -Aspect) or stretched (stretch).
# -Resolution    the older path: the game renders at this height and the title's own upscaler does the rest
# -Lowest        the lowest height of the title's own dynamic resolution (1080 by default on Series X): it renders
#                between this and 1440 lines. Same save, RTX 4060 Ti (2026-11-29): 57.0 and 59.6 ms a frame (median,
#                two series) against 66.0 and 67.9 at -Resolution 1440; the frames sat at 1080 there.
# -RayTracing    the title's real ray tracing (slower; shaders build for minutes the first time)
# -Capture       F9 in the game saves that frame and the pictures it drew
# -NoPrecompile  start at once: by default every shader is translated and the pipelines earlier runs drew with are
#                made before the title starts (minutes the first time, seconds after)
# -Log           the runtime's log goes to a file under %LOCALAPPDATA%\Leonida\logs
# -DryRun        prints the settings this start would run with and stops: nothing is built or started
#
# Builds d3d12/ when it is missing (d3d12\scripts\build-nvidia.ps1: the release profile with the 8 GB settings)
# are there), keeps the caches under -Data and saves under -Saves (the Data folder when -Saves is empty), and hands
# everything else to d3d12\scripts\play-nvidia.ps1:
# -SeriesX, -Quality, -Adapter and -More pass through. Nothing goes online.
param(
    [string]$Game = "",
    [string]$Data = (Join-Path $env:LOCALAPPDATA "Leonida\d3d12"),
    [string]$Saves = "",
    [switch]$SeriesX,
    [switch]$SeriesS,
    [switch]$Quality,
    [ValidateSet('', '2160', '1440', '1080', '720', '540', '480')][string]$Resolution = '',
    [ValidateSet('', '1440', '1080', '720', '540', '480')][string]$Lowest = '',
    [ValidateSet('', 'quality', 'balanced', 'performance', 'ultra')][string]$Dlss = '',
    [ValidateSet(0, 2, 3, 4, 5, 6)][int]$FrameGen = 0,
    [switch]$NoFrameGen,
    [switch]$MotionBlur,
    [string]$Aspect = '',
    [ValidateSet('', 'fit', 'stretch')][string]$PresentScale = '',
    [string]$Adapter = '',
    [hashtable]$More = @{},
    [switch]$Rebuild,
    [switch]$SmoothMotion,
    [switch]$NoSmoothMotion,
    [switch]$NoDlss,
    [switch]$RayTracing,
    [switch]$Capture,
    [switch]$NoPrecompile,
    [switch]$Log,
    [switch]$ForceSM66,
    [switch]$DryRun
)

function Get-GameSearchRoots {
    $home = $env:USERPROFILE
    $roots = @()
    if ($home) { $roots += @((Join-Path $home 'Downloads'), (Join-Path $home 'Desktop'), (Join-Path $home 'Documents'), (Join-Path $home 'Games'), $home) }
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders'
    foreach ($id in @('{374DE290-123F-4565-9164-39C4925E467B}', '{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}', '{FDD39AD0-238F-46AF-ADB4-6C85480369C7}')) {
        try {
            $value = (Get-ItemProperty -LiteralPath $key -Name $id -ErrorAction Stop).$id
            if ($value) { $roots += [Environment]::ExpandEnvironmentVariables($value) }
        } catch { }
    }
    try { $roots += @(Get-PSDrive -PSProvider FileSystem -ErrorAction Stop | ForEach-Object { $_.Root }) } catch { }
    return $roots
}

function Find-GameDirs {
    param([int]$Depth = 2)
    $roots = @(Get-GameSearchRoots)
    $skip = @('windows', 'program files', 'program files (x86)', 'programdata', 'appdata', '$recycle.bin',
              'system volume information', 'node_modules', '.git')
    $found = [System.Collections.Generic.List[string]]::new()
    $seen = @{}
    function Visit([string]$Folder, [int]$Left) {
        if (-not (Test-Path -LiteralPath $Folder -PathType Container)) { return }
        $real = (Resolve-Path -LiteralPath $Folder).Path.ToLowerInvariant()
        if ($seen.ContainsKey($real)) { return }
        $seen[$real] = $true
        if ((Test-Path -LiteralPath (Join-Path $Folder 'MicrosoftGame.Config') -PathType Leaf) -and (Find-GameExe -Folder $Folder)) {
            $found.Add((Resolve-Path -LiteralPath $Folder).Path)
            return
        }
        if ($Left -le 0) { return }
        foreach ($child in Get-ChildItem -LiteralPath $Folder -Directory -Force -ErrorAction SilentlyContinue) {
            $name = $child.Name.ToLowerInvariant()
            if (($skip -contains $name) -or $name.StartsWith('.') -or $name.StartsWith('$')) { continue }
            Visit $child.FullName ($Left - 1)
        }
    }
    foreach ($root in $roots) { if (Test-Path -LiteralPath $root -PathType Container) { Visit $root $Depth } }
    return $found
}

function Resolve-GameDir {
    param([string]$Folder)
    if ($Folder) {
        if ((Test-Path -LiteralPath $Folder -PathType Container) -and
            (Test-Path -LiteralPath (Join-Path $Folder 'MicrosoftGame.Config') -PathType Leaf)) { return $Folder }
    }
    $dirs = @(Find-GameDirs)
    if ($dirs.Count -eq 1) {
        Write-Host "game folder (auto) $($dirs[0])"
        return $dirs[0]
    }
    if ($dirs.Count -gt 1) {
        throw "More than one game copy was found; pass -Game one of: $($dirs -join ', ')"
    }
    throw "No game folder was found. Pass -Game the folder with MicrosoftGame.Config and the .rpf archives."
}

function Find-GameExe {
    param([Parameter(Mandatory)][string]$Folder)
    if (Test-Path -LiteralPath $Folder -PathType Leaf) {
        if ($Folder -match '\.exe$') { return (Resolve-Path -LiteralPath $Folder).Path }
        return ""
    }
    if (-not (Test-Path -LiteralPath $Folder -PathType Container)) { return "" }
    $root = (Resolve-Path -LiteralPath $Folder).Path
    $first = Join-Path $root "game_scarlett_master.exe"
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
    return ""
}

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$runtime = Join-Path $repo "d3d12"
$exe = Join-Path $runtime "target\release\leonida.exe"
$Game = Resolve-GameDir -Folder $Game
$title = Find-GameExe -Folder $Game
if (-not $title) { throw "No launch executable found under: $Game" }
Write-Host "game           $title"
if (-not $DryRun -and ($Rebuild -or -not (Test-Path $exe))) {
    & (Join-Path $runtime "scripts\build-nvidia.ps1") -Build release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
}
# A shader cache of its own: one filled before the renderer changed (cache\) does not fit its pipelines.
if (-not $Saves) { $Saves = $Data }
New-Item -ItemType Directory -Force (Join-Path $Data "cache-2"), (Join-Path $Saves "data") | Out-Null
$env:LEONIDA_GAME_DIR = (Split-Path -Parent $title)
$env:LEONIDA_CACHE_DIR = Join-Path $Data "cache-2"
$env:LEONIDA_DATA_DIR = Join-Path $Saves "data"

# Leonida: Smooth Motion only with -SmoothMotion (it was the default for one start, which the title did not
# survive; -NoSmoothMotion is kept and means the same as leaving -SmoothMotion out).
$launch = @{ Exe = $title; Build = 'release'; NoSmoothMotion = (-not $SmoothMotion); More = $More }
# Leonida: the Series X profile is the default (the user's call: 1080p-1440p as on the bigger consoles).
if (-not $SeriesS) {
    $launch.SeriesX = $true
    # 1080 to 1440 lines by the title's own dynamic resolution and its own upscaler, unless a height is held
    # (-Resolution) or DLSS (which -FrameGen brings with it) makes the output.
    if (-not $Resolution -and -not $Lowest -and -not $Dlss -and -not $FrameGen) { $Lowest = '1080' }
}
if ($Dlss) { $launch.Dlss = $Dlss }
if ($FrameGen) { $launch.FrameGen = $FrameGen }
if ($Aspect) { $launch.Aspect = $Aspect }
if ($PresentScale) { $launch.PresentScale = $PresentScale }
foreach ($switch in 'Quality', 'NoDlss', 'NoFrameGen', 'MotionBlur', 'RayTracing', 'Capture', 'NoPrecompile', 'Log', 'ForceSM66', 'DryRun') {
    if ($PSBoundParameters[$switch]) { $launch[$switch] = $true }
}
if ($Resolution) { $launch.Resolution = $Resolution }
if ($Lowest) { $launch.Lowest = $Lowest }
if ($Adapter) { $launch.Adapter = $Adapter }
$logDir = Join-Path $env:LOCALAPPDATA "Leonida\logs"
New-Item -ItemType Directory -Force $logDir | Out-Null
$log = Join-Path $logDir "launch-d3d12.log"
$oldPreference = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
try {
    & (Join-Path $runtime "scripts\play-nvidia.ps1") @launch 2>&1 | Tee-Object -FilePath $log
    $code = $LASTEXITCODE
} catch {
    $message = $_ | Out-String
    $message | Tee-Object -FilePath $log -Append
    Write-Host $message
    Read-Host "Press Enter to close"
    throw
} finally {
    $ErrorActionPreference = $oldPreference
}
if ($code -ne 0) {
    Write-Host "Launch failed; the log is at $log"
    Read-Host "Press Enter to close"
    exit $code
}
