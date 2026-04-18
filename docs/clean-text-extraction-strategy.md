# Bypassing VT Encoding: The Clean-Text Extraction Strategy

This document expands on our architectural analysis of the Windows Terminal (ConPTY) stack, focusing on how to programmatically extract the pristine, unencoded text representation of the virtual screen. This is crucial for building a robust CLI orchestrator (`gemini-run`) that can "read" the TUI state without the brittleness of parsing ANSI/Virtual Terminal (VT) escape sequences.

## The Problem with Standard ConPTY (`CreatePseudoConsole`)

When an application uses the standard Windows API `CreatePseudoConsole` (or the custom `ConptyCreatePseudoConsole` exported by `OpenConsoleProxy.dll`), it establishes a strict contract based on VT sequences. In production, Windows Terminal initiates this in `src/cascadia/TerminalConnection/ConptyConnection.cpp`:

```cpp
// File: src/cascadia/TerminalConnection/ConptyConnection.cpp (Lines ~410-413)
if (!_pipe)
{
    auto pipe = Utils::CreateOverlappedPipe(PIPE_ACCESS_DUPLEX, 128 * 1024);
    THROW_IF_FAILED(ConptyCreatePseudoConsole(til::unwrap_coord_size(dimensions), pipe.client.get(), pipe.client.get(), _flags, &_hPC));
    _pipe = std::move(pipe.server);
}
```

Once the pseudoconsole is created, the system must set up bidirectional buffers and host the child application.

1.  **The Client (e.g., `gemini.cmd`):** Writes text and formatting (colors, cursor movements) to its standard output. To achieve this, the host process spawns the client with the `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE` attribute, passing the `HPCON` (`_hPC`) handle obtained above:

    ```cpp
    // File: src/cascadia/TerminalConnection/ConptyConnection.cpp (Lines ~46-53)
    THROW_IF_WIN32_BOOL_FALSE(UpdateProcThreadAttribute(
        siEx.lpAttributeList,
        0,
        PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
        _hPC.get(),
        sizeof(HPCON),
        nullptr,
        nullptr));
    ```
    This bridges the child process's standard handles to the ConPTY system.

2.  **The Engine (`hostlib.lib`) & `TextBuffer` Mutations:** When the client process emits VT escape sequences or executes Console API calls (e.g., to move the cursor), the data is parsed and dispatched to mutate the internal `TextBuffer`.

    For Console APIs, the mutation happens in the server's dispatch layer:
    ```cpp
    // File: src/server/ApiDispatchers.cpp (Lines ~696-712)
    [[nodiscard]] HRESULT ApiDispatchers::ServerSetConsoleCursorPosition(_Inout_ CONSOLE_API_MSG* const m, _Inout_ BOOL* const /*pbReplyPending*/)
    {
        const auto a = &m->u.consoleMsgL2.SetConsoleCursorPosition;
        // ...
        SCREEN_INFORMATION* pObj;
        RETURN_IF_FAILED(pObjectHandle->GetScreenBuffer(GENERIC_WRITE, &pObj));

        return m->_pApiRoutines->SetConsoleCursorPositionImpl(*pObj, til::wrap_coord(a->CursorPosition));
    }
    ```

    For standard text output and VT sequences, the parser (`AdaptDispatch`) directly calls `Insert` or `Replace` on the `TextBuffer` to push the raw characters into the memory grid:
    ```cpp
    // File: src/terminal/adapter/adaptDispatch.cpp (Lines ~162-171)
    void AdaptDispatch::_WriteToBuffer(const std::wstring_view string)
    {
        // ...
        if (_modes.test(Mode::InsertReplace))
        {
            textBuffer.Insert(cursorPosition.y, attributes, state);
        }
        else
        {
            textBuffer.Replace(cursorPosition.y, attributes, state);
        }
        // ...
    }
    ```
    This directly modifies the backing `TextBuffer` within the `SCREEN_INFORMATION` context. Input keystrokes travel a reverse path through the `InputStateMachineEngine` before being queued in the `InputBuffer`.

3.  **Reading from `TextBuffer` (The Plain Text Extract):** The `TextBuffer` class also provides native methods to extract clean text (used internally for clipboard copy and accessibility). This is exactly what we want to leverage to bypass VT encoding.
    
    ```cpp
    // File: src/buffer/out/textBuffer.cpp (Lines ~1887-1902)
    std::wstring TextBuffer::GetPlainText(const CopyRequest& req) const
    {
        if (req.beg > req.end)
        {
            return {};
        }

        std::wstring selectedText;

        for (auto iRow = req.beg.y; iRow <= req.end.y; ++iRow)
        {
            const auto& row = GetRowByOffset(iRow);
            const auto& [rowBeg, rowEnd, addLineBreak] = _RowCopyHelper(req, iRow, row);

            // save selected text (exclusive end)
            selectedText += row.GetText(rowBeg, rowEnd);
            // ...
    ```

