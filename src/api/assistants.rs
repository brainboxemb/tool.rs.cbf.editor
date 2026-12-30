//! Find the AI assistants on this computer, and add this program to their MCP servers.
//!
//! A file only changes when the user asks for it. Everything else in it stays, and the old file is
//! kept beside it.
//!
//! ---
//! architecture: [ARCH-MCP-01]

use super::mcp;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs, io};
use toml_edit::{Array, DocumentMut, Item, Table, value};

const NAME: &str = "cbf-editor";

/// How the settings of an assistant look.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    ClaudeDesktop,
    ClaudeCode,
    Copilot,
    VsCode,
    Codex,
}

/// An assistant that is on this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Assistant {
    pub name: &'static str,
    /// The file with its settings. It does not always exist yet.
    pub file: PathBuf,
    form: Form,
}

/// Whether an assistant starts this program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Connected,
    NotConnected,
    /// It starts this program from another place, for example an older version.
    OtherPlace,
}

/// Look for assistants, by the folders that they make.
pub fn find() -> Vec<Assistant> {
    find_with(|name| env::var_os(name))
}

fn find_with(variable: impl Fn(&str) -> Option<OsString>) -> Vec<Assistant> {
    let get = |name| variable(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let home = get(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let settings = if cfg!(windows) {
        get("APPDATA")
    } else if cfg!(target_os = "macos") {
        home.as_ref().map(|home| home.join("Library/Application Support"))
    } else {
        get("XDG_CONFIG_HOME").or_else(|| Some(home.as_ref()?.join(".config")))
    };
    let mut found = Vec::new();
    let mut add = |name, form, is_there: bool, file: PathBuf| {
        if is_there {
            found.push(Assistant { name, file, form });
        }
    };
    let mut claude = Vec::from_iter(settings.as_ref().map(|folder| folder.join("Claude")));
    // Windows can also have Claude Desktop as an app package, with a folder of its own.
    let packages = get("LOCALAPPDATA").map(|folder| folder.join("Packages"));
    let packages = packages.and_then(|folder| fs::read_dir(folder).ok());
    for package in packages.into_iter().flatten().flatten() {
        if package.file_name().to_string_lossy().starts_with("Claude_") {
            claude.push(package.path().join("LocalCache/Roaming/Claude"));
        }
    }
    for folder in claude {
        let file = folder.join("claude_desktop_config.json");
        add("Claude Desktop", Form::ClaudeDesktop, folder.is_dir(), file);
    }
    if let Some(home) = home {
        let file = home.join(".claude.json");
        let is_there = file.is_file() || home.join(".claude").is_dir();
        add("Claude Code", Form::ClaudeCode, is_there, file);
        let folder = home.join(".codex");
        add("Codex", Form::Codex, folder.is_dir(), folder.join("config.toml"));
        let folder = home.join(".copilot");
        add("Copilot CLI", Form::Copilot, folder.is_dir(), folder.join("mcp-config.json"));
    }
    if let Some(folder) = settings.map(|folder| folder.join("Code/User")) {
        add("VS Code", Form::VsCode, folder.is_dir(), folder.join("mcp.json"));
    }
    found
}

/// The settings that most assistants understand, to copy by hand.
pub fn example(program: &Path) -> String {
    let entry = Form::ClaudeDesktop.entry(program);
    format!("{:#}", json!({"mcpServers": {NAME: entry}}))
}

impl Form {
    fn servers(self) -> &'static str {
        match self {
            Self::VsCode => "servers",
            Self::Codex => "mcp_servers",
            _ => "mcpServers",
        }
    }

    fn entry(self, program: &Path) -> Value {
        let mut entry =
            json!({"command": program.to_string_lossy(), "args": [mcp::ARGUMENT]});
        match self {
            Self::ClaudeDesktop | Self::Codex => {}
            Self::ClaudeCode | Self::VsCode => entry["type"] = "stdio".into(),
            Self::Copilot => {
                entry["type"] = "local".into();
                entry["tools"] = json!(["*"]);
            }
        }
        entry
    }
}

impl Assistant {
    /// Claude Desktop, with its settings in this file.
    pub fn claude_desktop(file: PathBuf) -> Self {
        Self { name: "Claude Desktop", file, form: Form::ClaudeDesktop }
    }

    pub fn state(&self, program: &Path) -> State {
        let command = read(&self.file).ok().and_then(|text| self.command(&text));
        match command {
            None => State::NotConnected,
            Some(command) if command == program.to_string_lossy() => State::Connected,
            Some(_) => State::OtherPlace,
        }
    }

    /// Return the program that the assistant starts for us.
    fn command(&self, text: &str) -> Option<String> {
        let servers = self.form.servers();
        let command = match self.form {
            Form::Codex => {
                let all: DocumentMut = text.parse().ok()?;
                all.get(servers)?.get(NAME)?.get("command")?.as_str()?.to_owned()
            }
            _ => parse(text).ok()?[servers][NAME]["command"].as_str()?.to_owned(),
        };
        Some(command)
    }

    /// Add this program to the MCP servers.
    pub fn connect(&self, program: &Path) -> Result<(), String> {
        self.change(Some(program))
    }

    /// Take this program out of the MCP servers.
    pub fn disconnect(&self) -> Result<(), String> {
        self.change(None)
    }

    fn change(&self, program: Option<&Path>) -> Result<(), String> {
        let changed = read(&self.file).and_then(|text| {
            let new = match self.form {
                Form::Codex => change_toml(&text, self.form, program),
                _ => change_json(&text, self.form, program),
            };
            write(&self.file, &new?)
        });
        changed.map_err(|error| format!("Cannot change {}: {error}.", self.file.display()))
    }
}

fn strange() -> io::Error {
    io::Error::other("it has another form than we know")
}

fn parse(text: &str) -> io::Result<Value> {
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    Ok(serde_json::from_str(text)?)
}

fn change_json(text: &str, form: Form, program: Option<&Path>) -> io::Result<String> {
    let mut all = parse(text)?;
    let fields = all.as_object_mut().ok_or_else(strange)?;
    let servers = fields.entry(form.servers()).or_insert_with(|| json!({}));
    let servers = servers.as_object_mut().ok_or_else(strange)?;
    match program {
        Some(program) => servers.insert(NAME.into(), form.entry(program)),
        None => servers.shift_remove(NAME),
    };
    Ok(format!("{all:#}\n"))
}

fn change_toml(text: &str, form: Form, program: Option<&Path>) -> io::Result<String> {
    let mut all: DocumentMut = text.parse().map_err(io::Error::other)?;
    let mut servers = Table::new();
    // Without this, an empty title would stand above our own part.
    servers.set_implicit(true);
    let servers = all.entry(form.servers()).or_insert(Item::Table(servers));
    let servers = servers.as_table_like_mut().ok_or_else(strange)?;
    match program {
        Some(program) => {
            let mut entry = Table::new();
            entry["command"] = value(program.to_string_lossy().as_ref());
            entry["args"] = value(Array::from_iter([mcp::ARGUMENT]));
            servers.insert(NAME, Item::Table(entry));
        }
        None => {
            servers.remove(NAME);
        }
    }
    Ok(all.to_string())
}

/// Read the settings. Without a file there are none yet.
fn read(file: &Path) -> io::Result<String> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(text.trim_start_matches('\u{feff}').to_owned()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    }
}

