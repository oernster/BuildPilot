//! A fake of the run log port (LOG-003): files held in memory, failures arranged by the test.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use buildpilot::application::{RunKey, RunLogs};
use buildpilot::domain::operation::OperationId;

use super::fakes::WorldState;

/// What the fake has written and what the test arranged to fail.
#[derive(Default)]
pub struct RunLogsState {
    /// Each log file's lines, as written so far.
    pub files: HashMap<PathBuf, Vec<String>>,
    /// The run each open log belongs to and where it is.
    pub open: HashMap<String, (u64, PathBuf)>,
    /// How many times the logs were flushed.
    pub flushes: usize,
    /// Every export, as from and to.
    pub exports: Vec<(PathBuf, PathBuf)>,
    pub begin_error: Option<String>,
    pub append_error: Option<String>,
    pub flush_error: Option<String>,
    pub export_error: Option<String>,
}

pub struct FakeRunLogs {
    pub logs: Rc<RefCell<RunLogsState>>,
    /// The world's files, so a log begun is a file `PathProbe` can see.
    pub world: Rc<RefCell<WorldState>>,
}

impl RunLogs for FakeRunLogs {
    fn begin(&mut self, key: &RunKey, path: &Path) -> Result<(), String> {
        let mut logs = self.logs.borrow_mut();
        if let Some(message) = logs.begin_error.clone() {
            return Err(message);
        }
        logs.files.insert(path.to_path_buf(), Vec::new());
        logs.open
            .insert(key.operation.to_string(), (key.run, path.to_path_buf()));
        self.world.borrow_mut().files.insert(path.to_path_buf());
        Ok(())
    }

    fn append(&mut self, key: &RunKey, line: &str) -> Result<(), String> {
        let mut logs = self.logs.borrow_mut();
        let Some((run, path)) = logs.open.get(key.operation.as_str()).cloned() else {
            return Ok(());
        };
        if run != key.run {
            return Ok(());
        }
        if let Some(message) = logs.append_error.clone() {
            logs.open.remove(key.operation.as_str());
            return Err(message);
        }
        logs.files.entry(path).or_default().push(line.to_owned());
        Ok(())
    }

    fn flush(&mut self) -> Vec<(RunKey, String)> {
        let mut logs = self.logs.borrow_mut();
        logs.flushes += 1;
        let Some(message) = logs.flush_error.clone() else {
            return Vec::new();
        };
        logs.open
            .drain()
            .map(|(operation, (run, _))| {
                let operation =
                    OperationId::new(operation).expect("an open log's operation has an identity");
                (RunKey { operation, run }, message.clone())
            })
            .collect()
    }

    fn finish(&mut self, key: &RunKey) -> Result<(), String> {
        let mut logs = self.logs.borrow_mut();
        if logs
            .open
            .get(key.operation.as_str())
            .is_some_and(|(run, _)| *run == key.run)
        {
            logs.open.remove(key.operation.as_str());
        }
        Ok(())
    }

    fn export(&self, from: &Path, to: &Path) -> Result<(), String> {
        let mut logs = self.logs.borrow_mut();
        if let Some(message) = logs.export_error.clone() {
            return Err(message);
        }
        logs.exports.push((from.to_path_buf(), to.to_path_buf()));
        Ok(())
    }
}
