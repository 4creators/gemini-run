// SPDX-License-Identifier: AGPL-3.0-only
// Copyright © 2026 Jacek Błaszczyński

use clap::Parser;
use crate::condriver::args::{parse_log_flag, LogTarget};

#[derive(Parser, Debug, PartialEq)]
#[command(
    name = "condriver",
    author = "Jacek Błaszczyński",
    version = env!("CARGO_PKG_VERSION"),
    long_version = concat!(env!("CARGO_PKG_VERSION"), " (", env!("GIT_HASH"), ")"),
    about = "ConDriver - Console Driver\nCopyright © 2026 Jacek Błaszczyński",
    long_about = None
)]
pub struct Cli {
    /// Activates the condriver mode
    #[arg(short, long)]
    pub link: bool,

    /// Silences launcher-specific status messages
    #[arg(short, long)]
    pub quiet: bool,

    /// Structured colon-delimited logging configuration (e.g., --log:console, --log:file=path)
    #[arg(long = "log", value_parser = parse_log_wrapper)]
    pub log: Vec<LogTarget>,

    /// Commands to execute once the user prompt activates
    #[arg(short, long)]
    pub command: Vec<String>,

    /// Path to a script file containing commands to execute
    #[arg(short, long)]
    pub script: Option<String>,

    /// Arguments passed to the target CLI
    #[arg(last = true)]
    pub args: Vec<String>,
}

fn parse_log_wrapper(s: &str) -> Result<LogTarget, String> {
    parse_log_flag(s)
}