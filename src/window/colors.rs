//! The colors of the window, dark and light. Everything that has a color gets it from here.
//!
//! ---
//! architecture: [ARCH-WINDOW-01]

use eframe::egui::text::{ByteIndex, LayoutJob, TextFormat};
use eframe::egui::{self, Color32, Frame, Stroke, TextStyle, Theme, Visuals};
use egui_extras::syntax_highlighting::{CodeTheme, TokenType, highlight};
use std::ops::Range;

const fn color(value: u32) -> Color32 {
    let [_, red, green, blue] = value.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

/// The colors of one theme.
pub struct Colors {
    toolbar: Color32,
    /// Behind the explorer and the result.
    side: Color32,
    /// Behind the text of a model. Fields to type in have it too.
    paper: Color32,
    raised: Color32,
    hovered: Color32,
    pressed: Color32,
    line: Color32,
    text: Color32,
    weak: Color32,
    strong: Color32,
    selected: Color32,
    selected_text: Color32,
    pub blue: Color32,
    pub green: Color32,
    pub red: Color32,
    pub amber: Color32,
    purple: Color32,
    pub teal: Color32,
}

const DARK: Colors = Colors {
    toolbar: color(0x2f3642),
    side: color(0x272c36),
    paper: color(0x1f242d),
    raised: color(0x3a4250),
    hovered: color(0x475163),
    pressed: color(0x536077),
    line: color(0x3d4553),
    text: color(0xd5dbe5),
    weak: color(0x98a3b5),
    strong: color(0xf4f7fb),
    selected: color(0x2f6fb3),
    selected_text: color(0xffffff),
    blue: color(0x6cb2f2),
    green: color(0x6fcf97),
    red: color(0xff8585),
    amber: color(0xf0bd6a),
    purple: color(0xc7a0f0),
    teal: color(0x66cbc6),
};

const LIGHT: Colors = Colors {
    toolbar: color(0xdce9f6),
    side: color(0xf2f6fb),
    paper: color(0xffffff),
    raised: color(0xffffff),
    hovered: color(0xcfe2f5),
    pressed: color(0xb5d2ee),
    line: color(0xc6d3e1),
    text: color(0x2a3442),
    weak: color(0x5c6b7e),
    strong: color(0x10203a),
    selected: color(0x236ead),
    selected_text: color(0xffffff),
    blue: color(0x1d68ab),
    green: color(0x1b7a45),
    red: color(0xc0303b),
    amber: color(0x945800),
    purple: color(0x7b3fb5),
    teal: color(0x0c7474),
};

/// Return the colors of the theme that is on the screen.
pub fn of(ui: &egui::Ui) -> &'static Colors {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

/// Give the window its colors.
pub fn install(context: &egui::Context) {
    context.set_visuals_of(Theme::Dark, DARK.visuals(Visuals::dark()));
    context.set_visuals_of(Theme::Light, LIGHT.visuals(Visuals::light()));
}

/// Put an icon in front of a text. Only the icon has this color.
pub fn icon_text(ui: &egui::Ui, icon: &str, color: Color32, text: &str) -> LayoutJob {
    let font = TextStyle::Button.resolve(ui.style());
    let mut job = LayoutJob::default();
    job.append(icon, 0.0, TextFormat::simple(font.clone(), color));
    // The button chooses the color of the rest, for example when it is selected.
    let text = format!(" {text}");
    job.append(&text, 0.0, TextFormat::simple(font, Color32::PLACEHOLDER));
    job
}

impl Colors {
    pub fn toolbar(&self) -> Frame {
        Frame::NONE.fill(self.toolbar).inner_margin(6)
    }

    pub fn paper(&self) -> Frame {
        Frame::NONE.fill(self.paper).inner_margin(8)
    }

    /// Color a Python text. The code itself is gray, so that the few colors say something: comments
    /// are green, and the words of Python, what is called, numbers and strings have their own.
    pub fn python(&self, ui: &egui::Ui, text: &str) -> LayoutJob {
        let theme = self.code(ui.visuals().dark_mode);
        let mut job = highlight(ui.ctx(), ui.style(), &theme, text, "py");
        for section in &mut job.sections {
            // The highlighter does not tell a number from a name, or an explanation from a string.
            let part = &job.text[as_bytes(&section.byte_range)];
            if part.starts_with("\"\"\"") || part.starts_with("'''") {
                section.format.color = self.green;
            } else if section.format.color == self.teal
                && !part.starts_with(|first: char| first.is_ascii_digit())
            {
                section.format.color = self.text;
            }
        }
        job
    }

    fn code(&self, dark: bool) -> CodeTheme {
        let mut theme = if dark { CodeTheme::dark(12.0) } else { CodeTheme::light(12.0) };
        for (token, color) in [
            (TokenType::Comment, self.green),
            (TokenType::Function, self.blue),
            (TokenType::Keyword, self.purple),
            // Names and numbers. `python` makes the names gray.
            (TokenType::Literal, self.teal),
            (TokenType::StringLiteral, self.amber),
            (TokenType::Punctuation, self.text),
        ] {
            theme.format_mut(token).color = color;
        }
        theme
    }

    fn visuals(&self, mut visuals: Visuals) -> Visuals {
        visuals.panel_fill = self.side;
        visuals.window_fill = self.side;
        visuals.window_stroke = Stroke::new(1.0, self.line);
        visuals.extreme_bg_color = self.paper;
        visuals.faint_bg_color = self.side;
        visuals.weak_text_color = Some(self.weak);
        visuals.hyperlink_color = self.blue;
        visuals.warn_fg_color = self.amber;
        visuals.error_fg_color = self.red;
        visuals.selection.bg_fill = self.selected;
        visuals.selection.stroke = Stroke::new(1.0, self.selected_text);
        let widgets = &mut visuals.widgets;
        for (widget, fill, border, text) in [
            (&mut widgets.noninteractive, self.side, self.line, self.text),
            (&mut widgets.inactive, self.raised, self.line, self.text),
            (&mut widgets.hovered, self.hovered, self.blue, self.strong),
            (&mut widgets.active, self.pressed, self.blue, self.strong),
            (&mut widgets.open, self.hovered, self.line, self.strong),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.fg_stroke = Stroke::new(1.0, text);
        }
        visuals
    }
}

fn as_bytes(range: &Range<ByteIndex>) -> Range<usize> {
    range.start.0..range.end.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much two colors differ in brightness, as WCAG describes it. 1 is no difference.
    fn contrast(one: Color32, other: Color32) -> f32 {
        let brightness = |color: Color32| {
            let [red, green, blue, _] = egui::Rgba::from(color).to_array();
            0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05
        };
        let (one, other) = (brightness(one), brightness(other));
        one.max(other) / one.min(other)
    }

    /// A friendly color is of no use when the text is hard to read. 4.5 is the usual limit.
    #[test]
    fn every_text_can_be_read() {
        for (name, colors) in [("dark", DARK), ("light", LIGHT)] {
            let Colors { text, weak, blue, green, red, amber, purple, teal, .. } = colors;
            for back in [colors.paper, colors.side] {
                for front in [text, weak, blue, green, red, amber, purple, teal] {
                    let contrast = contrast(front, back);
                    assert!(contrast >= 4.5, "{name}: {front:?} on {back:?}: {contrast}");
                }
            }
            assert!(contrast(colors.selected_text, colors.selected) >= 4.5, "{name}");
        }
    }

    /// Names are most of a model. With a color of their own, nothing stands out any more, and they
    /// look like the comments.
    #[test]
    fn code_is_gray_and_comments_are_green() {
        let text = "\"\"\"A plate.\"\"\"\nplate = Box(60, 40, \"x\")  # thin\n";
        let mut found = Vec::new();
        let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            let job = DARK.python(ui, text);
            let part = |range: &Range<ByteIndex>| job.text[as_bytes(range)].to_owned();
            let parts = job.sections.iter();
            found = parts.map(|one| (part(&one.byte_range), one.format.color)).collect();
        });
        output.textures_delta.clear();
        let color = |text: &str| found.iter().find(|(part, _)| part == text).unwrap().1;
        assert_eq!(color("\"\"\"A plate.\"\"\""), DARK.green);
        assert_eq!(color("# thin"), DARK.green);
        assert_eq!(color("40"), DARK.teal);
        assert_eq!(color("plate"), DARK.text);
        assert_eq!(color("Box"), DARK.blue);
        assert_eq!(color("60"), DARK.teal);
        assert_eq!(color("\"x\""), DARK.amber);
    }
}
