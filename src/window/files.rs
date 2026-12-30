//! Draw the project files below the explorer: which files a model uses, and what those use.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-PROJECT-FILES-01]

use super::Action;
use super::colors::{self, icon_text};
use crate::api::Command;
use crate::model::{Import, UsedFile};
use crate::project;
use crate::session::Session;
use eframe::egui::{self, RichText, collapsing_header::CollapsingState};
use egui_phosphor::regular as icons;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The model of which we show the files.
#[derive(Default)]
pub struct View {
    model: Option<PathBuf>,
}

impl View {
    /// Show the files of this model, also when another model uses it.
    pub fn choose(&mut self, model: PathBuf) {
        self.model = Some(model);
    }

    /// Go along with the file in front, and look which files it uses.
    pub fn follow(&mut self, session: &mut Session) {
        let open = &session.documents().all;
        let front = session.documents().active();
        let front = front.and_then(|document| document.path.clone());
        if open.is_empty() {
            self.model = None;
        } else if let Some(front) = front
            && !self.model.as_ref().is_some_and(|model| has(session, model, &front))
        {
            if project::is_project(&front) {
                // It belongs to the model beside it.
                let beside = open.iter().filter_map(|document| document.path.as_ref());
                let mut beside = beside
                    .filter(|path| **path != front && path.parent() == front.parent());
                if let Some(model) = beside.next() {
                    self.model = Some(model.clone());
                }
            } else {
                self.model = Some(front);
            }
        }
        if let Some(model) = &self.model {
            session.watch_files(model);
        }
    }

    /// Draw the files. Without a model there is nothing to see, so the explorer gets the room.
    pub fn show(&self, ui: &mut egui::Ui, session: &Session) -> Option<Action> {
        let model = self.model.as_ref()?;
        let panel = egui::Panel::bottom("project files").resizable(true);
        let panel = panel.default_size(240.0).min_size(80.0);
        let area = panel.show(ui, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("Project files").strong())
                .on_hover_text("The files that this model uses. It does not have to run.");
            let area = egui::ScrollArea::both().auto_shrink(false);
            area.show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let files = match session.files(model) {
                    None => {
                        ui.spinner();
                        return None;
                    }
                    Some(Err(error)) => {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                        return None;
                    }
                    Some(Ok(files)) => files,
                };
                let front = session.documents().active();
                let front = front.and_then(|document| document.path.as_deref());
                let mut tree = Tree { files, front, seen: BTreeSet::new(), action: None };
                if let Some(model) = files.first() {
                    tree.show(ui, model, &mut Vec::new());
                }
                tree.action
            })
            .inner
        });
        area.inner
    }
}

/// Whether a file belongs to the files of this model.
fn has(session: &Session, model: &Path, path: &Path) -> bool {
    let files = session.files(model).and_then(Result::ok).unwrap_or_default();
    let mut paths = files.iter().flat_map(|file| [Some(&file.path), file.project.as_ref()]);
    model == path || paths.any(|one| one.is_some_and(|one| one == path))
}

struct Tree<'a> {
    files: &'a [UsedFile],
    front: Option<&'a Path>,
    /// The files that are drawn already. More files can use the same one.
    seen: BTreeSet<&'a Path>,
    action: Option<Action>,
}

impl<'a> Tree<'a> {
    /// Draw a file, and what it uses below it. `above` has the files that led to it.
    fn show(
        &mut self,
        ui: &mut egui::Ui,
        file: &'a UsedFile,
        above: &mut Vec<&'a UsedFile>,
    ) {
        let is_first = self.seen.insert(&file.path);
        let project = file.project.as_deref();
        let is_new = above.iter().all(|one| one.project.as_deref() != project);
        let project = project.filter(|_| is_new);
        // Two files can import each other, and that has no end.
        let is_circle = above.iter().any(|one| one.path == file.path);
        if is_circle || (file.imports.is_empty() && project.is_none()) {
            ui.horizontal(|ui| {
                // As wide as the arrow of the others.
                ui.add_space(ui.spacing().indent);
                self.show_line(ui, file, above.first().copied());
            });
            return;
        }
        let id = ui.make_persistent_id(&file.path);
        // The second time it is closed, or the same files would be there again and again.
        let state = CollapsingState::load_with_default_open(ui.ctx(), id, is_first);
        let model = above.first().copied();
        let header = state.show_header(ui, |ui| self.show_line(ui, file, model));
        header.body(|ui| {
            above.push(file);
            let mut names = BTreeSet::new();
            for one in &file.imports {
                // A file can import another one twice.
                if names.insert(&one.name) {
                    self.show_import(ui, file, one, above);
                }
            }
            above.pop();
            if let Some(path) = project {
                ui.horizontal(|ui| {
                    ui.add_space(ui.spacing().indent);
                    let look = (icons::LIST_BULLETS, colors::of(ui).amber, project::FILE);
                    self.button(ui, path, look);
                });
            }
        });
    }

    fn show_import(
        &mut self,
        ui: &mut egui::Ui,
        file: &UsedFile,
        one: &Import,
        above: &mut Vec<&'a UsedFile>,
    ) {
        let found = self.files.iter().find(|file| Some(&file.path) == one.path.as_ref());
        if let Some(found) = found {
            ui.push_id(one.line, |ui| self.show(ui, found, above));
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(ui.spacing().indent);
            let text = icon_text(ui, icons::WARNING, colors::of(ui).red, &one.name);
            let line = ui.add(egui::Button::selectable(false, text));
            let problem = one.problem.as_deref().unwrap_or_default();
            if line.on_hover_text(problem).clicked() {
                self.open(&file.path, Some(one.line));
            }
        });
    }

    /// Draw the name of a file. In another folder than the model, that folder is behind it.
    fn show_line(&mut self, ui: &mut egui::Ui, file: &UsedFile, model: Option<&UsedFile>) {
        let colors = colors::of(ui);
        let (icon, color) = match (&file.problem, model) {
            (Some(_), _) => (icons::WARNING, colors.red),
            (None, None) => (icons::CUBE, colors.blue),
            (None, Some(_)) => (icons::FILE_PY, colors.teal),
        };
        let name = file.path.file_name().unwrap_or_default().to_string_lossy();
        let line = self.button(ui, &file.path, (icon, color, &name));
        if let Some(problem) = &file.problem {
            line.on_hover_text(&problem.text);
        }
        let folder = file.path.parent();
        if let Some(folder) =
            folder.filter(|_| model.is_some_and(|model| model.path.parent() != folder))
        {
            let name = folder.file_name().unwrap_or(folder.as_os_str());
            ui.weak(name.to_string_lossy());
        }
    }

    fn button(
        &mut self,
        ui: &mut egui::Ui,
        path: &Path,
        (icon, color, name): (&str, egui::Color32, &str),
    ) -> egui::Response {
        let is_active = self.front == Some(path);
        // On the blue of the chosen line, a blue icon would be gone.
        let color = if is_active { egui::Color32::PLACEHOLDER } else { color };
        let line = egui::Button::selectable(is_active, icon_text(ui, icon, color, name));
        let line = ui.add(line).on_hover_text(path.display().to_string());
        if line.clicked() {
            self.open(path, None);
        }
        line
    }

    fn open(&mut self, path: &Path, line: Option<usize>) {
        self.action = Some(Action::Do(Command::OpenModel { path: path.into(), line }));
    }
}
