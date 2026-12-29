//! The window: the explorer on the left, the editor, and the result below it.
//!
//! This file holds the state and does what a button asks. The other files here only draw a
//! part of the window, and return an [`Action`] when the user wants something.
//!
//! ---
//! architecture: [ARCH-WINDOW-01]

mod editor;
mod explorer;
mod question;
mod result;

use crate::cad::Program;
use crate::document::{Documents, Result};
use crate::explorer::Folder;
use crate::model::{Job, Run};
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};
use question::Question;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

/// The names of what we remember for the next time.
const FOLDER: &str = "folder";
const PROGRAM: &str = "program";

const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const RUN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F5);

/// What the user asks for with a button, a key or a click.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    ChooseFolder,
    ScanFolder,
    New,
    ChooseFile,
    Open(PathBuf),
    Save,
    SaveAs,
    /// Save, also when another program changed the file.
    Overwrite,
    /// Close the file with this id, after a question when it is not saved.
    Close(u64),
    /// Close it and throw away the changes.
    Discard(u64),
    Run,
    Stop,
    GoToLine(usize),
    /// Close the window and throw away all changes.
    Quit,
}

/// Starts a run and calls the function when it has ended. The tests give another one.
pub type Start = Box<dyn Fn(Job, Box<dyn FnOnce() + Send>) -> Run>;

/// A run that is busy, and the file that it belongs to.
struct Busy {
    run: Run,
    id: u64,
    /// The text that runs. The user can type on in the meantime.
    text: String,
    program: Program,
}

/// The whole window.
pub struct Window {
    documents: Documents,
    folder: Option<PathBuf>,
    models: Folder,
    /// The models that another thread is looking for. A folder can be large or far away.
    scan: Option<Receiver<Folder>>,
    filter: String,
    start: Start,
    /// The CAD program for the next run.
    program: Program,
    /// The run that is busy.
    run: Option<Busy>,
    question: Option<Question>,
    /// The line that the editor must show next.
    go_to: Option<usize>,
    had_focus: bool,
    may_quit: bool,
}

impl Window {
    /// Make the window, with the folder of the last time.
    pub fn new(context: &eframe::CreationContext<'_>, start: Start) -> Self {
        let stored = context.storage.and_then(|storage| storage.get_string(FOLDER));
        let folder = stored.map(PathBuf::from).filter(|folder| folder.is_dir());
        let program = context.storage.and_then(|storage| storage.get_string(PROGRAM));
        let program = program.and_then(|name| Program::from_backend(&name));
        let mut window = Self {
            documents: Documents::default(),
            folder,
            models: Folder::default(),
            scan: None,
            filter: String::new(),
            start,
            program: program.unwrap_or_default(),
            run: None,
            question: None,
            go_to: None,
            had_focus: true,
            may_quit: false,
        };
        window.do_action(Action::ScanFolder, &context.egui_ctx);
        window
    }

    /// Show the models of this folder.
    pub fn show_folder(&mut self, folder: PathBuf, context: &egui::Context) {
        self.folder = Some(folder);
        self.models = Folder::default();
        self.do_action(Action::ScanFolder, context);
    }

