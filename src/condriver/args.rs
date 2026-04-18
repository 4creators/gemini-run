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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_console() {
        assert_eq!(parse_log_flag("console").unwrap(), LogTarget::Console);
    }

    #[test]
    fn test_parse_file() {
        assert_eq!(
            parse_log_flag("file=C:\\logs\\test.log").unwrap(),
            LogTarget::File("C:\\logs\\test.log".to_string())
        );
        assert_eq!(
            parse_log_flag("file=test.log").unwrap(),
            LogTarget::File("test.log".to_string())
        );
    }

    #[test]
    fn test_parse_memory() {
        assert_eq!(parse_log_flag("memory").unwrap(), LogTarget::Memory(100));
        assert_eq!(parse_log_flag("memory=500").unwrap(), LogTarget::Memory(500));
    }

    #[test]
    fn test_parse_errors() {
        assert!(parse_log_flag("unknown").is_err());
        assert!(parse_log_flag("file").is_err());
        assert!(parse_log_flag("file=").is_err());
        assert!(parse_log_flag("memory=abc").is_err());
        assert!(parse_log_flag("console=something").is_err());
    }
}
