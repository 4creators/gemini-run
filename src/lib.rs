// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use std::fs;
use std::path::Path;

pub mod condriver;

pub fn normalize_path(path: &str) -> String {
    path.trim_end_matches(&['\\', '/'][..]).replace('\\', "/").to_lowercase()
}

pub fn find_ide_pid(ide_dir: &Path, target_workspace: &str) -> Option<String> {
    let target_normalized = normalize_path(target_workspace);

    if !ide_dir.exists() || !ide_dir.is_dir() {
        return None;
    }

    if let Ok(entries) = fs::read_dir(ide_dir) {
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json") {
                let file_name = path.file_name().unwrap_or_default().to_string_lossy();
                // Expecting filename format: gemini-ide-server-<PID>-<PORT>.json or similar
                // We extract the first sequence of digits after the prefix.
                if let Ok(content) = fs::read_to_string(&path) {
                    if let Ok(discovery) = serde_json::from_str::<serde_json::Value>(&content) {
                        if let Some(workspace_path) = discovery.get("workspacePath").and_then(|v| v.as_str()) {
                            if normalize_path(workspace_path) == target_normalized {
                                // First check if it happens to be in the JSON
                                if let Some(pid_val) = discovery.get("pid") {
                                    let pid_str = if let Some(s) = pid_val.as_str() {
                                        s.to_string()
                                    } else if let Some(n) = pid_val.as_u64() {
                                        n.to_string()
                                    } else {
                                        pid_val.to_string().trim_matches('"').to_string()
                                    };
                                    return Some(pid_str);
                                }
                                
                                // Otherwise, extract from filename (e.g. gemini-ide-server-8752-31638.json)
                                let parts: Vec<&str> = file_name.split('-').collect();
                                for part in parts {
                                    if part.chars().all(char::is_numeric) && !part.is_empty() {
                                        return Some(part.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn find_windows_terminal_exe() -> Option<std::path::PathBuf> {
    let base_dir = Path::new("C:\\Program Files\\WindowsApps");
    if let Ok(entries) = fs::read_dir(base_dir) {
        let mut best_path = None;
        let mut best_version = String::new();

        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().to_string();
            // Look for the stable Windows Terminal package
            if name.starts_with("Microsoft.WindowsTerminal_") && !name.contains("preview") {
                let exe_path = entry.path().join("WindowsTerminal.exe");
                if exe_path.exists() {
                    if name > best_version {
                        best_version = name;
                        best_path = Some(exe_path);
                    }
                }
            }
        }
        if best_path.is_some() {
            return best_path;
        }
    }
    None
}

pub fn resolve_submit_keystroke() -> u8 {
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
