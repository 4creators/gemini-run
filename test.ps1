# SPDX-License-Identifier: AGPL-3.0-only
# Copyright © 2026 Jacek Błaszczyński

<#
.SYNOPSIS
Runs the test suite for ConDriver and the compiled Windows Terminal components.

.DESCRIPTION
Executes the Rust granular test suite (cargo test) and the C++ terminal unit tests
(TAEF) for the specified configuration and platform.

.PARAMETER Configuration
Specifies the test configuration. Valid values are 'Debug' and 'Release'. 
Defaults to 'Debug'. Aliases: -c

.PARAMETER Platform
Specifies the target architecture. Valid values are 'x64' and 'arm64'. 
Defaults to 'x64'. Aliases: -p

.PARAMETER RunTests
Filter applied to the C++ tests (using TAEF syntax). 
Defaults to '/select:not(@Name=''*ScreenBufferTests*'')' to skip the massive 
execution matrix of colors and text attributes. Aliases: -rt

.PARAMETER ShowTiming
If specified, prints a summary of the time taken for each test stage. Aliases: -t

.EXAMPLE
# Run all Rust tests and all fast C++ tests (skips ScreenBufferTests)
.\test.ps1

.EXAMPLE
# Run tests for Release configuration
.\test.ps1 -c Release

.EXAMPLE
# Run ONLY the ConsoleArguments tests (Overrides default filter)
.\test.ps1 -rt "/name:ConsoleArgumentsTests*"

.EXAMPLE
# Run tests and show timing data
.\test.ps1 -t
#>

[CmdletBinding(PositionalBinding=$false)]
param(
    [Alias("h", "help")]
    [switch]$ShowHelp,

    [Alias("c")]
    [ValidateSet("Debug", "Release")]
    [string]$Configuration = "Debug",

    [Alias("p")]
    [ValidateSet("x64", "arm64")]
    [string]$Platform = "x64",

    [Alias("rt")]
    [switch]$RunTests,

    [Alias("t")]
    [switch]$ShowTiming,

    [System.Collections.IDictionary]$BuildTimings,
    [TimeSpan]$BuildTotalTime,

    [Parameter(ValueFromRemainingArguments=$true, Position=0)]
    [string[]]$FilterArgs
)

if ($ShowHelp) {
    Get-Help $PSCommandPath -Detailed
    exit 0
}

$ErrorActionPreference = "Stop"
$timings = [ordered]@{}
$totalTimer = [System.Diagnostics.Stopwatch]::StartNew()
$stageTimer = [System.Diagnostics.Stopwatch]::StartNew()

Write-Host "=== Checking Prerequisites for Testing ===" -ForegroundColor Cyan
Write-Host "Target Configuration: $Configuration" -ForegroundColor Yellow
Write-Host "Target Platform: $Platform" -ForegroundColor Yellow

# 1. Check for Rust test tools
if (-not (Get-Command "cargo" -ErrorAction SilentlyContinue)) {
    Write-Error "Actionable Error: 'cargo' command not found."
    exit 1
}

# 2. Check for TAEF (Test Authoring and Execution Framework) in the terminal repo
$terminalRepo = "..\terminal"
$taefPath = Get-ChildItem -Path "$terminalRepo\packages\Microsoft.Taef.*\build\Binaries\$Platform\te.exe" | Select-Object -First 1 | Select-Object -ExpandProperty FullName

if (-not $taefPath -or -not (Test-Path $taefPath)) {
    Write-Error "Actionable Error: TAEF (te.exe) for $Platform not found in the terminal packages directory.`nPlease ensure the terminal repository has been built to restore its NuGet dependencies."
    exit 1
}

# 3. Check for the hardcoded OpenConsole path expected by src/condriver/mod.rs
$modRsPath = "src\condriver\mod.rs"
$expectedOpenConsolePath = ""

if (Test-Path $modRsPath) {
    $line = Select-String -Path $modRsPath -Pattern "let open_console_path = r`"(.*OpenConsole\.exe)`";"
    if ($line -and $line.Matches.Groups.Count -ge 2) {
        $expectedOpenConsolePath = $line.Matches.Groups[1].Value
    }
}
if (-not $expectedOpenConsolePath) {
    $expectedOpenConsolePath = "C:\bin\x64\wterm\terminal-1.24.10621.0\OpenConsole.exe"
}

if (-not (Test-Path $expectedOpenConsolePath)) {
    Write-Error "Actionable Error: The custom OpenConsole.exe was not found at '$expectedOpenConsolePath'.`nPlease copy it from '.\artifacts\$Configuration\$Platform\OpenConsole.exe'."
    exit 1
}

