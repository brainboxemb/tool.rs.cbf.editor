//! Ask CBF which files a model uses. It reads them, and runs nothing.
//!
//! ---
//! architecture: [ARCH-PROJECT-FILES-01, ARCH-PYTHON-01]

use super::Problem;
use super::worker;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The model to look at, with what is open.
pub struct Look {
    pub path: PathBuf,
    /// The folders with models that this one can import, as for a run.
    pub model_path: Vec<PathBuf>,
    /// The open files that are not saved, with their text.
    pub unsaved: BTreeMap<PathBuf, String>,
    /// The open folders. A file in one of them gets the path that the user knows.
    pub folders: Vec<PathBuf>,
}

/// A file that a model uses, or the model itself.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct UsedFile {
    pub path: PathBuf,
    /// The `proj.yml` beside it.
    pub project: Option<PathBuf>,
    pub imports: Vec<Import>,
    /// Why CBF cannot read it.
    pub problem: Option<Problem>,
}

/// One import in a file.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Import {
    pub line: usize,
    pub name: String,
    pub path: Option<PathBuf>,
    /// Why there is no path.
    pub problem: Option<String>,
}

/// Return the model and every file that it uses, each once. `program` is the worker. This waits
/// for it, so call it in another thread.
pub fn list_files(program: &Path, look: &Look) -> Result<Vec<UsedFile>, String> {
    let mut command = Command::new(program);
    command
        .arg(worker::ARGUMENT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    crate::hide_console(&mut command);
    let failed = |error: &dyn std::fmt::Display| format!("Cannot list the files: {error}.");
    let mut python = command.spawn().map_err(|error| failed(&error))?;
    let unsaved = look.unsaved.iter();
    let unsaved: BTreeMap<_, _> =
        unsaved.map(|(path, text)| (path.to_string_lossy(), text)).collect();
    let job = json!({
        "list": look.path.to_string_lossy(),
        "model_path": texts(&look.model_path),
        "unsaved": unsaved,
        "folders": texts(&look.folders),
    });
    // The pipe closes here, or Python would wait for more.
    let sent = python.stdin.take().map(|mut stdin| writeln!(stdin, "{job}"));
    let output = python.wait_with_output().map_err(|error| failed(&error))?;
    if let Some(Err(error)) = sent {
        return Err(failed(&error));
    }
    #[derive(Deserialize)]
    struct Answer {
        files: Vec<UsedFile>,
    }
    let answer = serde_json::from_slice::<Answer>(&output.stdout);
    answer.map(|answer| answer.files).map_err(|_| {
        failed(&String::from_utf8_lossy(&output.stderr).trim().trim_end_matches('.'))
    })
}

fn texts(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| path.to_string_lossy().into_owned()).collect()
}
