//! Where a run's output is kept on disk: each operation's log file (LOG-001, LOG-002).
//!
//! An operation writes to the log file the operator chose; with none chosen, to a file named
//! after the operation in its working directory.

use std::path::{Path, PathBuf};

/// What a log file's name ends with.
pub const LOG_EXTENSION: &str = "log";

/// The name used when an operation's name leaves nothing a file may be called.
pub const FALLBACK_STEM: &str = "build";

/// What stands in for a character Windows refuses in a file name.
const REPLACEMENT: char = '_';

/// Characters Windows refuses in a file name, besides control characters.
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Names Windows keeps for devices, whatever follows the dot.
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The log's file name for an operation called `name` (LOG-002): the name with each character
/// Windows refuses replaced, without leading or trailing spaces and dots, then `.log`. A device
/// name gets the replacement character added so Windows treats it as a file.
pub fn default_log_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if FORBIDDEN.contains(&c) || c.is_control() {
                REPLACEMENT
            } else {
                c
            }
        })
        .collect();
    let stem = cleaned.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let stem = if stem.is_empty() {
        FALLBACK_STEM.to_owned()
    } else if RESERVED
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(stem))
    {
        format!("{stem}{REPLACEMENT}")
    } else {
        stem.to_owned()
    };
    format!("{stem}.{LOG_EXTENSION}")
}

/// Where an operation called `name`, run in `working_dir`, writes its log: `chosen` when the
/// operator chose one (LOG-001), else the default name in the working directory (LOG-002).
pub fn log_path(working_dir: &Path, name: &str, chosen: Option<&Path>) -> PathBuf {
    chosen.map_or_else(
        || working_dir.join(default_log_name(name)),
        Path::to_path_buf,
    )
}