$stageTimer.Stop()
$timings["Prerequisites Check"] = $stageTimer.Elapsed
Write-Host "All prerequisites met.`n" -ForegroundColor Green

$stageTimer.Restart()
Write-Host "=== Running Terminal Host Tests (C++ TAEF) ===" -ForegroundColor Cyan
$testDll = ".\artifacts\$Configuration\$Platform\Conhost.Unit.Tests.dll"

if (-not (Test-Path $testDll)) {
    Write-Error "Actionable Error: Test DLL not found at '$testDll'. Ensure you have built the '$Configuration' configuration for '$Platform'."
    exit 1
}

$testFilter = "/select:not(@Name='*ScreenBufferTests*')"
if ($FilterArgs.Count -gt 0) {
    $testFilter = $FilterArgs[0]
}

$taefArgs = @($testDll, $testFilter)
Write-Host "Filtering Terminal Tests with: $testFilter" -ForegroundColor DarkGray

& $taefPath $taefArgs
if ($LASTEXITCODE -ne 0) {
    Write-Error "Terminal Host Tests failed for $Configuration|$Platform."
    exit $LASTEXITCODE
}
$stageTimer.Stop()
$timings["C++ TAEF Tests"] = $stageTimer.Elapsed

$stageTimer.Restart()
Write-Host "`n=== Running ConDriver Tests (Rust) ===" -ForegroundColor Cyan

# Inject dynamic OpenConsole path for the Rust integration tests
$openConsolePath = Resolve-Path ".\artifacts\$Configuration\$Platform\OpenConsole.exe" -ErrorAction Stop
$env:CONDRV_OPENCONSOLE_PATH = $openConsolePath.Path

$cargoArgs = @("test")
if ($Configuration -eq "Release") {
    $cargoArgs += "--release"
}

& cargo $cargoArgs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$stageTimer.Stop()
$timings["Rust Cargo Tests"] = $stageTimer.Elapsed

$totalTimer.Stop()

Write-Host "`n=== All tests passed successfully for $Configuration|$Platform ===" -ForegroundColor Green

if ($ShowTiming) {
    if ($BuildTimings) {
        Write-Host "`n=== Build Timing Summary ===" -ForegroundColor Magenta
        foreach ($key in $BuildTimings.Keys) {
            $elapsed = $BuildTimings[$key]
            Write-Host ("{0,-30} : {1:00}m {2:00}.{3:000}s" -f $key, $elapsed.Minutes, $elapsed.Seconds, $elapsed.Milliseconds)
        }
        Write-Host ("{0,-30} : {1:00}m {2:00}.{3:000}s" -f "Total Build Time", $BuildTotalTime.Minutes, $BuildTotalTime.Seconds, $BuildTotalTime.Milliseconds) -ForegroundColor Magenta
    }

    Write-Host "`n=== Test Timing Summary ===" -ForegroundColor Magenta
    foreach ($key in $timings.Keys) {
        $elapsed = $timings[$key]
        Write-Host ("{0,-30} : {1:00}m {2:00}.{3:000}s" -f $key, $elapsed.Minutes, $elapsed.Seconds, $elapsed.Milliseconds)
    }
    Write-Host ("{0,-30} : {1:00}m {2:00}.{3:000}s" -f "Total Test Time", $totalTimer.Elapsed.Minutes, $totalTimer.Elapsed.Seconds, $totalTimer.Elapsed.Milliseconds) -ForegroundColor Magenta

    if ($BuildTimings) {
        $grandTotal = $BuildTotalTime.Add($totalTimer.Elapsed)
        Write-Host "`n=== Grand Total ===" -ForegroundColor Magenta
        Write-Host ("{0,-30} : {1:00}m {2:00}.{3:000}s" -f "Total Build & Test Time", $grandTotal.Minutes, $grandTotal.Seconds, $grandTotal.Milliseconds) -ForegroundColor Magenta
    }
}
