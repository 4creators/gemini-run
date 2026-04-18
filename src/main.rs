// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use std::env;
use std::path::PathBuf;
use std::process::Command;
use windows::Win32::System::Threading::{WaitForSingleObject, GetExitCodeProcess, INFINITE};

// Using the aliased library name to comply with neutral-naming mandates
use run_driver::condriver::args::LogTarget;
use run_driver::condriver::cli::Cli;
use run_driver::find_ide_pid;
use clap::Parser;

fn main() {
    // Pre-process arguments to map custom structured syntax to standard clap syntax
    // This allows "--log:console" to be parsed as "--log=console" by clap.
    let processed_args: Vec<String> = env::args().map(|arg| {
        if arg.starts_with("--log:") {
            arg.replacen(':', "=", 1)
        } else {
            arg
        }
    }).collect();

    let cli = Cli::parse_from(processed_args);

    let current_dir = env::current_dir().expect("Failed to get current directory");
    let current_dir_str = current_dir.to_string_lossy().to_string();

    let temp_dir = env::var("TEMP").unwrap_or_else(|_| r"C:\Windows\Temp".to_string());
    
    // Using neutral naming per global constraints
    let ide_dir = PathBuf::from(temp_dir).join("target-cli").join("ide");

    let found_pid = find_ide_pid(&ide_dir, &current_dir_str);

    if let Some(pid) = found_pid {
        unsafe { let _ = env::set_var("TARGET_CLI_IDE_PID", &pid); }
        let target_cmd = env::var("TARGET_CMD").unwrap_or_else(|_| "target-cli.cmd".to_string());

        if cli.link {
            if !cli.quiet {
                println!("Found IDE session (PID: {}). Launching headless driver...", pid);
            }

            let mut log_targets = cli.log;
            if log_targets.is_empty() {
                // Default to console if none provided in link mode
                log_targets.push(LogTarget::Console);
            }

            match run_driver::condriver::ConDriver::spawn(&target_cmd, &cli.args, log_targets) {
                Ok(mut driver) => {
                    let submit_byte = resolve_submit_keystroke();

                    // Execute Script if provided
                    if let Some(script_path) = &cli.script {
                        if let Ok(content) = std::fs::read_to_string(script_path) {
                            for line in content.lines() {
                                let _ = driver.wait_for_idle("> $", std::time::Duration::from_secs(10));
                                let _ = driver.send_keystroke(line.as_bytes());
                                let _ = driver.send_keystroke(&[submit_byte]); // Submit (Dynamic)
                            }
                        }
                    }
                    
                    // Execute Commands if provided
                    for cmd in &cli.command {
                        let _ = driver.wait_for_idle("> $", std::time::Duration::from_secs(10));
                        let _ = driver.send_keystroke(cmd.as_bytes());
                        let _ = driver.send_keystroke(&[submit_byte]); // Submit (Dynamic)
                    }

                    unsafe {
                        let _ = WaitForSingleObject(driver.process_handle, INFINITE);
                        let mut exit_code: u32 = 0;
                        if GetExitCodeProcess(driver.process_handle, &mut exit_code).is_ok() {
                            std::process::exit(exit_code as i32);
                        } else {
                            std::process::exit(1);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Failed to spawn condriver: {}", e);
                    std::process::exit(1);
                }
            }
        } else {
            if !cli.quiet {
                println!(
                    "Found IDE session (PID: {}). Launching Windows Terminal (wt.exe)...",
                    pid
                );
            }

            let mut c = Command::new("wt.exe");

            if env::var("TARGET_RUN_HEADLESS").is_ok() {
                c.arg("-w").arg("hidden");
            }
            if let Ok(title) = env::var("TARGET_RUN_WT_TITLE") {
                c.arg("--title").arg(title);
            }
            c.arg("-d").arg(".");
            c.arg(&target_cmd);

            if !cli.args.is_empty() {
                c.args(&cli.args);
            }

            match c.status() {
                Ok(s) if s.success() => std::process::exit(0),
                Ok(s) => std::process::exit(s.code().unwrap_or(1)),
                Err(e) => {
                    eprintln!("Failed to launch Windows Terminal (wt.exe): {}", e);
                    std::process::exit(1);
                }
            }
        }
    } else {
        if !cli.quiet {
            eprintln!("Could not find an active IDE Companion session for this workspace.");
            eprintln!("Make sure VS Code is open to this folder and the extension is running.");
        }
        std::process::exit(1);
    }
}

fn resolve_submit_keystroke() -> u8 {
    let default_submit = b'\r'; // 0x0D
    
    let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) else {
        return default_submit;
    };
    
    let path = std::path::PathBuf::from(home).join(".gemini").join("keybindings.json");
    if let Ok(content) = std::fs::read_to_string(path) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
            if let Some(arr) = json.as_array() {
                for item in arr {
                    if let (Some(cmd), Some(key)) = (item.get("command").and_then(|v| v.as_str()), item.get("key").and_then(|v| v.as_str())) {
                        if cmd == "input.submit" {
                            let key = key.to_lowercase();
                            if key == "enter" || key == "return" {
                                return b'\r';
                            } else if key.starts_with("ctrl+") && key.len() == 6 {
                                let c = key.chars().last().unwrap();
                                if c.is_ascii_alphabetic() {
                                    // Calculate the control character byte (e.g., 'a' is 1, 'y' is 25)
                                    return (c as u8 - b'a') + 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    
    default_submit
}