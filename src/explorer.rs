//! Find the models in a folder, with their titles.
//!
//! ---
//! architecture: [ARCH-EXPLORER-01]

use crate::project;
use std::fs;
use std::path::{Path, PathBuf};

/// Folders that never hold models of the user, but can be very large.
const SKIPPED: [&str; 5] = ["build", "dist", "node_modules", "target", "__pycache__"];
/// A folder inside a folder inside a folder; more is probably not a folder of models.
const DEEPEST: usize = 12;
/// A model file is small. This keeps us from reading a very large file.
const LARGEST: u64 = 1024 * 1024;

/// A model file that was found.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub title: String,
    pub path: PathBuf,
    /// The `proj.yml` beside it. Models in the same folder share it.
    pub project: Option<PathBuf>,
}

/// A folder with models in it, or in one of its folders.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub name: String,
    pub folders: Vec<Folder>,
    pub models: Vec<Model>,
}

impl Folder {
    /// Look for models in this folder. A folder that we may not read counts as empty.
    pub fn scan(path: &Path) -> Self {
        scan(path, 0)
    }

    pub fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.models.is_empty()
    }

    /// Return only the models with this text in their title or path.
    pub fn filter(&self, text: &str) -> Self {
        let text = text.trim().to_lowercase();
        self.keep(&|model| {
            let path = model.path.to_string_lossy().to_lowercase();
            path.contains(&text) || model.title.to_lowercase().contains(&text)
        })
    }

    fn keep(&self, wanted: &dyn Fn(&Model) -> bool) -> Self {
        let folders = self.folders.iter().map(|folder| folder.keep(wanted));
        Self {
            name: self.name.clone(),
            folders: folders.filter(|folder| !folder.is_empty()).collect(),
            models: self.models.iter().filter(|m| wanted(m)).cloned().collect(),
        }
    }
}

fn scan(path: &Path, depth: usize) -> Folder {
    let mut result = Folder { name: name_of(path), ..Folder::default() };
    for entry in fs::read_dir(path).into_iter().flatten().flatten() {
        let path = entry.path();
        // This does not follow links, so a link to a folder above cannot make a circle.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() && depth < DEEPEST && !is_skipped(&path) {
            add(&mut result, scan(&path, depth + 1));
        } else if kind.is_file() && path.extension().is_some_and(|ending| ending == "py") {
            result.models.extend(read_model(path));
        }
    }
    if depth > 0 {
        hide_helpers(&mut result);
    }
    result.folders.sort_by_key(|folder| folder.name.to_lowercase());
    result.models.sort_by_key(|model| model.title.to_lowercase());
    result
}

/// In `star_knob`, the model is `star_knob.py`. The files beside it are parts or older versions,
/// which others can import. Without a file with the name of the folder, all files are models.
/// This is not for the folder that the user chose, or loose models in it could disappear.
fn hide_helpers(folder: &mut Folder) {
    let is_main = |model: &Model| {
        model.path.file_stem().is_some_and(|name| name.to_string_lossy() == folder.name)
    };
    if folder.models.iter().any(is_main) {
        folder.models.retain(is_main);
    }
}

/// Add a folder. In the catalog every model has a folder of its own, and then the folder
/// says nothing that the title does not say, so only the model is shown.
fn add(parent: &mut Folder, mut folder: Folder) {
    if folder.folders.is_empty() && folder.models.len() == 1 {
        parent.models.append(&mut folder.models);
    } else if !folder.is_empty() {
        parent.folders.push(folder);
    }
}

