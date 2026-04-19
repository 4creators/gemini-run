// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use run_driver::{find_ide_pid, normalize_path};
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
