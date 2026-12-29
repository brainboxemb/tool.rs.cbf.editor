//! Draw the commands of a run as a log: a table with one line for each, and beside it
//! everything about the line that is chosen. The table never moves when a line is chosen.
//!
//! ---
//! architecture: [ARCH-WINDOW-01]

use crate::model::Exchange;
use eframe::egui::{self, Color32, Key, RichText, TextWrapMode};
use egui_extras::{Column, TableBuilder, TableRow};
use egui_phosphor::regular as icons;
use serde_json::Value;
use std::fmt::Write as _;
use std::time::Duration;

const ROW: f32 = 18.0;

/// The most characters of a value on one line. A window is never wide enough for more.
const LINE: usize = 300;

/// The most values of one list that the details show. A large solid has thousands of edges.
const MOST_VALUES: usize = 100;

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    All,
    Builds,
    Asks,
    Refused,
}

/// What the user wants to see of the commands.
#[derive(Default)]
pub struct View {
    kind: Kind,
    search: String,
    /// The document and the number of the chosen command.
    chosen: Option<(u64, usize)>,
}

impl View {
    fn shows(&self, exchange: &Exchange) -> bool {
        let kind = match self.kind {
            Kind::All => true,
            Kind::Builds => exchange.builds,
            Kind::Asks => !exchange.builds,
            Kind::Refused => exchange.error.is_some(),
        };
        let search = self.search.trim().to_lowercase();
        kind && (search.is_empty() || line(exchange).to_lowercase().contains(&search))
    }
}

/// Draw the filters, on the line of the tabs.
pub fn filters(ui: &mut egui::Ui, exchanges: &[Exchange], view: &mut View) {
    for (kind, name) in [
        (Kind::All, "All"),
        (Kind::Builds, "Builds"),
        (Kind::Asks, "Asks"),
        (Kind::Refused, "Refused"),
    ] {
        ui.selectable_value(&mut view.kind, kind, name);
    }
    let search = egui::TextEdit::singleline(&mut view.search);
    ui.add(search.hint_text("Filter").desired_width(140.0));
    let shown: Vec<_> = exchanges.iter().filter(|one| view.shows(one)).collect();
    if ui.button("Copy").on_hover_text("Copy these commands and answers as text").clicked()
    {
        let lines = shown.iter().map(|one| format!("{}\n    {}", line(one), answer(one)));
        ui.ctx().copy_text(lines.collect::<Vec<_>>().join("\n"));
    }
    let time = shown.iter().map(|one| one.took).sum();
    ui.weak(format!("{} of {}, {}", shown.len(), exchanges.len(), duration(time)));
}

pub fn show(ui: &mut egui::Ui, document: u64, exchanges: &[Exchange], view: &mut View) {
    let shown: Vec<usize> =
        (0..exchanges.len()).filter(|&index| view.shows(&exchanges[index])).collect();
    let chosen = view.chosen.filter(|(owner, _)| *owner == document);
    let mut chosen = chosen.map(|(_, index)| index).filter(|index| shown.contains(index));
    let moved = move_with_keys(ui, &shown, &mut chosen);
    if let Some(index) = chosen {
        let panel = egui::Panel::right("command").resizable(true).default_size(380.0);
        let closed = panel.min_size(200.0).show(ui, |ui| {
            let closed = details_title(ui, &exchanges[index]);
            // Another command starts at its top.
            let area = egui::ScrollArea::vertical().id_salt(index).auto_shrink(false);
            area.show(ui, |ui| details(ui, &exchanges[index]));
            closed
        });
        if closed.inner {
            chosen = None;
        }
    }
    table(ui, exchanges, &shown, &mut chosen, moved);
    view.chosen = chosen.map(|index| (document, index));
}

/// The arrow keys go to the next or the previous command, unless the user types somewhere.
fn move_with_keys(ui: &egui::Ui, shown: &[usize], chosen: &mut Option<usize>) -> bool {
    let Some(place) = chosen.and_then(|index| shown.iter().position(|&one| one == index))
    else {
        return false;
    };
    if ui.memory(|memory| memory.focused().is_some()) {
        return false;
    }
    let (up, down) = ui.input(|input| {
        (input.key_pressed(Key::ArrowUp), input.key_pressed(Key::ArrowDown))
    });
    let next = match (up, down) {
        (true, false) => place.saturating_sub(1),
        (false, true) => (place + 1).min(shown.len() - 1),
        _ => return false,
    };
    *chosen = Some(shown[next]);
    true
}

