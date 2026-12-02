use std::fs;

use buildpilot::application::ports::{RunKey, RunLogs};
use buildpilot::domain::operation::OperationId;
use buildpilot::infrastructure::run_logs::FileRunLogs;

fn key(run: u64) -> RunKey {
    RunKey {
        operation: OperationId::new("a").unwrap(),
        run,
    }
}

// LOG-003: the folder is made, each line ends as Notepad expects and a new run replaces the
// last run's file.
#[test]
fn a_log_is_written_and_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("logs").join("app build.log");
    let mut logs = FileRunLogs::new();
    logs.begin(&key(1), &path).unwrap();
    logs.append(&key(1), "first").unwrap();
    logs.append(&key(1), "é ünïcode").unwrap();
    assert!(logs.flush().is_empty());
    assert_eq!(fs::read_to_string(&path).unwrap(), "first\r\né ünïcode\r\n");
    logs.finish(&key(1)).unwrap();

    logs.begin(&key(2), &path).unwrap();
    // A late line from the first run is not written into the second's file.
    logs.append(&key(1), "stale").unwrap();
    logs.append(&key(2), "second").unwrap();
    // Finishing the first run again leaves the second open.
    logs.finish(&key(1)).unwrap();
    logs.append(&key(2), "still open").unwrap();
    logs.finish(&key(2)).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "second\r\nstill open\r\n"
    );
    // A closed log takes no more lines and says nothing.
    logs.append(&key(2), "after").unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "second\r\nstill open\r\n"
    );
}

// LOG-003: a new run's log starting before the last one finished closes the last one whole.
#[test]
fn beginning_again_closes_the_open_log() {
    let folder = tempfile::tempdir().unwrap();
    let first = folder.path().join("one.log");
    let mut logs = FileRunLogs::new();
    logs.begin(&key(1), &first).unwrap();
    logs.append(&key(1), "kept").unwrap();
    logs.begin(&key(2), &folder.path().join("two.log")).unwrap();
    assert_eq!(fs::read_to_string(&first).unwrap(), "kept\r\n");
}

// LOG-004: a file that cannot be made is refused with the system's words.
#[test]
fn a_log_that_cannot_be_made_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    // A folder already sits where the file would go.
    let error = FileRunLogs::new()
        .begin(&key(1), folder.path())
        .unwrap_err();
    assert!(!error.is_empty());
    // A file sits where a folder would have to be made.
    let blocker = folder.path().join("blocker");
    fs::write(&blocker, "").unwrap();
    let error = FileRunLogs::new()
        .begin(&key(1), &blocker.join("x.log"))
        .unwrap_err();
    assert!(!error.is_empty());
}

// LOG-005: Export copies the log; copying it onto itself leaves it whole.
#[test]
fn export_copies_and_leaves_itself_alone() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join("app.log");
    fs::write(&log, "line\r\n").unwrap();
    let logs = FileRunLogs::new();
    let copy = folder.path().join("copy.log");
    logs.export(&log, &copy).unwrap();
    assert_eq!(fs::read_to_string(&copy).unwrap(), "line\r\n");
    logs.export(&log, &log).unwrap();
    assert_eq!(fs::read_to_string(&log).unwrap(), "line\r\n");
    let missing = folder.path().join("missing.log");
    assert!(logs.export(&missing, &copy).is_err());
}
