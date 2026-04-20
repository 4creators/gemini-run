// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use run_driver::condriver::ConDriver;
use std::io::{Read, Write};
use std::os::windows::io::AsRawHandle;
use std::time::Duration;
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
    assert!(cmd.contains("--headless"));
    assert!(cmd.contains("--textMeasurement graphemes"));
    assert!(cmd.contains("--width 277"));
    assert!(cmd.contains("--height 77"));
    assert!(cmd.contains("--server 0x123"));
    assert!(cmd.contains("--signal 0x456"));
    assert!(cmd.contains("--driver-pipe"));
    assert!(cmd.contains("test-pipe"));
    assert!(cmd.contains(r#""target.exe""#));
    assert!(cmd.contains(r#""quoted arg""#));
}

#[test]
fn test_keystroke_pipe_flow() {
    let (read_end, write_end) = ConDriver::create_inheritable_pipe().unwrap();
    
    let mut driver = ConDriver {
        process_handle: HANDLE::default(),
        thread_handle: HANDLE::default(),
        remote_input: write_end,
        raw_vt_output: std::fs::File::open("NUL").unwrap(),
        screen_telemetry: std::fs::File::open("NUL").unwrap(),
        log_targets: vec![],
        internal_accumulator: String::new(),
        memory_log: vec![],
        hpcon: None,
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
            internal_accumulator: String::new(),
            memory_log: vec![],
            hpcon: None,
        };
        
        let mut flags = 0u32;
        unsafe {
            assert!(GetHandleInformation(HANDLE(raw_handle as *mut _), &mut flags).is_ok(), "Handle should be valid while driver exists");
        }
    }

    let mut flags = 0u32;
    unsafe {
        let success = GetHandleInformation(HANDLE(raw_handle as *mut _), &mut flags);
        assert!(success.is_err(), "Handle should be invalid (closed) after driver is dropped");
    }
}

#[test]
fn test_prompt_detection_success() {
    let (read_end, mut write_end) = ConDriver::create_inheritable_pipe().unwrap();
    let mut driver = ConDriver {
        process_handle: HANDLE::default(),
        thread_handle: HANDLE::default(),
        remote_input: std::fs::File::open("NUL").unwrap(),
        raw_vt_output: std::fs::File::open("NUL").unwrap(),
        screen_telemetry: read_end,
        log_targets: vec![],
        internal_accumulator: String::new(),
        memory_log: vec![],
        hpcon: None,
    };

    // Simulate target-cli sending text then a prompt
    write_end.write_all(b"Welcome\n> ").unwrap();
    write_end.flush().unwrap();
    // Close the write end to send EOF after the data, so wait_for_idle doesn't block forever if it misses the regex
    drop(write_end);

    let result = driver.wait_for_idle("> $", Duration::from_secs(2));
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "Welcome\n> ");
}

#[test]
fn test_wait_for_idle_multi_part_read() {
    let (read_end, mut write_end) = ConDriver::create_inheritable_pipe().unwrap();
    let mut driver = ConDriver {
        process_handle: HANDLE::default(),
        thread_handle: HANDLE::default(),
        remote_input: std::fs::File::open("NUL").unwrap(),
        raw_vt_output: std::fs::File::open("NUL").unwrap(),
        screen_telemetry: read_end,
        log_targets: vec![],
        internal_accumulator: String::new(),
        memory_log: vec![],
        hpcon: None,
    };

    write_end.write_all(b"Part 1... ").unwrap();
    write_end.flush().unwrap();
    
    // The prompt only appears in the second chunk
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        let _ = write_end.write_all(b"Part 2\nPROMPT> ");
        let _ = write_end.flush();
    });

    let result = driver.wait_for_idle("PROMPT> $", Duration::from_secs(2));
    assert!(result.is_ok());
    let output = result.unwrap();
    assert!(output.contains("Part 1"));
    assert!(output.contains("Part 2"));
    assert!(output.ends_with("PROMPT> "));
}

