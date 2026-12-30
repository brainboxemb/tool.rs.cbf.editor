//! The window: the explorer on the left, the editor, and the result below it.
//!
//! The files here draw what the [`Session`] holds. When the user wants something, they return an
//! [`Action`]. Almost always that is a [`Command`], the same one that an AI assistant can send.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-COMMAND-01]

mod colors;
mod commands;
mod editor;
mod explorer;
mod files;
mod question;
mod result;
mod settings;

use crate::api::{Command, port};
use crate::cad::Program;
use crate::project;
use crate::session::{MOST_FOLDERS, Refusal, Session, Shared, Start};
use colors::Colors;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};
use egui_phosphor::regular as icons;
use question::Question;
use settings::{Find, Settings};
use std::path::PathBuf;
use std::sync::Arc;

/// The names of what we remember for the next time.
const FOLDERS: &str = "folders";
/// Until version 0.9 there was only one.
const FOLDER: &str = "folder";
const PROGRAM: &str = "program";
const LINE_NUMBERS: &str = "line_numbers";
const ASSISTANTS: &str = "assistants";
const PORT: &str = "port";

const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const RUN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F5);

/// What the user asks for with a button, a key or a click.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Do(Command),
    /// Open a file of this model from the explorer, and show the files of that model.
    Open {
        model: PathBuf,
        path: PathBuf,
    },
    /// These first ask for a folder or a file, and then send a command.
    ChooseFolder,
    ChooseFile,
    SaveAs(u64),
    /// Close the window and throw away all changes.
    Quit,
}

/// The whole window. What is open is in the session; here is only how the user sees it.
pub struct Window {
    session: Shared,
    filter: String,
    question: Option<Question>,
    line_numbers: bool,
    result_view: result::View,
    files: files::View,
    settings: Settings,
    had_focus: bool,
    may_quit: bool,
}

impl Window {
    /// Make the window, with the folders of the last time.
    pub fn new(
        context: &eframe::CreationContext<'_>,
        worker: PathBuf,
        start: Start,
    ) -> Self {
        let stored = |name| context.storage.and_then(|storage| storage.get_string(name));
        let mut fonts = egui::FontDefinitions::default();
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
        context.egui_ctx.set_fonts(fonts);
        colors::install(&context.egui_ctx);
        let screen = context.egui_ctx.clone();
        let session =
            Session::new(worker, start, Arc::new(move || screen.request_repaint()));
        let mut window = Self {
            session: Shared::new(session),
            filter: String::new(),
            question: None,
            line_numbers: stored(LINE_NUMBERS).as_deref() != Some("false"),
            result_view: result::View::default(),
            files: files::View::default(),
            settings: Settings::new(
                stored(ASSISTANTS).as_deref() == Some("true"),
                stored(PORT).and_then(|port| port.parse().ok()).unwrap_or(port::USUAL),
            ),
            had_focus: true,
            may_quit: false,
        };
        if let Some(program) = stored(PROGRAM).and_then(|name| Program::from_backend(&name))
        {
            window.send(Command::ChooseProgram { program });
        }
        let folders = stored(FOLDERS).and_then(|text| serde_json::from_str(&text).ok());
        let one = || stored(FOLDER).map(PathBuf::from).into_iter().collect();
        window.session.lock().remember_folders(folders.unwrap_or_else(one));
        window
    }

    /// Show the models of this folder too.
    pub fn show_folder(&mut self, folder: PathBuf) {
        self.send(Command::OpenFolder { folder });
    }

    /// The state behind this window.
    pub fn session(&self) -> Shared {
        self.session.clone()
    }

    /// Let AI assistants use this window, when the user has turned that on. They find it with a
    /// file in `control`. `find` looks for the assistants on this computer.
    pub fn listen(&mut self, control: PathBuf, find: Find) {
        self.settings.listen(control, find, &self.session);
    }

    fn send(&mut self, command: Command) {
        let session = self.session.clone();
        let mut session = session.lock();
        self.do_actions(&mut session, vec![Action::Do(command)]);
    }

    /// Send the commands. Return the other actions, because those may not hold the session.
    fn do_actions(&mut self, session: &mut Session, actions: Vec<Action>) -> Vec<Action> {
        let mut others = Vec::new();
        for action in actions {
            let command = match action {
                Action::Do(command) => command,
                Action::Open { model, path } => {
                    self.files.choose(model);
                    Command::OpenModel { path, line: None }
                }
                other => {
                    others.push(other);
                    continue;
                }
            };
            match session.execute(command) {
                // F5 during a run does nothing, as the button.
                Ok(()) | Err(Refusal::Busy) => {}
                Err(Refusal::NoPlace(file)) => others.push(Action::SaveAs(file)),
                Err(refusal) => self.question = Some(Question::about(refusal, session)),
            }
        }
        others
    }

