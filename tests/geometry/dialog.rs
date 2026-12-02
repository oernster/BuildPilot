//! The Add and Edit dialog inside the window.

use buildpilot::ui::{MainWindow, OperationForm, Ring, StepEditor};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalSize, ModelRc, SharedString, VecModel};

use crate::{TOLERANCE, by_id, settle, window};

/// The note EDIT-002 shows while the operation runs: the longest line the dialog carries.
const RUNNING_NOTE: &str = "This operation is running. Changes to its steps, folder, \
     environment or log file take effect on its next run.";

/// Opens the Edit dialog for a two-step operation with the running note and an error showing.
fn open_full_dialog(window: &MainWindow) {
    let steps: Vec<SharedString> = vec!["1. buildexe.py".into(), "2. buildinstaller.py".into()];
    window
        .global::<StepEditor>()
        .set_labels(ModelRc::new(VecModel::from(steps)));
    let form = window.global::<OperationForm>();
    form.set_heading("Edit build operation".into());
    form.set_note(RUNNING_NOTE.into());
    form.set_error("Name is missing: enter a display name.".into());
    window.set_show_operation_dialog(true);
    settle();
}

// EDIT-001, LOG-001: at the size the window opens at, the whole Edit dialog (heading, every
// field and the buttons) is inside it, for a two-step operation with the running note and an
// error showing. Labels sit beside their fields so that it does.
#[test]
fn the_operation_dialog_fits_the_window() {
    let window = window();
    let (width, height) = (window.get_default_width(), window.get_default_height());
    window.window().set_size(LogicalSize::new(width, height));
    open_full_dialog(&window);
    let panel = by_id(&window, "Modal::content");
    let top = panel.absolute_position().y;
    let bottom = top + panel.size().height;
    assert!(
        top >= -TOLERANCE && bottom <= height + TOLERANCE,
        "the dialog spans y {top} to {bottom} in a window {height} high"
    );
}

/// Presses Tab `count` times.
fn tab(window: &MainWindow, count: usize) {
    for _ in 0..count {
        let text: slint::SharedString = slint::platform::Key::Tab.into();
        window
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text });
        settle();
    }
}

/// More Tab presses than the dialog has stops, so a walk goes all the way round.
const ROUND_TRIP: usize = 30;

/// Every field of the dialog, as the ring names it.
const FIELDS: [&str; 6] = [
    "Name",
    "Script of step 1",
    "Working directory",
    "Arguments of step 1, one per line",
    "Installer",
    "Log file",
];

// A11Y-003: at the window's smallest, Tab round the dialog reaches every field, however far
// down the form it sits.
#[test]
fn tab_reaches_every_field_in_a_short_window() {
    let window = window();
    open_full_dialog(&window);
    let mut reached = Vec::new();
    for _ in 0..ROUND_TRIP {
        tab(&window, 1);
        reached.push(window.global::<Ring>().get_focused().to_string());
    }
    let missed: Vec<&str> = FIELDS
        .into_iter()
        .filter(|field| !reached.iter().any(|stop| stop == field))
        .collect();
    assert!(
        missed.is_empty(),
        "Tab never reached {missed:?}; it reached {reached:?}"
    );
}
