//! Draw the project: the folders with models, and the folders to import from.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-PROJECT-01]

use super::Action;
use crate::api::Command;
use crate::project::{FILE, MOST_FOLDERS};
use crate::session::Session;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icons;

/// One of the two lists in the project.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum List {
    Models,
    ImportPaths,
}

impl List {
    /// Return the folders that are in this list now.
    pub fn of(self, session: &Session) -> &[String] {
        match self {
            Self::Models => &session.project().model_folders,
            Self::ImportPaths => &session.project().import_paths,
        }
    }

    /// Make the command that gives this list other folders, and keeps the other list.
    pub fn set(self, folders: Vec<String>) -> Command {
        let (model_folders, import_paths) = match self {
            Self::Models => (Some(folders), None),
            Self::ImportPaths => (None, Some(folders)),
        };
        Command::SetProject { model_folders, import_paths }
    }
}

pub fn show(
    context: &egui::Context,
    session: &Session,
    is_open: &mut bool,
) -> Option<Action> {
    let folder = session.folder()?;
    let mut action = None;
    egui::Window::new("Project")
        .open(is_open)
        .collapsible(false)
        .resizable(false)
        // With more folders than usual, the list scrolls.
        .default_size([460.0, 380.0])
        .vscroll(true)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(context.content_rect().center())
        .show(context, |ui| {
            if let Some(problem) = session.project_problem() {
                ui.label(RichText::new(problem).color(ui.visuals().error_fg_color));
                ui.weak("Correct the file in another editor, and come back to this window.");
                return;
            }
            ui.strong("Your models");
            ui.weak("You see these in the explorer, to open and change them.");
            action = list(ui, session, List::Models);
            ui.add_space(8.0);
            ui.separator();
            ui.strong("Only to import");
            ui.weak("You do not see these in the explorer, but your models can use them. For example, with the catalog here, a model can say: import star_knob");
            action = action.take().or(list(ui, session, List::ImportPaths));
            ui.add_space(8.0);
            ui.separator();
            let file = folder.join(FILE);
            ui.weak(format!("When a name is in more folders, the first one wins. These lists are in {}. A change makes that file when it is not there.", file.display()));
        });
    action
}

/// Draw one list. Every change sends the whole new list.
fn list(ui: &mut egui::Ui, session: &Session, which: List) -> Option<Action> {
    let entries = which.of(session);
    let mut changed = None;
    let mut change = |edit: &dyn Fn(&mut Vec<String>)| {
        let mut folders = entries.to_vec();
        edit(&mut folders);
        changed = Some(Action::Do(which.set(folders)));
    };
    for (index, entry) in entries.iter().enumerate() {
        let right = egui::Layout::right_to_left(egui::Align::Center);
        let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(size, right, |ui| {
            if ui.button(icons::TRASH).on_hover_text("Remove from this list").clicked() {
                change(&|folders| drop(folders.remove(index)));
            }
            let up = ui.add_enabled(index > 0, egui::Button::new(icons::ARROW_UP));
            if up.on_hover_text("Look here earlier").clicked() {
                change(&|folders| folders.swap(index, index - 1));
            }
            if session.missing().contains(entry) {
                ui.colored_label(ui.visuals().error_fg_color, "Not found");
            }
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.with_layout(left, |ui| {
                let text = if entry == "." { "This folder" } else { entry };
                ui.add(egui::Label::new(text).truncate());
            });
        });
    }
    let has_room = entries.len() < MOST_FOLDERS;
    ui.push_id(which as u8, |ui| {
        let add = ui.add_enabled(has_room, egui::Button::new("Add folder…"));
        let add = add.on_disabled_hover_text(format!("At most {MOST_FOLDERS} folders"));
        if add.clicked() {
            changed = Some(Action::AddFolder(which));
        }
    });
    changed
}
