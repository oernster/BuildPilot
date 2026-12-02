use std::path::{Path, PathBuf};

use buildpilot::domain::operation::OperationConfig;
use buildpilot::domain::run_log::{FALLBACK_STEM, default_log_name, log_path};

use super::support::{config, spec};

const SCRIPT: &str = r"C:\src\app\build.ps1";

// LOG-002: the name as it is, then .log.
#[test]
fn the_default_name_is_the_operation_name() {
    assert_eq!(default_log_name("app build"), "app build.log");
}

// LOG-002: each character Windows refuses in a file name becomes an underscore.
#[test]
fn refused_characters_are_replaced() {
    assert_eq!(
        default_log_name(r#"a<b>c:d"e/f\g|h?i*j"#),
        "a_b_c_d_e_f_g_h_i_j.log"
    );
    assert_eq!(default_log_name("tab\there"), "tab_here.log");
}

// LOG-002: Windows drops leading and trailing dots and spaces, so they are not kept.
#[test]
fn edge_dots_and_spaces_are_dropped() {
    assert_eq!(default_log_name("  release. . "), "release.log");
}

// LOG-002: a name with nothing usable left still names a file.
#[test]
fn an_empty_stem_falls_back() {
    assert_eq!(default_log_name(" . "), format!("{FALLBACK_STEM}.log"));
}

// LOG-002: a device name, in any case, is made a file name.
#[test]
fn a_device_name_is_not_used_as_it_is() {
    assert_eq!(default_log_name("con"), "con_.log");
    assert_eq!(default_log_name("LPT1"), "LPT1_.log");
    assert_eq!(default_log_name("console"), "console.log");
}

// LOG-001, LOG-002: a chosen file wins; else the default sits in the working directory.
#[test]
fn the_log_path_is_chosen_or_beside_the_steps() {
    let folder = Path::new(r"C:\src\app");
    assert_eq!(
        log_path(folder, "app build", None),
        PathBuf::from(r"C:\src\app\app build.log")
    );
    let chosen = Path::new(r"D:\logs\app.log");
    assert_eq!(log_path(folder, "app build", Some(chosen)), chosen);
}

// LOG-002: an operation with no log file chosen writes beside its steps, under its name.
#[test]
fn an_operation_logs_to_its_default_file() {
    let config = config(SCRIPT);
    assert_eq!(config.chosen_log_file(), None);
    assert_eq!(
        config.log_file(),
        PathBuf::from(r"C:\src\app\app build.log")
    );
}

// LOG-001: a blank log file is none; a relative one sits in the working directory.
#[test]
fn a_chosen_log_file_is_made_whole() {
    let mut blank = spec(SCRIPT);
    blank.log_file = Some(PathBuf::new());
    assert_eq!(
        OperationConfig::try_from(blank).unwrap().chosen_log_file(),
        None
    );

    let mut relative = spec(SCRIPT);
    relative.log_file = Some(PathBuf::from(r".\logs\out.log"));
    let config = OperationConfig::try_from(relative).unwrap();
    assert_eq!(config.log_file(), PathBuf::from(r"C:\src\app\logs\out.log"));
    assert_eq!(config.to_spec().log_file, Some(config.log_file()));
}

// EDIT-002, LOG-001: a new log file takes effect on the next run, so the operator is told.
#[test]
fn a_new_log_file_differs_in_execution() {
    let before = config(SCRIPT);
    let mut moved = spec(SCRIPT);
    moved.log_file = Some(PathBuf::from(r"D:\logs\app.log"));
    let after = OperationConfig::try_from(moved).unwrap();
    assert!(before.differs_in_execution(&after));
    assert!(!before.differs_in_execution(&before.clone()));
}
