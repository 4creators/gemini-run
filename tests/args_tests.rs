// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use run_driver::condriver::args::{parse_log_flag, LogTarget};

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