    /// Do what needs a dialog. The session is free in the meantime, so others can go on.
    fn ask(&mut self, action: Action, context: &egui::Context) {
        match action {
            Action::Do(_) | Action::Open { .. } => {
                let session = self.session.clone();
                self.do_actions(&mut session.lock(), vec![action]);
            }
            Action::ChooseFolder => {
                if let Some(folder) = self.dialog().pick_folder() {
                    self.show_folder(folder);
                }
            }
            Action::ChooseFile => {
                if let Some(path) =
                    self.dialog().add_filter("Model", &["py", "yml"]).pick_file()
                {
                    self.send(Command::OpenModel { path, line: None });
                }
            }
            Action::SaveAs(file) => {
                let name = {
                    let session = self.session.lock();
                    let all = &session.documents().all;
                    all.iter().find(|one| one.id == file).map(|one| one.name())
                };
                let Some(name) = name else {
                    return;
                };
                let name = name.replace("new model", "model.py");
                let dialog = if name == project::FILE {
                    self.dialog().add_filter("YAML", &["yml"])
                } else {
                    self.dialog().add_filter("Python", &["py"])
                };
                if let Some(path) = dialog.set_file_name(name).save_file() {
                    // The dialog has asked already whether another file may go.
                    let path = Some(path);
                    self.send(Command::SaveModel { file, path, overwrite: true });
                }
            }
            Action::Quit => {
                self.may_quit = true;
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn dialog(&self) -> rfd::FileDialog {
        let dialog = rfd::FileDialog::new();
        match self.session.lock().folders().first() {
            Some(folder) => dialog.set_directory(folder),
            None => dialog,
        }
    }

    /// Look at the files again when the user comes back from another program.
    fn refresh(&mut self, session: &mut Session, context: &egui::Context) {
        let has_focus = context.input(|input| input.focused);
        if has_focus && !self.had_focus {
            session.refresh();
        }
        self.had_focus = has_focus;
    }

    fn keys(&self, session: &Session, context: &egui::Context) -> Vec<Action> {
        if self.question.is_some() {
            return Vec::new();
        }
        let mut keys =
            vec![(NEW, Action::Do(Command::NewModel {})), (OPEN, Action::ChooseFile)];
        if let Some(document) = session.documents().active() {
            keys.push((SAVE, save(document.id)));
            if !document.is_project() {
                keys.push((RUN, Action::Do(Command::RunModel { file: document.id })));
            }
        }
        let pressed =
            |key: &KeyboardShortcut| context.input_mut(|input| input.consume_shortcut(key));
        let asked = keys.into_iter().filter(|(key, _)| pressed(key));
        asked.map(|(_, action)| action).collect()
    }

    fn ask_before_quit(&mut self, session: &Session, context: &egui::Context) {
        let wants_to = context.input(|input| input.viewport().close_requested());
        if wants_to && !self.may_quit && session.documents().is_changed() {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.question = Some(Question::quit());
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, session: &Session) -> Vec<Action> {
        // Without a file these buttons are off, so the number does not matter then.
        let document = session.documents().active();
        let is_model = document.is_some_and(|document| !document.is_project());
        let file = document.map(|document| document.id);
        let (has_file, file) = (file.is_some(), file.unwrap_or_default());
        let mut program = session.program();
        let mut actions = Vec::new();
        let mut others = Vec::new();
        let mut button = |ui: &mut egui::Ui, (icon, color, text), key, enabled, action| {
            let text = colors::icon_text(ui, icon, color, text);
            let mut button = ui.add_enabled(enabled, egui::Button::new(text));
            if let Some(key) = key {
                button = button.on_hover_text(ui.ctx().format_shortcut(key));
            }
            if button.clicked() {
                actions.push(action);
            }
        };
        let Colors { blue, green, red, amber, .. } = *colors::of(ui);
        let panel = egui::Panel::top("toolbar").frame(colors::of(ui).toolbar());
        panel.show(ui, |ui| {
            ui.horizontal(|ui| {
                button(
                    ui,
                    (icons::FOLDER_PLUS, amber, "Add folder…"),
                    None,
                    session.folders().len() < MOST_FOLDERS,
                    Action::ChooseFolder,
                );
                ui.separator();
                button(ui, (icons::FILE_PLUS, green, "New"), Some(&NEW), true, new());
                button(
                    ui,
                    (icons::FILE, blue, "Open…"),
                    Some(&OPEN),
                    true,
                    Action::ChooseFile,
                );
                button(
                    ui,
                    (icons::FLOPPY_DISK, blue, "Save"),
                    Some(&SAVE),
                    has_file,
                    save(file),
                );
                button(
                    ui,
                    (icons::FLOPPY_DISK_BACK, blue, "Save as…"),
                    None,
                    has_file,
                    Action::SaveAs(file),
                );
                let project = egui::Button::new(project::FILE);
                let project = ui.add_enabled(is_model, project).on_hover_text(
                    "Where this model finds the models that it imports. Opens the file, or \
                     makes a new one.",
                );
                if project.clicked() {
                    others.push(Action::Do(Command::OpenProject { file }));
                }
                ui.separator();
                let is_busy = session.busy().is_some();
                ui.label("Build in");
                ui.add_enabled_ui(!is_busy, |ui| {
                    for one in Program::ALL {
                        ui.selectable_value(&mut program, one, one.name());
                    }
                });
                button(
                    ui,
                    (icons::PLAY, green, "Run"),
                    Some(&RUN),
                    is_model && !is_busy,
                    Action::Do(Command::RunModel { file }),
                );
                let stop = Action::Do(Command::StopRun {});
                button(ui, (icons::STOP, red, "Stop"), None, is_busy, stop);
                let right = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(right, |ui| {
                    theme_button(ui);
                    ui.toggle_value(&mut self.line_numbers, icons::LIST_NUMBERS)
                        .on_hover_text("Line numbers");
                    if ui.button(icons::GEAR).on_hover_text("Settings").clicked() {
                        self.settings.toggle();
                    }
                    if self.settings.is_listening() {
                        let text = "AI assistants can use this window";
                        ui.colored_label(green, icons::ROBOT).on_hover_text(text);
                    }
                });
            });
        });
        actions.append(&mut others);
        if program != session.program() {
            actions.push(Action::Do(Command::ChooseProgram { program }));
        }
        actions
    }
}

fn new() -> Action {
    Action::Do(Command::NewModel {})
}

fn save(file: u64) -> Action {
    Action::Do(Command::SaveModel { file, path: None, overwrite: false })
}

/// A button that goes to the other theme.
fn theme_button(ui: &mut egui::Ui) {
    let (icon, name, other) = match ui.ctx().theme() {
        egui::Theme::Dark => (icons::SUN, "Light colors", egui::Theme::Light),
        egui::Theme::Light => (icons::MOON, "Dark colors", egui::Theme::Dark),
    };
    if ui.button(icon).on_hover_text(name).clicked() {
        ui.ctx().set_theme(other);
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        let shared = self.session.clone();
        // Nobody else can change something between drawing and what the user does with it.
        let mut session = shared.lock();
        session.collect();
        self.files.follow(&mut session);
        self.refresh(&mut session, &context);
        self.ask_before_quit(&session, &context);
        let line = session.take_line();
        let mut actions = self.keys(&session, &context);
        actions.extend(self.toolbar(ui, &session));
        let documents = session.documents();
        let explorer = explorer::Explorer {
            folders: session.folders(),
            models: session.models(),
            is_scanning: session.is_scanning(),
            active: documents.active().and_then(|document| document.path.clone()),
        };
        let files = |ui: &mut egui::Ui| self.files.show(ui, &session);
        actions.extend(explorer.show(ui, &mut self.filter, files));
        if let Some(document) = documents.active() {
            let busy = session.busy().filter(|(file, _)| *file == document.id);
            let program = busy.map(|(_, program)| program);
            actions.extend(result::show(ui, document, program, &mut self.result_view));
        }
        let view = editor::View { line_numbers: self.line_numbers, go_to: line };
        actions.extend(editor::show(ui, documents, &view));
        self.settings.show(&context, &shared);
        if let Some(question) = &self.question
            && let Some(answer) = question.show(&context)
        {
            self.question = None;
            actions.extend(answer);
        }
        let others = self.do_actions(&mut session, actions);
        drop(session);
        for action in others {
            self.ask(action, &context);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(LINE_NUMBERS, self.line_numbers.to_string());
        storage.set_string(ASSISTANTS, self.settings.allowed.to_string());
        storage.set_string(PORT, self.settings.number.to_string());
        let session = self.session.lock();
        storage.set_string(PROGRAM, session.program().backend().into());
        let folders = session.folders().iter().map(|folder| folder.to_string_lossy());
        let folders = serde_json::json!(folders.collect::<Vec<_>>());
        storage.set_string(FOLDERS, folders.to_string());
    }
}