    fn do_action(&mut self, action: Action, context: &egui::Context) {
        match action {
            Action::ChooseFolder => {
                if let Some(folder) = self.dialog().pick_folder() {
                    self.show_folder(folder, context);
                }
            }
            Action::ScanFolder => self.scan(context),
            Action::New => self.documents.add_new(),
            Action::ChooseFile => {
                if let Some(path) = self.dialog().add_filter("Python", &["py"]).pick_file()
                {
                    self.open(path);
                }
            }
            Action::Open(path) => self.open(path),
            Action::Save => self.save(context),
            Action::SaveAs => {
                self.save_as(context);
            }
            Action::Overwrite => {
                let document = self.documents.active();
                if let Some(path) = document.and_then(|document| document.path.clone()) {
                    self.write(path, context);
                }
            }
            Action::Close(id) => match self.documents.find(id) {
                Some(document) if document.is_changed() => {
                    self.question = Some(Question::close(document));
                }
                _ => self.close(id),
            },
            Action::Discard(id) => self.close(id),
            Action::Run => self.run(context),
            Action::Stop => {
                if let Some(busy) = &self.run {
                    busy.run.stop();
                }
            }
            Action::GoToLine(line) => self.go_to = Some(line),
            Action::Quit => {
                self.may_quit = true;
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn dialog(&self) -> rfd::FileDialog {
        let dialog = rfd::FileDialog::new();
        match &self.folder {
            Some(folder) => dialog.set_directory(folder),
            None => dialog,
        }
    }

    fn scan(&mut self, context: &egui::Context) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let (sender, receiver) = channel();
        let context = context.clone();
        thread::spawn(move || {
            // Nobody listens any more when the user chose another folder.
            let _ = sender.send(Folder::scan(&folder));
            context.request_repaint();
        });
        self.scan = Some(receiver);
    }

    fn open(&mut self, path: PathBuf) {
        let name = path.display().to_string();
        if let Err(error) = self.documents.open(path) {
            self.question =
                Some(Question::message(format!("Cannot open {name}: {error}.")));
        }
    }

    fn close(&mut self, id: u64) {
        // The result would have no place to go to, so stop the run as well.
        self.run.take_if(|busy| busy.id == id);
        self.documents.close(id);
    }

    fn save(&mut self, context: &egui::Context) {
        let Some(document) = self.documents.active() else {
            return;
        };
        match document.path.clone() {
            None => self.save_as(context),
            Some(_) if document.changed_elsewhere() => {
                self.question = Some(Question::overwrite(document));
            }
            Some(path) => self.write(path, context),
        }
    }

    fn save_as(&mut self, context: &egui::Context) {
        let Some(name) = self.documents.active().map(|document| document.name()) else {
            return;
        };
        let name = name.replace("new model", "model.py");
        let dialog = self.dialog().add_filter("Python", &["py"]);
        if let Some(path) = dialog.set_file_name(name).save_file() {
            self.write(path, context);
        }
    }

    fn write(&mut self, path: PathBuf, context: &egui::Context) {
        let Some(document) = self.documents.active() else {
            return;
        };
        let name = path.display().to_string();
        match document.save(path) {
            // The title of the model can be new, or the whole file.
            Ok(()) => self.scan(context),
            Err(error) => {
                self.question =
                    Some(Question::message(format!("Cannot save {name}: {error}.")));
            }
        }
    }

    fn run(&mut self, context: &egui::Context) {
        if self.run.is_some() {
            return;
        }
        let Some(document) = self.documents.active() else {
            return;
        };
        document.refresh();
        let text = document.text.clone();
        let job = Job {
            program: self.program,
            path: document.path.clone().unwrap_or_else(|| document.name().into()),
            text: text.clone(),
            previous: document.built.clone(),
        };
        document.result = None;
        let id = document.id;
        let context = context.clone();
        let run = (self.start)(job, Box::new(move || context.request_repaint()));
        let program = self.program;
        self.run = Some(Busy { run, id, text, program });
    }

    /// Take over what the other threads have ready.
    fn collect(&mut self) {
        if let Some(models) = self.scan.as_ref().and_then(|scan| scan.try_recv().ok()) {
            self.models = models;
            self.scan = None;
        }
        let report = self.run.as_ref().and_then(|busy| busy.run.report());
        if let Some(report) = report
            && let Some(busy) = self.run.take()
            && let Some(document) = self.documents.find(busy.id)
        {
            document.built.clone_from(&report.built);
            document.result =
                Some(Result { report, text: busy.text, program: busy.program });
        }
    }

    /// Look at the files again when the user comes back from another program.
    fn refresh(&mut self, context: &egui::Context) {
        let has_focus = context.input(|input| input.focused);
        if has_focus && !self.had_focus {
            self.documents.all.iter_mut().for_each(|document| document.refresh());
            self.scan(context);
        }
        self.had_focus = has_focus;
    }

    fn keys(&self, context: &egui::Context) -> Vec<Action> {
        if self.question.is_some() {
            return Vec::new();
        }
        let keys = [
            (NEW, Action::New),
            (OPEN, Action::ChooseFile),
            (SAVE, Action::Save),
            (RUN, Action::Run),
        ];
        let pressed =
            |key: &KeyboardShortcut| context.input_mut(|input| input.consume_shortcut(key));
        let asked = keys.into_iter().filter(|(key, _)| pressed(key));
        asked.map(|(_, action)| action).collect()
    }

    fn ask_before_quit(&mut self, context: &egui::Context) {
        let wants_to = context.input(|input| input.viewport().close_requested());
        if wants_to && !self.may_quit && self.documents.is_changed() {
            context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.question = Some(Question::quit());
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let has_file = self.documents.active().is_some();
        let mut actions = Vec::new();
        let mut button = |ui: &mut egui::Ui, text: &str, key, enabled, action| {
            let mut button = egui::Button::new(text);
            if let Some(key) = key {
                button = button.shortcut_text(ui.ctx().format_shortcut(key));
            }
            if ui.add_enabled(enabled, button).clicked() {
                actions.push(action);
            }
        };
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                button(ui, "Open folder…", None, true, Action::ChooseFolder);
                ui.separator();
                button(ui, "New", Some(&NEW), true, Action::New);
                button(ui, "Open…", Some(&OPEN), true, Action::ChooseFile);
                button(ui, "Save", Some(&SAVE), has_file, Action::Save);
                button(ui, "Save as…", None, has_file, Action::SaveAs);
                ui.separator();
                let is_busy = self.run.is_some();
                ui.label("Build in");
                ui.add_enabled_ui(!is_busy, |ui| {
                    for program in Program::ALL {
                        ui.selectable_value(&mut self.program, program, program.name());
                    }
                });
                button(ui, "Run", Some(&RUN), has_file && !is_busy, Action::Run);
                button(ui, "Stop", None, is_busy, Action::Stop);
                let right = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(right, theme_button);
            });
        });
        actions
    }
}

