//! Draw the explorer: the models of a folder, by title.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-EXPLORER-01]

use super::Action;
use super::colors::{self, icon_text};
use crate::api::Command;
use crate::explorer::{Folder, Model};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as icons;
use std::path::{Path, PathBuf};

pub struct Explorer<'a> {
    pub folder: Option<&'a Path>,
    pub models: &'a Folder,
    /// The folders of the project that are not there.
    pub missing: &'a [String],
    /// What is wrong in the project file.
    pub problem: Option<&'a str>,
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
        let Some(folder) = self.folder else {
            ui.label("Open a folder to see the CBF models in it.");
            return ui
                .button(icon_text(
                    ui,
                    icons::FOLDER_OPEN,
                    colors::of(ui).amber,
                    "Choose a folder…",
                ))
                .clicked()
                .then_some(Action::ChooseFolder);
        };
        let mut action = None;
        ui.horizontal(|ui| {
            if ui
                .button(icons::ARROWS_CLOCKWISE)
                .on_hover_text("Look for models again")
                .clicked()
            {
                action = Some(Action::Do(Command::ListModels { search: None }));
            }
            let project = ui.button(icons::FOLDERS);
            if project.on_hover_text("Folders of this project").clicked() {
                action = Some(Action::ToggleProject);
            }
            let name = folder.file_name().unwrap_or(folder.as_os_str());
            let name = RichText::new(name.to_string_lossy()).strong();
            ui.add(egui::Label::new(name).truncate())
                .on_hover_text(folder.display().to_string());
        });
        let red = ui.visuals().error_fg_color;
        if let Some(problem) = self.problem {
            ui.colored_label(red, problem);
        }
        for missing in self.missing {
            ui.colored_label(red, format!("Folder not found: {missing}"));
        }
        let search = egui::TextEdit::singleline(filter).hint_text("Search models");
        ui.add(search.desired_width(f32::INFINITY));
        ui.add_space(4.0);
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let found = self.models.filter(filter);
            if !found.is_empty() {
                // While searching, all folders are open, or the answer could be hidden.
                self.show_folder(ui, &found, !filter.is_empty(), &mut action);
            } else if self.is_scanning {
                ui.spinner();
            } else {
                ui.weak("No models found.");
            }
        });
        action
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
            if self.show_model(ui, model) {
                *action = Some(Action::Do(Command::OpenModel { path: model.path.clone() }));
            }
        }
    }

    fn show_model(&self, ui: &mut egui::Ui, model: &Model) -> bool {
        let is_active = self.active.as_ref() == Some(&model.path);
        // On the blue of the chosen line, a blue icon would be gone.
        let blue = colors::of(ui).blue;
        let color = if is_active { egui::Color32::PLACEHOLDER } else { blue };
        let title = icon_text(ui, icons::CUBE, color, &model.title);
        let line = ui.add(egui::Button::selectable(is_active, title));
        line.on_hover_text(model.path.display().to_string()).clicked()
    }
}
