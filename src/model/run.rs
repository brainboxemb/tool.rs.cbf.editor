//! Start the process with Python, and pass its commands on to the CAD program.
//!
//! ---
//! architecture: [ARCH-PROCESS-01, ARCH-DESIGN-01, ARCH-STOP-01]

use super::worker;
use crate::cad::{Built, Cad, Program, Stopped};
use crate::project;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How much of what a model prints we keep. A model that never stops can print forever.
const MOST_OUTPUT: usize = 64 * 1024;

/// The model to run, with the text of the editor.
pub struct Job {
    /// The CAD program to build it in.
    pub program: Program,
    pub path: PathBuf,
    pub text: String,
    /// The folders with models that this one can import. The first that has a model wins.
    pub model_path: Vec<PathBuf>,
    /// Other files that are open and not saved, with their text. The model can import them.
    pub unsaved: BTreeMap<PathBuf, String>,
    /// The design of the last run of this model. The new design takes its place.
    pub previous: Option<Built>,
}

/// One measured solid, in millimeters.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Solid {
    pub volume: f64,
    pub minimum: [f64; 3],
    pub maximum: [f64; 3],
}

/// Something that the user must know, with the line of the model when that is known.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Problem {
    pub line: Option<usize>,
    pub text: String,
}

impl Problem {
    /// Return the line in the `proj.yml` beside the model and the text, when the mistake is there.
    /// CBF names another file before it, when the mistake is beside a model that is imported.
    pub fn in_project(&self) -> Option<(usize, &str)> {
        let rest = self.text.strip_prefix(project::FILE)?.strip_prefix(", line ")?;
        let (line, text) = rest.split_once(": ")?;
        Some((line.parse().ok()?, text))
    }
}

impl From<String> for Problem {
    fn from(text: String) -> Self {
        Self { line: None, text }
    }
}

/// A command or question to the CAD program, as CBF describes it.
#[derive(Clone, Debug, Deserialize)]
pub struct Exchange {
    pub name: String,
    pub params: Value,
    pub answer: Value,
    /// Why the program refused it.
    pub error: Option<String>,
    /// Whether it can change the design. Otherwise CBF only asks something.
    pub builds: bool,
    /// How long the CAD program worked on it. CBF can count two commands as one.
    #[serde(skip)]
    pub took: Duration,
}

/// How a run ended.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The solids. When there is a problem, this is empty.
    pub solids: Vec<Solid>,
    pub problem: Option<Problem>,
    pub warnings: Vec<Problem>,
    /// Everything that CBF sent, in order. After a problem, the last one often shows why.
    pub exchanges: Vec<Exchange>,
    /// What the model printed.
    pub output: String,
    /// Whether there is a new design in the CAD program. After a problem it can be half ready.
    pub has_design: bool,
    /// The design that the next run of this model can replace.
    pub built: Option<Built>,
}

/// A run that is busy. It stops when this is dropped.
pub struct Run {
    stop: Arc<Stop>,
    report: Receiver<Report>,
}

impl Run {
    /// Run the model in the CAD program that is open. `ready` is called at the end.
    pub fn start(job: Job, ready: impl FnOnce() + Send + 'static) -> Self {
        let cad = job.program;
        let connect = move || cad.connect();
        match std::env::current_exe() {
            Ok(program) => Self::start_with(program, job, connect, ready),
            Err(error) => panic!("This program cannot find itself: {error}"),
        }
    }

    /// Run the model with this program as the worker, in the CAD program of `connect`.
    pub fn start_with(
        program: PathBuf,
        job: Job,
        connect: impl FnOnce() -> Result<Box<dyn Cad>, String> + Send + 'static,
        ready: impl FnOnce() + Send + 'static,
    ) -> Self {
        let stop = Arc::new(Stop::default());
        let (sender, report) = channel();
        let shared = Arc::clone(&stop);
        thread::spawn(move || {
            let mut design = Design::new(design_name(&job.path), connect);
            let mut report = run(&program, &job, &mut design, &shared);
            report.has_design = design.is_open;
            report.built = design.replace(job.previous, &|| shared.is_stopped());
            // Nobody listens any more when the window was closed.
            let _ = sender.send(report);
            ready();
        });
        Self { stop, report }
    }

