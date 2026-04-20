# SPDX-License-Identifier: AGPL-3.0-only
# Copyright © 2026 Jacek Błaszczyński

<#
.SYNOPSIS
Builds the ConDriver Rust project and the essential Windows Terminal components.

.DESCRIPTION
This script safely builds ONLY the specific components required from the Terminal 
repository (OpenConsole.exe and optionally Conhost.Unit.Tests.dll) for the specified 
configuration and platform. It bypasses the massive 20-minute UI/AppX build of the 
full Windows Terminal solution.

.PARAMETER Configuration
Specifies the build configuration. Valid values are 'Debug' and 'Release'. 
Defaults to 'Debug'. Aliases: -c

.PARAMETER Platform
Specifies the target architecture. Valid values are 'x64' and 'arm64'. 
Defaults to 'x64'. Aliases: -p

.PARAMETER Target
Specifies the build target. Valid values are 'Build', 'Clean', and 'Rebuild'. 
Defaults to 'Build'. Aliases: -tgt

.PARAMETER BuildTests
If specified, also compiles the C++ terminal unit tests (Conhost.Unit.Tests.dll) 
alongside the main executable.

.PARAMETER RunTests
If provided, compiles the tests and then automatically invokes test.ps1.
Accepts an optional string to act as a test filter for the C++ TAEF test runner.
If no string is provided, it defaults to running all tests EXCEPT the massive 
ScreenBufferTests matrix (which takes ~15 minutes to run). Aliases: -rt

.PARAMETER ShowTiming
If specified, prints a summary of the time taken for each stage of the script. Aliases: -t

.EXAMPLE
# Build the default Debug/x64 binaries (No tests compiled)
.\build.ps1

.EXAMPLE
# Clean all Rust and C++ artifacts for the default configuration
.\build.ps1 -tgt Clean

.EXAMPLE
# Rebuild the Release/x64 binaries from scratch
.\build.ps1 -c Release -tgt Rebuild

.EXAMPLE
# Build and run all tests (Rust + C++), skipping the slow ScreenBuffer tests
.\build.ps1 -rt

.EXAMPLE
# Build, run tests, and show timing data
.\build.ps1 -rt -t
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

    [Alias("tgt")]
    [ValidateSet("Build", "Clean", "Rebuild")]
    [string]$Target = "Build",

    [switch]$BuildTests,

    [Alias("rt")]
    [switch]$RunTests,

    [Alias("t")]
    [switch]$ShowTiming,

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

Write-Host "=== Checking Prerequisites for Building ===" -ForegroundColor Cyan
Write-Host "Target Configuration: $Configuration" -ForegroundColor Yellow
Write-Host "Target Platform: $Platform" -ForegroundColor Yellow

# Check if RunTests was explicitly passed
$shouldRunTests = $RunTests.IsPresent

$testFilter = "/select:not(@Name='*ScreenBufferTests*')"
if ($FilterArgs.Count -gt 0) {
    $testFilter = $FilterArgs[0]
}

# 1. Check for Rust
if (-not (Get-Command "cargo" -ErrorAction SilentlyContinue)) {
    Write-Error "Actionable Error: 'cargo' command not found. Install Rust via rustup.rs."
    exit 1
}

# 2. Check for Visual Studio 2022 with C++ Compiler (MSVC)
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) {
    Write-Error "Actionable Error: Visual Studio Installer not found (vswhere.exe missing)."
    exit 1
}

$msbuild = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find MSBuild\**\Bin\MSBuild.exe | Select-Object -First 1

if (-not $msbuild -or -not (Test-Path $msbuild)) {
    Write-Error "Actionable Error: MSBuild.exe not found within the detected Visual Studio installation."
    exit 1
}

# 3. Terminal Dependency checks
$terminalRepo = "..\terminal"
$terminalGitUrl = "https://github.com/4creators/terminal.git"

if (-not (Test-Path $terminalRepo)) {
    Write-Host "Terminal dependency not found. Cloning from $terminalGitUrl into $terminalRepo..." -ForegroundColor Yellow
    & git clone -b master $terminalGitUrl $terminalRepo
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Actionable Error: Failed to clone terminal repository."
        exit $LASTEXITCODE
    }
} else {
    Push-Location $terminalRepo
    $remoteUrl = & git config --get remote.origin.url
    if ($remoteUrl -and $remoteUrl -notmatch "4creators/terminal") {
        Write-Error "Actionable Error: The repository at '$terminalRepo' points to '$remoteUrl'. This build requires the specific dependency fork at '$terminalGitUrl'."
        Pop-Location
        exit 1
    }
    
    $currentBranch = & git rev-parse --abbrev-ref HEAD
    if ($currentBranch -ne "master") {
        Write-Warning "The terminal dependency is on branch '$currentBranch'. You may need to checkout 'master' to ensure the ConDriver telemetry hooks are present."
    }
    Pop-Location
}

$stageTimer.Stop()
$timings["Prerequisites Check"] = $stageTimer.Elapsed

$stageTimer.Restart()
Write-Host "`n=== Restoring Terminal Dependencies (NuGet) ===" -ForegroundColor Cyan
Push-Location $terminalRepo
$nuget = ".\dep\nuget\nuget.exe"
if (Test-Path $nuget) {
    & $nuget restore .\dep\nuget\packages.config -PackagesDirectory .\packages
} else {
    Write-Warning "nuget.exe not found in dep\nuget\. MSBuild will attempt to rely on cached packages."
}
Pop-Location
$stageTimer.Stop()
$timings["NuGet Restore"] = $stageTimer.Elapsed

