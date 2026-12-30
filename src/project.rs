//! Read and write `proj.yml`, which says where the models of a folder are.
//!
//! A folder without this file is a project too: all its models are shown, and nothing outside it
//! can be imported.
//!
//! ---
//! architecture: [ARCH-PROJECT-01]

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;
use yaml_edit::{Document, Sequence, YamlNode};

pub const FILE: &str = "proj.yml";

/// The most folders in a list. Every run looks through all of them.
pub const MOST_FOLDERS: usize = 5;

const MODEL_FOLDERS: &str = "model_folders";
const IMPORT_PATHS: &str = "import_paths";

/// The text of a new file. It explains itself to whoever finds it in Git.
const NEW: &str = "\
# Where CBF Editor finds models. A path starts at this file. A list has at most 5 folders.
# When two folders have a model with the same name, an import gets the first one.

# Your own models. You see them in the explorer, to open and change them.
model_folders:
  - .

# Models that yours only use, such as a catalog. You do not see them in the explorer.
# With ../catalog.cad.cbf/models here, a model of yours can say: import star_knob
import_paths: []
";

/// The two lists of folders, as they are written in the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub model_folders: Vec<String>,
    pub import_paths: Vec<String>,
}

impl Default for Project {
    fn default() -> Self {
        Self { model_folders: vec![".".into()], import_paths: Vec::new() }
    }
}

impl Project {
    /// Read the project of a folder. The error is for the user.
    pub fn read(folder: &Path) -> Result<Self, String> {
        match read_text(folder)? {
            Some(text) => Self::parse(&text),
            None => Ok(Self::default()),
        }
    }

    fn parse(text: &str) -> Result<Self, String> {
        let mut project = Self::default();
        let Some(document) = parse(text)? else {
            return Ok(project);
        };
        let mapping = document.as_mapping();
        let mapping = mapping.ok_or_else(|| {
            format!("{FILE}: write a name and a list, such as {MODEL_FOLDERS}: [models].")
        })?;
        for (name, value) in mapping.iter() {
            let name = name.as_scalar().map(|name| name.as_string()).unwrap_or_default();
            let list = match name.as_str() {
                MODEL_FOLDERS => &mut project.model_folders,
                IMPORT_PATHS => &mut project.import_paths,
                _ => {
                    return Err(format!(
                        "{FILE}: {name} is unknown. Use {MODEL_FOLDERS} and {IMPORT_PATHS}."
                    ));
                }
            };
            let folders = value.as_sequence().and_then(entries);
            *list = folders.ok_or_else(|| {
                format!("{FILE}: {name} must be a list of folders, such as [models].")
            })?;
            check_length(&name, list)?;
        }
        Ok(project)
    }

    /// Write the lists to the file, and leave everything else in it as it is.
    pub fn write(&self, folder: &Path) -> Result<(), String> {
        check_length(MODEL_FOLDERS, &self.model_folders)?;
        check_length(IMPORT_PATHS, &self.import_paths)?;
        let mut text = read_text(folder)?.unwrap_or_else(|| NEW.into());
        for (name, list) in
            [(MODEL_FOLDERS, &self.model_folders), (IMPORT_PATHS, &self.import_paths)]
        {
            let document = parse(&text)?;
            let old = document.as_ref().and_then(|document| document.get_sequence(name));
            if let (Some(document), Some(old)) = (document, old) {
                replace(&old, list);
                text = document.to_string();
            } else if !list.is_empty() {
                text = text.trim_end().to_owned() + &format!("\n\n{name}: []\n");
                let document = parse(&text)?.ok_or("There is no text to change.")?;
                if let Some(new) = document.get_sequence(name) {
                    replace(&new, list);
                }
                text = document.to_string();
            }
        }
        // People can write YAML in many ways. Never leave a file that says something else.
        if Self::parse(&text).as_ref() != Ok(self) {
            return Err(format!(
                "{FILE} is written in a way that we cannot change. Change it in another editor."
            ));
        }
        fs::write(folder.join(FILE), text)
            .map_err(|error| format!("Cannot save {FILE}: {error}."))
    }

