// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use run_driver::condriver::args::LogTarget;
use run_driver::condriver::ConDriver;
use std::time::Duration;

#[test]
fn test_gemini_cli_startup() {
    let open_console_path = std::env::var("CONDRV_OPENCONSOLE_PATH")
        .expect("CONDRV_OPENCONSOLE_PATH environment variable must be set for tests");

    let driver_result = ConDriver::spawn_conpty(
        &open_console_path,
        r#"C:\Users\AdminJacek\AppData\Roaming\npm\gemini.cmd"#,
        &[],
        vec![LogTarget::Memory(32768), LogTarget::Console],
    );

    assert!(driver_result.is_ok(), "Failed to spawn Gemini CLI: {:?}", driver_result.err());
    let mut driver = driver_result.unwrap();

    // Wait for the CLI to initialize and fully render the TUI (15 seconds).
    println!("Waiting 15 seconds for Gemini CLI TUI to render...");
    std::thread::sleep(Duration::from_secs(15));

    println!("--- ACCUMULATED OUTPUT ---");
    println!("{}", driver.internal_accumulator);
    println!("--------------------------");

    // Exit the CLI using the specific /quit command and dynamic enter key
    println!("Sending /quit to terminate the CLI...");
    let submit_byte = run_driver::resolve_submit_keystroke();
    let mut exit_cmd = b"/quit".to_vec();
    exit_cmd.push(submit_byte);
    let _ = driver.send_keystroke(&exit_cmd);
    
    // Give it a moment to process the exit command
    std::thread::sleep(Duration::from_secs(2));
}