    pub fn stop(&self) {
        self.stop.stop();
    }

    /// Return the report when the run has ended.
    pub fn report(&self) -> Option<Report> {
        match self.report.try_recv() {
            Ok(report) => Some(report),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(failed("The run ended by surprise.".into()))
            }
        }
    }

    /// Wait until the run has ended.
    pub fn wait(self) -> Report {
        let report = self.report.recv();
        report.unwrap_or_else(|_| failed("The run ended by surprise.".into()))
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Ends the process with Python, from another thread.
#[derive(Default)]
struct Stop {
    stopped: AtomicBool,
    worker: Mutex<Option<Child>>,
}

impl Stop {
    fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        self.kill();
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    fn kill(&self) {
        if let Some(mut worker) = self.worker.lock().unwrap().take() {
            // It fails when the process has already ended, and that is fine.
            let _ = worker.kill();
            let _ = worker.wait();
        }
    }
}

/// The new design in the CAD program. It opens with the first command, so a model with a
/// mistake leaves nothing behind.
struct Design<F> {
    name: String,
    connect: Option<F>,
    cad: Option<Box<dyn Cad>>,
    is_open: bool,
}

impl<F: FnOnce() -> Result<Box<dyn Cad>, String>> Design<F> {
    fn new(name: String, connect: F) -> Self {
        Self { name, connect: Some(connect), cad: None, is_open: false }
    }

    fn run(
        &mut self,
        command: &str,
        params: &Value,
        stopped: Stopped,
    ) -> Result<Value, String> {
        if let Some(connect) = self.connect.take() {
            self.cad = Some(connect()?);
        }
        let cad = self.cad.as_mut().ok_or("There is no connection.")?;
        if !self.is_open {
            cad.open_design(&self.name, stopped)?;
            self.is_open = true;
        }
        cad.run(command, params, stopped)
    }

    /// Close the previous design when there is a new one. Return the one that is left.
    fn replace(&mut self, previous: Option<Built>, stopped: Stopped) -> Option<Built> {
        let cad = self.cad.as_mut().filter(|_| self.is_open);
        // After Stop, the program can still be busy with a command. Then leave it alone.
        let Some(cad) = cad.filter(|_| !stopped()) else {
            return previous;
        };
        let Some(built) = cad.built(stopped) else {
            return previous;
        };
        if let Some(previous) = previous {
            // It fails when the user closed it already. An extra tab does no harm either.
            let _ = cad.close(&previous, stopped);
        }
        Some(built)
    }
}

/// Name the design after the file, or after the folder when the file is just `model.py`.
fn design_name(path: &Path) -> String {
    let folder = path.parent().and_then(Path::file_name);
    let file = path.file_stem();
    let name = match (file, folder) {
        (Some(file), Some(folder)) if file == "model" => Some(folder),
        _ => file,
    };
    name.unwrap_or_default().to_string_lossy().into_owned()
}

fn failed(text: String) -> Report {
    Report { problem: Some(text.into()), ..Report::default() }
}

/// What the process with Python says. `worker.py` describes these lines.
#[derive(Deserialize)]
#[serde(untagged)]
enum Message {
    Command {
        command: String,
        params: Value,
    },
    Done {
        done: Exchange,
    },
    End {
        #[serde(default)]
        solids: Vec<Solid>,
        problem: Option<Problem>,
        warnings: Vec<Problem>,
    },
}

fn run<F>(program: &Path, job: &Job, design: &mut Design<F>, stop: &Stop) -> Report
where
    F: FnOnce() -> Result<Box<dyn Cad>, String>,
{
    let (stdin, stdout, printed) = match start(program, stop) {
        Ok(worker) => worker,
        Err(error) => return failed(format!("Cannot start Python: {error}.")),
    };
    let mut exchanges = Vec::new();
    let report = talk(job, stdin, stdout, design, stop, &mut exchanges);
    let mut report = report.unwrap_or_else(failed);
    report.exchanges = exchanges;
    // The end of the process also ends what it prints.
    stop.kill();
    report.output = printed.join().unwrap_or_default();
    if stop.is_stopped() {
        report.solids.clear();
        report.problem = Some("Stopped.".to_owned().into());
    }
    report
}

type Worker = (ChildStdin, ChildStdout, thread::JoinHandle<String>);

fn start(program: &Path, stop: &Stop) -> std::io::Result<Worker> {
    let mut command = Command::new(program);
    command
        .arg(worker::ARGUMENT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    crate::hide_console(&mut command);
    let mut worker = command.spawn()?;
    let stdin = worker.stdin.take().expect("stdin is a pipe");
    let stdout = worker.stdout.take().expect("stdout is a pipe");
    let stderr = worker.stderr.take().expect("stderr is a pipe");
    let printed = thread::spawn(move || read_output(stderr));
    *stop.worker.lock().unwrap() = Some(worker);
    if stop.is_stopped() {
        stop.kill();
    }
    Ok((stdin, stdout, printed))
}

fn talk<F>(
    job: &Job,
    mut stdin: ChildStdin,
    stdout: ChildStdout,
    design: &mut Design<F>,
    stop: &Stop,
    exchanges: &mut Vec<Exchange>,
) -> Result<Report, String>
where
    F: FnOnce() -> Result<Box<dyn Cad>, String>,
{
    const ENDED: &str = "Python stopped before the model was ready.";
    let mut send = |line: Value| writeln!(stdin, "{line}").map_err(|_| ENDED.to_owned());
    let unsaved = job.unsaved.iter();
    let unsaved: BTreeMap<_, _> =
        unsaved.map(|(path, text)| (path.to_string_lossy(), text)).collect();
    let model_path = job.model_path.iter().map(|folder| folder.to_string_lossy());
    send(json!({
        "program": job.program.backend(),
        "path": job.path.to_string_lossy(),
        "text": job.text,
        "model_path": model_path.collect::<Vec<_>>(),
        "unsaved": unsaved,
    }))?;
    let mut took = Duration::ZERO;
    for line in BufReader::new(stdout).lines() {
        let line = line.map_err(|_| ENDED)?;
        let message = serde_json::from_str(&line)
            .map_err(|error| format!("Python gave an unknown answer: {error}."))?;
        match message {
            Message::Command { command, params } => {
                let start = Instant::now();
                let answer = match design.run(&command, &params, &|| stop.is_stopped()) {
                    Ok(result) => json!({"result": result}),
                    Err(error) => json!({"error": error}),
                };
                took += start.elapsed();
                send(answer)?;
            }
            Message::Done { done } => {
                exchanges.push(Exchange { took: std::mem::take(&mut took), ..done });
            }
            Message::End { solids, problem, warnings } => {
                return Ok(Report { solids, problem, warnings, ..Report::default() });
            }
        }
    }
    Err(ENDED.into())
}

/// Read everything, also what we do not keep, or the model would wait for us forever.
fn read_output(mut stream: impl Read) -> String {
    let mut kept = Vec::new();
    let mut part = [0; 4096];
    while let Ok(count @ 1..) = stream.read(&mut part) {
        let room = MOST_OUTPUT - kept.len();
        kept.extend_from_slice(&part[..count.min(room)]);
    }
    // Python on Windows ends a line with two characters.
    String::from_utf8_lossy(&kept).replace("\r\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Some people call every model file `model.py`. Then the tab in SolidCraft must show the
    /// name of the folder, or all tabs would have the same name.
    #[test]
    fn a_design_has_a_name_that_says_something() {
        assert_eq!(design_name(Path::new("models/wall_hook/model.py")), "wall_hook");
        assert_eq!(design_name(Path::new("examples/plate.py")), "plate");
        assert_eq!(design_name(Path::new("model.py")), "model");
    }

    /// A model that prints without end must not fill the memory.
    #[test]
    fn long_output_is_cut_off() {
        let output = read_output(std::io::repeat(b'x').take(10 * MOST_OUTPUT as u64));
        assert_eq!(output.len(), MOST_OUTPUT);
    }
}
