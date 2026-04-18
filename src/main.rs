// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use std::env;
use std::path::PathBuf;
use std::process::Command;
use gemini_run::find_ide_pid;

fn main() {
    let current_dir = env::current_dir().expect("Failed to get current directory");
    let current_dir_str = current_dir.to_string_lossy().to_string();

    let temp_dir = env::var("TEMP").unwrap_or_else(|_| r"C:\Windows\Temp".to_string());
    let ide_dir = PathBuf::from(temp_dir).join("gemini").join("ide");

    let found_pid = find_ide_pid(&ide_dir, &current_dir_str);

    if let Some(pid) = found_pid {
        let args: Vec<String> = env::args().skip(1).collect();

        let mut cmd = if env::var("GEMINI_RUN_TEST_PTY").is_ok() {
            println!("[TEST MODE] Launching gemini.cmd directly in current PTY...");
            let mut c = Command::new("cmd.exe");
            c.arg("/c").arg("gemini.cmd");
            c.env("GEMINI_CLI_IDE_PID", pid);
            if !args.is_empty() {
                c.args(&args);
            }
            c
        } else {
            println!("Found VS Code session (PID: {}). Launching Windows Terminal (wt.exe)...", pid);
            let mut c = Command::new("wt.exe");
            
            if env::var("GEMINI_RUN_HEADLESS").is_ok() {
                c.arg("-w").arg("hidden");
            }
            if let Ok(title) = env::var("GEMINI_RUN_WT_TITLE") {
                c.arg("--title").arg(title);
            }
            c.arg("-d").arg(".");
            c.env("GEMINI_CLI_IDE_PID", pid);
            
            let target_cmd = env::var("GEMINI_RUN_TARGET_CMD").unwrap_or_else(|_| "gemini.cmd".to_string());
            c.arg(&target_cmd);
            
            if !args.is_empty() {
                c.args(&args);
            }
            c
        };

        let status = cmd.status();

        match status {
            Ok(s) if s.success() => std::process::exit(0),
            Ok(s) => std::process::exit(s.code().unwrap_or(1)),
            Err(e) => {
                eprintln!("Failed to launch Windows Terminal (wt.exe): {}", e);
                std::process::exit(1);
            }
        }
    } else {
        eprintln!("Could not find an active VS Code IDE Companion session for this workspace.");
        eprintln!("Make sure VS Code is open to this folder and the Gemini Companion extension is running.");
        std::process::exit(1);
    }
}