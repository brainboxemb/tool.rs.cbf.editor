//! Build models in the real window of a CAD program.
//!
//! These tests only run for the programs that are named in `CBF_EDITOR_CAD`, such as
//! `CBF_EDITOR_CAD=solidcraft,mitcad`. The programs must be open.
//!
//! ---
//! architecture: [ARCH-CAD-01, ARCH-DESIGN-01, ARCH-SOLIDCRAFT-01, ARCH-MITCAD-01]

use cbf_editor::cad::{Cad, Program};
use cbf_editor::model::{Job, Report, Run};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

const BOX: &str = "from cbf import Box\nmodel = Box(1, 2, 3)\n";

fn wanted() -> Vec<Program> {
    let names = std::env::var("CBF_EDITOR_CAD").unwrap_or_default();
    let names = names.split(',').filter(|name| !name.is_empty());
    let program = |name| Program::from_backend(name).expect("a known CAD program");
    names.map(program).collect()
}

fn run(program: Program, path: PathBuf, text: String, last: Option<&Report>) -> Report {
    let this = PathBuf::from(env!("CARGO_BIN_EXE_cbf-editor"));
    let previous = last.and_then(|report| report.built.clone());
    let (model_path, unsaved) = Default::default();
    let job = Job { program, path, text, model_path, unsaved, previous };
    Run::start_with(this, job, move || program.connect(), || ()).wait()
}

/// The tests share one window, so only one of them may use it at a time.
static WINDOW: Mutex<()> = Mutex::new(());

/// A design of the user, that no run may touch.
struct Mine {
    program: Program,
    cad: Box<dyn Cad>,
    /// MitCAD needs this in every question. SolidCraft gets it from our own code.
    id: Value,
}

impl Mine {
    fn open(program: Program) -> Self {
        let mut cad = program.connect().unwrap();
        cad.open_design("Mine", &|| false).unwrap();
        let mut id = Value::Null;
        if program == Program::MitCad {
            let list = cad.run("document_list", &json!({}), &|| false).unwrap();
            let all = list["documents"].as_array().unwrap();
            let active = all.iter().find(|design| design["active"] == true);
            id = active.unwrap()["document"].clone();
        }
        Self { program, cad, id }
    }

    fn look(&mut self) -> Value {
        let (command, params) = match self.program {
            Program::SolidCraft => ("document.inspect", json!({})),
            Program::MitCad => {
                ("model_query", json!({"document": self.id, "query": {"query": "bodies"}}))
            }
        };
        self.cad.run(command, &params, &|| false).unwrap()
    }
}

/// The most important promise: the design of the user stays as it is. One simple model is
/// enough here. Whether every shape is right is tested in CBF itself.
#[test]
fn a_model_gets_its_own_design() {
    let _window = WINDOW.lock().unwrap_or_else(PoisonError::into_inner);
    for program in wanted() {
        let mut mine = Mine::open(program);
        let before = mine.look();
        let report = run(program, "plate.py".into(), BOX.into(), None);
        assert_eq!(report.problem, None, "{program:?}");
        assert_eq!(report.solids.len(), 1, "{program:?}");
        assert_eq!(mine.look(), before, "{program:?}");
    }
}

/// A new run replaces the design of the last one. But the user can have worked on in that
/// design, and then closing it would throw that work away.
#[test]
fn only_an_unchanged_design_is_replaced() {
    let _window = WINDOW.lock().unwrap_or_else(PoisonError::into_inner);
    if !wanted().contains(&Program::SolidCraft) {
        return;
    }
    let program = Program::SolidCraft;
    let build = |last: Option<&Report>| {
        let report = run(program, "plate.py".into(), BOX.into(), last);
        assert_eq!(report.problem, None);
        report
    };
    let mut cad = program.connect().unwrap();
    // Every command needs a design of our own, also a question about another one.
    cad.open_design("Looks", &|| false).unwrap();
    let mut open = || {
        let list = cad.run("document.list", &json!({}), &|| false).unwrap();
        list["documents"].to_string()
    };
    let id = |report: &Report| format!("\"{}\"", report.built.as_ref().unwrap().id);

    let first = build(None);
    let second = build(Some(&first));
    let now = open();
    assert!(!now.contains(&id(&first)) && now.contains(&id(&second)), "{now}");

    // A change of the user gives another revision, so this is how such a design looks to us.
    let mut changed = second.clone();
    changed.built.as_mut().unwrap().revision += 1;
    build(Some(&changed));
    assert!(open().contains(&id(&second)));
}
