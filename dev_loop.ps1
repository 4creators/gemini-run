# SPDX-License-Identifier: AGPL-3.0-only
# Copyright © 2026 Jacek Błaszczyński

$ErrorActionPreference = "Stop"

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

Write-Host "`n=== Running Integration Test ===" -ForegroundColor Cyan
# Run the test script that actually spins up openconsole and writes to it
.\spawn_test.ps1
$testExitCode = $LASTEXITCODE

Write-Host "`n=== Stopping ETW Trace & Converting ===" -ForegroundColor Cyan
logman stop ConDrvTrace -ets | Out-Null
Start-Sleep -Seconds 2
tracerpt ConDrvTrace.etl -o ConDrvTrace.xml -of XML -y | Out-Null

Write-Host "`n=== Primitive Log Output ===" -ForegroundColor Cyan
if (Test-Path .\artifacts\Debug\x64\condriver_debug.log) {
    Get-Content .\artifacts\Debug\x64\condriver_debug.log
} else {
    Write-Host "No primitive log generated." -ForegroundColor DarkGray
}

Write-Host "`n=== ETW DriverHook Events ===" -ForegroundColor Cyan
if (Test-Path ConDrvTrace.xml) {
    Select-String -Path ConDrvTrace.xml -Pattern "DriverHook_" | Select-Object -Unique | ForEach-Object {
        Write-Host $_.Line.Trim() -ForegroundColor Green
    }
} else {
    Write-Host "No trace XML found." -ForegroundColor DarkGray
}

Write-Host "`n=== Done ===" -ForegroundColor Cyan
exit $testExitCode