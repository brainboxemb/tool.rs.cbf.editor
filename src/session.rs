//! The state of the program, and the only code that changes it.
//!
//! The window and an AI assistant share one session, and both change it with a [`Command`]. It
//! knows nothing about a screen. When something could get lost it refuses, and whoever sent the
//! command decides: the window asks the user, and an assistant gets the reason as a text.
//!
//! ---
//! architecture: [ARCH-COMMAND-01, ARCH-FILES-01]

use crate::api::Command;
use crate::cad::Program;
use crate::document::{Document, Documents, Result as Outcome};
use crate::explorer::Folder;
use crate::model::{Exchange, Job, Run};
use crate::project::Project;
use serde_json::{Value, json};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const GUIDE: &str = include_str!("../vendor/cbf/docs/guide/modeling.md");

/// How long a sender waits for a run. Many MCP clients give up after a minute.
const PATIENCE: Duration = Duration::from_secs(45);
const PAUSE: Duration = Duration::from_millis(50);

/// The most folders in the explorer. We look through all of them again and again.
pub const MOST_FOLDERS: usize = 5;

const NO_FOLDER: &str = "No folder is open. Use open_folder first.";

/// Starts a run and calls the function when it has ended. The tests give another one.
pub type Start = Box<dyn Fn(Job, Box<dyn FnOnce() + Send>) -> Run + Send>;

/// Called when the window must draw again.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Why a command was not done. Nothing has changed then.
#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// Closing this file loses text.
    NotSaved(u64),
    /// Another program changed this file, and saving loses that.
    ChangedElsewhere(u64),
    /// This new model has no file yet.
    NoPlace(u64),
    /// Another run is busy.
    Busy,
    Other(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotSaved(_) => {
                "The text is not saved. Save it first, or ask the user and use discard."
            }
            Self::ChangedElsewhere(_) => {
                "Another program changed this file. Ask the user, and use overwrite to throw \
                 away those changes."
            }
            Self::NoPlace(_) => "This model has no file yet. Give a path.",
            Self::Busy => "Another run is busy. Wait for it, or use stop_run.",
            Self::Other(text) => text,
        })
    }
}

/// A run that is busy, and the file that it belongs to.
struct Busy {
    run: Run,
    file: u64,
    /// The text that runs. The user can type on in the meantime.
    text: String,
    program: Program,
}

/// The models in each open folder, or nothing when the folder is not there.
type Models = Vec<(PathBuf, Option<Folder>)>;

/// What is open and what is busy.
pub struct Session {
    documents: Documents,
    folders: Vec<PathBuf>,
    models: Models,
    /// The models that another thread is looking for. A folder can be large or far away.
    scan: Option<Receiver<Models>>,
    /// The CAD program for the next run.
    program: Program,
    run: Option<Busy>,
    /// The line that the editor must show next.
    go_to: Option<usize>,
    start: Start,
    wake: Wake,
}

impl Session {
    pub fn new(start: Start, wake: Wake) -> Self {
        Self {
            documents: Documents::default(),
            folders: Vec::new(),
            models: Vec::new(),
            scan: None,
            program: Program::default(),
            run: None,
            go_to: None,
            start,
            wake,
        }
    }

    pub fn documents(&self) -> &Documents {
        &self.documents
    }

    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// Open the folders of the last time. One can be away for a while, such as a folder on another
    /// computer. It stays in the list, so that the user does not have to add it again.
    pub fn remember_folders(&mut self, folders: Vec<PathBuf>) {
        self.folders = folders;
        self.folders.truncate(MOST_FOLDERS);
        self.scan();
    }

    /// Return the models of each open folder. A folder that is not there has nothing.
    pub fn models(&self) -> &[(PathBuf, Option<Folder>)] {
        &self.models
    }

    pub fn is_scanning(&self) -> bool {
        self.scan.is_some()
    }

    pub fn program(&self) -> Program {
        self.program
    }

    /// Return the file that is being built, and where.
    pub fn busy(&self) -> Option<(u64, Program)> {
        self.run.as_ref().map(|busy| (busy.file, busy.program))
    }

    /// Return the line that the editor must show, once.
    pub fn take_line(&mut self) -> Option<usize> {
        self.go_to.take()
    }

