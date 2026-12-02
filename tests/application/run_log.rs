//! Each run's log file (SRS 3.22).

use std::path::{Path, PathBuf};
use std::time::Duration;

use buildpilot::application::{App, AppError, Notice};
use buildpilot::domain::deck::DeckError;
use buildpilot::domain::operation::OperationId;
use buildpilot::domain::output::Stream;

use super::fakes::World;
use super::support::{SCRIPT_A, add, draft, exited, line, output_texts, world};

/// Where alpha's log goes with none chosen (LOG-002).
const DEFAULT_LOG: &str = r"C:\src\alpha\alpha build.log";
const SECOND_STEP: &str = r"C:\src\alpha\package.ps1";

fn lines_of(world: &World, path: &str) -> Vec<String> {
    world
        .logs
        .borrow()
        .files
        .get(Path::new(path))
        .cloned()
        .unwrap_or_default()
}

/// Adds alpha with two steps, so step notes are written (STEP-006).
fn two_steps(world: &World, app: &mut App) -> OperationId {
    world.state.borrow_mut().files.insert(SECOND_STEP.into());
    let mut spec = draft(app, SCRIPT_A);
    spec.steps
        .push(buildpilot::domain::step::StepSpec::for_script(Path::new(
            SECOND_STEP,
        )));
    app.add(spec).unwrap()
}

// LOG-002, LOG-003: every line the tray gets goes to the log, then how the run ended.
#[test]
fn a_run_writes_its_output_to_the_default_log() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    app.run(&a).unwrap();
    let key = world.launch_key(0);
    app.handle_event(line(&key, Stream::Stdout, "compiling"));
    app.handle_event(line(&key, Stream::Stderr, "warning: unused"));
    world.advance(Duration::from_secs(3));
    app.handle_event(exited(&key, 0));

    let mut expected = output_texts(&app, &a);
    assert_eq!(expected, ["compiling", "warning: unused"]);
    expected.push("Exited with code 0 after 0:03".to_owned());
    assert_eq!(lines_of(&world, DEFAULT_LOG), expected);
    assert!(world.logs.borrow().open.is_empty());
    assert_eq!(app.log_file(&a), Ok(PathBuf::from(DEFAULT_LOG)));
}

// LOG-001, LOG-003: a chosen file is used; a new run replaces the last one's lines.
#[test]
fn a_chosen_log_is_replaced_each_run() {
    let world = world();
    let mut app = world.app();
    let mut spec = draft(&app, SCRIPT_A);
    spec.log_file = Some(PathBuf::from(r"D:\logs\alpha.log"));
    let a = app.add(spec).unwrap();
    app.run(&a).unwrap();
    let first = world.launch_key(0);
    app.handle_event(line(&first, Stream::Stdout, "first run"));
    app.stop(&a).unwrap();
    app.handle_event(exited(&first, 1));
    app.run(&a).unwrap();
    let second = world.launch_key(1);
    // A late line from the first run is not the second run's.
    app.handle_event(line(&first, Stream::Stdout, "stale"));
    app.handle_event(line(&second, Stream::Stdout, "second run"));
    assert_eq!(lines_of(&world, r"D:\logs\alpha.log"), ["second run"]);
    assert!(lines_of(&world, DEFAULT_LOG).is_empty());
}

// LOG-003: a stopped run says so.
#[test]
fn a_stopped_run_ends_its_log_saying_so() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    app.run(&a).unwrap();
    app.stop(&a).unwrap();
    app.handle_event(exited(&world.launch_key(0), 1));
    assert_eq!(
        lines_of(&world, DEFAULT_LOG),
        ["Stopped (exit code 1) after 0:00"]
    );
}

// LOG-003, STEP-006: BuildPilot's own step lines are in the log, as in the tray.
#[test]
fn step_notes_reach_the_log() {
    let world = world();
    let mut app = world.app();
    let a = two_steps(&world, &mut app);
    app.run(&a).unwrap();
    app.handle_event(exited(&world.launch_key(0), 0));
    let logged = lines_of(&world, DEFAULT_LOG);
    assert!(logged[0].starts_with("Step 1 of 2: "), "{logged:?}");
    assert!(logged[1].starts_with("Step 2 of 2: "), "{logged:?}");
}

// LOG-003: a run that cannot start says why in its log.
#[test]
fn a_run_that_cannot_start_says_why() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    world.state.borrow_mut().files.remove(Path::new(SCRIPT_A));
    app.run(&a).unwrap();
    let logged = lines_of(&world, DEFAULT_LOG);
    assert_eq!(logged.len(), 1);
    assert!(logged[0].starts_with("Could not start: Script not found"));

    let world = super::support::world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    world.state.borrow_mut().spawn_error = Some("access denied".to_owned());
    app.run(&a).unwrap();
    let logged = lines_of(&world, DEFAULT_LOG);
    assert!(logged[0].starts_with("Could not start: "), "{logged:?}");
    assert!(logged[0].ends_with("access denied"), "{logged:?}");
}