#[test]
fn test_logging_to_memory() {
    let (read_end, mut write_end) = ConDriver::create_inheritable_pipe().unwrap();
    let mut driver = ConDriver {
        process_handle: HANDLE::default(),
        thread_handle: HANDLE::default(),
        remote_input: std::fs::File::open("NUL").unwrap(),
        raw_vt_output: std::fs::File::open("NUL").unwrap(),
        screen_telemetry: read_end,
        log_targets: vec![run_driver::condriver::args::LogTarget::Memory(100)],
        internal_accumulator: String::new(),
        memory_log: vec![],
        hpcon: None,
    };

    write_end.write_all(b"data-chunk").unwrap();
    write_end.write_all(b"DONE").unwrap();
    write_end.flush().unwrap();
    drop(write_end);

    let _ = driver.wait_for_idle("DONE$", Duration::from_secs(1));
    
    assert!(driver.memory_log.iter().any(|s| s.contains("data-chunk")));
}

#[test]
fn test_logging_to_file() {
    let temp_log = std::env::temp_dir().join("condriver_test_file.log");
    if temp_log.exists() { std::fs::remove_file(&temp_log).unwrap(); }

    let (read_end, mut write_end) = ConDriver::create_inheritable_pipe().unwrap();
    let mut driver = ConDriver {
        process_handle: HANDLE::default(),
        thread_handle: HANDLE::default(),
        remote_input: std::fs::File::open("NUL").unwrap(),
        raw_vt_output: std::fs::File::open("NUL").unwrap(),
        screen_telemetry: read_end,
        log_targets: vec![run_driver::condriver::args::LogTarget::File(temp_log.to_string_lossy().to_string())],
        internal_accumulator: String::new(),
        memory_log: vec![],
        hpcon: None,
    };

    write_end.write_all(b"persisted-data").unwrap();
    write_end.write_all(b"FIN").unwrap();
    write_end.flush().unwrap();
    drop(write_end);

    let _ = driver.wait_for_idle("FIN$", Duration::from_secs(1));
    
    let contents = std::fs::read_to_string(&temp_log).unwrap();
    assert!(contents.contains("persisted-data"));
    let _ = std::fs::remove_file(&temp_log);
}

#[test]
fn test_cli_short_version_output() {
    use run_driver::condriver::cli::Cli;
    use clap::CommandFactory;

    let version_output = Cli::command().render_version().to_string();
    let current_cargo_version = env!("CARGO_PKG_VERSION");
    
    assert!(
        version_output.contains(current_cargo_version), 
        "Short CLI version '{}' did not contain Cargo version '{}'", 
        version_output, 
        current_cargo_version
    );
}

#[test]
fn test_cli_long_version_output() {
    use run_driver::condriver::cli::Cli;
    use clap::CommandFactory;

    let long_version_output = Cli::command().render_long_version().to_string();
    let current_cargo_version = env!("CARGO_PKG_VERSION");
    let current_git_hash = env!("GIT_HASH");
    
    assert!(
        long_version_output.contains(current_cargo_version) && long_version_output.contains(current_git_hash), 
        "Long CLI version '{}' did not contain '{}' and '{}'", 
        long_version_output, 
        current_cargo_version,
        current_git_hash
    );
}

#[test]
fn test_cli_help_detailed() {
    use run_driver::condriver::cli::Cli;
    use clap::CommandFactory;

    let help = Cli::command().render_help().to_string();
    assert!(help.contains("ConDriver - Console Driver"));
    assert!(help.contains("Copyright © 2026 Jacek Błaszczyński"));
    assert!(help.contains("-l, --link"));
    assert!(help.contains("-q, --quiet"));
    assert!(help.contains("--log <LOG>"));
    assert!(help.contains("-c, --command <COMMAND>"));
    assert!(help.contains("-s, --script <SCRIPT>"));
    assert!(help.contains("[-- <ARGS>...]"));
}

#[test]
fn test_cli_parse_orchestration_flags() {
    use run_driver::condriver::cli::Cli;
    use clap::Parser;
    
    let args = vec![
        "prog", 
        "--command", "status", 
        "--command", "exit", 
        "--script", "init.txt"
    ];
    let config = Cli::try_parse_from(args).unwrap();
    assert_eq!(config.command, vec!["status".to_string(), "exit".to_string()]);
    assert_eq!(config.script, Some("init.txt".to_string()));
}

#[test]
fn test_cli_help_and_version() {
    use run_driver::condriver::cli::Cli;
    use clap::Parser;

    // Verify help trigger
    let res_help = Cli::try_parse_from(vec!["prog", "--help"]);
    assert!(res_help.is_err());
    assert_eq!(res_help.unwrap_err().kind(), clap::error::ErrorKind::DisplayHelp);

    // Verify version trigger
    let res_ver = Cli::try_parse_from(vec!["prog", "--version"]);
    assert!(res_ver.is_err());
    assert_eq!(res_ver.unwrap_err().kind(), clap::error::ErrorKind::DisplayVersion);
}

