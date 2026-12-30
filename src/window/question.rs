//! Ask something before work gets lost, or tell what went wrong.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-FILES-01]

use super::Action;
use crate::api::Command;
use crate::session::{Refusal, Session};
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

    /// Ask what to do now, when the program refused something to keep the work of the user.
    pub fn about(refusal: Refusal, session: &Session) -> Self {
        let title = |file| {
            let found = session.documents().all.iter().find(|document| document.id == file);
            found.map(|document| document.title()).unwrap_or_default()
        };
        match refusal {
            Refusal::NotSaved(file) => Self {
                text: format!("{} is not saved. Close it anyway?", title(file)),
                answers: vec![
                    (
                        "Close without saving",
                        Some(Action::Do(Command::CloseModel { file, discard: true })),
                    ),
                    ("Cancel", None),
                ],
            },
            Refusal::ChangedElsewhere(file) => Self {
                text: format!(
                    "Another program changed {}. Saving throws away those changes.",
                    title(file)
                ),
                answers: vec![
                    (
                        "Save my text",
                        Some(Action::Do(Command::SaveModel {
                            file,
                            path: None,
                            overwrite: true,
                        })),
                    ),
                    ("Save as another file…", Some(Action::SaveAs(file))),
                    ("Cancel", None),
                ],
            },
            other => Self::message(other.to_string()),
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
