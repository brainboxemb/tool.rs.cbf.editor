//! The open model files, and what is not saved yet.
//!
//! ---
//! architecture: [ARCH-FILES-01]

use crate::cad::{Built, Program};
use crate::model::Report;
use crate::project;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::{fs, io};

const NEW_MODEL: &str = "\
\"\"\"A new model.\"\"\"

from cbf import Box

model = Box(20, 30, 40)
";

/// One file in the editor.
pub struct Document {
    /// Stays the same as long as the file is open, also when other tabs are closed.
    pub id: u64,
    /// A new file has no path until it is saved.
    pub path: Option<PathBuf>,
    /// The text in the editor. Lines always end with `\n` here.
    pub text: String,
    /// The text of the file as we last read or wrote it.
    on_disk: String,
    uses_crlf: bool,
    pub result: Option<Result>,
    /// The design of the last run, that the next run replaces.
    pub built: Option<Built>,
}

/// The last run of a file.
pub struct Result {
    pub report: Report,
    /// The text that was run.
    pub text: String,
    pub program: Program,
}

impl Document {
    pub fn name(&self) -> String {
        let name = self.path.as_deref().and_then(Path::file_name);
        name.map_or("new model".into(), |name| name.to_string_lossy().into())
    }

    /// Whether this is a `proj.yml`, which belongs to a model and is not one itself.
    pub fn is_project(&self) -> bool {
        self.path.as_deref().is_some_and(project::is_project)
    }

    /// Return a name that also differs for the many files called `model.py` or `proj.yml`.
    pub fn title(&self) -> String {
        let folder = self.path.as_deref().and_then(Path::parent);
        match folder.and_then(Path::file_name) {
            Some(folder) if self.is_project() || self.name() == "model.py" => {
                format!("{}/{}", folder.to_string_lossy(), self.name())
            }
            _ => self.name(),
        }
    }

    pub fn is_changed(&self) -> bool {
        self.text != self.on_disk
    }

    /// Return a short text that differs for every other text in the editor. With it, whoever
    /// writes shows which text they have read.
    pub fn version(&self) -> String {
        let mut hasher = DefaultHasher::new();
        self.text.hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }

    /// Take over the file when another program changed it, but never throw away work.
    pub fn refresh(&mut self) {
        if self.is_changed() || !self.changed_elsewhere() {
            return;
        }
        if let Some(Ok((text, uses_crlf))) = self.path.as_deref().map(read) {
            self.on_disk.clone_from(&text);
            self.text = text;
            self.uses_crlf = uses_crlf;
        }
    }

    /// Whether the file is no longer what we last read or wrote. A file that is gone does
    /// not count, because saving then loses nothing.
    pub fn changed_elsewhere(&self) -> bool {
        let file = self.path.as_deref().map(read);
        matches!(file, Some(Ok((text, _))) if text != self.on_disk)
    }

    pub fn save(&mut self, path: PathBuf) -> io::Result<()> {
        let text = if self.uses_crlf {
            self.text.replace('\n', "\r\n")
        } else {
            self.text.clone()
        };
        fs::write(&path, text)?;
        self.path = Some(path);
        self.on_disk.clone_from(&self.text);
        Ok(())
    }
}

/// All open files. The one in front is `active`.
#[derive(Default)]
pub struct Documents {
    pub all: Vec<Document>,
    pub active: usize,
    last_id: u64,
}

impl Documents {
    pub fn active(&self) -> Option<&Document> {
        self.all.get(self.active)
    }

    /// Put this file in front.
    pub fn show(&mut self, id: u64) {
        if let Some(index) = self.all.iter().position(|document| document.id == id) {
            self.active = index;
        }
    }

    pub fn find(&mut self, id: u64) -> Option<&mut Document> {
        self.all.iter_mut().find(|document| document.id == id)
    }

    pub fn is_changed(&self) -> bool {
        self.all.iter().any(Document::is_changed)
    }

    /// Return the text of every file that is not saved yet. A new file has no place yet, so
    /// nothing can import it.
    pub fn unsaved(&self) -> BTreeMap<PathBuf, String> {
        let changed = self.all.iter().filter(|document| document.is_changed());
        changed
            .filter_map(|document| Some((document.path.clone()?, document.text.clone())))
            .collect()
    }

