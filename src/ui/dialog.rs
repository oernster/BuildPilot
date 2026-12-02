//! The Add and Edit dialog (SRS 3.2 to 3.4) and its file pickers.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use slint::{ComponentHandle, Image, SharedString};

use crate::domain::operation::{IconRef, OperationId, OperationSpec};
use crate::domain::run_log::{LOG_EXTENSION, default_log_name};
use crate::domain::step::StepList;

use super::{MainWindow, OperationForm, StepEditor, Ui};

/// Image types an icon may be (ICON-004).
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "ico"];
/// What the installer picker offers (PKG-001).
const INSTALLER_EXTENSIONS: &[&str] = &["exe"];

/// Whether the dialog adds or edits; the icon and steps it currently holds.
pub(super) struct DialogState {
    editing: Option<OperationId>,
    icon: IconRef,
    pub(super) steps: StepList,
}

pub(super) fn wire(ui: &Rc<Ui>, window: &MainWindow) {
    let this = ui.clone();
    window.on_add(move || this.open_add_choice());
    let this = ui.clone();
    window.on_edit(move |row| {
        if let Ok(id) = OperationId::new(row.as_str()) {
            this.open_edit(id);
        }
    });
    let form = window.global::<OperationForm>();
    let this = ui.clone();
    form.on_browse_script(move || {
        if let Some(script) = this.pick_script(None) {
            this.with_form(|f| f.set_script(SharedString::from(script.display().to_string())));
        }
    });
    let this = ui.clone();
    form.on_browse_folder(move || {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Working directory")
            .pick_folder()
        {
            this.with_form(|f| f.set_working_dir(SharedString::from(folder.display().to_string())));
            this.refresh_environment();
        }
    });
    let this = ui.clone();
    form.on_browse_installer(move || {
        let mut picker = rfd::FileDialog::new()
            .set_title("Choose the installer")
            .add_filter("Programs", INSTALLER_EXTENSIONS);
        if let Some(folder) = this.form_folder() {
            picker = picker.set_directory(folder);
        }
        if let Some(installer) = picker.pick_file() {
            this.with_form(|f| {
                f.set_installer(SharedString::from(installer.display().to_string()))
            });
        }
    });
    let this = ui.clone();
    form.on_browse_log_file(move || {
        if let Some(log) = this.pick_log_file() {
            this.with_form(|f| f.set_log_file(SharedString::from(log.display().to_string())));
        }
    });
    let this = ui.clone();
    form.on_choose_icon(move || {
        let picked = rfd::FileDialog::new()
            .set_title("Choose an icon")
            .add_filter("Images", IMAGE_EXTENSIONS)
            .pick_file();
        if let Some(image) = picked {
            this.set_dialog_icon(IconRef::Chosen(image));
        }
    });
    let this = ui.clone();
    form.on_use_placeholder_icon(move || this.set_dialog_icon(IconRef::Placeholder));
    let this = ui.clone();
    form.on_save(move || this.save_dialog());
    let this = ui.clone();
    form.on_cancel(move || this.close_dialog());
}

