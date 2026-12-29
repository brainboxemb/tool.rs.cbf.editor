//! Find the SolidCraft that is open on this computer.
//!
//! SolidCraft writes its port in `current.port`, and a secret for that port in a file next
//! to it. Its own documentation describes this in `docs/control-protocol.md`.
//!
//! ---
//! architecture: [ARCH-SOLIDCRAFT-01]

use super::connection::Connection;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs};

const NOT_OPEN: &str = "No open SolidCraft found. Start SolidCraft, and check that \
     Preferences > Assistant > Agents through MCP is on.";

/// Connect to the SolidCraft that was opened last.
pub fn connect() -> Result<Connection, String> {
    let folder = folder(|name| env::var_os(name)).ok_or(NOT_OPEN)?;
    let (port, token) = read(&folder)?;
    // The file can be old: a SolidCraft that crashed does not remove it.
    Connection::open(port, token).map_err(|_| NOT_OPEN.into())
}

fn folder(variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let get = |name| variable(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if let Some(folder) = get("SOLIDCRAFT_CONTROL_DIR") {
        return Some(folder);
    }
    if cfg!(windows) {
        Some(get("LOCALAPPDATA")?.join("SolidCraft/control"))
    } else if cfg!(target_os = "macos") {
        Some(get("HOME")?.join("Library/Application Support/SolidCraft/control"))
    } else {
        let data =
            get("XDG_DATA_HOME").or_else(|| Some(get("HOME")?.join(".local/share")))?;
        Some(data.join("solidcraft/control"))
    }
}

fn read(folder: &Path) -> Result<(u16, String), String> {
    let port = fs::read_to_string(folder.join("current.port")).map_err(|_| NOT_OPEN)?;
    let port = port.trim().parse::<u16>().map_err(|_| NOT_OPEN)?;
    let file = folder.join(format!("{port}.token"));
    let token = fs::read_to_string(&file)
        .map_err(|error| format!("Cannot read {}: {error}.", file.display()))?;
    Ok((port, token.trim().into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The folder of SolidCraft differs per system, and one variable can replace it.
    #[test]
    fn the_variable_of_solidcraft_goes_first() {
        let both = |name: &str| Some(OsString::from(format!("/{name}")));
        assert_eq!(folder(both), Some("/SOLIDCRAFT_CONTROL_DIR".into()));
        let usual = folder(|name| both(name).filter(|_| name != "SOLIDCRAFT_CONTROL_DIR"));
        assert!(usual.unwrap().ends_with("control"));
        assert_eq!(folder(|_| None), None);
    }

    /// The port and the secret come from two files. Without the first one, the message must
    /// tell the user what to do, because this is what happens when SolidCraft is closed.
    #[test]
    fn a_closed_solidcraft_gives_advice() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(read(folder.path()), Err(NOT_OPEN.into()));
        fs::write(folder.path().join("current.port"), "27878\n").unwrap();
        assert!(read(folder.path()).unwrap_err().contains("27878.token"));
        fs::write(folder.path().join("27878.token"), "secret\n").unwrap();
        assert_eq!(read(folder.path()), Ok((27878, "secret".into())));
    }
}
