//! Everything that can be done with this program, as a list of commands.
//!
//! The window sends these commands when the user clicks or types, and an AI assistant sends the
//! same ones through MCP. Each command is described once, here. The text above it is what an
//! assistant reads to choose a command, so write it for a reader who sees nothing else.
//!
//! ---
//! architecture: [ARCH-COMMAND-01, ARCH-MCP-01]

pub mod assistants;
pub mod mcp;
pub mod port;

use crate::cad::Program;
use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;

/// One thing to do or to ask. `reads` marks what changes nothing, and `careful` what can lose
/// something or run code; an assistant can ask the user before those.
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(
    tag = "command",
    content = "params",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Command {
    /// Show the version of CBF and what is open: the folder with its project, the files with their numbers, the chosen CAD program, and
    /// the file that is being built. Start here.
    #[schemars(extend("reads" = true))]
    GetStatus {},
    /// Read how to write a model in CBF, the Python library for shapes. Read this before you
    /// write a model.
    #[schemars(extend("reads" = true))]
    ReadGuide {},
    /// Open a folder with models. It takes the place of the folder that is open now. Files in the
    /// editor stay open.
    OpenFolder {
        /// The full path of the folder.
        folder: PathBuf,
    },
    /// Choose the folders of the project. This writes them to `proj.yml` in the open folder, and
    /// makes that file when it is not there. `get_status` shows the lists. A list that you give
    /// takes the place of the old one, and a list that you leave out stays. A path starts in the
    /// open folder. When two folders have a model with the same name, an import gets the first.
    SetProject {
        /// The folders with the models of the user, at most 5. `list_models` returns these, and
        /// they can import each other. Without a project file this is only the open folder, written as `.`.
        #[serde(default)]
        model_folders: Option<Vec<String>>,
        /// Folders with models that those only use, at most 5. With a catalog here, `import
        /// star_knob` works. `list_models` leaves them out.
        #[serde(default)]
        import_paths: Option<Vec<String>>,
    },
    /// Look for the models of the open folder. Returns the title and the path of each.
    /// In a folder `star_knob` with a `star_knob.py`, only that one is a model. The files beside it are
    /// helpers, which `open_model` can open.
    #[schemars(extend("reads" = true))]
    ListModels {
        /// Only return models with this text in the title or the path.
        #[serde(default)]
        search: Option<String>,
    },
    /// Make a new model in the editor, with a simple box in it. It has no file until you save it.
    NewModel {},
    /// Open a model file in the editor and put it in front. Returns its number, for the other
    /// commands, and its text.
    OpenModel {
        /// The path of the file. A path that is not complete starts in the open folder.
        path: PathBuf,
    },
    /// Put a file in front in the editor, for example to show the user a line.
    ShowModel {
        /// The number of the file.
        file: u64,
        /// The line to go to. The first line is 1.
        #[serde(default)]
        line: Option<usize>,
    },
    /// Read the text of a file as it is in the editor, also when it is not saved. The version
    /// that comes with it is needed to write.
    #[schemars(extend("reads" = true))]
    ReadModel {
        /// The number of the file.
        file: u64,
    },
    /// Replace the whole text of a file in the editor. This does not save it. It is refused when
    /// the text was changed after you read it, for example because the user is typing.
    WriteModel {
        /// The number of the file.
        file: u64,
        /// The new text of the whole file.
        text: String,
        /// The version of the text that you read.
        version: String,
    },
    /// Save a file. It is refused when that would throw away something: a change by another
    /// program, or another file that is at the new path.
    #[schemars(extend("careful" = true))]
    SaveModel {
        /// The number of the file.
        file: u64,
        /// Save it at this path instead. A new model needs this the first time. A path that is
        /// not complete starts in the open folder.
        #[serde(default)]
        path: Option<PathBuf>,
        /// Save it anyway, and lose what is there now. Ask the user first.
        #[serde(default)]
        overwrite: bool,
    },
    /// Close a file in the editor. A run of this file stops. It is refused when the text is not
    /// saved.
    #[schemars(extend("careful" = true))]
    CloseModel {
        /// The number of the file.
        file: u64,
        /// Close it anyway, and lose the text that is not saved. Ask the user first.
        #[serde(default)]
        discard: bool,
    },
    /// Choose the CAD program that the next runs build in. It must be open on this computer.
    ChooseProgram {
        /// The CAD program.
        program: Program,
    },
    /// Build a model in the CAD program, in a new design of its own, and wait for the result:
    /// the solids with their volume and size in millimeters, or the problem with its line. It
    /// uses the text in the editor, so saving is not needed. This runs the Python in the file.
    #[schemars(extend("careful" = true))]
    RunModel {
        /// The number of the file.
        file: u64,
    },
    /// Stop the run that is busy.
    StopRun {},
    /// Read the result of the last run of a file. When it is still busy, this waits for it.
    #[schemars(extend("reads" = true))]
    ReadResult {
        /// The number of the file.
        file: u64,
    },
    /// Read which commands the last run of a file sent to the CAD program. This helps to find out
    /// why a run was refused. Returns a list with one line for each, or everything about one.
    #[schemars(extend("reads" = true))]
    ReadCommands {
        /// The number of the file.
        file: u64,
        /// Return this command of the list with its parameters and its answer.
        #[serde(default)]
        number: Option<usize>,
    },
}

impl Command {
    /// Read a command that comes from outside. The reason of a refusal is for the sender.
    pub fn parse(name: &str, params: Value) -> Result<Self, String> {
        let params = if params.is_null() { json!({}) } else { params };
        serde_json::from_value(json!({"command": name, "params": params}))
            .map_err(|error| format!("{name}: {error}."))
    }
}

/// A command as another program sees it.
pub struct Description {
    pub name: String,
    pub text: String,
    /// The JSON Schema of the parameters.
    pub params: Value,
    pub reads: bool,
    pub careful: bool,
}

/// Describe all commands, in the order of the list above.
pub fn describe() -> Vec<Description> {
    let settings = SchemaSettings::draft2020_12().with(|settings| {
        settings.inline_subschemas = true;
        settings.meta_schema = None;
    });
    let schema = settings.into_generator().into_root_schema_for::<Command>();
    let commands = schema.get("oneOf").and_then(Value::as_array);
    commands.expect("an enum gives a list").iter().map(describe_one).collect()
}

fn describe_one(schema: &Value) -> Description {
    let text = |value: &Value| value.as_str().unwrap_or_default().replace('\n', " ");
    let mut params = schema["properties"]["params"].clone();
    tidy(&mut params);
    Description {
        name: text(&schema["properties"]["command"]["const"]),
        text: text(&schema["description"]),
        params,
        reads: schema["reads"] == true,
        careful: schema["careful"] == true,
    }
}

/// Put every description on one line, and remove the names of number types in Rust.
fn tidy(schema: &mut Value) {
    match schema {
        Value::Object(fields) => {
            if fields.get("format").is_some_and(Value::is_string) {
                fields.remove("format");
            }
            if let Some(Value::String(text)) = fields.get_mut("description") {
                *text = text.replace('\n', " ");
            }
            fields.values_mut().for_each(tidy);
        }
        Value::Array(values) => values.iter_mut().for_each(tidy),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An assistant only sees these descriptions. A command or parameter without a text would
    /// make it guess.
    #[test]
    fn every_command_explains_itself() {
        let commands = describe();
        assert!(commands.iter().any(|command| command.name == "run_model"));
        for command in &commands {
            let name = &command.name;
            assert!(!name.is_empty() && !command.text.is_empty(), "{name}: no text");
            assert_eq!(command.params["type"], "object", "{name}");
            assert_eq!(command.params["additionalProperties"], false, "{name}");
            for (field, schema) in
                command.params["properties"].as_object().into_iter().flatten()
            {
                assert!(schema["description"].is_string(), "{name}: {field} has no text");
            }
        }
    }

    /// A misspelled parameter must be refused. Otherwise the assistant thinks that it did
    /// something else than what happened.
    #[test]
    fn a_wrong_parameter_is_refused() {
        assert_eq!(Command::parse("stop_run", Value::Null), Ok(Command::StopRun {}));
        let right = Command::parse("close_model", json!({"file": 1}));
        assert_eq!(right, Ok(Command::CloseModel { file: 1, discard: false }));
        for (name, params) in [
            ("close_model", json!({"file": 1, "discrad": true})),
            ("close_model", json!({})),
            ("stop_run", json!({"file": 1})),
            ("remove_model", json!({})),
        ] {
            assert!(Command::parse(name, params.clone()).is_err(), "{name} {params}");
        }
    }
}
