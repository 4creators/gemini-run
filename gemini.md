# Gemini CLI Session Handover

## Project: gemini-run
**Goal:** A native Windows wrapper (Rust) to launch the Gemini CLI in an external Windows Terminal, seamlessly connected to an active VS Code instance via the Gemini CLI Companion extension.

### Current Status
- Basic functionality (finding VS Code PID, launching terminal, injecting `GEMINI_CLI_IDE_PID`) is implemented and unit-tested.
- The wrapper successfully bypasses `pwsh` string building and uses `std::process::Command` to directly spawn the terminal.
- We discovered that while `wt.exe` (the alias) strips environment variables via its IPC architecture when spawning new tabs, executing the actual `WindowsTerminal.exe` binary directly *does* perfectly inherit and pass environment variables to its child shell.

### Anti-Patterns in Testing (Lessons Learned)
During our E2E testing attempts, we encountered several dead ends. To prevent future regression or evasion of the real end goal (verifying Gemini CLI successfully launches and connects to the IDE), adhere to these principles:

1. **Why `sysinfo` is insufficient for E2E testing:**
   Checking the environment variables of a spawned process using `sysinfo` only proves that `gemini-run` successfully *passed* the variable (`GEMINI_CLI_IDE_PID`) to the OS. It does **not** prove that the `gemini` CLI didn't crash upon startup, that it parsed the variable correctly, or that the IDE Companion extension was ready and successfully completed the handshake. A real E2E test must interact with the running CLI and verify its internal state (e.g., executing `/ide status` and reading the output).

2. **Why `SendKeys` / UI Automation is inadequate:**
   Using tools like `WScript.Shell.SendKeys` to inject keystrokes relies on the Windows GUI message pump. This requires the terminal window to be physically visible, focused, and uninterrupted on the desktop. It fails completely in headless CI/CD environments, is extremely prone to timing/race conditions (e.g., sending keys before the shell is ready to read them), and steals mouse/keyboard focus from the user.

3. **Gemini CLI's Console Expectations (The TUI requirement):**
   The Gemini CLI is a modern Text User Interface (TUI) built with libraries like Ink (Node.js). It expects a true pseudo-terminal (PTY) environment that supports rich Virtual Terminal (VT) sequences and interactive states. If it is run with standard piped I/O (`stdout`/`stdin`), it detects that it is not in a TTY environment (`stdout.isTTY == false`) and disables its interactive features. Attempting to force interactive components (like `/ide status`) in a headless/piped environment results in fatal crashes (e.g., exit code 42).

### The Testing Roadblock (TUI vs Pipes)
We need a robust E2E test to verify that the Gemini CLI successfully connects to the IDE.
- **Standard Pipes Fail:** Windows Terminal is a DirectX GUI app. It detaches standard OS pipes (`stdout`/`stdin`). We cannot read Gemini's output by simply piping the terminal process.
- **PTY Libraries (portable-pty):** Attempting to use headless Pseudo Consoles (ConPTY) via `portable-pty` proved highly problematic. It defaults to the legacy `conhost.exe`, which fails to correctly render Gemini's modern React-based TUI (Ink). Sideloading the modern `OpenConsole.exe` and `conpty.dll` into the test runner directory also presented significant friction and compilation warnings.

### Windows Terminal Architecture Analysis
- **WindowsTerminal.exe:** The modern UI layer (DirectX). Does not talk directly to shells.
- **CreatePseudoConsole (ConPTY API):** The "glue" API.
- **OpenConsole.exe:** The Console Host (ConPTY server). It translates classic Windows Console API calls from the shell (`cmd.exe`) into modern Virtual Terminal (VT) sequences that the UI layer renders.
- **cmd.exe / gemini.cmd:** The actual shell/process running the TUI.

### Next Session: The Chosen Path Forward
We have decided to abandon black-box PTY crates, flaky UI automation (`SendKeys`), and surface-level process inspection (`sysinfo`).
In the next session, we will implement **Option 1: White-Box Testing via Custom Terminal Hooks**.

1. **Leverage Custom Build:** We will use the user's custom-compiled Windows Terminal stack located at `C:\bin\x64\wterm\`.
2. **Inject Testing Facilities:** We will modify the C++ source code of `OpenConsole.exe` (or `WindowsTerminal.exe`) to expose a testing interface (e.g., a named pipe or shared memory buffer).
3. **Read TUI State Natively:** Because `OpenConsole` maintains the true state of the virtual screen grid before translating it to VT sequences, our Rust test suite will connect to this custom hook to definitively read the exact text on the screen (verifying the `/ide status` output) without dealing with ANSI escape codes or window focus issues.
