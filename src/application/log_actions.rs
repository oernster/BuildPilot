//! Each run's log file (SRS 3.22): written as the output arrives, opened and exported on
//! request. A log that cannot be written is a notice; it never stops a build (LOG-004).

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::domain::deck::DeckError;
use crate::domain::elapsed::format_elapsed;
use crate::domain::operation::{OperationConfig, OperationId};
use crate::domain::output::Stream;

use super::ports::RunKey;
use super::{App, AppError, Notice};

impl App {
    /// Starts run `key`'s log at `config`'s log file, replacing the previous run's (LOG-003).
    pub(super) fn begin_log(&mut self, key: &RunKey, config: &OperationConfig) {
        let path = config.log_file();
        match self.ports.run_logs.begin(key, &path) {
            Ok(()) => {
                self.runtimes.entry(key.operation.clone()).or_default().log = Some(path);
            }
            Err(message) => self.raise(Notice::LogFailed {
                name: config.name().to_owned(),
                path,
                message,
            }),
        }
    }

    /// Adds `text` to run `key`'s output and to its log (OUT-003, LOG-003).
    pub(super) fn record_output(&mut self, key: &RunKey, stream: Stream, text: &str) {
        // The run began, so the operation has its runtime; this only finds it.
        self.runtimes
            .entry(key.operation.clone())
            .or_default()
            .output
            .push(stream, text);
        if let Err(message) = self.ports.run_logs.append(key, text) {
            self.log_failed(key, message);
        }
    }

    /// Ends run `key`'s log with `last`, the line saying how the run ended (LOG-003).
    pub(super) fn end_log(&mut self, key: &RunKey, last: &str) {
        let ended = self
            .ports
            .run_logs
            .append(key, last)
            .and_then(|()| self.ports.run_logs.finish(key));
        if let Err(message) = ended {
            self.log_failed(key, message);
        }
    }

    fn log_failed(&mut self, key: &RunKey, message: String) {
        let path = self
            .runtimes
            .get(&key.operation)
            .and_then(|runtime| runtime.log.clone())
            .unwrap_or_default();
        let name = self.name_of(&key.operation);
        self.raise(Notice::LogFailed {
            name,
            path,
            message,
        });
    }

    /// Writes out every open log, so each reads whole while its run goes on (LOG-003).
    pub fn flush_logs(&mut self) {
        for (key, message) in self.ports.run_logs.flush() {
            self.log_failed(&key, message);
        }
    }

    /// Where operation `id`'s log is: its latest run's this session, else where its next run
    /// will write it (LOG-001, LOG-002).
    pub fn log_file(&self, id: &OperationId) -> Result<PathBuf, AppError> {
        if let Some(path) = self
            .runtimes
            .get(id)
            .and_then(|runtime| runtime.log.clone())
        {
            return Ok(path);
        }
        let operation = self
            .deck
            .get(id)
            .ok_or_else(|| DeckError::NotFound(id.clone()))?;
        Ok(operation.config().log_file())
    }

    /// Opens operation `id`'s log in its associated application, with everything written so
    /// far (LOG-005).
    pub fn open_log(&mut self, id: &OperationId) -> Result<(), AppError> {
        let path = self.existing_log(id)?;
        self.flush_logs();
        self.ports.shell.open(&path).map_err(AppError::Shell)
    }

    /// Copies operation `id`'s log to `to`, with everything written so far (LOG-005).
    pub fn export_log(&mut self, id: &OperationId, to: &Path) -> Result<(), AppError> {
        let path = self.existing_log(id)?;
        self.flush_logs();
        self.ports
            .run_logs
            .export(&path, to)
            .map_err(|message| AppError::Export {
                to: to.to_path_buf(),
                message,
            })?;
        let name = self.name_of(id);
        self.ports
            .log
            .record(&format!("Exported the log of {name} to {}", to.display()));
        Ok(())
    }

    /// Operation `id`'s log, refused when there is no file there yet.
    fn existing_log(&self, id: &OperationId) -> Result<PathBuf, AppError> {
        let path = self.log_file(id)?;
        if self.ports.paths.is_file(&path) {
            Ok(path)
        } else {
            Err(AppError::NoLog {
                name: self.name_of(id),
                path,
            })
        }
    }
}

/// The log's last line for a run whose process exited with `code` after `took` (LOG-003).
pub(super) fn exit_line(stopped: bool, code: i32, took: Duration) -> String {
    let took = format_elapsed(took);
    if stopped {
        format!("Stopped (exit code {code}) after {took}")
    } else {
        format!("Exited with code {code} after {took}")
    }
}

/// The log's last line for a run that could not start a step (LOG-003).
pub(super) fn not_started_line(error: &impl std::fmt::Display) -> String {
    format!("Could not start: {error}")
}
