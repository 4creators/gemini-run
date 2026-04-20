# OpenConsole Orchestration Architecture Analysis

## The "Invalid Server Handle" Bug

When attempting to orchestrate `OpenConsole.exe` manually via command line arguments, the orchestrator (Rust) creates standard anonymous pipes and passes them as the `--server` and `--signal` arguments. 

However, `OpenConsole` immediately rejects the handle and terminates. This happens because of a strict validation check inside `wWinMain` in `src/host/exe/exemain.cpp`.

### The Validation Logic
Upon boot, `OpenConsole` explicitly queries the NT Kernel to verify that the `--server` handle belongs to the internal Console Driver (`\Device\ConDrv`), not a standard pipe.

**Permalink:** [src/host/exe/exemain.cpp#L55-L68](https://github.com/microsoft/terminal/blob/7a83c0f1679ccac4c3f24f031bf403bd000ab320/src/host/exe/exemain.cpp#L55-L68)

```cpp
[[nodiscard]] static HRESULT ValidateServerHandle(const HANDLE handle)
{
    // Make sure this is a console file.
    FILE_FS_DEVICE_INFORMATION DeviceInformation;
    IO_STATUS_BLOCK IoStatusBlock;
    const auto Status = NtQueryVolumeInformationFile(handle, &IoStatusBlock, &DeviceInformation, sizeof(DeviceInformation), FileFsDeviceInformation);
    if (FAILED_NTSTATUS(Status))
    {
        RETURN_NTSTATUS(Status);
    }
    else if (DeviceInformation.DeviceType != FILE_DEVICE_CONSOLE)
    {
        return E_INVALIDARG; // 0x80070057
    }
    else
    {
        return S_OK;
    }
}
```

Because an anonymous pipe has a device type of `FILE_DEVICE_NAMED_PIPE`, the validation fails and `OpenConsole` aborts, causing an `ERROR_BROKEN_PIPE` exception in the Rust orchestrator.

## Impact on TUI Applications (e.g. Gemini CLI)

If we omit `--server` and `--signal` to bypass this validation (as we did in our integration testing), `OpenConsole` successfully boots as a standard invisible host (`conhost`). It creates its own internal `\Device\ConDrv` server and processes `cmd.exe` output correctly.

However, **this breaks the ability to host TUI applications.**

The `ConsoleArguments::InConptyMode()` function dictates whether `OpenConsole` spins up the `VtIo` engine.

**Permalink:** [src/host/ConsoleArguments.cpp#L579-L585](https://github.com/microsoft/terminal/blob/7a83c0f1679ccac4c3f24f031bf403bd000ab320/src/host/ConsoleArguments.cpp#L579-L585)

```cpp
bool ConsoleArguments::InConptyMode() const noexcept
{
    // If we only have a signal handle, then that's fine, they probably called
    //      CreatePseudoConsole with neither handle.
    // If we only have one of the other handles, that's fine they're still
    //      invoking us by passing in pipes, so they know what they're doing.
    return IsValidHandle(_vtInHandle) || IsValidHandle(_vtOutHandle) || HasSignalHandle();
}
```

Without the `--server` and `--signal` handles, `InConptyMode()` returns `false`. 
The `VtIo` engine—which is responsible for capturing changes to the internal `TextBuffer`, rendering them as VT escape sequences, and streaming them back to the orchestrator—never starts.

### The Conclusion
If a TUI application like Gemini CLI (built with `ink`) runs inside an environment where `VtIo` is disabled:
1. It believes it is in a real terminal.
2. It sends VT sequences to draw the UI.
3. `OpenConsole` parses them and updates its internal buffer.
4. **Failure:** Because `VtIo` is disabled, the newly rendered screen state is never emitted back out to the Rust orchestrator as VT sequences. The orchestrator only receives raw text dumps (via the ETW hook), but it completely loses all spatial terminal grid data required to visually recreate the TUI inside an IDE.

To properly orchestrate TUI applications, a wrapper cannot fake the `--server` arguments with anonymous pipes. It must either call the official Windows API `CreatePseudoConsole` (which safely provisions the `\Device\ConDrv\Server` handle internally), or reimplement the undocumented `CreateServerHandle` NT calls in Rust natively.

---

## How Windows Terminal (Cascadia) Solves This

When Windows Terminal spawns `OpenConsole.exe`, it does not manually build the command line or attempt to spoof the `--server` handle with an anonymous pipe. Instead, it delegates to the official `CreatePseudoConsole` API provided by the operating system (or statically linked via `winconpty.lib`).

### 1. Connection Initiation in Cascadia
Windows Terminal creates standard anonymous pipes for user input/output, but then immediately passes them into `ConptyCreatePseudoConsole`.

**Permalink:** [src/cascadia/TerminalConnection/ConptyConnection.cpp#L409-L414](https://github.com/microsoft/terminal/blob/7a83c0f1679ccac4c3f24f031bf403bd000ab320/src/cascadia/TerminalConnection/ConptyConnection.cpp#L409-L414)

```cpp
        if (!_pipe)
        {
            auto pipe = Utils::CreateOverlappedPipe(PIPE_ACCESS_DUPLEX, 128 * 1024);
            THROW_IF_FAILED(ConptyCreatePseudoConsole(til::unwrap_coord_size(dimensions), pipe.client.get(), pipe.client.get(), _flags, &_hPC));
            _pipe = std::move(pipe.server);
            // ...
```

### 2. Undocumented \Device\ConDrv Calls
Inside `winconpty.cpp`, the library requests a legitimate, low-level server handle directly from the Windows Kernel Console Driver (`\Device\ConDrv\Server`). This guarantees that `OpenConsole.exe`'s validation check will succeed.

**Permalink:** [src/winconpty/winconpty.cpp#L141-L147](https://github.com/microsoft/terminal/blob/7a83c0f1679ccac4c3f24f031bf403bd000ab320/src/winconpty/winconpty.cpp#L141-L147)

```cpp
    wil::unique_handle serverHandle;
    if (FAILED(CreateServerHandle(serverHandle.addressof(), TRUE)))
    {
        // Try again after loading ConDrv.
        _EnsureDriverIsLoaded();
        RETURN_IF_NTSTATUS_FAILED(CreateServerHandle(serverHandle.addressof(), TRUE));
    }
```

**CRITICAL NOTE:** If a custom orchestrator simply calls the official `CreatePseudoConsole` API exported by the Windows SDK (`kernel32.dll`), the operating system will inherently launch the legacy, inbox `conhost.exe` shipped with Windows. To utilize a custom, modern build of `OpenConsole.exe` (which contains our custom ETW telemetry hooks and advanced rendering features), the orchestrator *must* dynamically load the companion `winconpty.dll` built alongside `OpenConsole.exe` and invoke its specific `ConptyCreatePseudoConsole` export.

### 3. Proper Handle Whitelisting
The ConPTY engine creates a signal pipe internally and whitelists exactly four handles for inheritance: the `\Device\ConDrv\Server` handle, the user's `hInput`, the user's `hOutput`, and the conhost side of the signal pipe.

**Permalink:** [src/winconpty/winconpty.cpp#L195-L200](https://github.com/microsoft/terminal/blob/7a83c0f1679ccac4c3f24f031bf403bd000ab320/src/winconpty/winconpty.cpp#L195-L200)

```cpp
    // Only pass the handles we actually want the conhost to know about to it:
    const size_t INHERITED_HANDLES_COUNT = 4;
    HANDLE inheritedHandles[INHERITED_HANDLES_COUNT];
    inheritedHandles[0] = serverHandle.get();
    inheritedHandles[1] = hInput;
    inheritedHandles[2] = hOutput;
    inheritedHandles[3] = signalPipeConhostSide.get();
```

Because of this deeply internal negotiation, any custom orchestrator (like `con-drv`) that wishes to support full TUI capabilities must leverage the `CreatePseudoConsole` API rather than attempting to spoof standard pipes as ALPC server endpoints.

## The VT Handshake (Device Attributes)

Once `OpenConsole.exe` connects to the orchestrator via ConPTY pipes, it does not immediately wait for a shell prompt (like `C:\>`). The communication is governed by a strict, low-level Virtual Terminal (VT) handshake protocol.

### 1. ConPTY Sends the Handshake Request
Upon boot, `OpenConsole`'s `VtIo` engine immediately sends a Primary Device Attributes (DA1) query `\x1b[c` to the orchestrator, asking "What are your capabilities?".

**Permalink:** [src/host/vtio.cpp#L196-L203](https://github.com/microsoft/terminal/blob/7a83c0f1679ccac4c3f24f031bf403bd000ab320/src/host/vtio.cpp#L196-L203)
```cpp
            writer.WriteUTF8(
                "\x1b[c"      // DA1 Report (Primary Device Attributes)
                "\x1b[?1004h" // Focus Event Mode
                "\x1b[?9001h" // Win32 Input Mode
            );
            writer.Submit();
```

### 2. ConPTY Blocks and Waits (Synchronization)
After sending the request, `OpenConsole` suspends its boot process and blocks the console thread for up to 3000ms. It will not render the screen or allow the client application to print anything until the orchestrator replies.

**Permalink:** [src/host/vtio.cpp#L207-L210](https://github.com/microsoft/terminal/blob/7a83c0f1679ccac4c3f24f031bf403bd000ab320/src/host/vtio.cpp#L207-L210)
```cpp
        {
            // Allow the input thread to momentarily gain the console lock.
            auto& gci = ServiceLocator::LocateGlobals().getConsoleInformation();
            const auto suspension = gci.SuspendLock();
            _deviceAttributes = _pVtInputThread->WaitUntilDA1(3000);
        }
```

### 3. Orchestrator Reply (WT-like Capabilities)
If the orchestrator simply dumps text blindly, it introduces race conditions and corrupts the VT state. A production-grade orchestrator (like Windows Terminal or our Rust `ConDriver`) must intercept `\x1b[c` and reply with its supported capabilities to immediately unblock `WaitUntilDA1`.

To support all TUI applications flawlessly, the orchestrator should perfectly emulate Windows Terminal's capability reports:
- **DA1 (Primary Device Attributes):** `\x1b[?61;4;6;7;14;21;22;23;24;28;32;42;52c` (VT220, Sixel, Color, etc.)
- **DA2 (Secondary Device Attributes):** `\x1b[>0;10;1c` (VT100, Version 1.0, PC Keyboard)
- **DA3 (Tertiary Device Attributes):** `\x1bP!|00000000\x1b\\` (Terminal unit ID)
- **VT52:** `\x1b/Z`

Once the orchestrator responds, `OpenConsole` unblocks and transitions to `State::Running`, instantly flushing the initial screen state (including the `cmd.exe` prompt and any buffered text) over the VT pipe.