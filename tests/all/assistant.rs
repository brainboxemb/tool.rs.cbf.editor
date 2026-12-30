//! Use the program as an AI assistant does: through MCP, and without a window where that can.
//!
//! ---
//! architecture: [ARCH-COMMAND-01, ARCH-MCP-01]

use crate::pretend::Pretend;
use cbf_editor::api::mcp;
use cbf_editor::api::port::{self, Port};
use cbf_editor::session::{Session, Shared};
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

const WORKER: &str = env!("CARGO_BIN_EXE_cbf-editor");
const BOX: &str = "from cbf import Box\nmodel = Box(20, 30, 40)\n";
const ENDLESS: &str = "from cbf import Box\nwhile True:\n    pass\nmodel = Box(1, 1, 1)\n";

/// A session with an open port, as in the program, but without a window.
struct Open {
    session: Shared,
    control: tempfile::TempDir,
    models: tempfile::TempDir,
    _port: Port,
}

impl Open {
    fn new() -> Self {
        let cad = Pretend::default();
        let start =
            Box::new(move |job, ready: Box<dyn FnOnce() + Send>| cad.start(job, ready));
        let session = Shared::new(Session::new(WORKER.into(), start, Arc::new(|| ())));
        let (control, models) =
            (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::write(models.path().join("hook.py"), BOX).unwrap();
        let port = Port::open(control.path(), session.clone(), 0).unwrap();
        let open = Self { session, control, models, _port: port };
        open.call("open_folder", json!({"folder": open.models.path()})).unwrap();
        open
    }

    fn call(&self, command: &str, params: Value) -> Result<Value, String> {
        port::send(self.control.path(), command, &params)
    }

    /// Open a new model with this text, and return its number.
    fn write(&self, text: &str) -> u64 {
        let new = self.call("new_model", json!({})).unwrap();
        let params = json!({"file": new["file"], "text": text, "version": new["version"]});
        self.call("write_model", params).unwrap();
        new["file"].as_u64().unwrap()
    }
}

/// The program as an MCP server, the way an assistant starts it.
struct Assistant {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Assistant {
    fn start(control: &Path) -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_cbf-editor"))
            .arg(mcp::ARGUMENT)
            .env("CBF_EDITOR_CONTROL_DIR", control)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = process.stdin.take().unwrap();
        let output = BufReader::new(process.stdout.take().unwrap());
        Self { process, input, output }
    }