Write-Host "`n=== Building Custom Windows Terminal Components (C++) ===" -ForegroundColor Cyan
$conDrvDirName = (Get-Item .).Name # Get current directory name
Push-Location $terminalRepo
$terminalRoot = "$(Get-Location)\" # Required for MSBuild to resolve $(SolutionDir) correctly

# Stage: Build Product Code
$stageTimer.Restart()
$prodProj = "src\host\exe\Host.EXE.vcxproj"
Write-Host " -> Compiling $prodProj (Product Code) - Target: $Target" -ForegroundColor DarkGray
& $msbuild $prodProj /t:$Target /p:Configuration=$Configuration /p:Platform=$Platform /p:SolutionDir=$terminalRoot /p:ConDrvDirName=$conDrvDirName
if ($LASTEXITCODE -ne 0) {
    Write-Error "Failed to build $prodProj ($Configuration|$Platform)"
    Pop-Location
    exit $LASTEXITCODE
}

$conptyProj = "src\winconpty\dll\winconptydll.vcxproj"
Write-Host " -> Compiling $conptyProj (ConPTY Library) - Target: $Target" -ForegroundColor DarkGray
& $msbuild $conptyProj /t:$Target /p:Configuration=$Configuration /p:Platform=$Platform /p:SolutionDir=$terminalRoot /p:ConDrvDirName=$conDrvDirName
if ($LASTEXITCODE -ne 0) {
    Write-Error "Failed to build $conptyProj ($Configuration|$Platform)"
    Pop-Location
    exit $LASTEXITCODE
}
$stageTimer.Stop()
$timings["C++ Product Build"] = $stageTimer.Elapsed

# Stage: Build Test Code
if ($BuildTests -or $shouldRunTests) {
    $stageTimer.Restart()
    $testProj = "src\host\ut_host\Host.UnitTests.vcxproj"
    Write-Host "`n -> Compiling $testProj (Test Code) - Target: $Target" -ForegroundColor DarkGray
    & $msbuild $testProj /t:$Target /p:Configuration=$Configuration /p:Platform=$Platform /p:SolutionDir=$terminalRoot /p:ConDrvDirName=$conDrvDirName
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Failed to build $testProj ($Configuration|$Platform)"
        Pop-Location
        exit $LASTEXITCODE
    }
    $stageTimer.Stop()
    $timings["C++ Tests Build"] = $stageTimer.Elapsed
}
Pop-Location

$stageTimer.Restart()
Write-Host "`n=== Processing ConDriver (Rust) ===" -ForegroundColor Cyan
if ($Target -eq "Clean" -or $Target -eq "Rebuild") {
    Write-Host " -> Cleaning Rust Cargo target" -ForegroundColor DarkGray
    & cargo clean
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

if ($Target -eq "Build" -or $Target -eq "Rebuild") {
    $cargoArgs = @("build")
    $cargoOutDir = "target\debug"
    if ($Configuration -eq "Release") {
        $cargoArgs += "--release"
        $cargoOutDir = "target\release"
    }

    Write-Host " -> Building Rust Cargo target" -ForegroundColor DarkGray
    & cargo $cargoArgs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    # Copy Rust artifacts to the unified directory
    $artifactsDir = ".\artifacts\$Configuration\$Platform"
    if (-not (Test-Path $artifactsDir)) { New-Item -ItemType Directory -Force -Path $artifactsDir | Out-Null }

    Write-Host " -> Copying ConDriver artifacts to $artifactsDir" -ForegroundColor DarkGray
    Copy-Item -Path "$cargoOutDir\con-drv.exe" -Destination $artifactsDir -Force
    if (Test-Path "$cargoOutDir\con-drv.pdb") {
        Copy-Item -Path "$cargoOutDir\con-drv.pdb" -Destination $artifactsDir -Force
    }
}

$stageTimer.Stop()
$timings["Rust $Target & Copy"] = $stageTimer.Elapsed

$totalTimer.Stop()

Write-Host "`n=== Build completed successfully ===" -ForegroundColor Green

if ($ShowTiming -and -not $shouldRunTests) {
    Write-Host "`n=== Build Timing Summary ===" -ForegroundColor Magenta
    foreach ($key in $timings.Keys) {
        $elapsed = $timings[$key]
        Write-Host ("{0,-30} : {1:00}m {2:00}.{3:000}s" -f $key, $elapsed.Minutes, $elapsed.Seconds, $elapsed.Milliseconds)
    }
    Write-Host ("{0,-30} : {1:00}m {2:00}.{3:000}s" -f "Total Build Time", $totalTimer.Elapsed.Minutes, $totalTimer.Elapsed.Seconds, $totalTimer.Elapsed.Milliseconds) -ForegroundColor Magenta
}

if ($shouldRunTests) {
    Write-Host "`n=== Invoking Tests ===" -ForegroundColor Cyan
    $testArgs = @{ Configuration = $Configuration; Platform = $Platform }
    
    if ($ShowTiming) {
        $testArgs.ShowTiming = $true
        $testArgs.BuildTimings = $timings
        $testArgs.BuildTotalTime = $totalTimer.Elapsed
    }
    
    $testArgs.RunTests = $true

    if ($FilterArgs.Count -gt 0) {
        & .\test.ps1 @testArgs $FilterArgs[0]
    } else {
        & .\test.ps1 @testArgs
    }
    exit $LASTEXITCODE
}
