param(
    [string]$TargetDirectory = "C:/kelvin-build/target-dev",
    [string]$TempDirectory = "C:/kelvin-build/tmp-dev"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$previousTarget = $env:CARGO_TARGET_DIR
$previousTemp = $env:TEMP
$previousTmp = $env:TMP
$previousKicad = $env:KICAD_CLI
Push-Location $root
try {
    $free = (Get-PSDrive C).Free
    if ($free -lt 10GB) {
        throw "Drive C has less than 10 GB free. Free space before building."
    }
    New-Item -ItemType Directory -Force -Path $TempDirectory | Out-Null
    $env:CARGO_TARGET_DIR = $TargetDirectory
    $env:TEMP = $TempDirectory
    $env:TMP = $TempDirectory
    $env:KICAD_CLI = "D:/KiCad/bin/kicad-cli.exe"
    & cargo build -p kelvin-cli -p kelvin-app --bin kelvin --bin kelvin-app
    if ($LASTEXITCODE -ne 0) {
        throw "Kelvin build failed with exit code $LASTEXITCODE."
    }
    $app = Join-Path $TargetDirectory "debug/kelvin-app.exe"
    $cli = Join-Path $TargetDirectory "debug/kelvin.exe"
    if (!(Test-Path -LiteralPath $app -PathType Leaf) -or !(Test-Path -LiteralPath $cli -PathType Leaf)) {
        throw "The build did not produce both Kelvin executables."
    }
    & $app
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:TEMP = $previousTemp
    $env:TMP = $previousTmp
    $env:KICAD_CLI = $previousKicad
    Pop-Location
}
