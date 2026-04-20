# con-drv

A native Windows wrapper (written in Rust) to launch the Gemini CLI in an external Windows Terminal (`wt.exe`), seamlessly connected to your active Visual Studio Code instance via the Gemini CLI Companion extension.

## Features
- Automatically finds the current active VS Code IDE Companion session for your workspace based on the working directory.
- Resolves the correct Process ID (PID).
- Launches a new external `wt.exe` window running Gemini CLI with any specified arguments (e.g., `--debug`, `--model`) while securely passing the `GEMINI_CLI_IDE_PID` to maintain the IDE connection.

## Repository Structure

To help new contributors navigate the project, here is a high-level overview of the codebase:

- `src/main.rs`: The main entry point. Handles CLI parsing and routes execution to the standard launcher or the orchestrator.
- `src/lib.rs`: Core library definitions and module exports.
- `src/condriver/`: The Console Driver (`condriver`) module. This is the heart of the "White-Box" process orchestration. It dynamically loads our custom `winconpty.dll` to spawn the `OpenConsole.exe` ConPTY engine, implementing the custom named pipe telemetry and prompt detection logic.
- `src/bin/`: Additional standalone binaries or helper scripts.
- `docs/`: In-depth architectural analysis and design specifications.
  - `docs/specs/`: Technical specifications for features (e.g., `condriver` design).
  - `docs/plans/`: Step-by-step implementation plans for current and future work.
  - *Key Reading:* [`docs/windows-terminal-architecture-analysis.md`](docs/windows-terminal-architecture-analysis.md) and [`docs/clean-text-extraction-strategy.md`](docs/clean-text-extraction-strategy.md).
- `tests/`: End-to-end and integration tests verifying the native orchestration logic.

## Concurrency & Multi-Instance Support
This wrapper natively supports and safely encourages running multiple instances of the Gemini CLI concurrently.

1. **Isolated State:** The Gemini CLI isolates all session logs and context into workspace-specific subdirectories (e.g., `~/.gemini/tmp/<workspace_name>`).
2. **Multi-Window IDE Safety:** The VS Code Companion extension spawns a separate server for every open window, generating unique discovery JSON files bound to specific workspace paths. `con-drv` securely parses these files to guarantee your CLI session only ever connects to the exact VS Code window that owns its working directory, preventing crosstalk.
3. **Parallel Execution:** You can safely launch parallel agents across different projects, or use the built-in Git Worktree flag (`gemini -w`) to spin up an isolated agent to work on a concurrent feature branch without stepping on your main session's toes.

## Version
0.0.1

**Author:** Jacek Błaszczyński
**Assistance:** Gemini CLI
