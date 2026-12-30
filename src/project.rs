//! Read and write `proj.yml` beside a model, which says where it finds the models that it imports.
//!
//! CBF reads the file itself during a run. This is for the window and the assistants.
//!
//! ---
//! architecture: [ARCH-PROJECT-01]

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;
use yaml_edit::{Document, Sequence, YamlNode};

pub const FILE: &str = "proj.yml";

const IMPORT_PATHS: &str = "import_paths";

/// The text of a new file. It explains itself to whoever finds it in Git.
const NEW: &str = "\
# Where the model beside this file finds the models that it imports. A path starts at this file.
import_paths:
";

/// The list of folders, as it is written in the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    pub import_paths: Vec<String>,
}

impl Project {
    /// Read the project in the folder of a model. The error is for the user.
    pub fn read(folder: &Path) -> Result<Self, String> {
        read_text(folder)?.map_or_else(|| Ok(Self::default()), |text| Self::parse(&text))
    }

    fn parse(text: &str) -> Result<Self, String> {
        let mut project = Self::default();
        let Some(document) = parse(text)? else {
            return Ok(project);
        };
        let wrong =
            || format!("{FILE}: only {IMPORT_PATHS} can be here, with a list of folders.");
        for (name, value) in document.as_mapping().ok_or_else(wrong)?.iter() {
            let name = name.as_scalar().map(|name| name.as_string());
            if name.as_deref() != Some(IMPORT_PATHS) {
                return Err(wrong());
            }
            project.import_paths = match value.as_sequence() {
                Some(list) => entries(list).ok_or_else(wrong)?,
                None if value.to_string().trim().is_empty() => Vec::new(),
                None => return Err(wrong()),
            };
        }
        Ok(project)
    }

    /// Write the list to the file, and leave everything else in it as it is.
    pub fn write(&self, folder: &Path) -> Result<(), String> {
        let mut text = read_text(folder)?.unwrap_or_else(|| NEW.into());
        let document = parse(&text)?;
        let old =
            document.as_ref().and_then(|document| document.get_sequence(IMPORT_PATHS));
        if let (Some(document), Some(old)) = (document, old) {
            replace(&old, &self.import_paths);
            text = document.to_string();
        } else {
            // There is no list yet, so only comments and perhaps the name.
            let is_name = |line: &&str| line.trim_end() != format!("{IMPORT_PATHS}:");
            text = text.lines().filter(is_name).map(|line| format!("{line}\n")).collect();
            text += &format!("{IMPORT_PATHS}:\n  - x\n");
            if let Some(document) = parse(&text)?
                && let Some(list) = document.get_sequence(IMPORT_PATHS)
            {
                replace(&list, &self.import_paths);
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

    /// Return the folders that are not there.
    pub fn missing(&self, folder: &Path) -> Vec<String> {
        let entries = self.import_paths.iter();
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

/// Return the whole path of a folder in the file, without `..` in it.
fn full(folder: &Path, entry: &str) -> PathBuf {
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

    fn project(folders: &[&str]) -> Project {
        Project { import_paths: folders.iter().map(|&folder| folder.into()).collect() }
    }

    /// People write this file by hand. A mistake must be told, or a folder is missing and nobody
    /// knows why.
    #[test]
    fn a_file_is_read_or_refused_with_a_reason() {
        for (text, folders) in [
            ("", &[][..]),
            ("# later\n", &[]),
            ("import_paths:\n", &[]),
            ("import_paths: [../a, 2024]", &["../a", "2024"]),
            ("import_paths:\n  - '../a' # why\n  - b\n", &["../a", "b"]),
        ] {
            assert_eq!(Project::parse(text), Ok(project(folders)), "{text:?}");
        }
        for (text, reason) in [
            ("import_path: [a]", "only import_paths"),
            ("schema: 1\nimport_paths: []", "only import_paths"),
            ("- a", "only import_paths"),
            ("import_paths: a", "only import_paths"),
            ("import_paths: [[a]]", "only import_paths"),
            ("import_paths: [", "line 1"),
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
        let old =
            "# mine\r\nimport_paths:\r\n  # new\r\n  - 'a' # first\r\n  - b\r\n# end\r\n";
        fs::write(&file, old).unwrap();
        project(&["a", "b"]).write(place.path()).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), old);
        project(&["a", "c"]).write(place.path()).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), old.replace("- b", "- c"));
    }

    /// Every change must end in the file as it was asked, whatever was in it. An empty list and
    /// a name with a strange character are where YAML goes wrong.
    #[test]
    fn every_change_can_be_read_again() {
        let olds = [
            None,
            Some("import_paths:\n- a\n- b\n"),
            Some("import_paths: [a, b, c]"),
            Some("import_paths: []\n"),
            Some("# why\nimport_paths:\n"),
            Some("# only a comment"),
            Some(""),
        ];
        for old in olds {
            let place = tempfile::tempdir().unwrap();
            if let Some(old) = old {
                fs::write(place.path().join(FILE), old).unwrap();
            }
            for folders in [
                &["b", "a"][..],
                &["x", "D:\\my models", "it's: #1"],
                &[],
                &["c", "a", "b"],
                &["-", "x"],
            ] {
                let new = project(folders);
                assert_eq!(new.write(place.path()), Ok(()), "{old:?} {new:?}");
                assert_eq!(Project::read(place.path()), Ok(new), "{old:?}");
            }
        }
    }

    /// The workspace and the catalog are side by side, but not in the same place on every
    /// computer.
    #[test]
    fn a_path_starts_at_the_file() {
        let folder = Path::new("/work/space");
        let catalog = Path::new("/work/catalog/models");
        assert_eq!(full(folder, "../catalog/./models"), catalog);
        assert_eq!(relative(folder, catalog), "../catalog/models");
        assert_eq!(relative(folder, Path::new("/work/space/models")), "models");
        assert_eq!(relative(folder, folder), ".");
    }
}