4.  **The Output Pipe (`ConPTY`):** Historically, a `VtEngine` translated the clean `TextBuffer` grid *back* into messy ANSI/VT sequences. In the modern architecture, Console APIs are synchronously translated to VT via the `VtIo` component, which writes directly to the output pipe connected to the host application.

    ```cpp
    // File: src/host/VtIo.cpp (Lines ~536-546)
    for (;;)
    {
        if (WriteFile(_hOutput.get(), _front.data(), write, nullptr, _overlapped))
        {
            return;
        }

        switch (const auto gle = GetLastError())
        {
        case ERROR_BROKEN_PIPE:
            _hOutput.reset();
            SendCloseEvent();
            return;
    // ...
    ```

If `gemini-run` acts as a standard ConPTY host, it is forced to read this VT-encoded stream from `_hOutput` and attempt to strip the sequences using complex regular expressions to find plain text like "Connected". This is error-prone and defeats the purpose of having a structured terminal emulator.

## The "White-Box" Solution: Direct `TextBuffer` Extraction

To get the clean text and build a true orchestrator, we must bypass the `VtIo` translation and the standard proxy DLL (`OpenConsoleProxy.dll`), interacting directly with the `TextBuffer` class inside the headless server (`OpenConsole.exe`).

### Step 1: Modifying `OpenConsole.exe` (The Server)

`OpenConsole.exe` is the top-level headless server. Its entry point parses arguments to decide whether to launch in ConPTY mode or spawn a legacy console window:

```cpp
// File: src/host/exe/exemain.cpp (Lines ~272-277)
ConsoleArguments args(GetCommandLineW(),
                      GetStdHandle(STD_INPUT_HANDLE),
                      GetStdHandle(STD_OUTPUT_HANDLE));

auto hr = args.ParseCommandline();
// ...
if (args.InConptyMode()) { /* Headless mode */ }
```

We have full source access to the terminal repository. We will modify the `OpenConsole` entry point to expose a dedicated "Test Telemetry" pipe that streams the raw `TextBuffer` state.

1.  **The Hook Flag:** Modify `src/host/ConsoleArguments.cpp` to accept a new, hidden command-line argument: `--test-hook-pipe <PipeName>`.
2.  **The Extraction Logic:** Hook into the main rendering loop (e.g., within `src/renderer/base/Renderer.cpp` or a custom `IRenderEngine`). If the test pipe is active, the engine will use `TextBufferTextIterator` (or iterate over `GetRowByOffset(y).GetText()`) to extract the pristine, plain-text characters exactly as they sit in memory.
3.  **Streaming:** The engine writes this plain-text snapshot directly to the Windows Named Pipe whenever the screen updates.

### Step 2: The Rust Orchestrator (`gemini-run`)

Instead of using `portable-pty` or complex FFI bindings to load `OpenConsoleProxy.dll`, the Rust harness takes direct control of the process spawning.

1.  **Create the Telemetry Pipe:** The Rust orchestrator creates a Windows Named Pipe server (e.g., `\\.\pipe\GeminiCleanTextPipe_123`).
2.  **Create Input Pipes:** It creates a standard anonymous pipe for sending keystrokes (Input).
3.  **Spawn the Server Manually:** It spawns `OpenConsole.exe` directly via `std::process::Command`, mimicking the arguments the Proxy DLL normally generates, but injecting our custom hook:

    ```bash
    OpenConsole.exe --headless --server <InputPipeHandle> --test-hook-pipe GeminiCleanTextPipe_123 -- cmd.exe /c gemini.cmd -y -i
    ```

4.  **Interactive Control:** The orchestrator writes keystrokes (like `/ide status\x19` for `Ctrl+Y`) directly to the standard input pipe.
5.  **Clean Verification:** The orchestrator reads the pristine, non-VT encoded text directly from the custom Named Pipe, allowing for 100% deterministic assertions (e.g., `assert!(clean_text.contains("Connected"))`).

## Advantages of this Architecture

*   **No DLL Renaming Hacks:** We eliminate the need to rename `OpenConsoleProxy.dll` to `conpty.dll` to satisfy third-party crates.
*   **No Proxy DLL Required:** We completely bypass the COM marshaling layer, launching the headless engine directly.
*   **No Regex Stripping:** The orchestrator receives the exact `std::wstring` payload directly from the terminal's internal memory grid.
*   **Foundation for Orchestration:** By establishing a clean, structured data feed from the terminal buffer, `gemini-run` transitions from a simple launcher into a powerful orchestrator capable of programmatically reading the screen and making intelligent decisions on behalf of the user.
