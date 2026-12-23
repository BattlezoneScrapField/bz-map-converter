# Builds BZN_Map_Compatibility_Converter.exe and puts it beside this script.
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Copy-Item target\release\BZN_Map_Compatibility_Converter.exe . -Force
    Write-Output "Built $(Join-Path $PSScriptRoot 'BZN_Map_Compatibility_Converter.exe')"
} finally {
    Pop-Location
}
