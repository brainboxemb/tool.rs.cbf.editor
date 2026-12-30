//! Draw where the model in front finds the models that it imports.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-PROJECT-01]

use super::Action;
use crate::api::Command;
use crate::document::Document;
use crate::project::{FILE, Project};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icons;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Another program can change the file. We look again after this time, and not in every frame.
const FRESH: Duration = Duration::from_secs(1);

/// What `proj.yml` said when we last looked.
struct Look {
    folder: PathBuf,
    at: Instant,
    project: Result<Project, String>,
    missing: Vec<String>,
}

#[derive(Default)]
pub struct View {
    is_open: bool,
    look: Option<Look>,
}

impl View {
    pub fn toggle(&mut self) {
        self.is_open = !self.is_open;
        self.look = None;
    }

    pub fn show(&mut self, context: &egui::Context, document: &Document) -> Option<Action> {
        if !self.is_open {
            return None;
        }
        let mut is_open = true;
        let mut action = None;
        egui::Window::new("Imports")
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            // With many folders, the list scrolls.
            .default_size([460.0, 260.0])
            .vscroll(true)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(context.content_rect().center())
            .show(context, |ui| action = self.contents(ui, document));
        self.is_open = is_open;
        if action.is_some() {
            self.look = None;
        }
        action
    }

    fn contents(&mut self, ui: &mut egui::Ui, document: &Document) -> Option<Action> {
        ui.strong(format!("Folders with models that {} uses", document.name()));
        let Some(folder) = document.path.as_deref().and_then(Path::parent) else {
            ui.weak("Save this model first. The list is in a file beside it.");
            return None;
        };
        ui.weak("With the catalog in this list, the model can say: import star_knob. Files beside the model need no folder here. When a name is in more folders, the first one wins.");
        ui.add_space(4.0);
        let look = self.look(folder);
        let red = ui.visuals().error_fg_color;
        let action = match &look.project {
            Ok(project) => list(ui, document.id, &project.import_paths, &look.missing),
            Err(problem) => {
                ui.label(RichText::new(problem).color(red));
                ui.weak("Correct the file in another editor.");
                None
            }
        };
        ui.add_space(8.0);
        ui.weak(format!("This list is in {}.", folder.join(FILE).display()));
        action
    }

    fn look(&mut self, folder: &Path) -> &Look {
        let is_fresh = |look: &Look| look.folder == folder && look.at.elapsed() < FRESH;
        let look = self.look.take().filter(is_fresh).unwrap_or_else(|| {
            let project = Project::read(folder);
            let missing = project.as_ref().map(|project| project.missing(folder));
            Look {
                folder: folder.into(),
                at: Instant::now(),
                missing: missing.unwrap_or_default(),
                project,
            }
        });
        self.look.insert(look)
    }
}

/// Draw the list. Every change sends the whole new list.
fn list(
    ui: &mut egui::Ui,
    file: u64,
    entries: &[String],
    missing: &[String],
) -> Option<Action> {
    let mut changed = None;
    let mut change = |edit: &dyn Fn(&mut Vec<String>)| {
        let mut folders = entries.to_vec();
        edit(&mut folders);
        changed = Some(Action::Do(Command::SetImportPaths { file, folders }));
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
            if missing.contains(entry) {
                ui.colored_label(ui.visuals().error_fg_color, "Not found");
            }
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.with_layout(left, |ui| ui.add(egui::Label::new(entry).truncate()));
        });
    }
    if ui.button("Import from folder…").clicked() {
        return Some(Action::AddImport(file));
    }
    changed
}