    /// Return this list with other folders in it. A new one must be there. One of the old list
    /// can be away for a while, and that must not stop a change of the others.
    pub fn choose(
        folder: &Path,
        old: &[String],
        new: Vec<String>,
    ) -> Result<Vec<String>, String> {
        let mut list = Vec::new();
        for entry in new {
            let entry = if old.contains(&entry) {
                entry
            } else {
                let path = full(folder, &entry);
                if !path.is_dir() {
                    return Err(format!("There is no folder {}.", path.display()));
                }
                relative(folder, &path)
            };
            if !list.contains(&entry) {
                list.push(entry);
            }
        }
        Ok(list)
    }

    /// Return the folders in which a model can find another one. The first that has it wins.
    pub fn model_path(&self, folder: &Path) -> Vec<PathBuf> {
        let entries = self.model_folders.iter().chain(&self.import_paths);
        entries.map(|entry| full(folder, entry)).collect()
    }

    /// Return the folders that are not there.
    pub fn missing(&self, folder: &Path) -> Vec<String> {
        let entries = self.model_folders.iter().chain(&self.import_paths);
        entries.filter(|entry| !full(folder, entry).is_dir()).cloned().collect()
    }
}

/// Return the text of the file, or nothing when there is no file.
fn read_text(folder: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(folder.join(FILE)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Cannot read {FILE}: {error}.")),
    }
}

/// Read the text, or return nothing when there are only comments in it.
fn parse(text: &str) -> Result<Option<Document>, String> {
    let is_text = |line: &str| !line.is_empty() && !line.starts_with('#');
    if !text.lines().map(str::trim).any(is_text) {
        return Ok(None);
    }
    let document = Document::from_str(text);
    document.map(Some).map_err(|error| format!("{FILE}: {error}"))
}

/// Return the folders in a list, or nothing when something else is in it.
fn entries(list: &Sequence) -> Option<Vec<String>> {
    let text = |one: YamlNode| one.as_scalar().map(|one| one.as_string());
    list.values().map(text).collect()
}

fn check_length(name: &str, list: &[String]) -> Result<(), String> {
    if list.len() > MOST_FOLDERS {
        return Err(format!("{FILE}: {name} can have at most {MOST_FOLDERS} folders."));
    }
    Ok(())
}

/// Put other folders in a list. A folder that stays in its place keeps the comment beside it.
fn replace(list: &Sequence, new: &[String]) {
    let mut old = entries(list).unwrap_or_default();
    for index in (0..old.len()).rev().filter(|&index| !new.contains(&old[index])) {
        list.remove(index);
    }
    old.retain(|entry| new.contains(entry));
    for (index, entry) in new.iter().enumerate() {
        if old.get(index) == Some(entry) {
            continue;
        }
        if let Some(place) = old.iter().position(|one| one == entry) {
            old.remove(place);
            list.remove(place);
        }
        old.insert(index, entry.clone());
        if index < list.len() {
            list.insert(index, entry.as_str());
        } else {
            list.push(entry.as_str());
        }
    }
}

/// Return the whole path of a folder in the file, without `..` in it. Otherwise one file could
/// be open twice, under two names.
pub fn full(folder: &Path, entry: &str) -> PathBuf {
    let mut path = PathBuf::new();
    for part in folder.join(entry).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                path.pop();
            }
            _ => path.push(part),
        }
    }
    path
}