    /// Do what the command says. This never waits for slow work: a run and the search for models
    /// go on in another thread, and [`Session::collect`] takes over what they found.
    pub fn execute(&mut self, command: Command) -> Result<(), Refusal> {
        match command {
            Command::GetStatus {} | Command::ReadGuide {} => {}
            Command::OpenFolder { folder } => {
                if !folder.is_dir() {
                    let folder = folder.display();
                    return Err(Refusal::Other(format!("There is no folder {folder}.")));
                }
                if !self.folders.contains(&folder) {
                    if self.folders.len() == MOST_FOLDERS {
                        let text = format!(
                            "At most {MOST_FOLDERS} folders can be open. Close one first."
                        );
                        return Err(Refusal::Other(text));
                    }
                    self.folders.push(folder);
                }
                self.scan();
            }
            Command::CloseFolder { folder } => {
                if !self.folders.contains(&folder) {
                    let folder = folder.display();
                    return Err(Refusal::Other(format!("{folder} is not open.")));
                }
                self.folders.retain(|one| *one != folder);
                self.models.retain(|(one, _)| *one != folder);
                self.scan();
            }
            Command::SetImportPaths { file, folders } => {
                self.set_import_paths(file, folders)?;
            }
            Command::ListModels { .. } => {
                if self.folders.is_empty() {
                    return Err(Refusal::Other(NO_FOLDER.into()));
                }
                self.scan();
            }
            Command::NewModel {} => self.documents.add_new(),
            Command::OpenModel { path } => {
                let path = self.find_path(path);
                let name = path.display().to_string();
                self.documents.open(path).map_err(|error| {
                    Refusal::Other(format!("Cannot open {name}: {error}."))
                })?;
            }
            Command::ShowModel { file, line } => {
                self.document(file)?;
                self.documents.show(file);
                self.go_to = line;
            }
            Command::ReadModel { file } => self.document(file)?.refresh(),
            Command::WriteModel { file, text, version } => {
                let document = self.document(file)?;
                if document.version() != version {
                    let text = "The text was changed after you read it. Read it again.";
                    return Err(Refusal::Other(text.into()));
                }
                document.text = text.replace("\r\n", "\n");
            }
            Command::SaveModel { file, path, overwrite } => {
                self.save(file, path, overwrite)?;
            }
            Command::CloseModel { file, discard } => {
                if self.document(file)?.is_changed() && !discard {
                    return Err(Refusal::NotSaved(file));
                }
                // The result would have no place to go to, so stop the run as well.
                self.run.take_if(|busy| busy.file == file);
                self.documents.close(file);
            }
            Command::ChooseProgram { program } => self.program = program,
            Command::RunModel { file } => self.run(file)?,
            Command::StopRun {} => {
                if let Some(busy) = &self.run {
                    busy.run.stop();
                }
            }
            Command::ReadResult { file } | Command::ReadCommands { file, .. } => {
                self.document(file)?;
            }
        }
        Ok(())
    }

    /// Take over what the other threads have ready.
    pub fn collect(&mut self) {
        if let Some(models) = self.scan.as_ref().and_then(|scan| scan.try_recv().ok()) {
            self.models = models;
            self.scan = None;
        }
        let report = self.run.as_ref().and_then(|busy| busy.run.report());
        if let Some(report) = report
            && let Some(busy) = self.run.take()
            && let Some(document) = self.documents.find(busy.file)
        {
            document.built.clone_from(&report.built);
            document.result =
                Some(Outcome { report, text: busy.text, program: busy.program });
        }
    }

    /// Look at the files again, for example when the user comes back from another program.
    pub fn refresh(&mut self) {
        self.documents.all.iter_mut().for_each(Document::refresh);
        self.scan();
    }

    fn document(&mut self, file: u64) -> Result<&mut Document, Refusal> {
        self.documents.find(file).ok_or_else(|| {
            let text = format!("There is no open file {file}. get_status shows the files.");
            Refusal::Other(text)
        })
    }

    /// Return the whole path of a file to open. A path that is not complete starts in the first
    /// folder that has the file.
    fn find_path(&self, path: PathBuf) -> PathBuf {
        let places = self.folders.iter().map(|folder| folder.join(&path));
        places.into_iter().find(|place| place.is_file()).unwrap_or(path)
    }

    /// Write `proj.yml` beside a model. CBF reads that file in every run.
    fn set_import_paths(&mut self, file: u64, folders: Vec<String>) -> Result<(), Refusal> {
        let path = self.document(file)?.path.clone().ok_or(Refusal::NoPlace(file))?;
        let folder = path.parent().unwrap_or(Path::new(""));
        let old = Project::read(folder).map_err(Refusal::Other)?;
        let import_paths = Project::choose(folder, &old.import_paths, folders);
        let new = Project { import_paths: import_paths.map_err(Refusal::Other)? };
        if new != old {
            new.write(folder).map_err(Refusal::Other)?;
        }
        Ok(())
    }