    fn write(&mut self, message: &Value) {
        writeln!(self.input, "{message}").unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn ask(&mut self, id: u64, method: &str, params: Value) -> Value {
        let message =
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.write(&message);
        self.read()
    }

    /// Call a tool, and return its text and whether it is an error.
    fn tool(&mut self, name: &str, arguments: Value) -> (String, bool) {
        let params = json!({"name": name, "arguments": arguments});
        let result = &self.ask(7, "tools/call", params)["result"];
        let text = result["content"][0]["text"].as_str().unwrap();
        (text.into(), result["isError"].as_bool().unwrap())
    }
}

impl Drop for Assistant {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// The whole path of an assistant that makes a part: find a model, change it, build it, read the
/// size and save it. All of this must work without a window, or the window decides something.
#[test]
fn an_assistant_makes_a_part() {
    let open = Open::new();
    let found = open.call("list_models", json!({"search": "HOOK"})).unwrap();
    let path = &found["models"][0]["path"];
    let model = open.call("open_model", json!({"path": path})).unwrap();
    assert_eq!(model["text"], BOX);
    let file = &model["file"];
    let text = format!("{BOX}print('hello')\n");
    let params = json!({"file": file, "text": text, "version": model["version"]});
    open.call("write_model", params).unwrap();
    let result = open.call("run_model", json!({"file": file})).unwrap();
    assert_eq!(result["design"], "complete", "{result}");
    assert_eq!(result["solids"][0]["volume"], 24000.0);
    assert_eq!(result["printed"], "hello\n");
    assert_eq!(result["file"]["saved"], false);
    let commands = open.call("read_commands", json!({"file": file})).unwrap();
    let commands = commands["commands"].as_array().unwrap().clone();
    let number = commands.iter().position(|one| one["name"] == "solid.box").unwrap() + 1;
    let one = open.call("read_commands", json!({"file": file, "number": number})).unwrap();
    assert_eq!(one["answer"]["created_bodies"][0], "Body1");
    open.call("save_model", json!({"file": file})).unwrap();
    assert_eq!(fs::read_to_string(open.models.path().join("hook.py")).unwrap(), text);
}

/// A model in the workspace imports one of the catalog, which is another folder. The new file has the
/// open catalog as an example, so removing one character is enough. The text in the editor counts,
/// or a run needs a save first.
#[test]
fn a_model_imports_from_another_folder() {
    let open = Open::new();
    // YAML reads a part of this name as a comment, when nobody takes care of that.
    let place = tempfile::tempdir().unwrap();
    let catalog = place.path().join("it's my #1 catalog");
    fs::create_dir_all(catalog.join("knob")).unwrap();
    fs::write(catalog.join("knob/knob.py"), BOX).unwrap();
    let file = open.write("import knob\nmodel = knob.model\n");
    let project = || open.call("open_project", json!({"file": file}));
    let refused = project().unwrap_err();
    assert!(refused.contains("no file yet"), "{refused}");
    let saved = open.call("save_model", json!({"file": file, "path": "plate.py"})).unwrap();
    assert_eq!(saved["project"], Value::Null);
    // An open catalog is only to look at. A model must not depend on what is open.
    open.call("open_folder", json!({"folder": catalog})).unwrap();
    let problem = || {
        let result = open.call("run_model", json!({"file": file})).unwrap();
        result["problem"]["text"].as_str().unwrap_or_default().to_owned()
    };
    assert!(problem().contains("name its folder in proj.yml"), "{}", problem());

    let new = project().unwrap();
    assert!(problem().contains("name its folder in proj.yml"), "{}", problem());
    let change = |old: &Value, text: &str| {
        let params = json!({"file": old["file"], "text": text, "version": old["version"]});
        open.call("write_model", params).unwrap()
    };
    let text = new["text"].as_str().unwrap();
    let now = change(&new, &text.replace("  # - ", "  - "));
    assert_eq!(problem(), "");
    // The file is there already, so this only goes to it and keeps the text.
    assert_eq!(project().unwrap()["version"], now["version"]);
    let refused = open.call("run_model", json!({"file": new["file"]})).unwrap_err();
    assert!(refused.contains("not a model"), "{refused}");
    change(&now, "# mine\nimport_path: [x]\n");
    assert!(problem().starts_with("proj.yml, line 2: only import_paths"), "{}", problem());
}

/// An assistant that changes a model must know which other files it is made of. The answer uses the
/// text in the editor, and runs nothing, so a mistake is no reason to get no answer.
#[test]
fn an_assistant_sees_the_files_of_a_model() {
    let open = Open::new();
    fs::write(open.models.path().join("ring.py"), "size = (\n").unwrap();
    let file = open.write("import ring, away\nraise SystemExit\n");
    let refused = open.call("list_files", json!({"file": file})).unwrap_err();
    assert!(refused.contains("no file yet"), "{refused}");
    open.call("save_model", json!({"file": file, "path": "plate.py"})).unwrap();
    let files = open.call("list_files", json!({"file": file})).unwrap()["files"].take();
    assert_eq!(files.as_array().unwrap().len(), 2, "{files}");
    let place = |name: &str| json!(open.models.path().join(name));
    assert_eq!(files[0]["path"], place("plate.py"));
    assert_eq!(files[0]["imports"][0]["path"], place("ring.py"));
    let problem = files[0]["imports"][1]["problem"].as_str().unwrap();
    assert!(problem.contains("No module named 'away'"), "{problem}");
    assert!(files[1]["problem"]["line"].is_number(), "{files}");
}

/// The user adds folders to the window. One that is away must be told, and not hide the others.
#[test]
fn several_folders_are_open() {
    let open = Open::new();
    let place = tempfile::tempdir().unwrap();
    let folder = |number: usize| {
        let folder = place.path().join(number.to_string());
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("knob.py"), BOX).unwrap();
        folder
    };
    let add = |folder: &Path| open.call("open_folder", json!({"folder": folder}));
    let more: Vec<_> = (0..5).map(folder).collect();
    for folder in &more[..4] {
        add(folder).unwrap();
    }
    let found = add(&more[0]).unwrap();
    assert_eq!(found["folders"].as_array().unwrap().len(), 5);
    assert_eq!(found["models"].as_array().unwrap().len(), 5);
    assert!(add(&more[4]).unwrap_err().contains("At most 5"));
    fs::remove_dir_all(&more[1]).unwrap();
    let found = open.call("close_folder", json!({"folder": more[0]})).unwrap();
    assert_eq!(found["not_found"], json!([more[1]]));
    assert_eq!(found["models"].as_array().unwrap().len(), 3);
    assert!(open.call("close_folder", json!({"folder": more[0]})).is_err());
}

/// The user and an assistant work in the same text. When the user has typed in the meantime,
/// the text of the assistant must not wipe that out.
#[test]
fn an_assistant_never_wipes_out_what_the_user_typed() {
    let open = Open::new();
    let model = open.call("open_model", json!({"path": "hook.py"})).unwrap();
    let write = |text: &str| {
        let version = &model["version"];
        json!({"file": model["file"], "text": text, "version": version})
    };
    open.call("write_model", write("typed by the user")).unwrap();
    let refused = open.call("write_model", write("old idea")).unwrap_err();
    assert!(refused.contains("Read it again"), "{refused}");
    let now = open.call("read_model", json!({"file": model["file"]})).unwrap();
    assert_eq!(now["text"], "typed by the user");
}

/// The window asks the user before something gets lost. An assistant sees no question, so it must
/// be refused, with a reason that says what to do.
#[test]
fn an_assistant_is_refused_before_work_gets_lost() {
    let open = Open::new();
    let file = open.write("mine");
    let refused = |command, params| open.call(command, params).unwrap_err();
    assert!(refused("close_model", json!({"file": file})).contains("not saved"));
    assert!(refused("save_model", json!({"file": file})).contains("Give a path"));
    let taken = refused("save_model", json!({"file": file, "path": "hook.py"}));
    assert!(taken.contains("exists already"), "{taken}");
    let path = open.models.path().join("mine.py");
    open.call("save_model", json!({"file": file, "path": "mine.py"})).unwrap();
    fs::write(&path, "theirs").unwrap();
    let theirs = refused("save_model", json!({"file": file}));
    assert!(theirs.contains("Another program"), "{theirs}");
    assert_eq!(fs::read_to_string(&path).unwrap(), "theirs");
    assert_eq!(fs::read_to_string(open.models.path().join("hook.py")).unwrap(), BOX);
}

/// A model that never ends keeps the call of the assistant waiting. Another call must still be
/// able to stop it, and then the first one gets its answer.
#[test]
fn an_assistant_can_stop_its_own_run() {
    let open = Open::new();
    let file = open.write(ENDLESS);
    let result = std::thread::scope(|scope| {
        let run = scope.spawn(|| open.call("run_model", json!({"file": file})));
        while open.session.lock().busy().is_none() {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            open.call("run_model", json!({"file": file})).unwrap_err().contains("busy")
        );
        open.call("stop_run", json!({})).unwrap();
        run.join().unwrap().unwrap()
    });
    assert_eq!(result["problem"]["text"], "Stopped.");
}

/// Assistants speak different versions of MCP. Both the ones that start with a greeting and the
/// ones that do not must find the tools and reach the open window.
#[test]
fn old_and_new_assistants_reach_the_window() {
    let open = Open::new();
    let mut assistant = Assistant::start(open.control.path());
    let hello = assistant.ask(1, "initialize", json!({"protocolVersion": "2025-06-18"}));
    assert_eq!(hello["result"]["protocolVersion"], "2025-06-18");
    assistant.write(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    let tools = assistant.ask(2, "tools/list", json!({}));
    let tools = tools["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|tool| tool["name"] == "run_model"));

    let version =
        |version| json!({"_meta": {"io.modelcontextprotocol/protocolVersion": version}});
    let found = assistant.ask(3, "server/discover", version("2026-07-28"));
    assert_eq!(found["result"]["supportedVersions"], json!(["2026-07-28"]));
    let unknown = assistant.ask(4, "tools/list", version("2099-01-01"));
    assert_eq!(unknown["error"]["code"], -32022);

    let (text, is_error) = assistant.tool("get_status", json!({}));
    assert!(text.contains("solidcraft") && !is_error, "{text}");
    // Whoever writes a model must know which CBF it is for.
    assert!(text.contains(cbf_editor::CBF_VERSION), "{text}");
    let (text, is_error) = assistant.tool("read_guide", Value::Null);
    assert!(text.starts_with("# Modeling guide") && !is_error);
    let (text, is_error) = assistant.tool("read_model", json!({"file": 99}));
    assert!(text.contains("get_status") && is_error, "{text}");
}

/// MCP says that a call that was cancelled gets no answer. An assistant can fail on an answer
/// that it does not expect.
#[test]
fn a_cancelled_call_stays_silent() {
    let open = Open::new();
    let file = open.write(ENDLESS);
    let mut assistant = Assistant::start(open.control.path());
    let params = json!({"name": "run_model", "arguments": {"file": file}});
    assistant.write(
        &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params}),
    );
    while open.session.lock().busy().is_none() {
        std::thread::sleep(Duration::from_millis(10));
    }
    let method = "notifications/cancelled";
    assistant
        .write(&json!({"jsonrpc": "2.0", "method": method, "params": {"requestId": 1}}));
    assistant.tool("stop_run", json!({}));
    // This waits for the end of the run, so the first call has ended as well.
    let (text, _) = assistant.tool("read_result", json!({"file": file}));
    assert!(text.contains("Stopped."));
    assert_eq!(assistant.ask(8, "ping", json!({}))["id"], 8);
}

/// Most assistants start before the window. Then the user must read what to do, and it must work
/// after that without starting the assistant again.
#[test]
fn a_closed_window_gives_advice() {
    let control = tempfile::tempdir().unwrap();
    let mut assistant = Assistant::start(control.path());
    let (text, is_error) = assistant.tool("get_status", json!({}));
    assert!(
        is_error && text.contains("start CBF Editor") && text.contains("settings"),
        "{text}"
    );
    // A window that crashed leaves a file with a port that nobody listens to.
    let old = control.path().join("1.json");
    fs::write(&old, json!({"port": 1, "token": "old"}).to_string()).unwrap();
    let session =
        Session::new(WORKER.into(), Box::new(|_, _| unreachable!()), Arc::new(|| ()));
    let port = Port::open(control.path(), Shared::new(session), 0).unwrap();
    assert!(!assistant.tool("get_status", json!({})).1);
    drop(port);
    assert!(assistant.tool("get_status", json!({})).1);
    assert_eq!(fs::read_dir(control.path()).unwrap().count(), 0);
}

/// Every program and every web page can connect to a port of this computer. Without the secret
/// they must get nothing, because a model can do everything that the user can do.
#[test]
fn a_stranger_gets_no_answer() {
    let open = Open::new();
    let file = fs::read_dir(open.control.path()).unwrap().next().unwrap().unwrap().path();
    let address: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let port = address["port"].as_u64().unwrap() as u16;
    let guess = json!({"token": "guess", "command": "new_model"}).to_string();
    for line in [guess.as_str(), "POST / HTTP/1.1"] {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        writeln!(stream, "{line}").unwrap();
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        assert!(answer.is_empty());
    }
    let status = open.call("get_status", json!({})).unwrap();
    assert_eq!(status["files"], json!([]));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }
}

/// The user can choose the port. A second window cannot have the same one, but must still work.
#[test]
fn a_port_that_is_in_use_gives_another() {
    let folder = tempfile::tempdir().unwrap();
    let open = |number| {
        let session =
            Session::new(WORKER.into(), Box::new(|_, _| unreachable!()), Arc::new(|| ()));
        Port::open(folder.path(), Shared::new(session), number).unwrap()
    };
    let first = open(0);
    let number = first.number();
    assert_ne!(open(number).number(), number);
    drop(first);
    assert_eq!(open(number).number(), number);
}
