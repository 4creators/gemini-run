# Windows Terminal & ConPTY Architecture Analysis

This document provides an architectural breakdown of the Microsoft Windows Terminal repository (`microsoft/terminal`), specifically focusing on the components required to build a custom white-box testing harness for CLI applications like `gemini-run`.

Our goal is to understand how to bypass standard OS pipes (which fail with modern TUI applications that require a real pseudo-terminal) and instead interact programmatically with the true virtual screen state of the ConPTY engine.

## Core Component Breakdown

The ConPTY (Console Pseudo-Terminal) architecture is highly modular, split into three primary C++ projects within the `src/host` directory.

### 1. The Core Engine (`hostlib.vcxproj`)
- **Target:** `ConhostV2Lib.lib` (Static Library)
- **Purpose:** This library contains the actual "brains" of the Windows console subsystem. It implements the vast majority of the logic found in `src/host/host-common.vcxitems`.
- **Key Responsibilities:**
  - Parsing and emitting Virtual Terminal (VT) escape sequences.
  - Managing the `TextBuffer` (the internal 2D grid of characters and attributes representing the screen).
  - Processing input events (keystrokes, mouse clicks) and routing them to the hosted client application (e.g., `cmd.exe` or `node.exe`).
  - Executing the State Machine that handles screen rendering and layout.
- **Testing Implication:** Because the entire terminal emulation engine is compiled as a static library, the host executable is merely a thin wrapper. This modularity means we have direct C++ access to the internal `TextBuffer` class. We can potentially hook into this library to read the pristine, plain-text representation of the screen *before* it is translated into complex VT sequences.

### 2. The COM Bridge (`Host.Proxy.vcxproj`)
- **Target:** `OpenConsoleProxy.dll` (Often renamed to `conpty.dll` by external consumers)
- **Purpose:** This dynamic library acts as the cross-process communication bridge between a Terminal Emulator (like Windows Terminal or a Rust PTY crate) and the background ConPTY server.
- **Key Responsibilities:**
  - Compiles the Interface Definition Language (IDL) files (`IConsoleHandoff.idl`, `ITerminalHandoff.idl`).
  - Generates the COM (Component Object Model) proxy and stub code required for secure data marshaling across process boundaries.
  - Negotiates with the Windows OS to spawn the `OpenConsole.exe` COM server and hand off the anonymous pipes used for VT sequence I/O.
- **Testing Implication:** This explains why external tools (like the `portable-pty` crate) look for `conpty.dll`. It is the official gateway to the `CreatePseudoConsole` API.

### 3. The Executable Host (`Host.EXE.vcxproj`)
- **Target:** `OpenConsole.exe`
- **Purpose:** This is the top-level background process spawned by the OS (via the Proxy DLL) to act as the ConPTY server for a specific client application.
- **Key Responsibilities:**
  - Defines the `wWinMain` entry point (`exemain.cpp`).
  - Parses critical internal command-line arguments (like `--headless`, `--server 0x4`, `--signal 0x8`) using the `ConsoleArguments` class.
  - Registers itself as an Out-Of-Proc COM server (`CConsoleHandoff`).
  - Statically links against `ConhostV2Lib.lib` to initialize the virtual screen and spin up the I/O threads.
- **Testing Implication:** This is our primary injection point. By modifying `exemain.cpp` and the `ConsoleArguments` parser, we can introduce a custom testing flag (e.g., `--test-hook-pipe <name>`). This flag would instruct `OpenConsole.exe` to spin up a background thread, connect to a Windows Named Pipe created by our Rust test harness, and continuously dump the clean `TextBuffer` state to that pipe.

## The Strategy: White-Box Testing via Named Pipes

To reliably test interactive TUI applications (like the Gemini CLI) without flaky GUI automation (`SendKeys`) or brittle VT sequence regex parsing, we propose the following "White-Box" approach:

1. **Modify `OpenConsole.exe`:**
   - Add a new command-line argument to the parser in `ConsoleArguments.cpp` (e.g., `--test-named-pipe`).
   - When this argument is present, `OpenConsole.exe` will connect to the specified Named Pipe.
   - Inject a hook into the `hostlib` rendering pipeline that writes the raw text contents of the internal `TextBuffer` to the Named Pipe whenever the screen updates.

2. **The Rust Test Harness (`gemini-run`):**
   - The E2E test creates a Windows Named Pipe server.
   - The test spawns `OpenConsole.exe` directly via `std::process::Command`, passing standard PTY arguments (`--headless`) *and* our custom `--test-named-pipe` argument, instructing it to launch the target TUI app.
   - The Rust test listens on the Named Pipe, receiving the perfectly parsed, plain-text output of the terminal screen, allowing for 100% deterministic assertions on the UI state.