/// Write a path so that it also works on another computer, with the same folders side by side.
/// On another drive that is not possible, and then the whole path stays.
fn relative(folder: &Path, path: &Path) -> String {
    let base = full(folder, "");
    let same = base.components().zip(path.components()).take_while(|(a, b)| a == b).count();
    if same == 0 {
        return path.to_string_lossy().into_owned();
    }
    let up = base.components().skip(same).map(|_| "..".into());
    let down = path.components().skip(same);
    let down = down.map(|part| part.as_os_str().to_string_lossy());
    let parts: Vec<_> = up.chain(down).collect();
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists(models: &[&str], import_paths: &[&str]) -> Project {
        let list = |entries: &[&str]| entries.iter().map(|&entry| entry.into()).collect();
        Project { model_folders: list(models), import_paths: list(import_paths) }
    }

    /// People write this file by hand. What they leave out has a good value, and a mistake must
    /// be told, or a folder is missing and nobody knows why.
    #[test]
    fn a_file_is_read_or_refused_with_a_reason() {
        assert_eq!(Project::parse("").unwrap(), lists(&["."], &[]));
        assert_eq!(Project::parse("# later\n").unwrap(), lists(&["."], &[]));
        assert_eq!(Project::parse("model_folders: [2024]").unwrap(), lists(&["2024"], &[]));
        let both = "model_folders:\n  - 'a'\n  - b\nimport_paths: ['../c']\n";
        assert_eq!(Project::parse(both).unwrap(), lists(&["a", "b"], &["../c"]));
        for (text, reason) in [
            ("models: [a]", "models is unknown"),
            ("- a", "a name and a list"),
            ("model_folders: a", "must be a list"),
            ("model_folders: [[a]]", "must be a list"),
            ("model_folders: [1, 2, 3, 4, 5, 6]", "at most 5"),
            ("model_folders: [", "line 1"),
        ] {
            let problem = Project::parse(text).unwrap_err();
            assert!(problem.contains(reason), "{problem}");
        }
    }

    /// The file is in Git. A click in the window must not remove the comments in it, or change
    /// lines that have nothing to do with it.
    #[test]
    fn a_change_keeps_the_rest_of_the_file() {
        let place = tempfile::tempdir().unwrap();
        let file = place.path().join(FILE);
        let old = "# mine\r\nmodel_folders:\r\n  # new\r\n  - 'a' # first\r\n\r\nimport_paths: ['b', 'c'] # old\r\n";
        fs::write(&file, old).unwrap();
        lists(&["a"], &["b", "c"]).write(place.path()).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), old);
        lists(&["a", "d"], &["c"]).write(place.path()).unwrap();
        let new = "# mine\r\nmodel_folders:\r\n  # new\r\n  - 'a' # first\r\n  - d\r\n\r\nimport_paths: ['c'] # old\r\n";
        assert_eq!(fs::read_to_string(&file).unwrap(), new);
    }

    /// Every change must end in the file as it was asked, whatever was in it. An empty list and
    /// a name with a strange character are where YAML goes wrong.
    #[test]
    fn every_change_can_be_read_again() {
        let place = tempfile::tempdir().unwrap();
        let olds = [
            "model_folders:\n- a\n- b\n",
            "model_folders: [a, b, c]\nimport_paths:\n  - x\n",
            "import_paths: []",
            "# only a comment\n",
            "",
        ];
        for old in olds {
            fs::write(place.path().join(FILE), old).unwrap();
            for (models, import_paths) in [
                (&["b", "a"][..], &["../x"][..]),
                (&[], &["x", "D:\\my models", "it's: #1"]),
                (&["c", "a", "b"], &[]),
                (&["."], &["-", "x"]),
            ] {
                let project = lists(models, import_paths);
                assert_eq!(project.write(place.path()), Ok(()), "{old:?} {project:?}");
                assert_eq!(Project::read(place.path()), Ok(project), "{old:?}");
            }
        }
    }

    /// A new file must be readable for us and explain itself to others.
    #[test]
    fn a_new_file_explains_itself() {
        let place = tempfile::tempdir().unwrap();
        let project = lists(&["."], &["../catalog/models"]);
        project.write(place.path()).unwrap();
        assert_eq!(Project::read(place.path()), Ok(project));
        let text = fs::read_to_string(place.path().join(FILE)).unwrap();
        assert!(text.starts_with("# Where") && text.contains("import_paths: [../"));
    }

    /// The workspace and the catalog are side by side, but not in the same place on every
    /// computer.
    #[test]
    fn a_path_starts_at_the_file() {
        let folder = Path::new("/work/space");
        assert_eq!(full(folder, "../catalog/./models"), Path::new("/work/catalog/models"));
        assert_eq!(
            relative(folder, Path::new("/work/catalog/models")),
            "../catalog/models"
        );
        assert_eq!(relative(folder, Path::new("/work/space/models")), "models");
        assert_eq!(relative(folder, folder), ".");
    }
}
