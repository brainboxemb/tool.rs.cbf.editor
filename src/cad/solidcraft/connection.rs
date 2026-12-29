//! Send commands to SolidCraft and wait for the answers.
//!
//! Every request and every answer is one line of JSON over a local connection.
//!
//! ---
//! architecture: [ARCH-SOLIDCRAFT-01, ARCH-STOP-01]

use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::time::Duration;

/// How often a waiting request looks whether the user wants to stop.
const PATIENCE: Duration = Duration::from_millis(100);

/// One connection to an open SolidCraft.
pub struct Connection {
    stream: BufReader<TcpStream>,
    token: String,
    last_id: u64,
}

impl Connection {
    /// Connect to the SolidCraft at this port.
    pub fn open(port: u16, token: String) -> io::Result<Self> {
        let address = (Ipv4Addr::LOCALHOST, port).into();
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(PATIENCE))?;
        Ok(Self { stream: BufReader::new(stream), token, last_id: 0 })
    }

    /// Run one command, in the design with this id when there is one.
    ///
    /// SolidCraft can need long for a large model, so there is no time limit. `stopped` says
    /// whether the user no longer wants to wait.
    pub fn run(
        &mut self,
        command: &str,
        params: &Value,
        design: Option<&str>,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Value, String> {
        self.last_id += 1;
        let mut request = json!({
            "id": self.last_id,
            "token": self.token,
            "method": "engine.execute",
            "params": {"command": command, "params": params},
        });
        if let Some(design) = design {
            request["params"]["document"] = design.into();
        }
        let line = format!("{request}\n");
        let sent = self.stream.get_mut().write_all(line.as_bytes());
        sent.map_err(|error| lost(&error))?;
        let mut answer = self.read(stopped)?;
        if answer["ok"] == true && answer["id"] == self.last_id {
            return Ok(answer["result"].take());
        }
        let reason = answer["error"].as_str();
        Err(reason.unwrap_or("SolidCraft gave an unknown answer.").into())
    }

    fn read(&mut self, stopped: &dyn Fn() -> bool) -> Result<Value, String> {
        let mut line = Vec::new();
        loop {
            // After a time-out, `line` keeps the part that did arrive.
            match self.stream.read_until(b'\n', &mut line) {
                Ok(_) if line.ends_with(b"\n") => break,
                Ok(_) => return Err(lost(&ErrorKind::UnexpectedEof.into())),
                Err(error) if is_waiting(&error) => {
                    if stopped() {
                        return Err("Stopped.".into());
                    }
                }
                Err(error) => return Err(lost(&error)),
            }
        }
        serde_json::from_slice(&line)
            .map_err(|error| format!("SolidCraft answered: {error}."))
    }
}

/// Windows and Linux use a different name for a read that takes too long.
fn is_waiting(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}

fn lost(error: &io::Error) -> String {
    format!("The connection to SolidCraft was lost: {error}.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    /// Start something that listens like SolidCraft, and gives these answers in pieces.
    fn pretend(
        answers: Vec<Vec<&'static str>>,
    ) -> (Connection, thread::JoinHandle<Vec<Value>>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let mut stream = BufReader::new(listener.accept().unwrap().0);
            let mut requests = Vec::new();
            for pieces in answers {
                let mut line = String::new();
                stream.read_line(&mut line).unwrap();
                requests.push(serde_json::from_str(&line).unwrap());
                for piece in pieces {
                    stream.get_mut().write_all(piece.as_bytes()).unwrap();
                    thread::sleep(PATIENCE * 2);
                }
            }
            requests
        });
        (Connection::open(port, "secret".into()).unwrap(), server)
    }

    /// An answer can arrive slowly and in parts. Then nothing may get lost, and the request
    /// must carry the design, or SolidCraft would change the design that is in front.
    #[test]
    fn a_slow_answer_arrives_whole() {
        let (mut connection, server) =
            pretend(vec![vec!["{\"id\":1,\"ok\":true,", "\"result\":{\"a\":1}}\n"]]);
        let result =
            connection.run("solid.box", &json!({"length": 5}), Some("7-1"), &|| false);
        assert_eq!(result, Ok(json!({"a": 1})));
        let request = &server.join().unwrap()[0];
        assert_eq!(request["token"], "secret");
        let expected =
            json!({"command": "solid.box", "params": {"length": 5}, "document": "7-1"});
        assert_eq!(request["params"], expected);
    }

    /// The reason of a refusal is what the user needs to read, so it is passed on unchanged.
    /// A refusal does not end the connection.
    #[test]
    fn a_refusal_keeps_its_reason() {
        let (mut connection, server) = pretend(vec![
            vec!["{\"id\":1,\"ok\":false,\"error\":\"too thin\"}\n"],
            vec!["{\"id\":2,\"ok\":true,\"result\":null}\n"],
        ]);
        let mut run = || connection.run("solid.box", &json!({}), None, &|| false);
        assert_eq!(run(), Err("too thin".into()));
        assert_eq!(run(), Ok(Value::Null));
        server.join().unwrap();
    }

    /// Stop must work while SolidCraft is still calculating and says nothing.
    #[test]
    fn stopping_ends_the_wait() {
        let (mut connection, server) = pretend(vec![vec!["", "", ""]]);
        let result = connection.run("solid.box", &json!({}), None, &|| true);
        assert_eq!(result, Err("Stopped.".into()));
        server.join().unwrap();
    }

    /// SolidCraft can be closed during a run. That must give a message, not wait forever.
    #[test]
    fn a_closed_solidcraft_gives_a_message() {
        let (mut connection, server) = pretend(vec![vec![]]);
        let result = connection.run("solid.box", &json!({}), None, &|| false);
        assert!(result.unwrap_err().contains("lost"));
        server.join().unwrap();
    }
}
