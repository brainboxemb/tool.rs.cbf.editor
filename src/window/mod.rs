//! The window: the explorer on the left, the editor, and the result below it.
//!
//! The files here draw what the [`Session`] holds. When the user wants something, they return an
//! [`Action`]. Almost always that is a [`Command`], the same one that an AI assistant can send.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-COMMAND-01]

mod commands;
mod editor;
mod explorer;
mod question;
mod result;

use crate::api::{Command, claude_desktop, port::Port};
use crate::cad::Program;
use crate::session::{Refusal, Session, Shared, Start};
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};
use egui_phosphor::regular as icons;
use question::Question;
use std::path::PathBuf;
use std::sync::Arc;

/// The names of what we remember for the next time.
const FOLDER: &str = "folder";
const PROGRAM: &str = "program";
const LINE_NUMBERS: &str = "line_numbers";
const ASSISTANTS: &str = "assistants";

const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const RUN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F5);

/// What the user asks for with a button, a key or a click.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Do(Command),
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
    /// Where we write how AI assistants can reach this window. The tests have no such folder.
    control: Option<PathBuf>,
    /// Whether the user lets AI assistants use this window.
    assistants: bool,
    port: Option<Port>,
    /// The folders with settings of Claude Desktop, if it is on this computer.
    claude: Vec<PathBuf>,
    had_focus: bool,
    may_quit: bool,
}

impl Window {
    /// Make the window, with the folder of the last time.
    pub fn new(context: &eframe::CreationContext<'_>, start: Start) -> Self {
        let stored = |name| context.storage.and_then(|storage| storage.get_string(name));
        let mut fonts = egui::FontDefinitions::default();
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
        context.egui_ctx.set_fonts(fonts);
        let screen = context.egui_ctx.clone();
        let session = Session::new(start, Arc::new(move || screen.request_repaint()));
        let mut window = Self {
            session: Shared::new(session),
            filter: String::new(),
            question: None,
            line_numbers: stored(LINE_NUMBERS).as_deref() != Some("false"),
            result_view: result::View::default(),
            control: None,
            assistants: stored(ASSISTANTS).as_deref() == Some("true"),
            port: None,
            claude: Vec::new(),
            had_focus: true,
            may_quit: false,
        };
        if let Some(program) = stored(PROGRAM).and_then(|name| Program::from_backend(&name))
        {
            window.send(Command::ChooseProgram { program });
        }
        if let Some(folder) = stored(FOLDER).map(PathBuf::from).filter(|path| path.is_dir())
        {
            window.show_folder(folder);
        }
        window
    }

    /// Show the models of this folder.
    pub fn show_folder(&mut self, folder: PathBuf) {
        self.send(Command::OpenFolder { folder });
    }

    /// The state behind this window.
    pub fn session(&self) -> Shared {
        self.session.clone()
    }

    /// Offer the user to let AI assistants in, and do it when that was on the last time. They find
    /// the window with a file in `control`. `claude` has the settings of Claude Desktop.
    pub fn listen(&mut self, control: PathBuf, claude: Vec<PathBuf>) {
        self.claude = claude;
        self.control = Some(control);
        self.open_port();
    }

    /// Open or close the port, as the user wants it.
    fn open_port(&mut self) {
        self.port = None;
        let Some(folder) = self.control.as_ref().filter(|_| self.assistants) else {
            return;
        };
        match Port::open(folder, self.session.clone()) {
            Ok(port) => self.port = Some(port),
            Err(error) => {
                self.assistants = false;
                let text = format!("AI assistants cannot use this window: {error}.");
                self.question = Some(Question::message(text));
            }
        }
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
            let Action::Do(command) = action else {
                others.push(action);
                continue;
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
            Action::Do(command) => self.send(command),
            Action::ChooseFolder => {
                if let Some(folder) = self.dialog().pick_folder() {
                    self.show_folder(folder);
                }
            }
            Action::ChooseFile => {
                if let Some(path) = self.dialog().add_filter("Python", &["py"]).pick_file()
                {
                    self.send(Command::OpenModel { path });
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
                let dialog = self.dialog().add_filter("Python", &["py"]);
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
        match self.session.lock().folder() {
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
            keys.push((RUN, Action::Do(Command::RunModel { file: document.id })));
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
        let file = session.documents().active().map(|document| document.id);
        let (has_file, file) = (file.is_some(), file.unwrap_or_default());
        let mut program = session.program();
        let mut actions = Vec::new();
        let mut button = |ui: &mut egui::Ui, (icon, text), key, enabled, action| {
            let mut button =
                ui.add_enabled(enabled, egui::Button::new(icon_text(icon, text)));
            if let Some(key) = key {
                button = button.on_hover_text(ui.ctx().format_shortcut(key));
            }
            if button.clicked() {
                actions.push(action);
            }
        };
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                button(
                    ui,
                    (icons::FOLDER_OPEN, "Open folder…"),
                    None,
                    true,
                    Action::ChooseFolder,
                );
                ui.separator();
                button(ui, (icons::FILE_PLUS, "New"), Some(&NEW), true, new());
                button(ui, (icons::FILE, "Open…"), Some(&OPEN), true, Action::ChooseFile);
                button(ui, (icons::FLOPPY_DISK, "Save"), Some(&SAVE), has_file, save(file));
                button(
                    ui,
                    (icons::FLOPPY_DISK_BACK, "Save as…"),
                    None,
                    has_file,
                    Action::SaveAs(file),
                );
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
                    (icons::PLAY, "Run"),
                    Some(&RUN),
                    has_file && !is_busy,
                    Action::Do(Command::RunModel { file }),
                );
                let stop = Action::Do(Command::StopRun {});
                button(ui, (icons::STOP, "Stop"), None, is_busy, stop);
                let right = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(right, |ui| {
                    theme_button(ui);
                    ui.toggle_value(&mut self.line_numbers, icons::LIST_NUMBERS)
                        .on_hover_text("Line numbers");
                    if self.control.is_some() {
                        self.assistants_menu(ui);
                    }
                });
            });
        });
        if program != session.program() {
            actions.push(Action::Do(Command::ChooseProgram { program }));
        }
        actions
    }
}