fn table(
    ui: &mut egui::Ui,
    exchanges: &[Exchange],
    shown: &[usize],
    chosen: &mut Option<usize>,
    moved: bool,
) {
    // A click must choose the line, not start selecting its text.
    ui.style_mut().interaction.selectable_labels = false;
    ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
    // The details have the answer, so then the parameters can have the room.
    let answers = chosen.is_none();
    let mut table = TableBuilder::new(ui)
        .id_salt(("commands", answers))
        .striped(true)
        .auto_shrink(false)
        .sense(egui::Sense::click())
        .column(Column::exact(32.0))
        .column(Column::exact(20.0))
        .column(Column::initial(130.0).at_least(60.0).clip(true).resizable(true));
    if answers {
        let width = Column::initial(330.0).at_least(60.0).clip(true).resizable(true);
        table = table.column(width);
    }
    table = table.column(Column::remainder().at_least(60.0).clip(true));
    table = table.column(Column::exact(60.0));
    if let Some(place) = shown.iter().position(|&index| moved && Some(index) == *chosen) {
        table = table.scroll_to_row(place, None);
    }
    let titles = ["#", "", "Command", "Parameters", "Answer", "Time"];
    let table = table.header(ROW, |mut row| {
        for title in titles.into_iter().filter(|title| answers || *title != "Answer") {
            row.col(|ui| {
                ui.strong(title);
            });
        }
    });
    let mut clicked = None;
    table.body(|body| {
        body.rows(ROW, shown.len(), |mut row| {
            let index = shown[row.index()];
            row.set_selected(Some(index) == *chosen);
            draw_row(&mut row, index, &exchanges[index], answers);
            if row.response().clicked() {
                clicked = Some(index);
            }
        });
    });
    if clicked.is_some() {
        *chosen = clicked;
        // Now the arrow keys are for the list, and not for the button of the last click.
        ui.memory_mut(|memory| memory.focused().inspect(|&id| memory.surrender_focus(id)));
    }
}

fn draw_row(row: &mut TableRow<'_, '_>, index: usize, exchange: &Exchange, answers: bool) {
    let mut cell = |text: RichText| {
        row.col(|ui| {
            let color = match exchange {
                Exchange { error: Some(_), .. } => ui.visuals().error_fg_color,
                Exchange { builds: false, .. } => ui.visuals().weak_text_color(),
                _ => ui.visuals().text_color(),
            };
            ui.label(text.color(color));
        });
    };
    cell(RichText::new((index + 1).to_string()));
    cell(RichText::new(icon(exchange)));
    cell(RichText::new(&exchange.name));
    cell(RichText::new(short(&exchange.params)).monospace());
    if answers {
        cell(RichText::new(answer(exchange)).monospace());
    }
    cell(RichText::new(duration(exchange.took)));
}

fn icon(exchange: &Exchange) -> &'static str {
    match exchange {
        Exchange { error: Some(_), .. } => icons::X_CIRCLE,
        Exchange { builds: true, .. } => icons::CUBE,
        _ => icons::QUESTION,
    }
}

/// Returns whether the user closes the details.
fn details_title(ui: &mut egui::Ui, exchange: &Exchange) -> bool {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let close = ui.small_button(icons::X).on_hover_text("Close the details");
        ui.strong(&exchange.name);
        let kind = if exchange.builds { "builds" } else { "asks" };
        ui.weak(format!("{kind}, {}", duration(exchange.took)));
        close.clicked()
    })
    .inner
}

fn details(ui: &mut egui::Ui, exchange: &Exchange) {
    ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
    let part = |ui: &mut egui::Ui, title: &str, add: &dyn Fn(&mut egui::Ui)| {
        egui::CollapsingHeader::new(RichText::new(title).strong())
            .default_open(true)
            .show(ui, add);
    };
    part(ui, "Parameters", &|ui| tree(ui, &exchange.params));
    match &exchange.error {
        Some(error) => part(ui, "Refused", &|ui| {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }),
        None => part(ui, "Answer", &|ui| tree(ui, &exchange.answer)),
    }
}

/// Draw a value with one line for each part. A part that has parts opens with a click.
fn tree(ui: &mut egui::Ui, value: &Value) {
    let parts: Vec<(String, &Value)> = match value {
        Value::Object(parts) => {
            parts.iter().map(|(name, part)| (name.clone(), part)).collect()
        }
        Value::Array(parts) => {
            let parts = parts.iter().enumerate().take(MOST_VALUES);
            parts.map(|(index, part)| (index.to_string(), part)).collect()
        }
        _ => Vec::new(),
    };
    if parts.is_empty() {
        ui.monospace(exact(value));
        return;
    }
    let name_color = ui.visuals().hyperlink_color;
    for (name, part) in &parts {
        if is_simple(part) {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(RichText::new(format!("{name}:")).color(name_color));
                ui.monospace(RichText::new(exact(part)).color(value_color(ui, part)));
            });
        } else {
            let title = fit(ui, format!("{name}: {}", size(part)));
            let title = RichText::new(title).monospace();
            egui::CollapsingHeader::new(title.color(name_color))
                .id_salt(name)
                .show(ui, |ui| tree(ui, part));
        }
    }
    if let Value::Array(all) = value
        && all.len() > parts.len()
    {
        ui.weak(format!("… and {} more", all.len() - parts.len()));
    }
}

