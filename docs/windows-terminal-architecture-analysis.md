# Windows Terminal & ConPTY Architecture Analysis

This document provides an architectural breakdown of the Microsoft Windows Terminal repository (`microsoft/terminal`), specifically focusing on the components required to build a custom white-box testing harness for CLI applications like `con-drv`.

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

## The Implemented Strategy: True ConPTY Orchestration

Initial attempts to manually spoof standard anonymous pipes as `--server` and `--signal` arguments failed because `OpenConsole.exe` strictly validates that the server handle is a true kernel `\Device\ConDrv\Server` ALPC endpoint. Attempting to bypass this disables the `VtIo` engine entirely, breaking modern TUI applications.

To reliably test interactive TUI applications (like the Gemini CLI), we implemented the following "White-Box" approach:

### 1. The C++ `DriverHook` (Terminal)
- **Extended ConPTY API:** We modified `winconpty.dll` to expose `ConptyCreatePseudoConsoleEx`, which accepts an additional `driverPipeName` parameter. This securely negotiates the true kernel handles while silently appending our `--driver-pipe` argument to the headless `OpenConsole.exe` command line.
- **ETW Telemetry Hook:** Inside `OpenConsole.exe`, we hooked the native `DoWriteConsole` dispatch mechanism (`_stream.cpp`). As text is written to the console buffer, it is instantly intercepted and transmitted as clean, unencoded UTF-8 text over a Named Pipe back to the orchestrator, and logged via ETW (`DriverHook_WriteStream_VT`).

### 2. The Rust Orchestrator (`con-drv`)
- **Native Invocation:** The Rust driver dynamically links against our custom `conpty.dll` (using the `conpty.lib` import library) to invoke `ConptyCreatePseudoConsoleEx`, securely spawning `OpenConsole.exe` with full TUI support.
- **The VT Handshake (Crucial):** To prevent `OpenConsole` from blocking during boot (waiting up to 3000ms in `WaitUntilDA1`), the Rust orchestrator actively monitors the raw VT output pipe. When it detects the `\x1b[c` Device Attributes query, it immediately replies with Windows Terminal's exact capabilities (`\x1b[?61;4;6;7;14;21;22;23;24;28;32;42;52c`, etc.). This instantly unblocks the console, allowing it to flush the TUI screen state.
- **Dynamic Keystrokes:** The orchestrator can dynamically parse user keybindings (e.g., `.gemini/keybindings.json`) to determine the correct submission bytes (like `enter` vs `ctrl+y`) and inject them directly into the ConPTY input pipe, seamlessly driving complex applications like `gemini.cmd -i`.
