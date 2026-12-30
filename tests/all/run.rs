//! Run models with the Python and the CBF inside the program, without a CAD program.
//!
//! ---
//! architecture: [ARCH-PROCESS-01, ARCH-PYTHON-01, ARCH-DESIGN-01, ARCH-STOP-01]

use crate::pretend::Pretend;
use cbf_editor::cad::Program;
use cbf_editor::model::{Job, Report, Run};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const BOX: &str = "from cbf import Box\nmodel = Box(20, 30, 40)\n";

fn job(text: &str) -> Job {
    let path = PathBuf::from("models/plate.py");
    let text = text.into();
    let program = Program::SolidCraft;
    let (model_path, unsaved) = Default::default();
    Job { program, path, text, model_path, unsaved, previous: None }
}

fn run(cad: &Pretend, text: &str) -> Report {
    cad.start(job(text), || ()).wait()
}

/// Every run opens one new design, with the name of the model. Otherwise a model could change
/// the design that the user is working on.
#[test]
fn everything_happens_in_a_new_design() {
    let cad = Pretend::default();
    let report = run(&cad, BOX);
    assert_eq!(report.problem, None);
    assert_eq!(report.solids[0].volume, 24000.0);
    assert!(report.has_design);
    assert_eq!(*cad.designs.lock().unwrap(), ["plate"]);
}

/// A mistake in the model is shown with its line. The CAD program is not touched, so no empty
/// tabs are left behind while someone is still writing.
#[test]
fn a_mistake_gives_its_line_and_no_design() {
    let mistakes = [
        ("from cbf import Box\nmodel = Box(1, -2, 3)\n", 2, "greater than 0"),
        ("from cbf import Box\n\nmodel = Box(\n", 3, "never closed"),
        ("from cbf import Box\nmodel = Bax(1, 2, 3)\n", 2, "Bax"),
    ];
    for (text, line, reason) in mistakes {
        let cad = Pretend::default();
        let report = run(&cad, text);
        let problem = report.problem.unwrap();
        assert_eq!(problem.line, Some(line), "{}", problem.text);
        assert!(problem.text.contains(reason), "{}", problem.text);
        assert!(!report.has_design);
        assert!(cad.designs.lock().unwrap().is_empty());
    }
}

/// When the CAD program refuses something, the user needs its reason. The design stays open, so the report must say that there is one.
#[test]
fn a_refusal_keeps_its_reason() {
    let cad = Pretend { refuses: Some("solid.box"), ..Pretend::default() };
    let report = run(&cad, BOX);
    let problem = report.problem.unwrap();
    assert!(problem.text.contains("too thin"));
    assert_eq!(problem.line, Some(2));
    assert!(report.has_design);
    let last = report.exchanges.last().unwrap();
    assert_eq!((last.name.as_str(), last.builds), ("solid.box", true));
    assert_eq!(last.error.as_deref(), Some("too thin"));
}

/// People run a model again and again while they write. Then the new design must take the
/// place of the last one, or the CAD program soon has no room for more tabs. A mistake makes
/// no new design, so then the last one stays, and the next good run still replaces it.
#[test]
fn a_new_run_replaces_the_last_design() {
    let cad = Pretend::default();
    let first = run(&cad, BOX);
    let again = |text: &str, last: &Report| {
        let job = Job { previous: last.built.clone(), ..job(text) };
        cad.start(job, || ()).wait()
    };
    let mistake = again("model = ", &first);
    assert!(cad.closed.lock().unwrap().is_empty());
    assert_eq!(mistake.built, first.built);
    let second = again(BOX, &mistake);
    assert_eq!(*cad.closed.lock().unwrap(), ["1"]);
    assert_eq!(second.built.unwrap().id, "2");
}

/// Without an open CAD program, the user must read why nothing happens.
#[test]
fn a_missing_program_is_explained() {
    let program = PathBuf::from(env!("CARGO_BIN_EXE_cbf-editor"));
    let connect = || Err("Start SolidCraft.".into());
    let report = Run::start_with(program, job(BOX), connect, || ()).wait();
    assert!(report.problem.unwrap().text.contains("Start SolidCraft."));
    assert!(!report.has_design);
}

/// Our own messages and the text that a model prints use the same process. They must not
/// get mixed up, also not when the text looks like a message.
#[test]
fn what_a_model_prints_is_only_text() {
    let text = format!("print('{{\"solids\": []}}')\n{BOX}");
    let report = run(&Pretend::default(), &text);
    assert_eq!(report.solids.len(), 1);
    assert_eq!(report.output.trim_end(), "{\"solids\": []}");
}

/// Python looks for modules in many places. A file of the user with the name of a module
/// must not replace the CBF or the Python inside the program.
#[test]
fn the_program_uses_only_its_own_python() {
    let text = format!("import cbf, json\nprint(cbf.__file__)\n{BOX}");
    let report = run(&Pretend::default(), &text);
    assert_eq!(report.problem, None);
    assert!(report.output.contains("cbf-editor"), "{}", report.output);
}

/// A model can run forever by mistake. Stop must end it at once, or the user can only close
/// the whole program.
#[test]
fn stop_ends_a_model_that_never_ends() {
    let cad = Pretend::default();
    let run = cad.start(job("while True: pass"), || ());
    std::thread::sleep(Duration::from_millis(500));
    assert!(run.report().is_none());
    let start = Instant::now();
    run.stop();
    assert_eq!(run.wait().problem.unwrap().text, "Stopped.");
    assert!(start.elapsed() < Duration::from_secs(5));
}

/// A model can use a shape of another model, in any folder below the one that is open. Without
/// a line for both files, the user would look for the mistake in the wrong one.
#[test]
fn a_model_imports_another_model() {
    let folder = tempfile::tempdir().unwrap();
    let knob = folder.path().join("knob/knob.py");
    fs::create_dir(knob.parent().unwrap()).unwrap();
    let text = "from cbf import Box\ndef knob(size):\n    return Box(size, 30, 40)\n";
    fs::write(&knob, text).unwrap();
    let run = |size: i32| {
        let text = format!("import knob\nmodel = knob.knob({size})\n");
        let job = Job { model_path: vec![folder.path().into()], ..job(&text) };
        Pretend::default().start(job, || ()).wait()
    };
    let report = run(20);
    assert_eq!(report.problem, None);
    assert_eq!(report.solids.len(), 1);
    let problem = run(-1).problem.unwrap();
    assert_eq!(problem.line, Some(2));
    assert!(problem.text.starts_with("knob.py, line 3: "), "{}", problem.text);
}

/// Someone who works on a new version of a model from the catalog has it twice. The first folder
/// must win, or the user looks at the old one and does not know why nothing changes.
#[test]
fn the_first_folder_with_a_model_wins() {
    let (new, old) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::write(new.path().join("knob.py"), format!("{BOX}print('new')\n")).unwrap();
    fs::write(old.path().join("knob.py"), format!("{BOX}print('old')\n")).unwrap();
    fs::write(old.path().join("cap.py"), BOX).unwrap();
    let run = |folders: [&tempfile::TempDir; 2]| {
        let model_path = folders.map(|folder| folder.path().into()).into();
        let text = "import cap, knob\nmodel = cap.model + knob.model\n";
        let job = Job { model_path, ..job(text) };
        let report = Pretend::default().start(job, || ()).wait();
        assert_eq!(report.problem, None);
        report.output
    };
    assert_eq!(run([&new, &old]).trim_end(), "new");
    assert_eq!(run([&old, &new]).trim_end(), "old");
}