/// A button with the name of the other theme.
fn theme_button(ui: &mut egui::Ui) {
    let (name, other) = match ui.ctx().theme() {
        egui::Theme::Dark => ("Light", egui::Theme::Light),
        egui::Theme::Light => ("Dark", egui::Theme::Dark),
    };
    if ui.button(name).clicked() {
        ui.ctx().set_theme(other);
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        self.collect();
        self.refresh(&context);
        self.ask_before_quit(&context);
        let mut actions = self.keys(&context);
        actions.extend(self.toolbar(ui));
        let is_scanning = self.scan.is_some();
        let folder = self.folder.as_deref();
        let active = self.documents.active().and_then(|document| document.path.clone());
        let models = &self.models;
        let explorer = explorer::Explorer { folder, models, is_scanning, active };
        actions.extend(explorer.show(ui, &mut self.filter));
        let busy = self.run.as_ref().map(|busy| (busy.id, busy.program));
        if let Some(document) = self.documents.active() {
            let busy = busy.filter(|(id, _)| *id == document.id);
            let program = busy.map(|(_, program)| program);
            actions.extend(result::show(ui, document, program));
        }
        let go_to = self.go_to.take();
        actions.extend(editor::show(ui, &mut self.documents, go_to));
        if let Some(question) = &self.question
            && let Some(answer) = question.show(&context)
        {
            self.question = None;
            actions.extend(answer);
        }
        for action in actions {
            self.do_action(action, &context);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(PROGRAM, self.program.backend().into());
        if let Some(folder) = &self.folder {
            storage.set_string(FOLDER, folder.to_string_lossy().into_owned());
        }
    }
}
