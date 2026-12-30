//! Speak MCP, the language of AI assistants, and pass every call on to the open window.
//!
//! An assistant starts this program with [`ARGUMENT`], and exchanges one line of JSON at a time.
//! Nothing is decided here: the tools are the commands of [`super::Command`].
//!
//! ---
//! architecture: [ARCH-MCP-01]

use super::{Description, describe, port};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

/// The argument that turns this program into an MCP server.
pub const ARGUMENT: &str = "--mcp";

/// Every call says which version it uses.
const MODERN: &str = "2026-07-28";
/// Versions that start with `initialize`, the newest first. Many assistants still use these.
const OLDER: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const VERSION_FIELD: &str = "io.modelcontextprotocol/protocolVersion";
const SERVER_FIELD: &str = "io.modelcontextprotocol/serverInfo";

const INSTRUCTIONS: &str = "CBF Remote is an editor for CAD models in Python (CBF). It builds \
     them in SolidCraft or MitCAD on this computer. The user sees the same window and can work in \
     it at the same time. Start with get_status, and read_guide before you write a model. Usual \
     order: open_model or new_model, write_model, run_model, look at the result, save_model.";

/// The codes of JSON-RPC and MCP for a request that is not right.
const UNKNOWN_METHOD: i64 = -32601;
const WRONG_PARAMS: i64 = -32602;
const NOT_JSON: i64 = -32700;
const UNKNOWN_VERSION: i64 = -32022;

/// Serve one assistant until it closes stdin.
pub fn main(folder: PathBuf) -> io::Result<()> {
    let send = move |name: &str, params: &Value| port::send(&folder, name, params);
    serve(io::stdin().lock(), io::stdout(), send)
}

type Failure = (i64, String, Value);

struct Server<W, F> {
    output: Mutex<W>,
    send: F,
    tools: Vec<Description>,
    /// The calls that wait for the window. A call that is cancelled may get no answer.
    waiting: Mutex<HashSet<String>>,
}

/// Answer every line of `input`. `send` gives a command to the window.
pub fn serve<W, F>(input: impl BufRead, output: W, send: F) -> io::Result<()>
where
    W: Write + Send + 'static,
    F: Fn(&str, &Value) -> Result<Value, String> + Send + Sync + 'static,
{
    let (output, waiting) = (Mutex::new(output), Mutex::default());
    let server = Arc::new(Server { output, send, tools: describe(), waiting });
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            let error = json!({"code": NOT_JSON, "message": "This is no JSON."});
            server.write(&json!({"jsonrpc": "2.0", "id": null, "error": error}))?;
            continue;
        };
        let Some(id) = message.get("id").cloned() else {
            // A message without a number wants no answer.
            if message["method"] == "notifications/cancelled" {
                let id = message["params"]["requestId"].to_string();
                server.waiting.lock().unwrap().remove(&id);
            }
            continue;
        };
        if message["method"] == "tools/call" {
            // A run takes long, and another call must be able to stop it.
            server.waiting.lock().unwrap().insert(id.to_string());
            let server = Arc::clone(&server);
            thread::spawn(move || {
                let answer = server.answer(&message);
                if server.waiting.lock().unwrap().remove(&id.to_string()) {
                    // It fails when the assistant has left, and then nobody waits.
                    let _ = server.reply(&id, answer);
                }
            });
        } else {
            server.reply(&id, server.answer(&message))?;
        }
    }
    Ok(())
}

impl<W: Write, F: Fn(&str, &Value) -> Result<Value, String>> Server<W, F> {
    fn write(&self, message: &Value) -> io::Result<()> {
        let mut output = self.output.lock().unwrap();
        output.write_all(format!("{message}\n").as_bytes())?;
        output.flush()
    }

    fn reply(&self, id: &Value, answer: Result<Value, Failure>) -> io::Result<()> {
        let mut reply = json!({"jsonrpc": "2.0", "id": id});
        match answer {
            Ok(mut result) => {
                // The newest version needs this, and older ones ignore it.
                result["resultType"] = "complete".into();
                result["_meta"] = json!({SERVER_FIELD: server_info()});
                reply["result"] = result;
            }
            Err((code, message, data)) => {
                reply["error"] = json!({"code": code, "message": message, "data": data});
            }
        }
        self.write(&reply)
    }

    fn answer(&self, message: &Value) -> Result<Value, Failure> {
        let params = &message["params"];
        if let Some(version) = params["_meta"][VERSION_FIELD].as_str()
            && version != MODERN
        {
            let data = json!({"supported": [MODERN], "requested": version});
            return Err((UNKNOWN_VERSION, "Unsupported protocol version".into(), data));
        }
        match message["method"].as_str().unwrap_or_default() {
            "server/discover" => Ok(json!({
                "supportedVersions": [MODERN],
                "capabilities": {"tools": {}},
                "instructions": INSTRUCTIONS,
                "ttlMs": 0,
                "cacheScope": "private",
            })),
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let known = OLDER.into_iter().find(|version| *version == asked);
                Ok(json!({
                    "protocolVersion": known.unwrap_or(OLDER[0]),
                    "capabilities": {"tools": {}},
                    "serverInfo": server_info(),
                    "instructions": INSTRUCTIONS,
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => {
                let tools: Vec<_> = self.tools.iter().map(tool).collect();
                Ok(json!({"tools": tools, "ttlMs": 0, "cacheScope": "private"}))
            }
            "tools/call" => self.call(params),
            other => Err((UNKNOWN_METHOD, format!("Unknown method: {other}"), Value::Null)),
        }
    }

    fn call(&self, params: &Value) -> Result<Value, Failure> {
        let name = params["name"].as_str().unwrap_or_default();
        if !self.tools.iter().any(|tool| tool.name == name) {
            return Err((WRONG_PARAMS, format!("Unknown tool: {name}"), Value::Null));
        }
        // A refusal is for the assistant to read, so it is a result and not a failure of MCP.
        let (text, is_error) = match (self.send)(name, &params["arguments"]) {
            Ok(Value::String(text)) => (text, false),
            Ok(answer) => (answer.to_string(), false),
            Err(reason) => (reason, true),
        };
        Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
    }
}

fn server_info() -> Value {
    json!({"name": "cbf-remote", "title": "CBF Remote", "version": env!("CARGO_PKG_VERSION")})
}

fn tool(command: &Description) -> Value {
    json!({
        "name": command.name,
        "description": command.text,
        "inputSchema": command.params,
        "annotations": {
            "readOnlyHint": command.reads,
            "destructiveHint": command.careful,
        },
    })
}
