# ConDriver Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement a programmatic console driver (`condriver`) that natively orchestrates a headless `OpenConsole.exe` session, enabling the runner to read pristine screen state via a custom telemetry pipe and send automated keystrokes.

**Architecture:** A dedicated `condriver` module managing bidirectional pipes (remote_input, raw_vt_output, screen_telemetry). It uses a synchronous "Wait for Prompt" pattern to allow linear orchestration scripts and supports MSFT-style logging.

**Tech Stack:** Rust (std::process, std::os::windows), regex, clap (for CLI parsing).

---

### Task 1: Structured CLI Logger Parser

**Files:**
- Create: `src/condriver/args.rs`
- Modify: `src/lib.rs` (to export the module)

- [ ] **Step 1: Define LogTarget and Parser logic**
```rust
#[derive(Debug, PartialEq, Clone)]
pub enum LogTarget {
    Console,
    File(String),
    Memory(usize),
}

pub fn parse_log_flag(val: &str) -> Result<LogTarget, String> {
    let parts: Vec<&str> = val.split(':').collect();
    match parts.get(0) {
        Some(&"console") => Ok(LogTarget::Console),
        Some(&"file") => {
            let path = parts.get(1).ok_or("Log target 'file' requires a path")?;
            Ok(LogTarget::File(path.to_string()))
        },
        Some(&"memory") => {
            let size = parts.get(1).unwrap_or(&"100").parse().map_err(|_| "Invalid memory size")?;
            Ok(LogTarget::Memory(size))
        },
        _ => Err(format!("Unknown log target: {}", val)),
    }
}
```

- [ ] **Step 2: Add Unit Tests for Parser**
Run: `cargo test`
Expected: Success for console, file with path, and memory with/without size.

- [ ] **Step 3: Commit**
```bash
git add src/condriver/args.rs
git commit -m "feat(condriver): add MSFT-style log flag parser"
```

---

### Task 2: Core ConDriver Infrastructure

**Files:**
- Create: `src/condriver/mod.rs`
- Modify: `src/lib.rs`

- [ ] **Step 1: Define the ConDriver struct and Pipe setup**
```rust
pub struct ConDriver {
    process: std::process::Child,
    remote_input: std::fs::File,
    raw_vt_output: std::fs::File,
    screen_telemetry: std::fs::File, // Named Pipe
    log_targets: Vec<LogTarget>,
}
```

- [ ] **Step 2: Implement Anonymous Pipe helpers**
Use `winapi` or `std::os::windows::io` to create pairs of anonymous pipes for standard ConPTY I/O.

- [ ] **Step 3: Implement Named Pipe Server for screen_telemetry**
The orchestrator must create `\\.\pipe\terminal-telemetry-<pid>` and wait for `OpenConsole.exe` to connect.

- [ ] **Step 4: Commit**
```bash
git commit -m "feat(condriver): implement pipe infrastructure and struct definition"
```

---

### Task 3: OpenConsole.exe Orchestration

**Files:**
- Modify: `src/condriver/mod.rs`

- [ ] **Step 1: Implement ConDriver::spawn**
```rust
pub fn spawn(target_cmd: &str, args: Vec<String>, log_targets: Vec<LogTarget>) -> Result<Self> {
    // 1. Create pipes
    // 2. Format OpenConsole.exe command line:
    // --headless --server <in_handle> --signal <out_handle> --test-hook-pipe <pipe_name> -- <target_cmd>
    // 3. Spawn process
}
```

- [ ] **Step 2: Implement Keystroke logic**
```rust
pub fn send_keystroke(&mut self, data: &[u8]) -> std::io::Result<()> {
    self.remote_input.write_all(data)
}
```

- [ ] **Step 3: Commit**
```bash
git commit -m "feat(condriver): implement process spawning and keystroke transmission"
```

---

### Task 4: Real-time Logic & Prompt Detection

**Files:**
- Modify: `src/condriver/mod.rs`

- [ ] **Step 1: Implement wait_for_idle**
Create a loop that reads `screen_telemetry`. It must:
1. Print to `stdout` if `LogTarget::Console` is active.
2. Accumulate text into a buffer.
3. Use a regex to check if the end of the buffer matches the prompt.

- [ ] **Step 2: Implement raw_vt_output draining**
Spawn a background thread or use non-blocking I/O to ensure `raw_vt_output` is constantly drained to prevent process blocking.

- [ ] **Step 3: Commit**
```bash
git commit -m "feat(condriver): add prompt detection and output draining logic"
```

---

### Task 5: CLI Integration

**Files:**
- Modify: `src/main.rs`

- [ ] **Step 1: Add clap flags**
Add `--link`, `--quiet`, and the logging flags to the parser.

- [ ] **Step 2: Implement Orchestrator Branch**
If `--link` is present, instead of launching `wt.exe`, instantiate `ConDriver` and execute the provided commands.

- [ ] **Step 3: Commit**
```bash
git commit -m "feat: integrate condriver mode into the main CLI"
```

---

### Task 6: White-Box E2E Verification

**Files:**
- Create: `tests/whitebox_test.rs`

- [ ] **Step 1: Write the test**
The test should spawn the runner with `--link -q -- -i`, send interactive commands, and assert that the clean telemetry contains the expected status.

- [ ] **Step 2: Run and verify**
Run: `cargo test --test whitebox_test -- --nocapture`
Expected: PASS with clean text output.

- [ ] **Step 3: Commit**
```bash
git commit -m "test: add E2E white-box test for condriver orchestration"
```
