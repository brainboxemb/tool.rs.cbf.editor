//! Let other programs on this computer send commands to the open window.
//!
//! The window listens on a port that only this computer can reach. It writes the port and a
//! secret in a file that only the user can read. A request is one line of JSON, and so is the
//! answer; then the connection closes:
//!
//!     in   {"token": ..., "command": "run_model", "params": {"file": 1}}
//!     out  {"result": ...} or {"error": ...}
//!
//! ---
//! architecture: [ARCH-MCP-01]

use super::Command;
use crate::session::Shared;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

const NOT_OPEN: &str = "No open CBF Editor found. Ask the user to start CBF Editor, and to make \
     it available to AI assistants in its settings, with the gear at the right of its toolbar.";

/// The port when the user did not choose another one.
pub const USUAL: u16 = 27979;

/// A request with a whole model in it is still far smaller than this.
const LARGEST: u64 = 16 * 1024 * 1024;
/// How long the other side may take to send its line.
const PATIENCE: Duration = Duration::from_secs(5);

/// What another program needs to know to reach a window.
#[derive(Deserialize, Serialize)]
struct Address {
    port: u16,
    token: String,
}

/// The open port. It closes when this is dropped.
pub struct Port {
    address: SocketAddr,
    file: PathBuf,
    closed: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Port {
    /// Open a port for this session, and write in this folder how to reach it. When another window
    /// or program has this number, or with 0, the system chooses one.
    pub fn open(folder: &Path, session: Shared, number: u16) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, number))
            .or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))?;
        let address = listener.local_addr()?;
        let mut secret = [0; 32];
        getrandom::fill(&mut secret).map_err(io::Error::other)?;
        let token: String = secret.iter().map(|byte| format!("{byte:02x}")).collect();
        let file = folder.join(format!("{}.json", address.port()));
        fs::create_dir_all(folder)?;
        write_private(
            &file,
            &json!(Address { port: address.port(), token: token.clone() }),
        )?;
        let closed = Arc::new(AtomicBool::new(false));
        let mut port = Self { address, file, closed: Arc::clone(&closed), thread: None };
        port.thread = Some(thread::spawn(move || {
            for stream in listener.incoming() {
                if closed.load(Ordering::Acquire) {
                    return;
                }
                let (session, token) = (session.clone(), token.clone());
                // A run can take long, and stopping it must work in the meantime. A connection
                // that breaks needs no message: the other side already knows.
                if let Ok(stream) = stream {
                    thread::spawn(move || serve(stream, &token, &session));
                }
            }
        }));
        Ok(port)
    }

    pub fn number(&self) -> u16 {
        self.address.port()
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
        let _ = fs::remove_file(&self.file);
        // The thread waits for a connection, so give it one to see that it must stop.
        let woken = TcpStream::connect_timeout(&self.address, PATIENCE);
        // Wait for its end, because the user can open the same number again at once.
        if let Some(thread) = self.thread.take().filter(|_| woken.is_ok()) {
            let _ = thread.join();
        }
    }
}

fn write_private(file: &Path, value: &Value) -> io::Result<()> {
    // An old file keeps its old rights, so start with a new one.
    let _ = fs::remove_file(file);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    // On Windows, the folder with settings of a user is already closed for others.
    options.open(file)?.write_all(value.to_string().as_bytes())
}

#[derive(Deserialize)]
struct Request {
    token: String,
    command: String,
    #[serde(default)]
    params: Value,
}

fn serve(stream: TcpStream, token: &str, session: &Shared) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    let mut line = String::new();
    BufReader::new(&stream).take(LARGEST).read_line(&mut line)?;
    // A web page can also connect to this port. It does not know the token, and what a browser
    // sends is no JSON, so it gets no answer at all.
    let Ok(request) = serde_json::from_str::<Request>(&line) else {
        return Ok(());
    };
    if request.token != token {
        return Ok(());
    }
    let command = Command::parse(&request.command, request.params);
    let answer = match command.and_then(|command| session.call(command)) {
        Ok(result) => json!({"result": result}),
        Err(error) => json!({"error": error}),
    };
    (&stream).write_all(format!("{answer}\n").as_bytes())
}

/// Send a command to the window that was opened last, and wait for the answer.
pub fn send(folder: &Path, command: &str, params: &Value) -> Result<Value, String> {
    let (stream, token) = find(folder).ok_or(NOT_OPEN)?;
    let request = json!({"token": token, "command": command, "params": params});
    let lost = |error| format!("The connection to CBF Editor was lost: {error}.");
    (&stream).write_all(format!("{request}\n").as_bytes()).map_err(lost)?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).map_err(lost)?;
    let mut answer: Value = serde_json::from_str(&line)
        .map_err(|_| "CBF Editor was closed before it gave an answer.")?;
    match answer["error"].as_str() {
        Some(error) => Err(error.into()),
        None => Ok(answer["result"].take()),
    }
}

/// Connect to the newest window that is still open.
fn find(folder: &Path) -> Option<(TcpStream, String)> {
    let files = fs::read_dir(folder).ok()?.flatten();
    let files =
        files.filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file)));
    let mut files: Vec<_> = files.map(|(time, file)| (time, file.path())).collect();
    files.sort();
    files.into_iter().rev().find_map(|(_, path)| {
        let address: Address = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
        let place = (Ipv4Addr::LOCALHOST, address.port).into();
        match TcpStream::connect_timeout(&place, PATIENCE) {
            Ok(stream) => Some((stream, address.token)),
            // A window that crashed left its file behind.
            Err(error) => {
                if error.kind() == io::ErrorKind::ConnectionRefused {
                    let _ = fs::remove_file(&path);
                }
                None
            }
        }
    })
}
