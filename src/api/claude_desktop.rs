//! Add this program to the MCP servers of Claude Desktop, or take it out again.
//!
//! This only happens when the user asks for it. Everything else in that file stays.
//!
//! ---
//! architecture: [ARCH-MCP-01]

use super::mcp;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

const FILE: &str = "claude_desktop_config.json";
const SERVERS: &str = "mcpServers";
const NAME: &str = "cbf-remote";

/// Return the folders with settings of Claude Desktop on this computer. Windows can have two: the
/// one of the installer, and the one of the app package.
pub fn folders() -> Vec<PathBuf> {
    find(|name| env::var_os(name))
}

fn find(variable: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let get = |name| variable(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let mut folders = Vec::new();
    if cfg!(windows) {
        folders.extend(get("APPDATA").map(|folder| folder.join("Claude")));
        let packages = get("LOCALAPPDATA").map(|folder| folder.join("Packages"));
        let packages = packages.and_then(|folder| fs::read_dir(folder).ok());
        for package in packages.into_iter().flatten().flatten() {
            if package.file_name().to_string_lossy().starts_with("Claude_") {
                folders.push(package.path().join("LocalCache/Roaming/Claude"));
            }
        }
    } else if cfg!(target_os = "macos") {
        let home = get("HOME");
        folders.extend(home.map(|home| home.join("Library/Application Support/Claude")));
    } else {
        let config = get("XDG_CONFIG_HOME").or_else(|| Some(get("HOME")?.join(".config")));
        folders.extend(config.map(|folder| folder.join("Claude")));
    }
    folders.retain(|folder| folder.is_dir());
    folders
}

/// Say whether Claude Desktop starts this program, at the place where it is now.
pub fn has(folders: &[PathBuf], program: &Path) -> bool {
    let has = |folder: &PathBuf| {
        read(&folder.join(FILE)).is_ok_and(|all| all[SERVERS][NAME] == entry(program))
    };
    !folders.is_empty() && folders.iter().all(has)
}

/// Add this program, or take it out.
pub fn set(folders: &[PathBuf], program: &Path, wanted: bool) -> Result<(), String> {
    for folder in folders {
        let file = folder.join(FILE);
        change(&file, program, wanted)
            .map_err(|error| format!("Cannot change {}: {error}.", file.display()))?;
    }
    Ok(())
}

fn entry(program: &Path) -> Value {
    json!({"command": program.to_string_lossy(), "args": [mcp::ARGUMENT]})
}

fn change(file: &Path, program: &Path, wanted: bool) -> io::Result<()> {
    let mut all = read(file)?;
    let strange = || io::Error::other("it has another form than we know");
    let fields = all.as_object_mut().ok_or_else(strange)?;
    if wanted {
        let servers = fields.entry(SERVERS).or_insert_with(|| json!({}));
        let servers = servers.as_object_mut().ok_or_else(strange)?;
        servers.insert(NAME.into(), entry(program));
    } else {
        let servers = fields.get_mut(SERVERS).and_then(Value::as_object_mut);
        if servers.and_then(|servers| servers.shift_remove(NAME)).is_none() {
            return Ok(());
        }
    }
    // First write another file, so that a problem halfway cannot damage the settings.
    let new = file.with_extension("json.cbf-remote");
    fs::write(&new, format!("{all:#}\n"))?;
    fs::rename(&new, file)
}

/// Read the settings. Without a file there are none yet.
fn read(file: &Path) -> io::Result<Value> {
    match fs::read_to_string(file) {
        Ok(text) if text.trim().is_empty() => Ok(json!({})),
        Ok(text) => Ok(serde_json::from_str(text.trim_start_matches('\u{feff}'))?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(json!({})),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user can have other servers and settings there. Adding ours and taking it out again
    /// must leave those exactly as they were, also in the same order.
    #[test]
    fn other_settings_stay() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let old = "{\n  \"z\": 1,\n  \"mcpServers\": {\n    \"solidcraft\": {\n      \"command\": \"s\"\n    }\n  },\n  \"a\": true\n}\n";
        fs::write(&file, old).unwrap();
        let folders = [folder.path().to_owned()];
        let program = Path::new("/here/cbf-remote");
        assert!(!has(&folders, program));
        set(&folders, program, true).unwrap();
        assert!(has(&folders, program));
        assert!(!has(&folders, Path::new("/moved/cbf-remote")));
        let all = read(&file).unwrap();
        assert_eq!(all[SERVERS][NAME]["args"], json!(["--mcp"]));
        assert_eq!(all[SERVERS]["solidcraft"]["command"], "s");
        set(&folders, program, false).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), old);
    }

    /// When we cannot read the settings, writing would throw them away.
    #[test]
    fn settings_that_we_cannot_read_stay() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        for text in ["{ not json", "[]", "{\"mcpServers\": 1}"] {
            fs::write(&file, text).unwrap();
            let folders = [folder.path().to_owned()];
            assert!(set(&folders, Path::new("x"), true).is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), text);
        }
    }
}
