//! Ask something before work gets lost, or tell what went wrong.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-FILES-01]

use super::Action;
use crate::document::Document;
use eframe::egui;

/// A text with a few answers. Every answer closes it.
pub struct Question {
    text: String,
    answers: Vec<(&'static str, Option<Action>)>,
}

impl Question {
    pub fn message(text: String) -> Self {
        let answers = vec![("OK", None)];
        Self { text, answers }
    }

    pub fn close(document: &Document) -> Self {
        Self {
            text: format!("{} is not saved. Close it anyway?", document.title()),
            answers: vec![
                ("Close without saving", Some(Action::Discard(document.id))),
                ("Cancel", None),
            ],
        }
    }

    pub fn overwrite(document: &Document) -> Self {
        Self {
            text: format!(
                "Another program changed {}. Saving throws away those changes.",
                document.title()
            ),
            answers: vec![
                ("Save my text", Some(Action::Overwrite)),
                ("Save as another file…", Some(Action::SaveAs)),
                ("Cancel", None),
            ],
        }
    }

    pub fn quit() -> Self {
        Self {
            text: "Some files are not saved. Close the window anyway?".into(),
            answers: vec![("Close without saving", Some(Action::Quit)), ("Cancel", None)],
        }
    }

    /// Return the answer, when there is one. Escape does the same as Cancel.
    pub fn show(&self, context: &egui::Context) -> Option<Option<Action>> {
        let modal = egui::Modal::new(egui::Id::unique("question")).show(context, |ui| {
            ui.set_max_width(420.0);
            ui.label(&self.text);
            ui.add_space(8.0);
            let buttons = ui.horizontal(|ui| {
                let mut answers = self.answers.iter();
                answers
                    .find_map(|(text, action)| ui.button(*text).clicked().then_some(action))
            });
            buttons.inner.cloned()
        });
        let closed = modal.should_close().then_some(None);
        modal.inner.or(closed)
    }
}
