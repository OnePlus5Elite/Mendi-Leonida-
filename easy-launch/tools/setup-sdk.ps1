param([string]$Version = '1.620.2')

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$to = Join-Path $root 'Main\D3D12'
$get = Join-Path $PSScriptRoot 'get-d3d12.ps1'
& powershell -NoProfile -ExecutionPolicy Bypass -File $get -Version $Version -To $to
if ($LASTEXITCODE -ne 0) { throw "could not install the D3D12 Agility SDK ($LASTEXITCODE)" }
Write-Host "D3D12 Agility SDK $Version is ready in $to"
