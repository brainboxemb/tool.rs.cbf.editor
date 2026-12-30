//! Draw the tabs, and the text of the file in front with line numbers.
//!
//! ---
//! architecture: [ARCH-WINDOW-01]

use super::{Action, colors};
use crate::api::Command;
use crate::document::{Document, Documents};
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{self, Align, Align2, Color32, FontId, Rect, TextStyle, Vec2};
use egui_extras::syntax_highlighting::highlight;
use egui_phosphor::regular as icons;
use std::sync::Arc;

/// How the user wants to see the text.
pub struct View {
    pub line_numbers: bool,
    /// A line that must come into view, with the cursor on it.
    pub go_to: Option<usize>,
}

/// Draw the editor.
pub fn show(ui: &mut egui::Ui, documents: &Documents, view: &View) -> Vec<Action> {
    let mut actions = Vec::new();
    egui::CentralPanel::default().frame(colors::of(ui).paper()).show(ui, |ui| {
        if documents.all.is_empty() {
            ui.weak("Choose a model on the left, or start a new one.");
            return;
        }
        actions.extend(tabs(ui, documents));
        ui.separator();
        if let Some(document) = documents.active() {
            // Each file keeps its own place, cursor and undo.
            let typed = ui.push_id(document.id, |ui| text(ui, document, view));
            actions.extend(typed.inner);
        }
    });
    actions
}

fn tabs(ui: &mut egui::Ui, documents: &Documents) -> Option<Action> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        for (index, document) in documents.all.iter().enumerate() {
            let star = if document.is_changed() { " *" } else { "" };
            let name = format!("{}{star}", document.title());
            let tab = ui.selectable_label(index == documents.active, name);
            if tab.clicked() {
                let file = document.id;
                action = Some(Action::Do(Command::ShowModel { file, line: None }));
            }
            if let Some(path) = &document.path {
                tab.on_hover_text(path.display().to_string());
            }
            let close = ui.small_button(icons::X).on_hover_text("Close this file");
            if close.clicked() {
                action = Some(close_file(document.id));
            }
            ui.separator();
        }
    });
    action
}

fn close_file(file: u64) -> Action {
    Action::Do(Command::CloseModel { file, discard: false })
}

/// Draw the text. Typing changes a copy, and the command brings it to the session.
fn text(ui: &mut egui::Ui, document: &Document, view: &View) -> Option<Action> {
    let mut text = document.text.clone();
    let font = TextStyle::Monospace.resolve(ui.style());
    let digits = document.text.split('\n').count().to_string().len().max(3);
    let digit = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
    let gutter = if view.line_numbers { digit * digits as f32 + 16.0 } else { 4.0 };
    // The margin must be in the frame. The editor ignores its own margin when it has a frame.
    let margin = egui::Margin { left: gutter as i8, ..egui::Margin::same(4) };
    let theme = colors::of(ui).code(ui.visuals().dark_mode);
    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _: f32| {
        let mut job = highlight(ui.ctx(), ui.style(), &theme, text.as_str(), "py");
        // One line of the file is one line on the screen, so that the numbers are right.
        job.wrap.max_width = f32::INFINITY;
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let area = egui::ScrollArea::both().auto_shrink(false);
    area.show(ui, |ui| {
        let size = ui.available_size();
        let mut output = egui::TextEdit::multiline(&mut text)
            .id_salt("text")
            .code_editor()
            .frame(egui::Frame::NONE.inner_margin(margin))
            .min_size(size)
            .desired_width(size.x)
            .layouter(&mut layouter)
            .show(ui);
        let lines = Lines { galley: Arc::clone(&output.galley), start: output.galley_pos };
        if view.line_numbers {
            lines.draw_numbers(ui, font, digit);
        }
        if let Some(line) = problem_line(document) {
            lines.mark(ui, line, ui.visuals().error_fg_color);
        }
        if let Some(line) = view.go_to {
            ui.scroll_to_rect(lines.rect(line), Some(Align::Center));
            let cursor = CCursor::new(start_of(&document.text, line));
            let range = Some(CCursorRange::one(cursor));
            output.state.cursor.set_char_range(range);
            output.state.store(ui.ctx(), output.response.response.id);
            output.response.response.request_focus();
        }
    });
    (text != document.text).then(|| {
        let (file, version) = (document.id, document.version());
        Action::Do(Command::WriteModel { file, text, version })
    })
}

/// Return the line to mark, as long as the text is still the text that was run.
fn problem_line(document: &Document) -> Option<usize> {
    let result = document.result.as_ref()?;
    let line = result.report.problem.as_ref()?.line;
    line.filter(|_| result.text == document.text)
}

/// Return how many characters come before this line. The first line is 1.
fn start_of(text: &str, line: usize) -> usize {
    let before = text.split_inclusive('\n').take(line.saturating_sub(1));
    before.map(|line| line.chars().count()).sum()
}

/// Where the lines of the text are on the screen.
struct Lines {
    galley: Arc<egui::Galley>,
    start: egui::Pos2,
}

impl Lines {
    fn rect(&self, line: usize) -> Rect {
        let last = self.galley.rows.len() - 1;
        let row = &self.galley.rows[line.saturating_sub(1).min(last)];
        row.rect().translate(self.start.to_vec2())
    }

    fn draw_numbers(&self, ui: &egui::Ui, font: FontId, digit: f32) {
        let color = ui.visuals().weak_text_color();
        for line in 1..=self.galley.rows.len() {
            let rect = self.rect(line);
            if ui.is_rect_visible(rect.expand2(Vec2::new(f32::INFINITY, 0.0))) {
                let place = rect.left_top() - Vec2::new(digit + 4.0, 0.0);
                let painter = ui.painter();
                painter.text(place, Align2::RIGHT_TOP, line, font.clone(), color);
            }
        }
    }

    fn mark(&self, ui: &egui::Ui, line: usize, color: Color32) {
        let rect = self.rect(line);
        let whole = Rect::from_x_y_ranges(ui.clip_rect().x_range(), rect.y_range());
        ui.painter().rect_filled(whole, 0.0, color.gamma_multiply(0.15));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The editor counts characters and not bytes. With a letter such as é in the text,
    /// counting bytes would put the cursor in the wrong place.
    #[test]
    fn the_cursor_goes_to_the_start_of_the_line() {
        let text = "é = 1\nb = 2\n";
        assert_eq!(start_of(text, 1), 0);
        assert_eq!(start_of(text, 2), 6);
        assert_eq!(start_of(text, 99), 12);
    }
}
