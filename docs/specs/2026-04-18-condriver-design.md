# Design Spec: `condriver` (Console Driver) Module

**Status:** Draft
**Date:** 2026-04-18
**Author:** Jacek BÅ‚aszczyÅ„ski & Gemini CLI

## 1. Goal
Implement a robust, programmatic "driver" for the target CLI application that allows ConDriver - Console Driver to act as an orchestrator. This module will bypass the limitations of standard ConPTY by leveraging a custom "white-box" hook into the Windows Terminal `TextBuffer`.

## 2. CLI Interface
The orchestrator mode is activated via the `--link` flag. It uses a standard `--` delimiter to separate launcher arguments from the driven application's arguments.

### Flags:
*   `--link` (Short: `-l`): Activates the `condriver` mode.
*   `--quiet` (Short: `-q`): Silences launcher-specific status messages.
*   `--log:<target>[:<param>]`: structured colon-delimited logging configuration.
    *   `--log:console`: Echoes the clean `screen_telemetry` to the current terminal.
    *   `--log:file:<path>`: Streams clean text to a specified file.
    *   `--log:memory`: Maintains the last N lines in a ring buffer for programmatic access.

### Example Usage:
```bash
condriver --link --log:console --log:file:session.log -q -- -i --model flash
```

## 3. Architecture & Components

The `condriver` module (located in `src/condriver/`) manages the lifecycle of the `OpenConsole.exe` headless server and orchestrates three distinct data streams.

### 3.1 Data Streams (Pipes)
1.  **`remote_input`** (Anonymous Pipe):
    *   **Direction:** Launcher -> Target CLI
    *   **Purpose:** Transmits raw keystrokes and control codes.
    *   **Protocol:** 
        *   *Commands/Text:* Sent as raw bytes (e.g., `b"/ide status"`).
        *   *Control Chars:* Sent as raw hex bytes (e.g., `\x19` for `Ctrl+Y`).
        *   *Special Keys:* Use VT encoding (e.g., `\x1B[A` for Up Arrow) for future TUI navigation.
2.  **`raw_vt_output`** (Standard ConPTY Pipe):
    *   **Direction:** Target CLI -> Launcher
    *   **Purpose:** The standard ANSI/VT encoded stream. This stream **must** be drained to prevent the client process from blocking. It is used for preserving visual fidelity (colors, bolding) when echoing to the user.
3.  **`screen_telemetry`** (Named Pipe Hook):
    *   **Direction:** `OpenConsole.exe` (TextBuffer) -> Launcher
    *   **Purpose:** A pristine, plain-text stream of the virtual screen state, extracted directly from the engine's memory before VT-encoding. This is the source of truth for orchestration logic.

### 3.2 The `ConDriver` Struct
```rust
pub struct ConDriver {
    process: std::process::Child,
    remote_input: std::fs::File,
    raw_vt_output: std::fs::File,
    screen_telemetry: std::fs::File,
    log_targets: Vec<LogTarget>,
}
```

## 4. Key Logic: "Wait for Prompt"
The driver provides a synchronous-feeling API for the orchestrator logic.

### `wait_for_idle(timeout, prompt_regex)`
1.  Continuously reads from the `screen_telemetry` pipe.
2.  Dispatches chunks to the active `log_targets`.
3.  Monitors the "tail" of the accumulated buffer.
4.  Returns control to the caller only when the tail matches the `prompt_regex`, indicating the target CLI is ready for the next command.

## 5. Implementation Strategy

1.  **Low-Level Orchestration:** ConDriver will bypass high-level process wrappers and natively spawn `OpenConsole.exe` using the Win32 `CreateProcessW` API.
    *   *Rationale:* This provides direct access to `STARTUPINFOEXW` and the `PROC_THREAD_ATTRIBUTE_LIST`. It allows for "official" ConPTY handle injection and precise control over process security and inheritance, ensuring parity with the Microsoft production C++ stack.
2.  **C++ Hook:** Requires a companion change in the terminal repository to implement the `--test-hook-pipe` argument and `TextBuffer` extraction logic.
3.  **Real-time Echo:** To maintain a "native" feel, `raw_vt_output` will be streamed directly to `stdout` while logic happens in the background.

## 6. Testing Plan
*   **Unit Tests:** Verify the structured CLI parser.
*   **E2E Test:** A new "White-Box" test that spawns the driver and asserts on the `screen_telemetry` data for a successful connection.