/// Write the settings and keep the old file. A problem halfway cannot damage them, because the
/// new text first goes to another file.
fn write(file: &Path, text: &str) -> io::Result<()> {
    let beside = |ending: &str| {
        let mut name = file.as_os_str().to_owned();
        name.push(ending);
        PathBuf::from(name)
    };
    let new = beside(".cbf-editor.new");
    if file.exists() {
        fs::copy(file, beside(".cbf-editor.bak"))?;
        // A copy keeps the rights of the file. There can be secrets in it.
        fs::copy(file, &new)?;
    }
    fs::write(&new, text)?;
    fs::rename(&new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = "C:\\cbf\\cbf-editor.exe";

    fn assistant(form: Form, text: &str) -> (tempfile::TempDir, Assistant) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings");
        fs::write(&file, text).unwrap();
        (folder, Assistant { name: "x", file, form })
    }

    /// The user can have other servers and settings there. Connecting and disconnecting must
    /// leave those exactly as they were, also in the same order, and with the same comments.
    #[test]
    fn other_settings_stay() {
        let json = |servers| {
            format!(
                "{{\n  \"z\": 1,\n  \"{servers}\": {{\n    \"solidcraft\": {{\n      \"command\": \"s\"\n    }}\n  }},\n  \"a\": true\n}}\n"
            )
        };
        let toml = "# mine\nmodel = \"x\"\n\n[mcp_servers.solidcraft]\ncommand = \"s\"\n";
        for (form, old) in [
            (Form::ClaudeDesktop, json("mcpServers")),
            (Form::ClaudeCode, json("mcpServers")),
            (Form::Copilot, json("mcpServers")),
            (Form::VsCode, json("servers")),
            (Form::Codex, toml.into()),
        ] {
            let (_folder, assistant) = assistant(form, &old);
            let program = Path::new(PROGRAM);
            assert_eq!(assistant.state(program), State::NotConnected);
            assistant.connect(program).unwrap();
            assert_eq!(assistant.state(program), State::Connected, "{form:?}");
            assert_eq!(assistant.state(Path::new("moved")), State::OtherPlace);
            let text = fs::read_to_string(&assistant.file).unwrap();
            assert!(text.contains("solidcraft") && text.contains("--mcp"), "{text}");
            assistant.disconnect().unwrap();
            assert_eq!(fs::read_to_string(&assistant.file).unwrap(), old);
        }
    }

    /// An assistant without settings yet must also work. These are the forms that the assistants
    /// expect.
    #[test]
    fn a_new_file_has_the_form_of_the_assistant() {
        let connected = |form| {
            let (_folder, assistant) = assistant(form, "");
            fs::remove_file(&assistant.file).unwrap();
            assistant.connect(Path::new("p")).unwrap();
            fs::read_to_string(&assistant.file).unwrap()
        };
        let codex = "[mcp_servers.cbf-editor]\ncommand = \"p\"\nargs = [\"--mcp\"]\n";
        assert_eq!(connected(Form::Codex), codex);
        let entry =
            json!({"command": "p", "args": ["--mcp"], "type": "local", "tools": ["*"]});
        let copilot: Value = serde_json::from_str(&connected(Form::Copilot)).unwrap();
        assert_eq!(copilot, json!({"mcpServers": {"cbf-editor": entry}}));
        let entry = json!({"command": "p", "args": ["--mcp"], "type": "stdio"});
        let code: Value = serde_json::from_str(&connected(Form::VsCode)).unwrap();
        assert_eq!(code, json!({"servers": {"cbf-editor": entry}}));
    }

    /// When we cannot read the settings, writing would throw them away.
    #[test]
    fn settings_that_we_cannot_read_stay() {
        for (form, text) in [
            (Form::ClaudeCode, "{ not json"),
            (Form::ClaudeCode, "[]"),
            (Form::ClaudeCode, "{\"mcpServers\": 1}"),
            (Form::VsCode, "{} // mine"),
            (Form::Codex, "not toml"),
            (Form::Codex, "mcp_servers = 1"),
        ] {
            let (_folder, assistant) = assistant(form, text);
            assert!(assistant.connect(Path::new("p")).is_err(), "{text}");
            assert_eq!(fs::read_to_string(&assistant.file).unwrap(), text);
        }
    }

    /// Only assistants that are on this computer belong in the list.
    #[test]
    fn only_assistants_that_are_here_are_found() {
        let home = tempfile::tempdir().unwrap();
        let variable = |_: &str| Some(home.path().as_os_str().to_owned());
        assert_eq!(find_with(variable), []);
        fs::create_dir(home.path().join(".codex")).unwrap();
        fs::write(home.path().join(".claude.json"), "{}").unwrap();
        let names: Vec<_> = find_with(variable).iter().map(|one| one.name).collect();
        assert_eq!(names, ["Claude Code", "Codex"]);
    }
}