impl Ui {
    /// `act` on the dialog's fields, while the window is there.
    pub(super) fn with_form(&self, act: impl FnOnce(&OperationForm<'_>)) {
        self.with_window(|w| act(&w.global::<OperationForm>()));
    }

    /// `read` of the dialog's fields; `None` once the window has gone.
    pub(super) fn with_form_value<T>(
        &self,
        read: impl FnOnce(&OperationForm<'_>) -> T,
    ) -> Option<T> {
        self.with_window_value(|w| read(&w.global::<OperationForm>()))
    }

    /// The working directory as typed, when it is a full path a picker can start in.
    pub(super) fn form_folder(&self) -> Option<PathBuf> {
        self.with_form_value(|f| PathBuf::from(f.get_working_dir().trim()))
            .filter(|folder| folder.is_absolute())
    }

    /// Asks where the log goes (LOG-001), starting at the file the field names, else at the
    /// default file in the working directory (LOG-002).
    fn pick_log_file(&self) -> Option<PathBuf> {
        let (typed, name) = self.with_form_value(|f| {
            (
                PathBuf::from(f.get_log_file().trim()),
                f.get_name().to_string(),
            )
        })?;
        let mut picker = rfd::FileDialog::new()
            .set_title("Log file")
            .add_filter("Log files", &[LOG_EXTENSION]);
        let typed_folder = typed.parent().filter(|folder| folder.is_absolute());
        match (typed_folder, typed.file_name()) {
            (Some(folder), Some(file)) => {
                picker = picker
                    .set_directory(folder)
                    .set_file_name(file.to_string_lossy());
            }
            _ => {
                if let Some(folder) = self.form_folder() {
                    picker = picker.set_directory(folder);
                }
                picker = picker.set_file_name(default_log_name(&name));
            }
        }
        picker.save_file()
    }

    /// Asks for a build script of any type BuildPilot or the host table runs, starting in
    /// `folder` when given (ADD-001, STEP-008, HOST-003). The types are read before the picker
    /// opens, so no borrow of the app is held while Windows runs the dialog.
    pub(super) fn pick_script(&self, folder: Option<&Path>) -> Option<PathBuf> {
        let extensions = self.app.borrow().script_extensions();
        let mut picker = rfd::FileDialog::new()
            .set_title("Choose a build script")
            .add_filter("Build scripts", &extensions);
        if let Some(folder) = folder {
            picker = picker.set_directory(folder);
        }
        picker.pick_file()
    }

    fn open_edit(&self, id: OperationId) {
        let (spec, running) = {
            let app = self.app.borrow();
            let Some(operation) = app.deck().get(&id) else {
                return;
            };
            (operation.config().to_spec(), app.is_running(&id))
        };
        let note = if running {
            "This operation is running. Changes to its steps, folder, environment or log file take effect on its next run."
                .to_owned()
        } else {
            String::new()
        };
        self.open_dialog(Some(id), spec, "Edit build operation", "Save", note);
    }

    pub(super) fn open_dialog(
        &self,
        editing: Option<OperationId>,
        spec: OperationSpec,
        heading: &str,
        save_label: &str,
        note: String,
    ) {
        // PKG-002: with none set, the dialog shows the one found; blank when none is.
        let installer = spec
            .installer
            .clone()
            .or_else(|| self.app.borrow().default_installer(&spec.working_dir))
            .map(|installer| installer.display().to_string())
            .unwrap_or_default();
        // LOG-002: with none chosen the field stays blank, so the log follows the name.
        let log_file = spec
            .log_file
            .as_ref()
            .map(|log| log.display().to_string())
            .unwrap_or_default();
        self.with_form(|f| {
            f.set_installer(SharedString::from(installer));
            f.set_log_file(SharedString::from(log_file));
            f.set_heading(SharedString::from(heading));
            f.set_save_label(SharedString::from(save_label));
            f.set_name(SharedString::from(spec.name.as_str()));
            f.set_working_dir(SharedString::from(spec.working_dir.display().to_string()));
            f.set_note(SharedString::from(note));
            f.set_error(SharedString::default());
        });
        *self.dialog.borrow_mut() = Some(DialogState {
            editing,
            icon: IconRef::Placeholder,
            steps: StepList::new(spec.steps),
        });
        self.show_steps();
        self.reset_environment(spec.environment);
        // A folder scan sets its own warning after this (SCAN-009); anything else has none.
        self.with_window(|w| {
            w.global::<StepEditor>()
                .set_warning(SharedString::default())
        });
        self.set_dialog_icon(spec.icon);
        self.with_window(|w| w.set_show_operation_dialog(true));
    }

    fn set_dialog_icon(&self, icon: IconRef) {
        let (image, placeholder, note) = match &icon {
            IconRef::Placeholder => (Image::default(), true, "Placeholder".to_owned()),
            IconRef::Discovered(path) | IconRef::Chosen(path) => match self.load_image(path) {
                Some(image) => {
                    let found = matches!(icon, IconRef::Discovered(_));
                    (
                        image,
                        false,
                        if found {
                            "Found beside the script"
                        } else {
                            "Chosen image"
                        }
                        .to_owned(),
                    )
                }
                None => (
                    Image::default(),
                    true,
                    format!("Cannot show {}", path.display()),
                ),
            },
        };
        if let Some(state) = self.dialog.borrow_mut().as_mut() {
            state.icon = icon;
        }
        self.with_form(|f| {
            f.set_icon(image);
            f.set_icon_is_placeholder(placeholder);
            f.set_icon_note(SharedString::from(note));
        });
    }

    fn save_dialog(&self) {
        self.keep_typed_step();
        // The folder may have been typed rather than browsed: the choice must match it now.
        self.refresh_environment();
        let Some((editing, icon, steps)) = self.dialog.borrow().as_ref().map(|state| {
            (
                state.editing.clone(),
                state.icon.clone(),
                state.steps.steps().to_vec(),
            )
        }) else {
            return;
        };
        let environment = self.chosen_environment();
        let Some(spec) = self.with_form_value(|f| OperationSpec {
            name: f.get_name().to_string(),
            steps,
            working_dir: PathBuf::from(f.get_working_dir().trim()),
            environment,
            icon,
            installer: Some(PathBuf::from(f.get_installer().trim())),
            log_file: Some(PathBuf::from(f.get_log_file().trim())),
        }) else {
            return;
        };
        let outcome = match &editing {
            None => self.app.borrow_mut().add(spec).map(|_| None),
            Some(id) => self.app.borrow_mut().edit(id, spec).map(Some),
        };
        match outcome {
            Ok(edited) => {
                self.close_dialog();
                if let (Some(outcome), Some(id)) = (edited, &editing)
                    && outcome.applies_next_run
                {
                    let name = self.name_of(id);
                    self.notify(format!(
                        "{name} is running: your changes take effect on its next run."
                    ));
                }
                self.refresh();
            }
            Err(error) => self.with_form(|f| f.set_error(SharedString::from(error.to_string()))),
        }
    }

    fn close_dialog(&self) {
        self.dialog.borrow_mut().take();
        self.with_window(|w| w.set_show_operation_dialog(false));
    }

    pub(super) fn name_of(&self, id: &OperationId) -> String {
        self.app
            .borrow()
            .deck()
            .get(id)
            .map_or_else(|| id.to_string(), |op| op.config().name().to_owned())
    }
}
