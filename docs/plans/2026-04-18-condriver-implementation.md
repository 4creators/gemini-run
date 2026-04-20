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

- [x] **Step 1: Define LogTarget and Parser logic**
- [x] **Step 2: Add Unit Tests for Parser**
- [x] **Step 3: Commit**

---

### Task 2: Core ConDriver Infrastructure

**Files:**
- Create: `src/condriver/mod.rs`
- Modify: `src/lib.rs`

- [x] **Step 1: Define the ConDriver struct and Pipe setup**
- [x] **Step 2: Implement Anonymous Pipe helpers**
- [x] **Step 3: Implement Named Pipe Server for screen_telemetry**
- [x] **Step 4: Commit**

---

### Task 3: OpenConsole.exe Orchestration

**Files:**
- Modify: `src/condriver/mod.rs`

- [x] **Step 1: Implement ConDriver::spawn**
- [x] **Step 2: Implement Keystroke logic**
- [x] **Step 3: Commit**

---

### Task 4: Real-time Logic & Prompt Detection

**Files:**
- Modify: `src/condriver/mod.rs`

- [x] **Step 1: Implement wait_for_idle**
- [x] **Step 2: Implement raw_vt_output draining**
- [x] **Step 3: Commit**

---

### Task 5: CLI Integration

**Files:**
- Create: `src/condriver/cli.rs` (extracted from `main.rs`)
- Modify: `src/main.rs`, `tests/condriver_tests.rs`

- [ ] **Step 1: Define CLI struct with clap**                           [ ] tests written, [ ] tests passing
- [ ] **Step 2: Implement option: `--link` (`-l`)**                     [ ] tests written, [ ] tests passing
- [ ] **Step 3: Implement option: `--quiet` (`-q`)**                    [ ] tests written, [ ] tests passing
- [ ] **Step 4: Implement option: `--log` with multiple targets**       [ ] tests written, [ ] tests passing
- [ ] **Step 5: Implement mapping of `--log:target` to `--log=target`** [ ] tests written, [ ] tests passing
- [ ] **Step 6: Implement Orchestrator Branch in `main.rs`**            [ ] tests written, [ ] tests passing
If `--link` is present, instead of launching `wt.exe`, instantiate `ConDriver` and execute the provided commands.

- [ ] **Step 7: Commit**
```bash
git add Cargo.toml src/condriver/args.rs src/condriver/mod.rs src/condriver/cli.rs src/main.rs tests/condriver_tests.rs
git commit -m "feat: implement condriver infrastructure, CLI integration, and process orchestration"
```

---

### Task 6: White-Box E2E Verification

**Status:** Completed
**Description:** Created E2E test verifying ConPTY orchestration and TUI interaction. Implemented WT-like DA1, DA2, DA3, and VT52 handshakes in `spawn_output_drainer`. Successfully intercepted `gemini.cmd -i` interface text output and injected dynamic keystrokes via named pipe.

**Files:**
- Create: `tests/whitebox_test.rs`

- [x] **Step 1: Write the test**                                        [x] tests written, [x] tests passing
The test should spawn the runner with `--link -q -- -i`, send interactive commands, and assert that the clean telemetry contains the expected status.

- [x] **Step 2: Run and verify**
Run: `cargo test --test whitebox_test -- --nocapture`
Expected: PASS with clean text output.

- [x] **Step 3: Commit**
```bash
git add tests/whitebox_test.rs
git commit -m "test: add E2E white-box test for condriver orchestration"
```