# gemini-run

A native Windows wrapper (written in Rust) to launch the Gemini CLI in an external Windows Terminal (`wt.exe`), seamlessly connected to your active Visual Studio Code instance via the Gemini CLI Companion extension.

## Features
- Automatically finds the current active VS Code IDE Companion session for your workspace based on the working directory.
- Resolves the correct Process ID (PID).
- Launches a new external `wt.exe` window running Gemini CLI with any specified arguments (e.g., `--debug`, `--model`) while securely passing the `GEMINI_CLI_IDE_PID` to maintain the IDE connection.

## Concurrency & Multi-Instance Support
This wrapper natively supports and safely encourages running multiple instances of the Gemini CLI concurrently.

1. **Isolated State:** The Gemini CLI isolates all session logs and context into workspace-specific subdirectories (e.g., `~/.gemini/tmp/<workspace_name>`).
2. **Multi-Window IDE Safety:** The VS Code Companion extension spawns a separate server for every open window, generating unique discovery JSON files bound to specific workspace paths. `gemini-run` securely parses these files to guarantee your CLI session only ever connects to the exact VS Code window that owns its working directory, preventing crosstalk.
3. **Parallel Execution:** You can safely launch parallel agents across different projects, or use the built-in Git Worktree flag (`gemini -w`) to spin up an isolated agent to work on a concurrent feature branch without stepping on your main session's toes.

## Version
0.0.1

**Author:** Jacek Błaszczyński
**Assistance:** Gemini CLI
