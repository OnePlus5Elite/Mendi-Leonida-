param(
    [Parameter(Mandatory)][string]$Exe,
    [int]$DropMips = 2,
    [string]$Resolution = "1920x1080",
    [string]$Lowest = "",
    [switch]$Borderless,
    [switch]$Water,
    [switch]$NoOverlay,
    [switch]$NoSmoothMotion,
    [switch]$NoDlss,
    [switch]$SeriesX,
    [switch]$SeriesS,
    [switch]$Quality,
    [switch]$RayTracing,
    [ValidateSet('2160', '1440', '1080', '720', '540', '480')][string]$ResolutionHeight = '',
    [ValidateSet('diag', 'release')][string]$Build = 'release',
    [int]$FrameGen = 0,
    [string]$Dlss = '',
    [string]$Aspect = '',
    [string]$PresentScale = '',
    [string]$Adapter = '',
    [hashtable]$More = @{},
    [uint32]$WindowsBarMB,
    [switch]$Capture,
    [switch]$NoPrecompile,
    [switch]$Log,
    [switch]$ForceSM66,
    [switch]$DryRun
)

$picture = $Resolution
if ($picture -match '^\d{3,4}$') { $picture = "1920x$picture" }
if ($ResolutionHeight) { $picture = "1920x$ResolutionHeight" }
if ($Lowest -match '^\d{3,4}$') { $picture = "1920x$Lowest" }
if ($SeriesS) { $picture = "1280x720" }
if ($ForceSM66) { $env:LEONIDA_FORCE_SM66 = '1' } else { Remove-Item Env:LEONIDA_FORCE_SM66 -ErrorAction SilentlyContinue }

$launch = @{ Exe = $Exe; DropMips = $DropMips; Resolution = $picture }
$launch.Console = if ($SeriesS) { 'series-s' } else { 'series-x' }
if ($Borderless) { $launch.Borderless = $true }
if ($Water) { $launch.Water = $true }
if ($NoOverlay) { $launch.NoOverlay = $true }
if ($DryRun) {
    Write-Host "play-nvidia-8gb.ps1 @launch"
    return
}
& (Join-Path $PSScriptRoot 'play-nvidia-8gb.ps1') @launch
