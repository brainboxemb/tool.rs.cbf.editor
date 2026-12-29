//! Build models in the real window of a CAD program.
//!
//! These tests only run for the programs that are named in `CBF_REMOTE_CAD`, such as
//! `CBF_REMOTE_CAD=solidcraft,mitcad`. The programs must be open.
//!
//! ---
//! architecture: [ARCH-CAD-01, ARCH-DESIGN-01, ARCH-SOLIDCRAFT-01, ARCH-MITCAD-01]

use cbf_remote::cad::{Cad, Program};
use cbf_remote::model::{Job, Report, Run};
use serde_json::{Value, json};
use std::f64::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

fn wanted() -> Vec<Program> {
    let names = std::env::var("CBF_REMOTE_CAD").unwrap_or_default();
    let names = names.split(',').filter(|name| !name.is_empty());
    let program = |name| Program::from_backend(name).expect("a known CAD program");
    names.map(program).collect()
}

fn run(program: Program, path: PathBuf, text: String, last: Option<&Report>) -> Report {
    let this = PathBuf::from(env!("CARGO_BIN_EXE_cbf-remote"));
    let previous = last.and_then(|report| report.built.clone());
    let job = Job { program, path, text, previous };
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

/// The most important promise: the design of the user stays as it is, and the solid has the
/// volume that we calculate by hand.
#[test]
fn a_model_gets_its_own_design() {
    let _window = WINDOW.lock().unwrap_or_else(PoisonError::into_inner);
    for program in wanted() {
        let mut mine = Mine::open(program);
        let before = mine.look();

        let text = "from cbf import Box, Cylinder\nmodel = Box(60, 40, 10) - Cylinder(d=8, h=20)\n";
        let report = run(program, "plate.py".into(), text.into(), None);
        assert_eq!(report.problem, None, "{program:?}");
        let expected = 60.0 * 40.0 * 10.0 - PI * 4.0 * 4.0 * 10.0;
        let volume = report.solids[0].volume;
        assert!((volume - expected).abs() < 0.001, "{program:?}: {volume}");

        assert_eq!(mine.look(), before, "{program:?}");
    }
}

/// The examples of CBF use everything that it can do. CBF tests their volumes itself; here
/// we only need to know that every command also works through this program.
#[test]
fn every_example_of_cbf_builds() {
    let _window = WINDOW.lock().unwrap_or_else(PoisonError::into_inner);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/cbf/examples");
    let examples = python_files(&root);
    assert!(!examples.is_empty());
    for program in wanted() {
        let mut last = None;
        for path in &examples {
            let text = fs::read_to_string(path).unwrap();
            let report = run(program, path.clone(), text, last.as_ref());
            assert_eq!(report.problem, None, "{program:?}: {}", path.display());
            assert!(!report.solids.is_empty(), "{program:?}: {}", path.display());
            last = Some(report);
        }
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
        let text = "from cbf import Box\nmodel = Box(1, 2, 3)\n";
        let report = run(program, "plate.py".into(), text.into(), last);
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

fn python_files(folder: &Path) -> Vec<PathBuf> {
    let paths = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    paths
        .flat_map(|path| {
            if path.is_dir() {
                python_files(&path)
            } else {
                let is_python = path.extension().is_some_and(|ending| ending == "py");
                if is_python { vec![path] } else { Vec::new() }
            }
        })
        .collect()
}
