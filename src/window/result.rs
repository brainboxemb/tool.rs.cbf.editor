//! Draw the last run: the solids or what went wrong, or the commands behind it.
//!
//! ---
//! architecture: [ARCH-WINDOW-01]

use super::{Action, commands};
use crate::api::Command;
use crate::cad::Program;
use crate::document::Document;
use crate::model::{Problem, Report, Solid};
use crate::project;
use eframe::egui::{self, RichText};

/// What the user wants to see of a run.
#[derive(Default)]
pub struct View {
    shows_commands: bool,
    commands: commands::View,
}

/// Draw the result. `busy` is the CAD program that is building this file now.
pub fn show(
    ui: &mut egui::Ui,
    document: &Document,
    busy: Option<Program>,
    view: &mut View,
) -> Option<Action> {
    let panel = egui::Panel::bottom("result").resizable(true).default_size(240.0);
    let panel = panel.min_size(60.0);
    let area = panel.show(ui, |ui| {
        ui.add_space(4.0);
        if let Some(program) = busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Building in {}…", program.name()));
            });
            ui.take_available_space();
            return None;
        }
        let exchanges = document.result.as_ref().map(|result| &result.report.exchanges[..]);
        if let Some(exchanges @ [_, ..]) = exchanges {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut view.shows_commands, false, "Result");
                ui.selectable_value(&mut view.shows_commands, true, "Commands");
                if view.shows_commands {
                    ui.separator();
                    commands::filters(ui, exchanges, &mut view.commands);
                }
            });
            ui.add_space(4.0);
            if view.shows_commands {
                commands::show(ui, document.id, exchanges, &mut view.commands);
                return None;
            }
        }
        let area = egui::ScrollArea::vertical().auto_shrink(false);
        area.show(ui, |ui| contents(ui, document)).inner
    });
    area.inner
}

fn contents(ui: &mut egui::Ui, document: &Document) -> Option<Action> {
    if document.is_project() {
        ui.weak(
            "The model beside this file uses these folders. Run the model to try them.",
        );
        return None;
    }
    let Some(result) = &document.result else {
        ui.weak("Run the model to see it in the CAD program.");
        return None;
    };
    let (report, program) = (&result.report, result.program.name());
    if result.text != document.text {
        ui.weak("The model was changed after this run.");
    }
    let mut action = None;
    if let Some(problem) = &report.problem {
        let color = ui.visuals().error_fg_color;
        action = action.or(show_problem(ui, document, problem, color));
        if report.has_design {
            ui.weak(format!("The new design in {program} is not complete."));
        }
    } else {
        show_solids(ui, report, program);
    }
    for warning in &report.warnings {
        let color = ui.visuals().warn_fg_color;
        action = action.or(show_problem(ui, document, warning, color));
    }
    if !report.output.is_empty() {
        ui.add_space(4.0);
        ui.weak("Printed by the model:");
        ui.monospace(report.output.trim_end());
    }
    action
}

fn show_problem(
    ui: &mut egui::Ui,
    document: &Document,
    problem: &Problem,
    color: egui::Color32,
) -> Option<Action> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        // The mistake is in the other file, and not in the import that needed it.
        if let Some((line, text)) = problem.in_project()
            && let Some(path) = &document.path
        {
            if ui.link(format!("{}, line {line}", project::FILE)).clicked() {
                let path = path.with_file_name(project::FILE);
                let line = Some(line);
                action = Some(Action::Do(Command::OpenModel { path, line }));
            }
            ui.label(RichText::new(text).color(color));
            return;
        }
        if let Some(line) = problem.line
            && ui.link(format!("Line {line}")).clicked()
        {
            action = Some(Action::Do(Command::ShowModel {
                file: document.id,
                line: Some(line),
            }));
        }
        ui.label(RichText::new(&problem.text).color(color));
    });
    action
}

fn show_solids(ui: &mut egui::Ui, report: &Report, program: &str) {
    let count = match report.solids.len() {
        1 => "1 solid".to_owned(),
        count => format!("{count} solids"),
    };
    ui.label(format!("Built in a new tab of {program}: {count}."));
    ui.add_space(4.0);
    egui::Grid::new("solids").spacing([24.0, 4.0]).show(ui, |ui| {
        for title in ["", "Volume (mm³)", "Size (mm)", "From", "To"] {
            ui.weak(title);
        }
        ui.end_row();
        for (index, solid) in report.solids.iter().enumerate() {
            ui.label(format!("{}", index + 1));
            for text in describe(solid) {
                ui.label(text);
            }
            ui.end_row();
        }
    });
}

fn describe(solid: &Solid) -> [String; 4] {
    let size = std::array::from_fn(|axis| solid.maximum[axis] - solid.minimum[axis]);
    [
        format!("{:.2}", solid.volume),
        point(size, " × "),
        point(solid.minimum, ", "),
        point(solid.maximum, ", "),
    ]
}

fn point(values: [f64; 3], between: &str) -> String {
    values.map(number).join(between)
}

/// Write a length with at most three decimals. A CAD program can answer -0.0000000001 for 0.
pub fn number(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of a CAD program have small rounding errors. They must read like the numbers
    /// in the model, without cutting off a decimal that means something.
    #[test]
    fn sizes_read_like_the_model() {
        assert_eq!(number(-1.1e-13), "0");
        assert_eq!(number(30.000_000_000_000_018), "30");
        assert_eq!(number(-7.5), "-7.5");
        assert_eq!(number(25.141_025), "25.141");
        assert_eq!(number(100.0), "100");
    }
}
