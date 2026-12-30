//! Make `proj.yml` beside a model, which says where it finds the models that it imports.
//!
//! The user writes this file as text, and CBF reads it during a run. So here is only what is needed
//! to start one.
//!
//! ---
//! architecture: [ARCH-PROJECT-01]

use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

pub const FILE: &str = "proj.yml";

/// The text of a new file, before the examples.
const NEW: &str = "\
# Where the model beside this file finds the models that it imports.
# Each line is a folder. A path starts at this file, and .. is the folder above it.
# Remove the # of an example to use it.
import_paths:
";

/// Whether this is a file with folders, and not a model.
pub fn is_project(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == FILE)
}

/// Return the file beside this model, when it is there.
pub fn beside(model: &Path) -> Option<PathBuf> {
    Some(model.with_file_name(FILE)).filter(|path| path.is_file())
}

/// Make the file beside this model, or leave the one that is there. The examples in it are the
/// open folders, because counting the `..` by hand goes wrong easily.
pub fn make(model: &Path, folders: &[PathBuf]) -> io::Result<PathBuf> {
    let path = model.with_file_name(FILE);
    let own = path.parent().unwrap_or(Path::new(""));
    let others = folders.iter().filter(|folder| !model.starts_with(folder));
    let mut examples: Vec<_> = others.map(|folder| relative(own, folder)).collect();
    if examples.is_empty() {
        examples.push("../../../catalog.cad.cbf/models".into());
    }
    let mut text = NEW.to_owned();
    for example in examples {
        text += &format!("  # - {}\n", quote(&example));
    }
    match std::fs::File::create_new(&path) {
        Ok(mut file) => file.write_all(text.as_bytes())?,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    Ok(path)
}

/// Write a path so that it also works on another computer, with the same folders side by side.
/// On another drive that is not possible, and then the whole path stays.
fn relative(folder: &Path, path: &Path) -> String {
    let same = folder.components().zip(path.components()).take_while(|(a, b)| a == b);
    let same = same.count();
    if same == 0 {
        return path.to_string_lossy().into_owned();
    }
    let up = folder.components().skip(same).map(|_| "..".into());
    let down = path.components().skip(same);
    let down = down.map(|part| part.as_os_str().to_string_lossy());
    up.chain(down).collect::<Vec<_>>().join("/")
}

/// Put quotes around a path that YAML reads in another way.
fn quote(path: &str) -> String {
    if path.contains(" #") || path.contains(": ") {
        format!("'{}'", path.replace('\'', "''"))
    } else {
        path.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The workspace and the catalog are side by side, but not in the same place on every
    /// computer.
    #[test]
    fn a_path_starts_at_the_file() {
        let folder = Path::new("/work/space/models/plate");
        let path = |path| relative(folder, Path::new(path));
        assert_eq!(path("/work/catalog/models"), "../../../catalog/models");
        assert_eq!(path("/work/space/models"), "..");
    }
}
