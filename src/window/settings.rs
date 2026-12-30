//! Draw the settings: whether AI assistants may use this window, and which ones know it.
//!
//! These are no commands, because an assistant must not be able to let itself in.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-MCP-01]

use super::colors;
use crate::api::assistants::{self, Assistant, State};
use crate::api::port::Port;
use crate::session::Shared;
use eframe::egui::{self, RichText};
use std::path::PathBuf;

/// Finds the assistants on this computer. The tests give another one.
pub type Find = Box<dyn Fn() -> Vec<Assistant>>;

/// Who may use this window from outside.
pub struct Settings {
    /// Whether the user lets assistants use this window.
    pub allowed: bool,
    /// The port that the user wants.
    pub number: u16,
    is_open: bool,
    /// Where we write how to reach this window, and how to find assistants. The tests of the
    /// window have no such folder, and then nobody gets in.
    outside: Option<(PathBuf, Find)>,
    port: Option<Port>,
    /// The number as the user types it.
    typed: String,
    found: Vec<(Assistant, State)>,
    problem: Option<String>,
}

impl Settings {
    pub fn new(allowed: bool, number: u16) -> Self {
        Self {
            allowed,
            number,
            is_open: false,
            outside: None,
            port: None,
            typed: number.to_string(),
            found: Vec::new(),
            problem: None,
        }
    }

    /// Say where to write how others reach this window, and let them in when the user wants that.
    pub fn listen(&mut self, control: PathBuf, find: Find, session: &Shared) {
        self.outside = Some((control, find));
        self.open_port(session);
    }

    pub fn is_listening(&self) -> bool {
        self.port.is_some()
    }

    /// Show the settings, or hide them.
    pub fn toggle(&mut self) {
        self.is_open = !self.is_open;
        self.look();
    }

    /// Open or close the port, as the user wants it.
    fn open_port(&mut self, session: &Shared) {
        self.port = None;
        self.problem = None;
        let Some((folder, _)) = self.outside.as_ref().filter(|_| self.allowed) else {
            return;
        };
        match Port::open(folder, session.clone(), self.number) {
            Ok(port) => self.port = Some(port),
            Err(error) => self.problem = Some(format!("Cannot open a port: {error}.")),
        }
    }

    fn look(&mut self) {
        let program = std::env::current_exe().unwrap_or_default();
        let found = self.outside.as_ref().map(|(_, find)| find()).unwrap_or_default();
        let state = |one: Assistant| {
            let state = one.state(&program);
            (one, state)
        };
        self.found = found.into_iter().map(state).collect();
    }

    pub fn show(&mut self, context: &egui::Context, session: &Shared) {
        let mut is_open = self.is_open;
        egui::Window::new("Settings")
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .default_size([460.0, 710.0])
            // The window of the program can be too low for all of it.
            .vscroll(true)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(context.content_rect().center())
            .show(context, |ui| {
                self.access(ui, session);
                ui.add_space(8.0);
                ui.separator();
                self.assistants(ui, session);
                ui.add_space(8.0);
                ui.separator();
                others(ui);
                ui.add_space(8.0);
                ui.separator();
                about(ui);
            });
        self.is_open = is_open;
    }

    fn access(&mut self, ui: &mut egui::Ui, session: &Shared) {
        ui.strong("AI assistants");
        let text = "Make CBF Editor available to AI assistants on this computer";
        if ui.checkbox(&mut self.allowed, text).changed() {
            self.open_port(session);
        }
        ui.weak("They can do what you can do here. That includes running a model, which is a program.");
        ui.horizontal(|ui| {
            let label = ui.label("Port");
            let field = egui::TextEdit::singleline(&mut self.typed).desired_width(60.0);
            if ui.add(field).labelled_by(label.id).lost_focus() {
                match self.typed.trim().parse() {
                    Ok(number @ 1024..) if number != self.number => {
                        self.number = number;
                        self.open_port(session);
                    }
                    _ => {}
                }
                // This also takes back what is no port.
                self.typed = self.number.to_string();
            }
            match &self.port {
                None => ui.weak("Not listening"),
                Some(port) if port.number() == self.number => {
                    ui.label(format!("Listening on 127.0.0.1:{}", port.number()))
                }
                Some(port) => ui.label(format!(
                    "Port {} is in use, so listening on 127.0.0.1:{}",
                    self.number,
                    port.number()
                )),
            };
        });
        if let Some(problem) = &self.problem {
            ui.label(RichText::new(problem).color(ui.visuals().error_fg_color));
        }
    }

    fn assistants(&mut self, ui: &mut egui::Ui, session: &Shared) {
        ui.strong("Connect an assistant");
        ui.weak("This adds CBF Editor to the settings of the assistant, and keeps the old file as .bak. Restart the assistant after a change.");
        if self.found.is_empty() {
            ui.label("No assistants found on this computer.");
            return;
        }
        let mut chosen = None;
        egui::Grid::new("assistants").num_columns(3).spacing([24.0, 6.0]).show(ui, |ui| {
            for (one, state) in &self.found {
                ui.label(one.name).on_hover_text(one.file.display().to_string());
                let (text, action) = match state {
                    State::Connected => ("Connected", "Disconnect"),
                    State::NotConnected => ("Not connected", "Connect"),
                    State::OtherPlace => {
                        ("Starts CBF Editor from another place", "Connect")
                    }
                };
                if *state == State::Connected {
                    ui.colored_label(colors::of(ui).green, text);
                } else {
                    ui.label(text);
                }
                if ui.button(action).clicked() {
                    chosen = Some((one.clone(), *state));
                }
                ui.end_row();
            }
        });
        let Some((one, state)) = chosen else {
            return;
        };
        let connects = state != State::Connected;
        let done = if connects {
            let program = std::env::current_exe().map_err(|error| error.to_string());
            program.and_then(|program| one.connect(&program))
        } else {
            one.disconnect()
        };
        // Without access, the assistant would find a closed door.
        if done.is_ok() && connects && !self.allowed {
            self.allowed = true;
            self.open_port(session);
        }
        if let Err(problem) = done {
            self.problem = Some(problem);
        }
        self.look();
    }
}

fn about(ui: &mut egui::Ui) {
    ui.strong("About");
    ui.label(concat!("CBF Editor ", env!("CARGO_PKG_VERSION")));
    ui.label(format!("CBF of {}", crate::CBF_VERSION));
}

fn others(ui: &mut egui::Ui) {
    ui.strong("Other assistants");
    ui.weak("Add this to the MCP settings of the assistant. Most of them read this form.");
    let example = assistants::example(&std::env::current_exe().unwrap_or_default());
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(&example).monospace()).wrap());
    });
    if ui.button("Copy").clicked() {
        ui.ctx().copy_text(example);
    }
}
