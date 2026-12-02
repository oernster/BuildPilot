//! Each run's log file (LOG-003): the run's output, one line per line, as plain UTF-8 text.
//!
//! Lines are buffered and written out when the application flushes after each batch of events,
//! so a 50,000-line flood costs a few large writes rather than one per line (OUT-005).

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::application::ports::{RunKey, RunLogs};
use crate::domain::operation::OperationId;

/// How each line ends, so the file reads properly in Notepad.
pub const LINE_END: &str = "\r\n";

/// The open logs, one per running operation, each tagged with its run.
#[derive(Default)]
pub struct FileRunLogs {
    open: HashMap<OperationId, (u64, BufWriter<File>)>,
}

impl FileRunLogs {
    /// No logs open.
    pub fn new() -> Self {
        Self::default()
    }
}

impl RunLogs for FileRunLogs {
    fn begin(&mut self, key: &RunKey, path: &Path) -> Result<(), String> {
        // An earlier run of the operation still open has ended without its exit being taken in;
        // nothing is left to report a failure of its last write to.
        if let Some((_, mut writer)) = self.open.remove(&key.operation) {
            let _ = writer.flush();
        }
        if let Some(folder) = path
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
        {
            fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let file = File::create(path).map_err(|error| error.to_string())?;
        self.open
            .insert(key.operation.clone(), (key.run, BufWriter::new(file)));
        Ok(())
    }

    fn append(&mut self, key: &RunKey, line: &str) -> Result<(), String> {
        let Some((run, writer)) = self.open.get_mut(&key.operation) else {
            return Ok(());
        };
        if *run != key.run {
            return Ok(());
        }
        let written = writer
            .write_all(line.as_bytes())
            .and_then(|()| writer.write_all(LINE_END.as_bytes()));
        written.map_err(|error| {
            self.open.remove(&key.operation);
            error.to_string()
        })
    }

    fn flush(&mut self) -> Vec<(RunKey, String)> {
        let mut failed = Vec::new();
        for (operation, (run, writer)) in &mut self.open {
            if let Err(error) = writer.flush() {
                let key = RunKey {
                    operation: operation.clone(),
                    run: *run,
                };
                failed.push((key, error.to_string()));
            }
        }
        for (key, _) in &failed {
            self.open.remove(&key.operation);
        }
        failed
    }

    fn finish(&mut self, key: &RunKey) -> Result<(), String> {
        let ours = self
            .open
            .get(&key.operation)
            .is_some_and(|(run, _)| *run == key.run);
        if !ours {
            return Ok(());
        }
        match self.open.remove(&key.operation) {
            Some((_, mut writer)) => writer.flush().map_err(|error| error.to_string()),
            None => Ok(()),
        }
    }

    fn export(&self, from: &Path, to: &Path) -> Result<(), String> {
        if same_file(from, to) {
            return Ok(());
        }
        fs::copy(from, to)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

/// True when `a` and `b` name one existing file, however each is spelt.
fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}