/// Cut a title to the width of the details. It does not wrap, so it would push them over the
/// table.
fn fit(ui: &egui::Ui, mut title: String) -> String {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let letter = ui.fonts_mut(|fonts| fonts.glyph_width(&font, 'm'));
    let room = ui.available_width() - 2.0 * ui.spacing().indent;
    cut(&mut title, (room / letter).max(8.0) as usize);
    title
}

/// Whether a value reads well on one line, such as a point.
fn is_simple(value: &Value) -> bool {
    match value {
        Value::Object(parts) => parts.is_empty(),
        Value::Array(parts) => {
            parts.len() <= 4
                && parts.iter().all(|part| !part.is_object() && is_simple(part))
        }
        _ => true,
    }
}

fn size(value: &Value) -> String {
    match value {
        Value::Array(parts) => format!("{} values", parts.len()),
        // The parts say more than how many there are.
        _ => format!("{{{}}}", short(value)),
    }
}

fn value_color(ui: &egui::Ui, value: &Value) -> Color32 {
    let visuals = ui.visuals();
    match value {
        Value::String(_) => visuals.warn_fg_color,
        Value::Null => visuals.weak_text_color(),
        _ => visuals.text_color(),
    }
}

/// The value as the CAD program got or gave it.
fn exact(value: &Value) -> String {
    value.to_string()
}

fn line(exchange: &Exchange) -> String {
    format!("{} {}", exchange.name, exchange.params)
}

/// The answer on one line. A refused command has a reason instead.
fn answer(exchange: &Exchange) -> String {
    match &exchange.error {
        Some(error) => format!("Refused: {}", error.replace('\n', " ")),
        None => short(&exchange.answer),
    }
}

/// The value on one line, for looking over a list. Lengths are rounded.
fn short(value: &Value) -> String {
    let mut text = String::new();
    match value {
        Value::Object(parts) => add_parts(&mut text, parts),
        _ => add_short(&mut text, value),
    }
    cut(&mut text, LINE);
    text
}

fn cut(text: &mut String, most: usize) {
    if let Some((end, _)) = text.char_indices().nth(most) {
        text.truncate(end);
        text.push('…');
    }
}

fn add_parts(text: &mut String, parts: &serde_json::Map<String, Value>) {
    for (index, (name, part)) in parts.iter().enumerate() {
        if text.len() > LINE {
            return;
        }
        let between = if index == 0 { "" } else { ", " };
        let _ = write!(text, "{between}{name}: ");
        add_short(text, part);
    }
}

fn add_short(text: &mut String, value: &Value) {
    match value {
        Value::Object(parts) => {
            text.push('{');
            add_parts(text, parts);
            text.push('}');
        }
        Value::Array(parts) => {
            text.push('[');
            for (index, part) in parts.iter().enumerate() {
                if text.len() > LINE {
                    return;
                }
                text.push_str(if index == 0 { "" } else { ", " });
                add_short(text, part);
            }
            text.push(']');
        }
        Value::String(value) => text.push_str(value),
        Value::Number(number) => match number.as_f64() {
            Some(value) if number.is_f64() => text.push_str(&super::result::number(value)),
            _ => text.push_str(&number.to_string()),
        },
        Value::Bool(_) | Value::Null => text.push_str(&value.to_string()),
    }
}

fn duration(time: Duration) -> String {
    match time.as_secs_f64() {
        seconds if seconds < 0.001 => "<1 ms".into(),
        seconds if seconds < 1.0 => format!("{:.0} ms", seconds * 1000.0),
        seconds => format!("{seconds:.1} s"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A line must read quickly, and an answer with thousands of edges must not slow the window.
    #[test]
    fn a_value_fits_on_one_line() {
        let params =
            json!({"at": [0.0, 16.165_246_8], "ids": ["a"], "plane": {"axis": "y"}});
        assert_eq!(short(&params), "at: [0, 16.165], ids: [a], plane: {axis: y}");
        let long = short(&json!({ "edges": vec![1; 10_000] }));
        assert_eq!(long.chars().count(), LINE + 1);
    }
}
