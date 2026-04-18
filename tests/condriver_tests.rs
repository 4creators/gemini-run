// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use gemini_run::condriver::ConDriver;
use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::{HANDLE, GetHandleInformation, HANDLE_FLAG_INHERIT};

#[test]
fn test_pipe_inheritance_bit() {
    let pipe = ConDriver::create_inheritable_pipe();
    assert!(pipe.is_ok(), "Should create pipes");
    let (read, write) = pipe.unwrap();

    let mut flags = 0u32;
    unsafe {
        let h_read = HANDLE(read.as_raw_handle() as *mut _);
        let h_write = HANDLE(write.as_raw_handle() as *mut _);
        
        assert!(GetHandleInformation(h_read, &mut flags).is_ok(), "Failed to get handle info for read end");
        assert_eq!(flags & HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT.0, "Read handle must have inherit bit set");
        
        assert!(GetHandleInformation(h_write, &mut flags).is_ok(), "Failed to get handle info for write end");
        assert_eq!(flags & HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT.0, "Write handle must have inherit bit set");
    }
}

#[test]
fn test_command_line_formatting() {
    let args = vec!["-y".to_string(), "quoted arg".to_string()];
    let cmd = ConDriver::format_command_line(
        "C:\\bin\\open.exe",
        0x123,
        0x456,
        "test-pipe",
        "target.exe",
        &args
    );

    assert!(cmd.contains(r#""C:\bin\open.exe""#));
    assert!(cmd.contains("--server 0x123"));
    assert!(cmd.contains("--signal 0x456"));
    assert!(cmd.contains("test-pipe"));
    assert!(cmd.contains(r#""target.exe""#));
    assert!(cmd.contains(r#""quoted arg""#));
}

#[test]
fn test_keystroke_pipe_flow() {
    let (read_end, write_end) = ConDriver::create_inheritable_pipe().unwrap();
    
    // Create a ConDriver instance with dummy handles but real pipes
    let mut driver = ConDriver {
        process_handle: HANDLE::default(),
        thread_handle: HANDLE::default(),
        remote_input: write_end,
        raw_vt_output: std::fs::File::open("NUL").unwrap(),
        screen_telemetry: std::fs::File::open("NUL").unwrap(),
        log_targets: vec![],
    };

    driver.send_keystroke(b"hello\x19").unwrap();

    let mut buf = [0u8; 6];
    let mut child_reader = read_end;
    child_reader.read_exact(&mut buf).unwrap();
    assert_eq!(&buf, b"hello\x19");
}

#[test]
fn test_telemetry_pipe_naming() {
    let (_, name) = ConDriver::create_telemetry_pipe().unwrap();
    assert!(name.contains("terminal-telemetry-"), "Pipe name should follow neutral naming pattern");
}

#[test]
fn test_handle_lifecycle_on_drop() {
    let (read, _) = ConDriver::create_inheritable_pipe().unwrap();
    let raw_handle = read.as_raw_handle();
    
    {
        let _driver = ConDriver {
            process_handle: HANDLE(raw_handle as *mut _),
            thread_handle: HANDLE::default(),
            remote_input: std::fs::File::open("NUL").unwrap(),
            raw_vt_output: std::fs::File::open("NUL").unwrap(),
            screen_telemetry: std::fs::File::open("NUL").unwrap(),
            log_targets: vec![],
        };
        
        let mut flags = 0u32;
        unsafe {
            assert!(GetHandleInformation(HANDLE(raw_handle as *mut _), &mut flags).is_ok(), "Handle should be valid while driver exists");
        }
    }

    // After drop, the handle must be closed
    let mut flags = 0u32;
    unsafe {
        let success = GetHandleInformation(HANDLE(raw_handle as *mut _), &mut flags);
        assert!(success.is_err(), "Handle should be invalid (closed) after driver is dropped");
    }
}