impl Window {
    /// What AI assistants may do. All of it is off until the user turns it on.
    fn assistants_menu(&mut self, ui: &mut egui::Ui) {
        let button = egui::Button::new(icons::ROBOT).selected(self.assistants);
        let keep_open = egui::PopupCloseBehavior::CloseOnClickOutside;
        let menu = egui::containers::menu::MenuButton::from_button(button)
            .config(egui::containers::menu::MenuConfig::new().close_behavior(keep_open));
        let (button, _) = menu.ui(ui, |ui| {
            let text = "Assistants may use this window";
            let allowed = ui.checkbox(&mut self.assistants, text);
            if allowed
                .on_hover_text("They can also run a model, which is a program")
                .changed()
            {
                self.open_port();
            }
            if self.claude.is_empty() {
                ui.weak("Claude Desktop was not found on this computer.");
                return;
            }
            let Ok(program) = std::env::current_exe() else {
                return;
            };
            let mut added = claude_desktop::has(&self.claude, &program);
            let text = "Add to Claude Desktop";
            let hint =
                "Adds CBF Remote to the MCP servers in the settings of Claude Desktop";
            if ui.checkbox(&mut added, text).on_hover_text(hint).changed() {
                match claude_desktop::set(&self.claude, &program, added) {
                    // Without access, Claude would find a closed door.
                    Ok(()) if added && !self.assistants => {
                        self.assistants = true;
                        self.open_port();
                    }
                    Ok(()) => {}
                    Err(error) => self.question = Some(Question::message(error)),
                }
            }
            ui.weak("Restart Claude Desktop after a change.");
        });
        button.on_hover_text("AI assistants");
    }
}

fn new() -> Action {
    Action::Do(Command::NewModel {})
}

fn save(file: u64) -> Action {
    Action::Do(Command::SaveModel { file, path: None, overwrite: false })
}

/// Put an icon in front of a text.
fn icon_text(icon: &str, text: &str) -> String {
    format!("{icon} {text}")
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
        self.refresh(&mut session, &context);
        self.ask_before_quit(&session, &context);
        let line = session.take_line();
        let mut actions = self.keys(&session, &context);
        actions.extend(self.toolbar(ui, &session));
        let documents = session.documents();
        let explorer = explorer::Explorer {
            folder: session.folder(),
            models: session.models(),
            is_scanning: session.is_scanning(),
            active: documents.active().and_then(|document| document.path.clone()),
        };
        actions.extend(explorer.show(ui, &mut self.filter));
        if let Some(document) = documents.active() {
            let busy = session.busy().filter(|(file, _)| *file == document.id);
            let program = busy.map(|(_, program)| program);
            actions.extend(result::show(ui, document, program, &mut self.result_view));
        }
        let view = editor::View { line_numbers: self.line_numbers, go_to: line };
        actions.extend(editor::show(ui, documents, &view));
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
        storage.set_string(ASSISTANTS, self.assistants.to_string());
        let session = self.session.lock();
        storage.set_string(PROGRAM, session.program().backend().into());
        if let Some(folder) = session.folder() {
            storage.set_string(FOLDER, folder.to_string_lossy().into_owned());
        }
    }
}
