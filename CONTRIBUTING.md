# Contributing to ConDriver

Thank you for contributing to ConDriver! This document outlines the development workflow, architectural guidelines, and project-specific rules to ensure a smooth onboarding and collaboration process.

## Architectural Philosophy

`con-drv` is a native Windows wrapper (Rust) that orchestrates TUI applications using custom Windows Terminal stack. 

Because modern Text User Interfaces (TUIs) rely on complex Virtual Terminal (VT) sequences that standard OS pipes fail to handle, we use a **"White-Box" Orchestration** approach:
* We spawn a headless `OpenConsole.exe` (the Windows Terminal ConPTY engine).
* The engine is modified to expose a pristine, plain-text hook of its internal `TextBuffer` state via a named pipe (the `--driver-pipe` argument).
* The Rust `condriver` module reads this named pipe to interact deterministically with the UI state.

**Do not attempt to implement standard piped I/O (`stdout`/`stdin`) to read the TUI state, as this will disable the interactive features of the target application.**

## Workflow and Planning

This project follows a strict plan-driven development workflow:
1. **Design Specifications:** Before implementing new features, ensure there is a technical specification in `docs/specs/` detailing the architecture.
2. **Implementation Plans:** All major work is driven by step-by-step checklists in `docs/plans/`. When picking up a task, adhere to the active implementation plan.
3. **Verification Before Completion:** Always verify your changes locally before claiming completion. Empirical reproduction and verification are mandatory.
4. **Test-Driven Development:** When fixing bugs or adding functionality, always implement the relevant unit or end-to-end tests first to confirm the failure state before writing the implementation code.

## Build and Testing Requirements

This project uses `build.ps1` and `test.ps1` to orchestrate compilation and testing for both the Rust `con-drv` wrapper and the C++ Windows Terminal dependency.

### Prerequisites
1. **Rust (cargo):** Installed via [rustup.rs](https://rustup.rs/).
2. **Visual Studio 2022:** Installed with the "Desktop development with C++" workload.
3. **Terminal Dependency:** Clone `https://github.com/4creators/terminal.git` at `..\terminal` (relative to the main repo) and checkout the `master` branch.

### Terminal Dependencies
The custom C++ terminal utilizes a hybrid package management system. `build.ps1` handles these automatically:
* **vcpkg (Manifest Mode):** Compiles static C++ libraries during MSBuild. Key dependencies include `fmt`, `ms-gsl`, `jsoncpp`, `cli11`, and `cmark`.
* **NuGet:** Restores Microsoft frameworks and build tools before MSBuild execution. Key dependencies include `Microsoft.Taef` (testing), `Microsoft.UI.Xaml` (WinUI), and `Microsoft.Windows.CppWinRT`.

### Building
The `build.ps1` script restores dependencies, compiles the necessary C++ components (specifically `OpenConsole.exe` and its companion `winconpty.dll` ConPTY engine, skipping the full terminal UI), compiles Rust, and outputs artifacts to `.\artifacts\`.

```powershell
# Build Debug/x64 product code only (default)
.\build.ps1

# Build Release/x64 and include C++ test DLLs
.\build.ps1 -c Release -BuildTests

# Clean or rebuild artifacts
.\build.ps1 -tgt Clean
.\build.ps1 -c Release -tgt Rebuild
```

### Testing Setup (White-Box E2E)
Testing uses `test.ps1` to run Rust tests and C++ TAEF tests from the `.\artifacts\` directory.

**TAEF Filtering:** By default, test runs use the TAEF filter `/select:not(@Name='*ScreenBufferTests*')` to skip the 15-minute screen buffer matrix. You can override this by passing a custom filter string to the `-rt` (RunTests) parameter.

```powershell
# Run Rust tests and default C++ tests (skips ScreenBufferTests)
.\test.ps1

# Build and run default tests
.\build.ps1 -rt

# Run tests with a custom TAEF filter (e.g., only ConsoleArgumentsTests)
.\test.ps1 -rt "/name:ConsoleArgumentsTests*"

# Build, run default tests, and output detailed execution timing (-t)
.\build.ps1 -rt -t
```

### Testing Mandates
* **Prove Before Commit:** All new functionality must be proven to work with tests before committing.
* **All Tests Must Pass:** Ensure the test suite passes (`.\test.ps1`) before pushing.
* **Focused Testing:** Write focused tests for specific features. Avoid monolithic tests.
* **Positive & Error Cases:** Include both happy path and error handling test cases.
* **Test Location:** All tests must reside in the `tests/` directory.

## Coding Standards & Commit Rules

Please adhere to the following standards when contributing:

1. **Commit Formatting:** 
   - Keep commit message lines wrapped at ~72 characters.
   - Include a `Signed-off-by:` line in every commit.
   - Example:
     ```text
     feat(condriver): implement prompt detection

     This commit introduces regex-based prompt detection via the 
     screen_telemetry named pipe, allowing synchronous orchestrator APIs.

     Signed-off-by: Your Name <your.email@example.com>
     ```
2. **Git Push Rule:** After successfully committing, push changes to `origin/upstream` on `github.com` (specifically the `4creators` domain: `github.com/4creators`).
3. **Execution Rules (for AI/Automated Agents):** Edits, actions, and code changes MUST be presented and executed strictly ONE BY ONE. Do not execute bulk changes or chain commands using `&&` on Windows (use `;` or separate lines). Wait for user confirmation between individual actions.
4. **Code Discovery:** Prefer using the `codebase-memory-mcp` knowledge graph tools (e.g., `search_graph`, `trace_path`) over standard grep/glob when exploring the repository structure.

## Documentation

If you are modifying the overarching architecture or orchestration logic, update the relevant design documents in the `docs/specs/` directory to reflect the new state. 

Welcome to the team, and happy coding!
