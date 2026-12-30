//! Remember which files each model uses, and look again when that can be different.
//!
//! Python needs a moment to start, so another thread asks, and the last answer stays until then.
//!
//! ---
//! architecture: [ARCH-PROJECT-FILES-01]

use crate::model::{Look, UsedFile, list_files};
use crate::project;
use crate::session::Wake;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;

type Found = Result<Vec<UsedFile>, String>;

/// The files of the models that somebody asked for, by the path of the model.
pub struct Listings {
    /// The program that runs Python.
    worker: PathBuf,
    all: BTreeMap<PathBuf, Listing>,
}

#[derive(Default)]
struct Listing {
    found: Option<Found>,
    busy: Option<Receiver<Found>>,
    /// What the imports looked like when we asked.
    imports: u64,
    is_old: bool,
}

impl Listings {
    pub fn new(worker: PathBuf) -> Self {
        Self { worker, all: BTreeMap::new() }
    }

    /// Return the last answer, also when a new one is on its way.
    pub fn get(&self, model: &Path) -> Option<&Found> {
        self.all.get(model)?.found.as_ref()
    }

    pub fn is_busy(&self, model: &Path) -> bool {
        self.all.get(model).is_some_and(|listing| listing.busy.is_some())
    }

    /// Something changed on the disk, or the open folders did.
    pub fn forget(&mut self) {
        self.all.values_mut().for_each(|listing| listing.is_old = true);
    }

    /// Whether the last answer can be wrong now.
    pub fn is_old(&self, model: &Path, unsaved: &BTreeMap<PathBuf, String>) -> bool {
        self.all
            .get(model)
            .is_none_or(|listing| listing.is_old || listing.imports != imports(unsaved))
    }

    /// Ask again, in another thread. An older question that is still busy no longer counts.
    pub fn ask(&mut self, look: Look, wake: &Wake) {
        let listing = self.all.entry(look.path.clone()).or_default();
        listing.imports = imports(&look.unsaved);
        listing.is_old = false;
        let (sender, receiver) = channel();
        let (worker, wake) = (self.worker.clone(), wake.clone());
        thread::spawn(move || {
            let _ = sender.send(list_files(&worker, &look));
            wake();
        });
        listing.busy = Some(receiver);
    }

    /// Take over what is ready.
    pub fn collect(&mut self) {
        for listing in self.all.values_mut() {
            if let Some(found) = listing.busy.as_ref().and_then(|busy| busy.try_recv().ok())
            {
                listing.found = Some(found);
                listing.busy = None;
            }
        }
    }
}

/// Return a number that differs when an import differs. Python must not start for every letter
/// that somebody types.
fn imports(unsaved: &BTreeMap<PathBuf, String>) -> u64 {
    let mut hasher = DefaultHasher::new();
    for (path, text) in unsaved {
        path.hash(&mut hasher);
        let all = project::is_project(path);
        text.lines()
            .filter(|line| all || line.contains("import"))
            .for_each(|line| line.hash(&mut hasher));
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Python would start again and again while the user types a size.
    #[test]
    fn only_another_import_counts() {
        let of = |path: &str, text: &str| {
            imports(&BTreeMap::from([(PathBuf::from(path), text.to_owned())]))
        };
        let first = of("a.py", "import knob\nsize = 1");
        assert_eq!(first, of("a.py", "import knob\nsize = 25"));
        assert_ne!(first, of("a.py", "import ring\nsize = 1"));
        assert_ne!(of("proj.yml", "- ../a"), of("proj.yml", "- ../b"));
    }
}
