// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

#[derive(Debug, PartialEq, Clone)]
pub enum LogTarget {
    Console,
    File(String),
    Memory(usize),
}

pub fn parse_log_flag(val: &str) -> Result<LogTarget, String> {
    let parts: Vec<&str> = val.splitn(2, '=').collect();
    match parts[0] {
        "console" => {
            if parts.len() > 1 {
                return Err(format!("'console' target does not accept parameters: {}", val));
            }
            Ok(LogTarget::Console)
        }
        "file" => {
            if parts.len() < 2 || parts[1].is_empty() {
                return Err(format!("'file' target requires a path: {}", val));
            }
            // Because we split on '=', Windows drive letters are perfectly safe!
            Ok(LogTarget::File(parts[1].to_string()))
        }
        "memory" => {
            if parts.len() == 1 {
                Ok(LogTarget::Memory(100))
            } else {
                match parts[1].parse::<usize>() {
                    Ok(size) => Ok(LogTarget::Memory(size)),
                    Err(_) => Err(format!("'memory' target requires a numeric size: {}", val)),
                }
            }
        }
        _ => Err(format!("Unknown log target: {}", parts[0])),
    }
}