fn is_skipped(path: &Path) -> bool {
    let name = name_of(path);
    // A Python environment can have any name, but it always has this file.
    name.starts_with('.') || SKIPPED.contains(&&*name) || path.join("pyvenv.cfg").exists()
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

fn read_model(path: PathBuf) -> Option<Model> {
    if fs::metadata(&path).ok()?.len() > LARGEST {
        return None;
    }
    let text = fs::read_to_string(&path).ok()?;
    let project = project::beside(&path);
    let is_model = names_model(&text)
        && (imports_cbf(&text) || project.is_some() || has_folder_name(&path));
    is_model.then(|| Model {
        title: title(&text).unwrap_or_else(|| name_of(&path)),
        project,
        path,
    })
}

/// A variant can import only the file with the shape, and that one imports CBF. So this alone
/// does not decide what a model is.
fn imports_cbf(text: &str) -> bool {
    text.lines().any(|line| line.starts_with("from cbf") || line.starts_with("import cbf"))
}

/// A model file names its final shape `model`, as `model = ...` or `with ... as model:`. A line
/// that is indented is in a function or a block, and does not count.
fn names_model(text: &str) -> bool {
    text.lines().any(|line| {
        let rest = line.strip_prefix("model").unwrap_or_default().trim_start();
        rest.starts_with(':')
            || (rest.starts_with('=') && !rest.starts_with("=="))
            || names_model_in_with(line)
    })
}

/// The `with` can be on a line above, and then this one starts with the closing bracket.
fn names_model_in_with(line: &str) -> bool {
    (line.starts_with("with ") || line.starts_with(')'))
        && line
            .split(" as model")
            .skip(1)
            .any(|rest| rest.trim_start().starts_with([':', ',']))
}

/// Whether this is a file such as `star_knob/star_knob.py`.
fn has_folder_name(path: &Path) -> bool {
    path.parent().and_then(Path::file_name) == path.file_stem()
}

/// Return the `title` of the header, or else the first line of the text above the model.
fn title(text: &str) -> Option<String> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let quotes = ["\"\"\"", "'''"].into_iter().find(|q| text.starts_with(q))?;
    let (docstring, _) = text[quotes.len()..].split_once(quotes)?;
    let mut parts = docstring.splitn(2, "\n---");
    let first = parts.next()?.trim().lines().next().unwrap_or_default();
    let header = parts.next().unwrap_or_default();
    let named = header.lines().find_map(|line| line.strip_prefix("title:"));
    let title = named.unwrap_or(first.trim_end_matches('.'));
    let title = title.trim().trim_matches(['"', '\'']);
    (!title.is_empty()).then(|| title.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLATE: &str =
        "\"\"\"A plate.\n\"\"\"\nfrom cbf import Box\nmodel = Box(1, 2, 3)\n";

    fn write(folder: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }

    fn titles(folder: &Folder) -> Vec<&str> {
        folder.models.iter().map(|model| model.title.as_str()).collect()
    }

    /// A folder also holds tests and tools. Only files that give a shape are shown, so that a
    /// click on a line in the explorer always gives something to run.
    #[test]
    fn only_models_are_found() {
        let place = tempfile::tempdir().unwrap();
        write(
            place.path(),
            &[
                ("a.py", PLATE),
                ("b.py", "import cbf\nmodel: cbf.Solid = cbf.Box(1, 2, 3)"),
                (
                    "with.py",
                    "from cbf import Component\nwith Component(\"C\") as model:  # c\n",
                ),
                (
                    "long.py",
                    "from cbf import Component\nwith Component(\n    \"D\",\n) as model:\n",
                ),
                (
                    "inside.py",
                    "from cbf import Component\ndef f():\n    with Component(\"E\") as model:\n",
                ),
                (
                    "models.py",
                    "from cbf import Component\nwith Component(\"F\") as models:\n",
                ),
                ("list.py", "from cbf import Box\nmodels = [Box(1, 2, 3)]"),
                ("compare.py", "from cbf import Box\nmodel == 3"),
                ("number.py", "model = 3"),
            ],
        );
        assert_eq!(
            titles(&Folder::scan(place.path())),
            ["A plate", "b.py", "long.py", "with.py"]
        );
    }

    /// A variant imports the file with the shape, and not CBF. It was left out without a word.
    #[test]
    fn a_model_can_use_cbf_through_another_file() {
        const VARIANT: &str = "from hook import Hook\nmodel = Hook(tube=\"rail\")\n";
        let place = tempfile::tempdir().unwrap();
        write(
            place.path(),
            &[
                ("hook_rail/hook_rail.py", VARIANT),
                ("hook_rail/proj.yml", "import_paths:\n  - ../hook\n"),
                ("named/named.py", VARIANT),
                ("other/variant.py", VARIANT),
                ("other/proj.yml", "import_paths:\n  - ../hook\n"),
                ("tests/test_hook.py", VARIANT),
                ("shape/shape.py", "from hook import Hook\n"),
            ],
        );
        let found = Folder::scan(place.path());
        assert_eq!(titles(&found), ["hook_rail.py", "named.py", "variant.py"]);
    }

    /// The catalog gives a model a title in its header. The examples of CBF only have a
    /// sentence. A file without any text is shown by its name.
    #[test]
    fn a_title_comes_from_the_header_or_the_first_sentence() {
        let header = "\"\"\"A hook with a slope.\n\nMore.\n\n---\ntitle: Wall hook\nsource: x\n\"\"\"";
        assert_eq!(title(header).as_deref(), Some("Wall hook"));
        assert_eq!(title(PLATE).as_deref(), Some("A plate"));
        assert_eq!(title("from cbf import Box"), None);
        assert_eq!(title("\"\"\"\"\"\""), None);
    }

    /// A model can have helpers beside it, which are models too. In the explorer they would hide
    /// the one that matters. A loose file must stay, or a quick try is suddenly gone.
    #[test]
    fn the_model_has_the_name_of_its_folder() {
        let place = tempfile::tempdir().unwrap();
        // The folder that is open has a file with its own name, and still shows the others.
        let root = place.path().join("models");
        write(
            &root,
            &[
                ("models.py", PLATE),
                ("try.py", PLATE),
                ("star_knob/star_knob.py", PLATE),
                ("star_knob/detailed.py", PLATE),
                ("clamps/left.py", PLATE),
                ("clamps/right.py", PLATE),
            ],
        );
        let found = Folder::scan(&root);
        let names = |folder: &Folder| {
            let mut names: Vec<_> =
                folder.models.iter().map(|model| name_of(&model.path)).collect();
            names.sort();
            names
        };
        assert_eq!(names(&found), ["models.py", "star_knob.py", "try.py"]);
        assert_eq!(names(&found.folders[0]), ["left.py", "right.py"]);
    }

    /// The tree shows folders with several models. A folder with only one model disappears,
    /// and so do the folders of Git, Python and build tools.
    #[test]
    fn the_tree_has_no_needless_folders() {
        let place = tempfile::tempdir().unwrap();
        write(
            place.path(),
            &[
                ("models/hook/model.py", PLATE),
                ("models/knob/model.py", PLATE),
                ("models/knob/README.md", "text"),
                ("tests/test_models.py", "model = 3"),
                (".git/model.py", PLATE),
                ("env/pyvenv.cfg", ""),
                ("env/lib/model.py", PLATE),
                ("build/model.py", PLATE),
            ],
        );
        let found = Folder::scan(place.path());
        assert!(found.models.is_empty());
        assert_eq!(found.folders.len(), 1);
        assert_eq!(found.folders[0].name, "models");
        assert_eq!(found.folders[0].models.len(), 2);
        assert_eq!(found.filter("KNOB ").folders[0].models.len(), 1);
        assert!(found.filter("nothing").is_empty());
    }
}