// LOG-003: a later step that cannot start ends the log there.
#[test]
fn a_later_step_that_cannot_start_ends_the_log() {
    let world = world();
    let mut app = world.app();
    let a = two_steps(&world, &mut app);
    app.run(&a).unwrap();
    world.state.borrow_mut().spawn_error = Some("access denied".to_owned());
    app.handle_event(exited(&world.launch_key(0), 0));
    let logged = lines_of(&world, DEFAULT_LOG);
    assert!(logged.last().unwrap().starts_with("Could not start: "));
    assert!(world.logs.borrow().open.is_empty());
}

// LOG-004: a log that cannot be started is a notice; the build still runs.
#[test]
fn a_log_that_cannot_begin_is_a_notice() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    world.logs.borrow_mut().begin_error = Some("access denied".to_owned());
    app.run(&a).unwrap();
    assert!(app.is_running(&a));
    let notices = app.take_notices();
    assert_eq!(
        notices,
        [Notice::LogFailed {
            name: "alpha build".to_owned(),
            path: PathBuf::from(DEFAULT_LOG),
            message: "access denied".to_owned(),
        }]
    );
    assert!(notices[0].to_string().contains("still in the tray"));
    assert!(
        world
            .logged()
            .iter()
            .any(|line| line.contains("access denied"))
    );
}

// LOG-004: a write that fails is told once; the output still reaches the tray.
#[test]
fn a_failed_write_is_told_once() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    app.run(&a).unwrap();
    let key = world.launch_key(0);
    world.logs.borrow_mut().append_error = Some("disk full".to_owned());
    app.handle_event(line(&key, Stream::Stdout, "one"));
    app.handle_event(line(&key, Stream::Stdout, "two"));
    app.handle_event(exited(&key, 0));
    assert_eq!(output_texts(&app, &a), ["one", "two"]);
    let notices = app.take_notices();
    assert_eq!(notices.len(), 1);
    assert!(matches!(
        &notices[0],
        Notice::LogFailed { path, message, .. }
            if path == Path::new(DEFAULT_LOG) && message == "disk full"
    ));
}

// LOG-004: a closing line that cannot be written is told too.
#[test]
fn a_failed_closing_line_is_told() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    app.run(&a).unwrap();
    world.logs.borrow_mut().append_error = Some("disk full".to_owned());
    app.handle_event(exited(&world.launch_key(0), 0));
    assert!(matches!(
        &app.take_notices()[..],
        [Notice::LogFailed { message, .. }] if message == "disk full"
    ));
}

// LOG-003, LOG-004: flushing writes out every open log; a failed flush is a notice.
#[test]
fn flushing_reports_a_failure() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    app.flush_logs();
    assert_eq!(world.logs.borrow().flushes, 1);
    assert!(app.take_notices().is_empty());
    app.run(&a).unwrap();
    world.logs.borrow_mut().flush_error = Some("disk full".to_owned());
    app.flush_logs();
    assert!(matches!(
        &app.take_notices()[..],
        [Notice::LogFailed { message, .. }] if message == "disk full"
    ));
}

// LOG-005: before any run, the log is where the next run will write it.
#[test]
fn the_log_file_is_known_before_a_run() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    assert_eq!(app.log_file(&a), Ok(PathBuf::from(DEFAULT_LOG)));
    let ghost = OperationId::new("ghost").unwrap();
    assert_eq!(
        app.log_file(&ghost),
        Err(AppError::Deck(DeckError::NotFound(ghost)))
    );
}

// LOG-005: Open and Export are refused, saying where the log will be, until there is one.
#[test]
fn open_and_export_wait_for_a_log() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    let refused = AppError::NoLog {
        name: "alpha build".to_owned(),
        path: PathBuf::from(DEFAULT_LOG),
    };
    assert_eq!(app.open_log(&a), Err(refused.clone()));
    assert_eq!(
        app.export_log(&a, Path::new(r"D:\copy.log")),
        Err(refused.clone())
    );
    assert!(refused.to_string().contains(DEFAULT_LOG));

    let ghost = OperationId::new("ghost").unwrap();
    let gone = AppError::Deck(DeckError::NotFound(ghost.clone()));
    assert_eq!(app.open_log(&ghost), Err(gone.clone()));
    assert_eq!(app.export_log(&ghost, Path::new(r"D:\copy.log")), Err(gone));
}

// LOG-005: Open hands the log to Windows; Export copies it, written out first.
#[test]
fn open_and_export_the_log() {
    let world = world();
    let mut app = world.app();
    let a = add(&mut app, SCRIPT_A);
    app.run(&a).unwrap();
    app.open_log(&a).unwrap();
    assert_eq!(
        world.state.borrow().shell_calls,
        [("open", PathBuf::from(DEFAULT_LOG))]
    );
    let to = Path::new(r"D:\copy.log");
    app.export_log(&a, to).unwrap();
    assert_eq!(
        world.logs.borrow().exports,
        [(PathBuf::from(DEFAULT_LOG), to.to_path_buf())]
    );
    assert_eq!(world.logs.borrow().flushes, 2);
    assert!(
        world
            .logged()
            .iter()
            .any(|line| line.contains(r"D:\copy.log"))
    );

    world.logs.borrow_mut().export_error = Some("denied".to_owned());
    let refused = app.export_log(&a, to).unwrap_err();
    assert_eq!(
        refused,
        AppError::Export {
            to: to.to_path_buf(),
            message: "denied".to_owned(),
        }
    );
    assert!(refused.to_string().contains("denied"));
}