    pub fn add_new(&mut self) {
        self.add(None, NEW_MODEL.into(), false);
    }

    /// Open a file, or go to it when it is already open.
    pub fn open(&mut self, path: PathBuf) -> io::Result<()> {
        let same = |document: &Document| document.path.as_deref() == Some(&path);
        if let Some(index) = self.all.iter().position(same) {
            self.active = index;
            self.all[index].refresh();
            return Ok(());
        }
        let (text, uses_crlf) = read(&path)?;
        self.add(Some(path), text, uses_crlf);
        Ok(())
    }

    fn add(&mut self, path: Option<PathBuf>, text: String, uses_crlf: bool) {
        self.last_id += 1;
        self.active = self.all.len();
        self.all.push(Document {
            id: self.last_id,
            // A new model is only text that we made, so closing it needs no question.
            on_disk: text.clone(),
            path,
            text,
            uses_crlf,
            result: None,
            built: None,
        });
    }

    /// Close a file, and throw away what is not saved.
    pub fn close(&mut self, id: u64) {
        let Some(index) = self.all.iter().position(|document| document.id == id) else {
            return;
        };
        self.all.remove(index);
        if index < self.active || self.active == self.all.len() {
            self.active = self.active.saturating_sub(1);
        }
    }
}

fn read(path: &Path) -> io::Result<(String, bool)> {
    let text = fs::read_to_string(path)?;
    let uses_crlf = text.contains("\r\n");
    Ok((text.replace("\r\n", "\n"), uses_crlf))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(text: &str) -> (tempfile::TempDir, PathBuf, Documents) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("plate.py");
        fs::write(&path, text).unwrap();
        let mut documents = Documents::default();
        documents.open(path.clone()).unwrap();
        (folder, path, documents)
    }

    /// Windows files often end their lines with two characters. The editor works with one,
    /// but saving must not change every line of the file, because Git would show that.
    #[test]
    fn line_ends_stay_the_same() {
        let (_folder, path, mut documents) = opened("a\r\nb\r\n");
        let document = documents.all.first_mut().unwrap();
        assert_eq!(document.text, "a\nb\n");
        assert!(!document.is_changed());
        document.text.push_str("c\n");
        document.save(path.clone()).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "a\r\nb\r\nc\r\n");
    }

    /// Another program, or Git, can change a file that is open here. We show the new text,
    /// except when the user has typed something, because that would be lost.
    #[test]
    fn a_change_elsewhere_never_costs_work() {
        let (_folder, path, mut documents) = opened("old");
        fs::write(&path, "new").unwrap();
        let document = documents.all.first_mut().unwrap();
        document.refresh();
        assert_eq!(document.text, "new");
        assert!(!document.changed_elsewhere());

        document.text = "mine".into();
        fs::write(&path, "theirs").unwrap();
        document.refresh();
        assert_eq!(document.text, "mine");
        assert!(document.changed_elsewhere());
    }

    /// Opening the same file twice would give two texts for one file.
    #[test]
    fn a_file_opens_only_once() {
        let (_folder, path, mut documents) = opened("a");
        documents.add_new();
        assert_eq!(documents.active, 1);
        documents.open(path).unwrap();
        assert_eq!((documents.active, documents.all.len()), (0, 2));
    }

    /// When every model file is called `model.py`, the tabs must still differ.
    #[test]
    fn a_title_says_which_model_it_is() {
        let (_folder, path, mut documents) = opened("a");
        let document = documents.all.first_mut().unwrap();
        assert_eq!(document.title(), "plate.py");
        document.save(path.with_file_name("model.py")).unwrap();
        assert!(document.title().ends_with("/model.py"));
    }

    /// Closing a tab must keep the same file in front, or show its neighbour when the file
    /// in front is the one that closes.
    #[test]
    fn closing_keeps_the_right_file_in_front() {
        let mut documents = Documents::default();
        (0..3).for_each(|_| documents.add_new());
        documents.close(1);
        assert_eq!(documents.active().unwrap().id, 3);
        documents.close(3);
        assert_eq!(documents.active().unwrap().id, 2);
        documents.close(2);
        assert!(documents.active().is_none());
    }
}
