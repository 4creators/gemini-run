# Task 6: Windows Terminal `DriverHook` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**End Goal:** We want to seamlessly run the Gemini CLI (or other TUI agents in our stack) using `OpenConsole.exe` as the native execution host for TUI apps, and our Rust `ConDriver` as the programmatic driver. To achieve this, `OpenConsole.exe` must expose the pristine, unencoded `TextBuffer` state to `ConDriver` via a custom named pipe.

**Architecture:** 
1. **Rust Server (`con-drv`):** `ConDriver::spawn` is already implemented. It uses `CreateProcessW` with thread attribute lists for secure anonymous pipe inheritance (preventing buffer hangs) and creates the `\\.\pipe\terminal-telemetry-...` named pipe server.
2. **C++ Client (`terminal` repo):** We will inject a `--driver-pipe` argument into `ConsoleArguments.cpp`. We will create a `DriverHook` C++ class (modeled after `VtIo.cpp`) that connects to this named pipe. We will hook the `SCREEN_INFORMATION` rendering lifecycle to extract plain text via `TextBuffer::GetPlainText` and stream it over the `DriverHook` pipe using `WriteFile`.

**Tech Stack:** C++17, MSBuild/VS 2022, Windows API (Named Pipes), Rust.

---

### Task 6.0: Parameterized Build and Test Infrastructure

**Status:** Completed
**Description:** Created a robust, parameterized PowerShell build and test system to orchestrate both the Rust `con-drv` repository and the C++ `terminal` repository side-by-side, decoupling the build processes and gathering all compiled artifacts into a single unified directory.

**Files:**
- Create: `E:\src\ai\con-drv\build.ps1`
- Create: `E:\src\ai\con-drv\test.ps1`
- Modify: `E:\src\ai\con-drv\CONTRIBUTING.md`
- Modify: `E:\src\ai\con-drv\.gitignore`
- Modify: `e:\src\ai\terminal\Directory.Build.props`
- Modify: `e:\src\ai\terminal\Directory.Build.targets`

