//! Draw the explorer: the models of the open folders, by title.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-EXPLORER-01]

use super::Action;
use super::colors::{self, icon_text};
use crate::api::Command;
use crate::explorer::Folder;
use crate::project;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icons;
use std::path::{Path, PathBuf};

pub struct Explorer<'a> {
    pub folders: &'a [PathBuf],
    pub models: &'a [(PathBuf, Option<Folder>)],
    pub is_scanning: bool,
    /// The file in front in the editor.
    pub active: Option<PathBuf>,
}

impl Explorer<'_> {
    pub fn show(&self, ui: &mut egui::Ui, filter: &mut String) -> Option<Action> {
        let panel = egui::Panel::left("explorer").default_size(260.0).min_size(160.0);
        panel.show(ui, |ui| self.contents(ui, filter)).inner
    }

    fn contents(&self, ui: &mut egui::Ui, filter: &mut String) -> Option<Action> {
        ui.add_space(4.0);
        if self.folders.is_empty() {
            ui.label("Add a folder to see the CBF models in it.");
            return ui
                .button(icon_text(
                    ui,
                    icons::FOLDER_PLUS,
                    colors::of(ui).amber,
                    "Choose a folder…",
                ))
                .clicked()
                .then_some(Action::ChooseFolder);
        }
        let mut action = None;
        ui.horizontal(|ui| {
            if ui
                .button(icons::ARROWS_CLOCKWISE)
                .on_hover_text("Look for models again")
                .clicked()
            {
                action = Some(Action::Do(Command::ListModels { search: None }));
            }
            let search = egui::TextEdit::singleline(filter).hint_text("Search models");
            ui.add(search.desired_width(f32::INFINITY));
        });
        ui.add_space(4.0);
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            for folder in self.folders {
                self.show_open_folder(ui, folder, filter, &mut action);
            }
        });
        action
    }

    /// Draw one of the folders that the user added, with a button to close it.
    fn show_open_folder(
        &self,
        ui: &mut egui::Ui,
        folder: &Path,
        filter: &str,
        action: &mut Option<Action>,
    ) {
        use egui::collapsing_header::CollapsingState;
        let id = ui.make_persistent_id(folder);
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, true);
        if !filter.is_empty() {
            state.set_open(true);
        }
        let header = state.show_header(ui, |ui| {
            let name = RichText::new(self.name(folder)).strong();
            ui.label(name).on_hover_text(folder.display().to_string());
            let close = ui.add(egui::Button::new(icons::FOLDER_MINUS).frame(false));
            if close.on_hover_text("Remove this folder from the list").clicked() {
                let folder = folder.to_owned();
                *action = Some(Action::Do(Command::CloseFolder { folder }));
            }
        });
        header.body(|ui| {
            let found = self.models.iter().find(|(path, _)| path == folder);
            match found {
                Some((_, Some(models))) => {
                    let models = models.filter(filter);
                    if models.is_empty() {
                        ui.weak("No models found.");
                    }
                    // While searching, all folders are open, or the answer could be hidden.
                    self.show_folder(ui, &models, !filter.is_empty(), action);
                }
                Some((_, None)) => {
                    ui.colored_label(ui.visuals().error_fg_color, "Folder not found.");
                }
                None if self.is_scanning => {
                    ui.spinner();
                }
                None => {}
            }
        });
    }

    /// Name a folder. Many are called `models`, and then the folder above it tells which one.
    fn name(&self, folder: &Path) -> String {
        let last = folder.file_name().unwrap_or(folder.as_os_str());
        let same = self.folders.iter().filter(|one| one.file_name() == folder.file_name());
        match folder.parent().and_then(Path::file_name) {
            Some(above) if same.count() > 1 => {
                format!("{}/{}", above.to_string_lossy(), last.to_string_lossy())
            }
            _ => last.to_string_lossy().into_owned(),
        }
    }

    fn show_folder(
        &self,
        ui: &mut egui::Ui,
        folder: &Folder,
        open: bool,
        action: &mut Option<Action>,
    ) {
        for inside in &folder.folders {
            egui::CollapsingHeader::new(icon_text(
                ui,
                icons::FOLDER,
                colors::of(ui).amber,
                &inside.name,
            ))
            .id_salt(&inside.name)
            .default_open(true)
            .open(open.then_some(true))
            .show(ui, |ui| self.show_folder(ui, inside, open, action));
        }
        for model in &folder.models {
            let title = (icons::CUBE, colors::of(ui).blue, &*model.title);
            let mut open = self.show_file(ui, &model.path, title);
            if let Some(path) = &model.project {
                let title = (icons::LIST_BULLETS, colors::of(ui).amber, project::FILE);
                // The same file can be beside more models.
                let inside = ui.push_id(&model.path, |ui| {
                    ui.indent("project", |ui| self.show_file(ui, path, title)).inner
                });
                open = open.or(inside.inner);
            }
            *action = action.take().or(open);
        }
    }

    fn show_file(
        &self,
        ui: &mut egui::Ui,
        path: &Path,
        (icon, color, title): (&str, egui::Color32, &str),
    ) -> Option<Action> {
        let is_active = self.active.as_deref() == Some(path);
        // On the blue of the chosen line, a blue icon would be gone.
        let color = if is_active { egui::Color32::PLACEHOLDER } else { color };
        let line = egui::Button::selectable(is_active, icon_text(ui, icon, color, title));
        let line = ui.add(line).on_hover_text(path.display().to_string());
        let path = path.to_owned();
        line.clicked().then_some(Action::Do(Command::OpenModel { path, line: None }))
    }
}
