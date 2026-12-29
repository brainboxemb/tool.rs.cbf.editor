//! Exchange messages with MitCAD, through `mitcad-cli`.
//!
//! MitCAD offers the MCP protocol: one JSON message per line over standard input and
//! output. `mitcad-cli mcp --connect` passes these on to the open window.
//!
//! ---
//! architecture: [ARCH-MITCAD-01, ARCH-STOP-01]

use super::find::command;
use crate::cad::Stopped;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

const CLOSED: &str = "The connection to MitCAD was lost.";
/// How often a waiting request looks whether the user wants to stop.
const PATIENCE: Duration = Duration::from_millis(100);

/// The running `mitcad-cli`. It stops when this is dropped.
pub struct Bridge {
    process: Child,
    client: Client<ChildStdin>,
}

impl Bridge {
    pub fn start(program: &Path) -> Result<Self, String> {
        let mut command = command(program);
        command.args(["mcp", "--connect"]);
        // It writes there which window it chose, and nobody reads that.
        command.stderr(Stdio::null());
        let process = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
        let mut process =
            process.map_err(|error| format!("Cannot start mitcad-cli: {error}."))?;
        let input = process.stdin.take().expect("stdin is a pipe");
        let output = process.stdout.take().expect("stdout is a pipe");
        let mut bridge = Self { process, client: Client::new(input, output) };
        bridge.client.greet()?;
        Ok(bridge)
    }

    /// Call one tool of MitCAD, and return its answer.
    pub fn tool(
        &mut self,
        name: &str,
        params: &Value,
        stopped: Stopped,
    ) -> Result<Value, String> {
        self.client.tool(name, params, stopped)
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Our side of the protocol, apart from the process, so that the tests can use it.
struct Client<W> {
    input: W,
    lines: Receiver<String>,
    last_id: u64,
}

impl<W: Write> Client<W> {
    fn new(input: W, output: impl Read + Send + 'static) -> Self {
        // Reading from a process cannot be interrupted, so another thread does it.
        let (sender, lines) = channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self { input, lines, last_id: 0 }
    }

    /// The protocol starts with telling who we are.
    fn greet(&mut self) -> Result<(), String> {
        let version = env!("CARGO_PKG_VERSION");
        let params = json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "cbf-remote", "version": version},
        });
        self.request("initialize", &params, &|| false)?;
        self.write(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
    }

    fn tool(
        &mut self,
        name: &str,
        params: &Value,
        stopped: Stopped,
    ) -> Result<Value, String> {
        let params = json!({"name": name, "arguments": params});
        let answer = self.request("tools/call", &params, stopped)?;
        let text = answer["content"][0]["text"].as_str().unwrap_or_default();
        let content = match answer.get("structuredContent") {
            Some(content) => content.clone(),
            None => serde_json::from_str(text).unwrap_or_default(),
        };
        if answer["isError"] == true {
            let reason = content["error"].as_str().unwrap_or(text);
            return Err(reason.into());
        }
        Ok(content)
    }

    fn request(
        &mut self,
        method: &str,
        params: &Value,
        stopped: Stopped,
    ) -> Result<Value, String> {
        self.last_id += 1;
        let id = self.last_id;
        self.write(
            &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}),
        )?;
        loop {
            let line = match self.lines.recv_timeout(PATIENCE) {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) if stopped() => {
                    return Err("Stopped.".into());
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err(CLOSED.into()),
            };
            let mut message: Value = serde_json::from_str(&line)
                .map_err(|error| format!("MitCAD gave an unknown answer: {error}."))?;
            // MitCAD also sends news that nobody asked for.
            if message["id"] != id {
                continue;
            }
            if let Some(error) = message.get("error") {
                let reason = error["message"].as_str().unwrap_or("unknown error");
                return Err(format!("MitCAD refused {method}: {reason}"));
            }
            return Ok(message["result"].take());
        }
    }

    fn write(&mut self, message: &Value) -> Result<(), String> {
        let sent = writeln!(self.input, "{message}").and_then(|()| self.input.flush());
        sent.map_err(|_| CLOSED.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(answers: &'static str) -> (Result<Value, String>, String) {
        let mut client = Client::new(Vec::new(), answers.as_bytes());
        let result = client.tool("model_query", &json!({"a": 1}), &|| false);
        (result, String::from_utf8(client.input).unwrap())
    }

    /// MitCAD can send news between a question and its answer, so only the message with our
    /// number is the answer.
    #[test]
    fn news_is_not_the_answer() {
        let (result, asked) = ask(concat!(
            "{\"method\":\"notifications/resources/updated\"}\n",
            "{\"id\":1,\"result\":{\"structuredContent\":{\"b\":2}}}\n",
        ));
        assert_eq!(result, Ok(json!({"b": 2})));
        let asked: Value = serde_json::from_str(&asked).unwrap();
        assert_eq!(asked["params"], json!({"name": "model_query", "arguments": {"a": 1}}));
    }

    /// The reason of a refusal is what the user needs, such as a dialog that is still open.
    /// MitCAD gives it as a structure or as text.
    #[test]
    fn a_refusal_keeps_its_reason() {
        let structure = "{\"id\":1,\"result\":{\"isError\":true,\
            \"structuredContent\":{\"error\":\"a dialog is open\"}}}\n";
        assert_eq!(ask(structure).0, Err("a dialog is open".into()));
        let text = "{\"id\":1,\"result\":{\"isError\":true,\
            \"content\":[{\"type\":\"text\",\"text\":\"no place\"}]}}\n";
        assert_eq!(ask(text).0, Err("no place".into()));
    }

    /// When MitCAD closes during a run, waiting longer has no use.
    #[test]
    fn a_closed_mitcad_gives_a_message() {
        assert_eq!(ask("").0, Err(CLOSED.into()));
    }
}
