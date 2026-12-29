//! Find `mitcad-cli`, and the MitCAD that is open on this computer.
//!
//! MitCAD installs `mitcad-cli` next to its window program. It knows which windows are open.
//!
//! ---
//! architecture: [ARCH-MITCAD-01]

use serde_json::Value;
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NAME: &str = if cfg!(windows) { "mitcad-cli.exe" } else { "mitcad-cli" };
/// CBF uses the same variable to find the program.
const VARIABLE: &str = "CBF_MITCAD_CLI";

/// Return where `mitcad-cli` is. When we find nothing, the system looks for it.
pub fn program() -> PathBuf {
    choose(|name| env::var_os(name), &|path| path.is_file())
}

fn choose(
    variable: impl Fn(&str) -> Option<OsString>,
    exists: &dyn Fn(&Path) -> bool,
) -> PathBuf {
    if let Some(path) = variable(VARIABLE) {
        return path.into();
    }
    // The installer offers these two places, for one user and for everybody.
    let places = [("LOCALAPPDATA", "Programs/Mitcad/bin"), ("ProgramFiles", "Mitcad/bin")];
    let mut found = places.iter().filter_map(|(start, folder)| {
        let path = PathBuf::from(variable(start)?).join(folder).join(NAME);
        exists(&path).then_some(path)
    });
    found.next().unwrap_or_else(|| NAME.into())
}

/// Give advice when there is no open MitCAD. Asking first gives a better message than a
/// command that fails later.
pub fn check_open(program: &Path) -> Result<(), String> {
    let mut command = command(program);
    command.args(["mcp", "--list-instances"]);
    let answer = command.stdin(Stdio::null()).output().map_err(|error| {
        format!(
            "Cannot start {}: {error}. Install MitCAD, or set {VARIABLE} to the place of \
             mitcad-cli.",
            program.display()
        )
    })?;
    if is_open(&answer.stdout) {
        Ok(())
    } else {
        Err("No open MitCAD found. Start MitCAD first.".into())
    }
}

fn is_open(answer: &[u8]) -> bool {
    let answer: Value = serde_json::from_slice(answer).unwrap_or_default();
    let windows = answer["instances"].as_array();
    windows.is_some_and(|windows| !windows.is_empty())
}

/// Prepare to start a program without a black window on Windows.
pub fn command(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    crate::hide_console(&mut command);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Most users never set a variable, so the usual places of the installer must work. When
    /// somebody does set it, that choice goes first.
    #[test]
    fn the_program_is_found_where_the_installer_puts_it() {
        let folders =
            |name: &str| (name != VARIABLE).then(|| OsString::from(format!("/{name}")));
        let for_all = Path::new("/ProgramFiles/Mitcad/bin").join(NAME);
        assert_eq!(choose(folders, &|_| false), Path::new(NAME));
        assert_eq!(choose(folders, &|path| path == for_all), for_all);
        let chosen = |_: &str| Some(OsString::from("/mine"));
        assert_eq!(choose(chosen, &|_| true), Path::new("/mine"));
    }

    /// An empty list, or no answer at all, means that there is nothing to build in.
    #[test]
    fn an_empty_list_means_that_mitcad_is_closed() {
        assert!(is_open(b"{\"instances\":[{\"pid\":1}]}"));
        assert!(!is_open(b"{\"instances\":[]}"));
        assert!(!is_open(b""));
    }
}
