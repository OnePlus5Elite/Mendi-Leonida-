param([ValidateSet('diag', 'release')][string]$Build = 'release')

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
& cargo build --release --manifest-path (Join-Path $repoRoot 'Cargo.toml') --bin leonida
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