    /// Look for the models in the open folders, in another thread.
    fn scan(&mut self) {
        let folders = self.folders.clone();
        let (sender, receiver) = channel();
        let wake = Arc::clone(&self.wake);
        thread::spawn(move || {
            let find = |folder: PathBuf| {
                let found = folder.is_dir().then(|| Folder::scan(&folder));
                (folder, found)
            };
            // Nobody listens any more when the user opened or closed a folder.
            let _ = sender.send(folders.into_iter().map(find).collect());
            wake();
        });
        self.scan = Some(receiver);
    }

    fn save(
        &mut self,
        file: u64,
        path: Option<PathBuf>,
        overwrite: bool,
    ) -> Result<(), Refusal> {
        let first = self.folders.first().cloned().unwrap_or_default();
        let path = path.map(|path| first.join(path));
        let document = self.document(file)?;
        let own = document.path.clone();
        let path = path.or_else(|| own.clone()).ok_or(Refusal::NoPlace(file))?;
        let name = path.display().to_string();
        if !overwrite {
            if own.as_ref() != Some(&path) && path.exists() {
                let text = format!(
                    "{name} exists already. Choose another path, or ask the user and use \
                     overwrite."
                );
                return Err(Refusal::Other(text));
            }
            if own.as_ref() == Some(&path) && document.changed_elsewhere() {
                return Err(Refusal::ChangedElsewhere(file));
            }
        }
        document
            .save(path)
            .map_err(|error| Refusal::Other(format!("Cannot save {name}: {error}.")))?;
        // The title of the model can be new, or the whole file.
        self.scan();
        Ok(())
    }

    fn run(&mut self, file: u64) -> Result<(), Refusal> {
        if self.run.is_some() {
            return Err(Refusal::Busy);
        }
        let program = self.program;
        self.document(file)?.refresh();
        // Models in one folder find each other. For another folder there is `proj.yml`, or the
        // result would depend on which folders are open.
        let model_path: Vec<_> = match self.document(file)?.path.clone() {
            Some(path) => {
                self.folders.iter().filter(|one| path.starts_with(one)).cloned().collect()
            }
            None => self.folders.first().cloned().into_iter().collect(),
        };
        let unsaved = self.documents.unsaved();
        let document = self.document(file)?;
        let text = document.text.clone();
        let path = document.path.clone().unwrap_or_else(|| document.name().into());
        let job = Job {
            program,
            path,
            text: text.clone(),
            model_path,
            unsaved,
            previous: document.built.clone(),
        };
        document.result = None;
        let wake = Arc::clone(&self.wake);
        let run = (self.start)(job, Box::new(move || wake()));
        self.run = Some(Busy { run, file, text, program });
        Ok(())
    }

    /// Return the answer to a command that was done, or nothing when it is not ready yet.
    fn answer(&self, command: &Command) -> Option<Value> {
        let find = |file: &u64| self.documents.all.iter().find(|one| one.id == *file);
        Some(match command {
            Command::GetStatus {}
            | Command::ChooseProgram { .. }
            | Command::CloseModel { .. }
            | Command::StopRun {} => self.status(),
            Command::ReadGuide {} => GUIDE.into(),
            Command::OpenFolder { .. }
            | Command::CloseFolder { .. }
            | Command::ListModels { .. } => {
                if self.is_scanning() {
                    return None;
                }
                let search = match command {
                    Command::ListModels { search } => search.as_deref(),
                    _ => None,
                };
                let mut models = Vec::new();
                for folder in self.models.iter().filter_map(|(_, found)| found.as_ref()) {
                    list(&folder.filter(search.unwrap_or_default()), &mut models);
                }
                let missing = self.models.iter().filter(|(_, found)| found.is_none());
                let missing: Vec<_> = missing.map(|(folder, _)| folder).collect();
                json!({"folders": self.folders, "not_found": missing, "models": models})
            }
            Command::NewModel {} | Command::OpenModel { .. } => {
                self.documents.active().map(describe_with_text)?
            }
            Command::ReadModel { file } => {
                find(file).map_or_else(closed, describe_with_text)
            }
            Command::ShowModel { file, .. }
            | Command::WriteModel { file, .. }
            | Command::SetImportPaths { file, .. }
            | Command::SaveModel { file, .. } => find(file).map_or_else(closed, describe),
            Command::RunModel { file } | Command::ReadResult { file } => {
                if self.busy().is_some_and(|(busy, _)| busy == *file) {
                    return None;
                }
                find(file).map_or_else(closed, describe_result)
            }
            Command::ReadCommands { file, number } => {
                let result = find(file).and_then(|document| document.result.as_ref());
                let exchanges = result.map_or(&[][..], |result| &result.report.exchanges);
                match number {
                    None => {
                        let lines = exchanges.iter().enumerate();
                        let lines = lines.map(|(index, one)| describe_line(index + 1, one));
                        json!({"commands": lines.collect::<Vec<_>>()})
                    }
                    Some(number) => {
                        let one =
                            number.checked_sub(1).and_then(|index| exchanges.get(index));
                        one.map_or_else(
                            || format!("There is no command {number}.").into(),
                            |one| {
                                let mut line = describe_line(*number, one);
                                line["params"] = one.params.clone();
                                line["answer"] = one.answer.clone();
                                line
                            },
                        )
                    }
                }
            }
        })
    }