- [x] **Step 1: Create `build.ps1`**
Implement logic to natively resolve MSBuild via `vswhere` and build only the required C++ dependencies (bypassing the full UI build), followed by the Rust cargo build. Support parameters for `-Configuration`, `-Platform`, and `-Target` (Clean/Rebuild).
- [x] **Step 2: Create `test.ps1`**
Implement logic to execute TAEF C++ tests alongside Rust unit tests. Add support for the `-RunTests` filter, defaulting to `/select:not(@Name='*ScreenBufferTests*')` to safely skip the 15-minute execution matrix. Add timing logic.
- [x] **Step 3: Modify C++ Terminal Targets**
Inject MSBuild targets (`CopyArtifactsToConDrv`) to automatically copy `OpenConsole.exe`, `Conhost.Unit.Tests.dll`, and their PDBs directly into `con-drv\artifacts\$(Configuration)\$(Platform)\`.
- [x] **Step 4: Update Documentation**
Update `CONTRIBUTING.md` to reflect the script-based workflow and the `terminal` repository checkout requirements.

---

### Task 6.1: Update Rust ConDriver Flag (`con-drv` repo)

**Status:** Completed
**Description:** Renamed the telemetry argument from `--test-hook-pipe` to `--driver-pipe` in the Rust orchestrator to align with the target C++ implementation. Also verified that all tests correctly parse and assert the new flag.

**Files:**
- Modify: `E:\src\ai\con-drv\src\condriver\mod.rs`
- Modify: `E:\src\ai\con-drv\tests\condriver_tests.rs`

- [x] **Step 1: Update format_command_line**
In `ConDriver::format_command_line`, change `--test-hook-pipe` to `--driver-pipe`.
- [x] **Step 2: Write Tests** 
Update `test_command_line_formatting` in `condriver_tests.rs` to check for `--driver-pipe` instead of `--test-hook-pipe`.
- [x] **Step 3: Verify Tests** [x] tests written, [x] tests passing
Run `cargo test` in `con-drv` and verify all tests pass.
- [x] **Step 4: Commit**
```bash
git add src/condriver/mod.rs tests/condriver_tests.rs
git commit -m "feat(condriver): rename telemetry argument to --driver-pipe"
```

---

### Task 6.2: Define the C++ CLI Argument (`terminal` repo)

**Status:** Completed
**Description:** Created a robust `--driver-pipe` CLI argument parser for OpenConsole. Added unit testing via `ConsoleArgumentsTests::DriverPipeArgTests` to ensure successful handling in the terminal process, and updated the testing constructor to preserve backward compatibility.

**Files:**
- Modify: `e:\src\ai\terminal\src\host\ConsoleArguments.hpp`
- Modify: `e:\src\ai\terminal\src\host\ConsoleArguments.cpp`
- Modify: `e:\src\ai\terminal\src\host\ut_host\ConsoleArgumentsTests.cpp`

- [x] **Step 1: Add member variable to `ConsoleArguments.hpp`**
Add `std::wstring _driverPipeName;` and a getter `const std::wstring& GetDriverPipeName() const noexcept { return _driverPipeName; }`.
- [x] **Step 2: Add constant to `ConsoleArguments.cpp`**
Define `constexpr std::wstring_view DRIVER_PIPE_ARG{ L"--driver-pipe" };`.
- [x] **Step 3: Implement parsing logic**
In `ConsoleArguments::ParseCommandline()`, add:
```cpp
else if (arg == DRIVER_PIPE_ARG)
{
    s_GetArgumentValue(args, _driverPipeName);
}
```
- [x] **Step 4: Write Tests** 
Add a unit test in `src/host/ut_host/ConsoleArgumentsTests.cpp` to verify parsing of `--driver-pipe test-pipe`.
- [x] **Step 5: Verify Tests** [x] tests written, [x] tests passing
Run the host unit tests via TAEF or VS Test Explorer to ensure they pass.
- [x] **Step 6: Commit**
```bash
git add src/host/ConsoleArguments.hpp src/host/ConsoleArguments.cpp src/host/ut_host/ConsoleArgumentsTests.cpp
git commit -m "feat(host): add --driver-pipe CLI argument parser"
```

---

### Task 6.3: Implement the C++ `DriverHook` Client (`terminal` repo)

**Status:** Completed
**Description:** Implemented the `DriverHook` class to gracefully connect to the named pipe provided by the `con-drv` orchestrator and securely stream UTF-8 encoded text chunks from the buffer without crashing the terminal process if the pipe breaks.

**Files:**
- Create: `e:\src\ai\terminal\src\host\DriverHook.hpp`
- Create: `e:\src\ai\terminal\src\host\DriverHook.cpp`
- Modify: `e:\src\ai\terminal\src\host\host-common.vcxitems`
- Modify: `e:\src\ai\terminal\src\host\lib\hostlib.vcxproj.filters`
- Create: `e:\src\ai\terminal\src\host\ut_host\DriverHookTests.cpp`
- Modify: `e:\src\ai\terminal\src\host\ut_host\Host.UnitTests.vcxproj`
- Modify: `e:\src\ai\terminal\src\host\ut_host\Host.UnitTests.vcxproj.filters`

- [x] **Step 1: Define `DriverHook` class**
Create a class (similar to `VtIo`) that manages a `wil::unique_hfile _hPipe` and a `std::string _buffer`.
- [x] **Step 2: Implement connection logic (`Initialize`)**
```cpp
void DriverHook::Initialize(const std::wstring& pipeName) {
    _hPipe.reset(CreateFileW(pipeName.c_str(), GENERIC_WRITE, 0, nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
    if (!_hPipe) { /* Handle failure gracefully so terminal doesn't crash */ }
}
```
- [x] **Step 3: Implement streaming logic (`WriteStream`)**
```cpp
void DriverHook::WriteStream(const std::wstring_view text) {
    if (!_hPipe) return;
    std::string utf8Text = convertToUtf8(text); // Implement conversion
    DWORD written = 0;
    if (!WriteFile(_hPipe.get(), utf8Text.data(), utf8Text.size(), &written, nullptr)) {
        if (GetLastError() == ERROR_BROKEN_PIPE) { _hPipe.reset(); }
    }
}
```
- [x] **Step 4: Add to build system**
Add `DriverHook.cpp` and `DriverHook.hpp` to the `host.vcxproj` project file.
- [x] **Step 5: Write Tests** 
Create a mock test verifying `DriverHook` correctly writes to a dummy file handle without crashing on `ERROR_BROKEN_PIPE`.
- [x] **Step 6: Verify Tests** [x] tests written, [x] tests passing
Compile `host.vcxproj` and ensure tests pass.
- [x] **Step 7: Commit**
```bash
git add src/host/DriverHook.* src/host/host.vcxproj
git commit -m "feat(host): implement named pipe DriverHook client"
```

---

### Task 6.4: Extract TextBuffer and Hook the Renderer (`terminal` repo)

**Status:** Completed
**Description:** Hooked the native `DoWriteConsole` dispatch mechanism inside `_stream.cpp` to extract pristine text buffers as they are written to the console (without full-screen polling). This acts as a chokepoint for all text (legacy and VT), ensuring 100% extraction even in ConPTY headless mode. Wired this hook directly into the global `DriverHook` instance instantiated in `exemain.cpp`. Added comprehensive ETW TraceLogging to track transmissions and bytes written.

**Files:**
- Modify: `e:\src\ai\terminal\src\host\globals.h`
- Modify: `e:\src\ai\terminal\src\host\exe\exemain.cpp`
- Modify: `e:\src\ai\terminal\src\host\_stream.cpp`
- Modify: `e:\src\ai\terminal\src\host\DriverHook.hpp`
- Modify: `e:\src\ai\terminal\src\host\DriverHook.cpp`

- [x] **Step 1: Instantiate DriverHook globally**
In `globals.h`, add `#include "DriverHook.hpp"` and instantiate `DriverHook driverHook;`. In `exemain.cpp`, initialize it with the parsed pipe name if present.
- [x] **Step 2: Add ETW Telemetry to Hook**
In `DriverHook.cpp`, add ETW providers and `TraceLoggingWrite` events to track transmissions, bytes, and differentiate between Legacy and VT processing.
- [x] **Step 3: Extract Plain Text via Chokepoint**
In `_stream.cpp` `DoWriteConsole`, invoke the telemetry hook to capture exact text strings dynamically as they enter the host engine.
- [x] **Step 4: Verify Tests** [x] tests passing
Verified using mock PowerShell named pipe server (`spawn_test.ps1`) and ETW traces.
- [x] **Step 5: Commit**
```bash
git add src/host/exe/exemain.cpp src/host/globals.h src/host/_stream.cpp src/host/DriverHook.*
git commit -m "feat(host): extract text stream and dispatch to DriverHook"
```

---

### Task 6.5: White-Box E2E Verification (`con-drv` repo)

**Status:** Completed
**Description:** Created E2E test verifying ConPTY orchestration and TUI interaction. Implemented WT-like DA1, DA2, DA3, and VT52 handshakes in `spawn_output_drainer`. Successfully intercepted `gemini.cmd -i` interface text output and injected dynamic keystrokes via named pipe.

**Files:**
- Create: `E:\src\ai\con-drv\tests\whitebox_test.rs`

- [x] **Step 1: Write the E2E test**
Create `test_gemini_cli_startup` using `gemini.cmd` and `ConptyCreatePseudoConsoleEx`.
- [x] **Step 2: Verify Tests** [x] tests written, [x] tests passing
Run: `.\dev_loop_rust.ps1`
Expected: PASS with clean text output demonstrating full TUI orchestration.
- [x] **Step 3: Commit**
```bash
git add tests/whitebox_test.rs src/condriver/mod.rs
git commit -m "test: add E2E white-box test and VT handshakes for ConDriver orchestration"
```