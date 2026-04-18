// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use gemini_run::{find_ide_pid, normalize_path};
use std::env;
use std::fs;

#[test]
fn test_normalize_path_removes_trailing_slashes() {
    assert_eq!(normalize_path("C:\\Projects\\app\\"), "c:/projects/app");
    assert_eq!(normalize_path("C:/Projects/app/"), "c:/projects/app");
}

#[test]
fn test_normalize_path_converts_backslashes_to_forward_slashes() {
    assert_eq!(normalize_path("C:\\Projects\\App\\SubFolder"), "c:/projects/app/subfolder");
}

#[test]
fn test_normalize_path_converts_to_lowercase() {
    assert_eq!(normalize_path("C:\\Users\\AdminJacek\\MyProject"), "c:/users/adminjacek/myproject");
}

#[test]
fn test_normalize_path_idempotent() {
    let normalized = "c:/projects/app";
    assert_eq!(normalize_path(normalized), normalized);
}

#[test]
fn test_find_ide_pid_success() {
    let temp_dir = env::temp_dir().join("gemini_run_test_ide_dir");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).expect("Failed to create test dir");

    let mock_json = r#"{
        "pid": "9999",
        "workspacePath": "C:\\My\\Test\\Workspace"
    }"#;
    let file_path = temp_dir.join("gemini-ide-server-9999.json");
    fs::write(&file_path, mock_json).expect("Failed to write mock JSON");

    let pid = find_ide_pid(&temp_dir, "C:\\My\\Test\\Workspace");
    assert_eq!(pid, Some("9999".to_string()));

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_find_ide_pid_wrong_workspace() {
    let temp_dir = env::temp_dir().join("gemini_run_test_ide_dir_wrong");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).expect("Failed to create test dir");

    let mock_json = r#"{
        "pid": 8888,
        "workspacePath": "C:\\Different\\Workspace"
    }"#;
    let file_path = temp_dir.join("gemini-ide-server-8888.json");
    fs::write(&file_path, mock_json).expect("Failed to write mock JSON");

    let pid = find_ide_pid(&temp_dir, "C:\\My\\Test\\Workspace");
    assert_eq!(pid, None);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_conpty_sideload_verification() {
    use portable_pty::{native_pty_system, CommandBuilder, PtySize};
    use std::thread;
    use std::time::Duration;
    use sysinfo::System;

    // Sideload DLLs into target/debug/deps
    let mut target_dir = std::env::current_exe().unwrap();
    let test_runner_dir = target_dir.parent().unwrap().to_path_buf();
    
    let terminal_dir = std::path::PathBuf::from(r"C:\bin\x64\wterm\terminal-1.24.10621.0");
    if terminal_dir.exists() {
        let openconsole = terminal_dir.join("OpenConsole.exe");
        let proxy_dll = terminal_dir.join("OpenConsoleProxy.dll");
        if openconsole.exists() && proxy_dll.exists() {
            let _ = std::fs::copy(&openconsole, test_runner_dir.join("OpenConsole.exe"));
            let _ = std::fs::copy(&proxy_dll, test_runner_dir.join("conpty.dll"));
        }
    }

    let pty_system = native_pty_system();
    let pair = pty_system.openpty(PtySize {
        rows: 24,
        cols: 80,
        pixel_width: 0,
        pixel_height: 0,
    }).unwrap();

    let mut cmd = CommandBuilder::new("cmd.exe");
    let mut _child = pair.slave.spawn_command(cmd).unwrap();

    println!("PTY created. Sleeping for 2 seconds to let host spawn...");
    thread::sleep(Duration::from_secs(2));

    let mut sys = System::new_all();
    sys.refresh_processes();

    println!("Checking for OpenConsole or conhost globally...");
    for process in sys.processes().values() {
        let name = process.name().to_lowercase();
        if name.contains("openconsole") || name.contains("conhost") {
            println!("PID: {}, Name: {}, Exe: {:?}", process.pid(), process.name(), process.exe());
        }
    }
}