#[test]
fn test_cli_parse_link_short_and_long() {
    use run_driver::condriver::cli::Cli;
    use clap::Parser;
    
    let args_long = vec!["prog", "--link"];
    let config_long = Cli::try_parse_from(args_long).unwrap();
    assert!(config_long.link);

    let args_short = vec!["prog", "-l"];
    let config_short = Cli::try_parse_from(args_short).unwrap();
    assert!(config_short.link);
}

#[test]
fn test_cli_parse_quiet() {
    use run_driver::condriver::cli::Cli;
    use clap::Parser;
    
    let args = vec!["prog", "-q"];
    let config = Cli::try_parse_from(args).unwrap();
    assert!(config.quiet);
}

#[test]
fn test_cli_parse_complex_logging() {
    use run_driver::condriver::cli::Cli;
    use run_driver::condriver::args::LogTarget;
    use clap::Parser;
    
    // Simulate pre-processed args (main.rs replaces ':' with '=')
    let args = vec![
        "prog",
        "--log=console", 
        "--log=file=C:\\temp\\test.log",
        "--log=memory=500"
    ];
    let config = Cli::try_parse_from(args).unwrap();
    assert_eq!(config.log.len(), 3);
    assert_eq!(config.log[0], LogTarget::Console);
    assert_eq!(config.log[1], LogTarget::File("C:\\temp\\test.log".to_string()));
    assert_eq!(config.log[2], LogTarget::Memory(500));
}

#[test]
fn test_cli_parse_trailing_args() {
    use run_driver::condriver::cli::Cli;
    use clap::Parser;
    
    // With -- delimiter
    let args1 = vec!["prog", "--link", "--", "-i", "--model", "flash"];
    let config1 = Cli::try_parse_from(args1).unwrap();
    assert!(config1.link);
    assert_eq!(config1.args, vec!["-i".to_string(), "--model".to_string(), "flash".to_string()]);
}


#[test]
fn test_wait_for_idle_timeout() {
    let (read_end, _write_end) = ConDriver::create_inheritable_pipe().unwrap();
    let mut driver = ConDriver {
        process_handle: HANDLE::default(),
        thread_handle: HANDLE::default(),
        remote_input: std::fs::File::open("NUL").unwrap(),
        raw_vt_output: std::fs::File::open("NUL").unwrap(),
        screen_telemetry: read_end,
        log_targets: vec![],
        internal_accumulator: String::new(),
        memory_log: vec![],
        hpcon: None,
    };

    // Never write the prompt to simulate a timeout
    let result = driver.wait_for_idle("> $", Duration::from_millis(500));
    assert!(result.is_err());
    assert_eq!(result.err().unwrap().kind(), std::io::ErrorKind::TimedOut);
}

#[test]
fn test_output_drainer_functionality() {
    let (read_end, mut write_end) = ConDriver::create_inheritable_pipe().unwrap();
    let driver = ConDriver {
        process_handle: HANDLE::default(),
        thread_handle: HANDLE::default(),
        remote_input: std::fs::File::open("NUL").unwrap(),
        raw_vt_output: read_end,
        screen_telemetry: std::fs::File::open("NUL").unwrap(),
        log_targets: vec![],
        internal_accumulator: String::new(),
        memory_log: vec![],
        hpcon: None,
    };

    driver.spawn_output_drainer();

    // If the drainer works, it will continually read what we write. 
    // We write a large amount of data (100KB) which exceeds the standard Windows pipe buffer size (4KB-64KB).
    // If the background thread wasn't draining, this write_all would block forever.
    let big_data = vec![0u8; 100_000];
    
    // We do this in a thread with a timeout just in case it *does* hang, so our test suite doesn't freeze.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let res = write_end.write_all(&big_data);
        let _ = write_end.flush();
        let _ = tx.send(res);
    });

    let result = rx.recv_timeout(Duration::from_secs(5));
    assert!(result.is_ok(), "Drainer thread failed to consume the data in time, pipe blocked!");
    assert!(result.unwrap().is_ok(), "Writing to the pipe failed");
}

