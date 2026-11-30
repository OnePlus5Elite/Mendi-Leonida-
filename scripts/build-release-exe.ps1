param([string]$OutDir = "release")

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
& cargo build --release --locked --manifest-path (Join-Path $root "d3d12\Cargo.toml") --bin leonida
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$source = Join-Path $root "d3d12\target\release\leonida.exe"
if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "Missing release binary: $source" }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$destination = Join-Path $OutDir "leonida-x86_64.exe"
Copy-Item -LiteralPath $source -Destination $destination -Force
$hash = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  leonida-x86_64.exe" | Set-Content -LiteralPath (Join-Path $OutDir "leonida-x86_64.exe.sha256") -Encoding utf8 -NoNewline
Write-Host "Built $destination"
