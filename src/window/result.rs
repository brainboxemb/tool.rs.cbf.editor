//! Draw the last run: the solids or what went wrong, and the commands behind it.
//!
//! ---
//! architecture: [ARCH-WINDOW-01]

use super::Action;
use crate::cad::Program;
use crate::document::Document;
use crate::model::{Exchange, Problem, Report, Solid};
use eframe::egui::{self, RichText};

/// The longest answer that we show. The faces of a large solid can be thousands of lines.
const MOST_ANSWER: usize = 4000;

/// What the user wants to see of a run.
#[derive(Default)]
pub struct View {
    commands: bool,
    /// Also show what CBF only asked, and not just what builds the solid.
    questions: bool,
}

/// Draw the result. `busy` is the CAD program that is building this file now.
pub fn show(
    ui: &mut egui::Ui,
    document: &Document,
    busy: Option<Program>,
    view: &mut View,
) -> Option<Action> {
    let panel = egui::Panel::bottom("result").resizable(true).default_size(150.0);
    let panel = panel.min_size(60.0);
    let area = panel.show(ui, |ui| {
        let area = egui::ScrollArea::vertical().auto_shrink(false);
        area.show(ui, |ui| contents(ui, document, busy, view)).inner
    });
    area.inner
}

fn contents(
    ui: &mut egui::Ui,
    document: &Document,
    busy: Option<Program>,
    view: &mut View,
) -> Option<Action> {
    ui.add_space(4.0);
    if let Some(program) = busy {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(format!("Building in {}…", program.name()));
        });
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
    if !report.exchanges.is_empty() {
        choose_view(ui, &report.exchanges, view);
        if view.commands {
            show_commands(ui, &report.exchanges, view.questions);
            return None;
        }
    }
    let mut action = None;
    if let Some(problem) = &report.problem {
        let color = ui.visuals().error_fg_color;
        action = action.or(show_problem(ui, problem, color));
        if report.has_design {
            ui.weak(format!("The new design in {program} is not complete."));
        }
    } else {
        show_solids(ui, report, program);
    }
    for warning in &report.warnings {
        let color = ui.visuals().warn_fg_color;
        action = action.or(show_problem(ui, warning, color));
    }
    if !report.output.is_empty() {
        ui.add_space(4.0);
        ui.weak("Printed by the model:");
        ui.monospace(report.output.trim_end());
    }
    action
}

fn choose_view(ui: &mut egui::Ui, exchanges: &[Exchange], view: &mut View) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut view.commands, false, "Result");
        ui.selectable_value(&mut view.commands, true, "Commands");
        if view.commands {
            ui.separator();
            ui.checkbox(&mut view.questions, "Show questions too");
            if ui.button("Copy").on_hover_text("Copy this list as text").clicked() {
                let lines = visible(exchanges, view.questions).map(|(_, one)| line(one));
                ui.ctx().copy_text(lines.collect::<Vec<_>>().join("\n"));
            }
        }
    });
    ui.add_space(4.0);
}

fn visible(
    exchanges: &[Exchange],
    questions: bool,
) -> impl Iterator<Item = (usize, &Exchange)> {
    // A question that was refused explains a problem, so it always shows.
    let wanted = move |one: &Exchange| one.builds || questions || one.error.is_some();
    exchanges.iter().enumerate().filter(move |(_, one)| wanted(one))
}

fn line(exchange: &Exchange) -> String {
    format!("{} {}", exchange.name, exchange.params)
}

fn show_commands(ui: &mut egui::Ui, exchanges: &[Exchange], questions: bool) {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    for (index, exchange) in visible(exchanges, questions) {
        let mut title = RichText::new(line(exchange)).monospace();
        if exchange.error.is_some() {
            title = title.color(ui.visuals().error_fg_color);
        } else if !exchange.builds {
            title = title.weak();
        }
        egui::CollapsingHeader::new(title).id_salt(index).show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.monospace(details(exchange));
        });
    }
}

/// The whole command and its answer, for reading.
fn details(exchange: &Exchange) -> String {
    let answer = match &exchange.error {
        Some(error) => format!("Refused: {error}"),
        None => format!("Answer: {:#}", exchange.answer),
    };
    let mut text = format!("{:#}\n{answer}", exchange.params);
    if let Some((end, _)) = text.char_indices().nth(MOST_ANSWER) {
        text.truncate(end);
        text.push_str("\n… (the rest is not shown)");
    }
    text
}

fn show_problem(
    ui: &mut egui::Ui,
    problem: &Problem,
    color: egui::Color32,
) -> Option<Action> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(line) = problem.line
            && ui.link(format!("Line {line}")).clicked()
        {
            action = Some(Action::GoToLine(line));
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
fn number(value: f64) -> String {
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
