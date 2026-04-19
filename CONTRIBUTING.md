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

The Rust code is built with `cargo` and the C++ code in the terminal repository is built with Visual Studio 2022. Testing has strict requirements to ensure high quality and granular verification.

### Building Rust (ConDriver)
```powershell
cargo build
```

### Building C++ (Windows Terminal Hook)
The project assumes the custom terminal repository (`terminal`) is located at `../terminal` relative to the main repo (side-by-side).
In the terminal repo, we only need to build `OpenConsole.exe` and its dependencies. It is sufficient to build the host executable project:
```powershell
msbuild ..\terminal\src\host\exe\Host.EXE.vcxproj /p:Configuration=Release /p:Platform=x64
```

### Testing Setup (White-Box E2E)
Our E2E tests require the custom-compiled Windows Terminal stack that supports the telemetry hook.
1. Ensure you have built the custom `OpenConsole.exe` from the `../terminal` repository as described above.
2. When running tests, the `ConDriver` natively orchestrates this custom executable to verify terminal interactions.

### Testing Mandates
* **Prove Before Commit:** Before preparing any commit, **all new functionality must be proven to work with testing**. You cannot commit unverified code.
* **All Tests Must Pass:** Ensure the entire test suite passes (`cargo test`) before pushing or creating a PR.
* **Granular Testing:** Testing must be done in a granular way. Separate every feature and subfeature implemented into individual, focused tests. Do not write monolithic tests that check everything at once.
* **Positive & Error Cases:** Tests must comprise both positive test cases (happy path) and error test cases to confirm graceful error handling.
* **Test Location:** All tests and testing infrastructure **must be located in the `tests/` directory**.

Run standard unit tests and the white-box orchestration tests:
```powershell
cargo test
```
*Note: We prefer `pwsh` (PowerShell Core) over Windows PowerShell.*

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