    fn status(&self) -> Value {
        let front = self.documents.active().map(|document| document.id);
        json!({
            "cbf_version": crate::CBF_VERSION,
            "folders": self.folders,
            "program": self.program.backend(),
            "files": self.documents.all.iter().map(describe).collect::<Vec<_>>(),
            "in_front": front,
            "busy": self.busy().map(|(file, _)| file),
        })
    }
}

/// The user can close a file while an assistant waits for it.
fn closed() -> Value {
    "The user closed this file.".into()
}

fn list(folder: &Folder, models: &mut Vec<Value>) {
    let here = folder.models.iter();
    models.extend(here.map(|model| json!({"title": model.title, "path": model.path})));
    folder.folders.iter().for_each(|folder| list(folder, models));
}

fn describe(document: &Document) -> Value {
    let folder = document.path.as_deref().and_then(Path::parent);
    let project = folder.map_or_else(|| Ok(Project::default()), Project::read);
    json!({
        "file": document.id,
        "name": document.title(),
        "path": document.path,
        "version": document.version(),
        "saved": document.path.is_some() && !document.is_changed(),
        "changed_by_another_program": document.changed_elsewhere(),
        "import_paths": project.as_ref().map(|project| &project.import_paths).ok(),
        "problem_in_proj_yml": project.as_ref().err(),
    })
}

fn describe_with_text(document: &Document) -> Value {
    let mut answer = describe(document);
    answer["text"] = document.text.as_str().into();
    answer
}

fn describe_result(document: &Document) -> Value {
    let Some(Outcome { report, text, program }) = &document.result else {
        return "This file has no result yet. Use run_model.".into();
    };
    json!({
        "file": describe(document),
        "program": program.backend(),
        "problem": report.problem,
        "warnings": report.warnings,
        "solids": report.solids,
        "printed": report.output,
        "design": match (report.has_design, &report.problem) {
            (false, _) => "none",
            (true, None) => "complete",
            (true, Some(_)) => "not complete",
        },
        "text_changed_after_run": *text != document.text,
    })
}

fn describe_line(number: usize, exchange: &Exchange) -> Value {
    json!({
        "number": number,
        "name": exchange.name,
        "builds": exchange.builds,
        "error": exchange.error,
        "milliseconds": exchange.took.as_millis() as u64,
    })
}

/// The one session of this program, for the window and for the assistants.
#[derive(Clone)]
pub struct Shared(Arc<Mutex<Session>>);

impl Shared {
    pub fn new(session: Session) -> Self {
        Self(Arc::new(Mutex::new(session)))
    }

    /// Get the session for a moment. Never keep it while the user or a CAD program is busy.
    pub fn lock(&self) -> MutexGuard<'_, Session> {
        // After a mistake in another thread the text of the user is still there, so go on.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Do a command and wait for its answer, but not longer than an MCP client does.
    pub fn call(&self, command: Command) -> Result<Value, String> {
        let start = Instant::now();
        let mut session = self.lock();
        session.execute(command.clone()).map_err(|refusal| refusal.to_string())?;
        (session.wake)();
        loop {
            session.collect();
            if let Some(answer) = session.answer(&command) {
                return Ok(answer);
            }
            if start.elapsed() > PATIENCE {
                return Ok("This is still busy. Use read_result to wait for a run, or \
                           stop_run to end it."
                    .into());
            }
            drop(session);
            thread::sleep(PAUSE);
            session = self.lock();
        }
    }
}
