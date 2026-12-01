param(
    [Parameter(Mandatory = $true)]
    [string]$Exe,
    [int]$DropMips = 2,
    [string]$Resolution = "1920x1080",
    [switch]$Borderless,
    [switch]$Water,
    [switch]$NoOverlay,
    [ValidateSet('series-x', 'series-s')][string]$Console = 'series-x'
)

$repoRoot = Split-Path -Parent $PSScriptRoot
$leonida = Join-Path $repoRoot "target\release\leonida.exe"

if (-not (Test-Path $leonida)) {
    Write-Error "Release binary not found at $leonida. Build it first with: cargo build --release --bin leonida"
    exit 1
}

if ($Resolution) {
    $env:LEONIDA_RESOLUTION = $Resolution
}
if ($Borderless) {
    $env:LEONIDA_BORDERLESS = "1"
}
if ($Water) {
    $env:LEONIDA_TEXTURE_BACK = "1"
}
if ($NoOverlay) {
    $env:LEONIDA_OVERLAY = "0"
}

$env:LEONIDA_TEXTURE_DROP_MIPS = "$DropMips"
$env:LEONIDA_COPY_PLAIN = "1"
$env:LEONIDA_INDIRECT_GATHER = "1"
$env:LEONIDA_HEAP_WORKER = "1"
$env:LEONIDA_ALIAS_ONCE = "1"
$env:LEONIDA_JOIN_PARTS = "1"
$env:LEONIDA_BACK_OWN_VIEW = "1"
$env:LEONIDA_INDIRECT_WINDOW_DRAWS = "1"
$env:LEONIDA_GUARD_HOLES_FRAME = "1"
$env:LEONIDA_COPY_CHANGED = "1"
$env:LEONIDA_CARD_WINDOWS_MB = "2048"
$env:LEONIDA_CARD_BUFFERS_MB = "1024"
$env:LEONIDA_CLAMP_WAITS = "0"
$env:LEONIDA_WIDE_MERGE = "1"
$env:LEONIDA_RELAY_OWN_QUEUE = "1"

& $leonida run $Exe --execute --console $Console
