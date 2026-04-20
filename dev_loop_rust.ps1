# SPDX-License-Identifier: AGPL-3.0-only
# Copyright © 2026 Jacek Błaszczyński

$ErrorActionPreference = "Stop"
$Configuration = "Debug"
$Platform = "x64"

Write-Host "=== Cleaning Old Artifacts ===" -ForegroundColor Cyan
Remove-Item -Force ConDrvTrace.etl, ConDrvTrace.xml -ErrorAction Ignore
Remove-Item -Force .\artifacts\Debug\x64\condriver_debug.log -ErrorAction Ignore
logman stop ConDrvTrace -ets -ErrorAction Ignore | Out-Null

Write-Host "`n=== Building Project ===" -ForegroundColor Cyan
.\build.ps1 -c Debug -p x64 -tgt Build

if ($LASTEXITCODE -ne 0) {
    Write-Host "Build failed! Aborting loop." -ForegroundColor Red
    exit $LASTEXITCODE
}

Write-Host "`n=== Starting ETW Trace ===" -ForegroundColor Cyan
logman create trace ConDrvTrace -p "{fe1ff234-1f09-50a8-d38d-c44fab43e818}" 0xFFFFFFFFFFFFFFFF 5 -o ConDrvTrace.etl -ets | Out-Null
logman update trace ConDrvTrace -p "{b3a20822-1d54-472b-810a-b33df0115008}" 0xFFFFFFFFFFFFFFFF 5 -ets | Out-Null
Start-Sleep -Seconds 3

Write-Host "`n=== Running Integration Test (Rust Whitebox) ===" -ForegroundColor Cyan
# Inject dynamic OpenConsole path for the Rust integration tests
$openConsolePath = Resolve-Path ".\artifacts\$Configuration\$Platform\OpenConsole.exe" -ErrorAction Stop
$env:CONDRV_OPENCONSOLE_PATH = $openConsolePath.Path

# Build the test executable but do not run it yet
cargo test --test whitebox_test --no-run

# Find the latest built test executable
$testExe = Get-ChildItem -Path ".\target\debug\deps\whitebox_test-*.exe" | Sort-Object LastWriteTime -Descending | Select-Object -First 1

if ($testExe) {
    $artifactsDir = ".\artifacts\$Configuration\$Platform"
    $targetExe = "$artifactsDir\whitebox_test.exe"
    
    Write-Host " -> Copying test executable to $artifactsDir" -ForegroundColor DarkGray
    Copy-Item $testExe.FullName -Destination $targetExe -Force
    
    Write-Host " -> Executing test from artifacts directory" -ForegroundColor DarkGray
    & $targetExe
    $testExitCode = $LASTEXITCODE
} else {
    Write-Error "Could not find compiled whitebox_test executable."
    $testExitCode = 1
}

Write-Host "`n=== Stopping ETW Trace & Converting ===" -ForegroundColor Cyan
logman stop ConDrvTrace -ets | Out-Null
Start-Sleep -Seconds 2
tracerpt ConDrvTrace.etl -o ConDrvTrace.xml -of XML -y | Out-Null

Write-Host "`n=== ETW Telemetry Events ===" -ForegroundColor Cyan
if (Test-Path ConDrvTrace.xml) {
    Select-String -Path ConDrvTrace.xml -Pattern "DriverHook_|ConDriver_" | Select-Object -Unique | ForEach-Object {
        Write-Host $_.Line.Trim() -ForegroundColor Green
    }
} else {
    Write-Host "No trace XML found." -ForegroundColor DarkGray
}

Write-Host "`n=== Done ===" -ForegroundColor Cyan
exit $testExitCode