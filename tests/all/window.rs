//! Use the window as a user does, by its texts and buttons, without a screen.
//!
//! ---
//! architecture: [ARCH-WINDOW-01, ARCH-COMMAND-01, ARCH-EXPLORER-01, ARCH-FILES-01]

use crate::pretend::Pretend;
use cbf_editor::api::Command;
use cbf_editor::api::assistants::Assistant;
use cbf_editor::window::Window;
use eframe::egui::{self, accesskit::Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use egui_phosphor::regular as icons;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const HOOK: &str = "\"\"\"A hook.\n\n---\ntitle: Wall hook\n\"\"\"\nfrom cbf import Box\nmodel = Box(20, 30, 40)\n";
const KNOB: &str = "\"\"\"A knob.\n\n---\ntitle: Star knob\n\"\"\"\nfrom cbf import Box\nmodel = Box(-1, 3, 4)\n";

struct Screen {
    harness: Harness<'static, Window>,
    folder: tempfile::TempDir,
}

impl Screen {
    /// Open the window on a folder with two models.
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in [("hook", HOOK), ("knob", KNOB)] {
            fs::create_dir(folder.path().join(name)).unwrap();
            fs::write(folder.path().join(name).join(format!("{name}.py")), text).unwrap();
        }
        let path = folder.path().to_owned();
        let harness =
            Harness::builder().with_size([1000.0, 700.0]).build_eframe(move |context| {
                let cad = Pretend::default();
                let worker = env!("CARGO_BIN_EXE_cbf-editor").into();
                let start = Box::new(move |job, ready: Box<dyn FnOnce() + Send>| {
                    cad.start(job, ready)
                });
                let mut window = Window::new(context, worker, start);
                window.show_folder(path);
                window
            });
        let mut screen = Self { harness, folder };
        screen.wait_for("Star knob");
        screen
    }

    /// Other threads do the slow work, so give them time.
    fn wait_for(&mut self, text: &str) {
        let start = Instant::now();
        while !self.shows(text) {
            assert!(start.elapsed() < Duration::from_secs(10), "no {text:?}");
            std::thread::sleep(Duration::from_millis(20));
            self.harness.step();
        }
    }

    fn click(&mut self, text: &str) {
        let button = by().role(Role::Button).predicate(|node| {
            // An icon can stand before the text.
            node.label().is_some_and(|label| label.ends_with(text))
        });
        self.harness.get(button).click();
        self.harness.run_steps(3);
    }

    fn shows(&self, text: &str) -> bool {
        self.harness.query_all_by_label_contains(text).next().is_some()
    }

    fn type_text(&mut self, text: &str) {
        let role = by().role(Role::MultilineTextInput);
        let editor = self.harness.get(role);
        editor.focus();
        editor.type_text(text);
        self.harness.run_steps(3);
    }

    /// Return the text in the editor.
    fn text(&self) -> String {
        self.harness.get_by_role(Role::MultilineTextInput).value().unwrap_or_default()
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.path().join(name).join(format!("{name}.py"))
    }
}

/// The whole path of a user: choose a model by its title, run it, and read the size.
#[test]
fn choose_a_model_and_run_it() {
    let mut screen = Screen::new();
    screen.click("Wall hook");
    assert!(screen.shows("hook.py"));
    screen.click("Run");
    screen.wait_for("1 solid");
    assert!(screen.shows("24000.00"));
    assert!(screen.shows("20 × 30 × 40"));
}

/// A mistake shows its line, and typing afterwards must tell that the result is old.
#[test]
fn a_mistake_shows_its_line() {
    let mut screen = Screen::new();
    screen.click("Star knob");
    screen.click("Run");
    screen.wait_for("greater than 0");
    assert!(screen.shows("Line 7"));
    assert!(!screen.shows("changed after this run"));
    screen.type_text("#");
    assert!(screen.shows("changed after this run"));
}

/// With many models, searching must hide the others.
#[test]
fn searching_hides_other_models() {
    let mut screen = Screen::new();
    let role = by().role(Role::TextInput);
    let search = screen.harness.get(role);
    search.focus();
    search.type_text("hook");
    screen.harness.run_steps(3);
    assert!(screen.shows("Wall hook"));
    assert!(!screen.shows("Star knob"));
}

/// Closing a file that is not saved must ask first. Cancel keeps the text, and nothing is
/// written to the file.
#[test]
fn closing_a_changed_file_asks_first() {
    let mut screen = Screen::new();
    screen.click("Wall hook");
    screen.type_text("#");
    assert!(screen.shows("hook.py *"));
    screen.click(icons::X);
    assert!(screen.shows("Close it anyway?"));
    screen.click("Cancel");
    assert!(screen.shows("hook.py *"));
    screen.click(icons::X);
    screen.click("Close without saving");
    assert!(!screen.shows("hook.py *"));
    assert_eq!(fs::read_to_string(screen.file("hook")).unwrap(), HOOK);
}

/// When another program changed the file as well, saving would throw that away. So the
/// window must ask, and only then write.
#[test]
fn saving_over_a_change_elsewhere_asks_first() {
    let mut screen = Screen::new();
    screen.click("Wall hook");
    screen.type_text("#");
    fs::write(screen.file("hook"), "theirs").unwrap();
    screen.click("Save");
    assert!(screen.shows("Another program changed"));
    assert_eq!(fs::read_to_string(screen.file("hook")).unwrap(), "theirs");
    screen.click("Save my text");
    let saved = fs::read_to_string(screen.file("hook")).unwrap();
    assert!(saved.contains("Wall hook") && saved.contains('#'));
}

/// The numbers stand left of the text, so the text must make room for them. Without that, they
/// are there but nobody sees them.
#[test]
fn line_numbers_get_room_and_can_go() {
    let mut screen = Screen::new();
    screen.click("Wall hook");
    let left = |screen: &Screen| {
        let runs = screen.harness.query_all_by_role(Role::TextRun);
        let run =
            runs.filter(|run| run.value().is_some_and(|text| text.contains("A hook")));
        run.map(|run| run.rect().left()).next().unwrap()
    };
    let with_numbers = left(&screen);
    screen.click(icons::LIST_NUMBERS);
    assert!(left(&screen) + 20.0 < with_numbers);
}

/// Whoever wants to know what happened in the CAD program sees the commands that build the
/// solid. What CBF only asks would hide those, so it stays out until the user wants it.
#[test]
fn the_commands_of_a_run_can_be_seen() {
    let mut screen = Screen::new();
    screen.click("Wall hook");
    screen.click("Run");
    screen.wait_for("1 solid");
    assert!(!screen.shows("solid.box"));
    screen.click("Commands");
    assert!(screen.shows("document.inspect"));
    screen.click("Builds");
    assert!(!screen.shows("document.inspect"));
    // Everything about a command is beside the list, after a click on its line.
    let place = |screen: &Screen| screen.harness.get_by_label("Time").rect();
    let before = place(&screen);
    screen.harness.get_by_label("solid.box").click();
    screen.harness.run_steps(3);
    assert_eq!(place(&screen), before, "the list must not move");
    assert!(screen.shows("created_bodies:"));
    // The arrow keys walk through the list, here from the only command that builds.
    screen.click("All");
    screen.harness.key_press(egui::Key::ArrowDown);
    screen.harness.run_steps(3);
    assert!(screen.shows("asks, "));
}

/// Run uses the text in the editor. That must also be true for a file that the model imports,
/// or the user sees a change in one tab and does not see it in the design.
#[test]
fn a_run_uses_the_text_of_the_other_tabs() {
    let mut screen = Screen::new();
    fs::write(screen.file("knob"), "import hook\nmodel = hook.model\n").unwrap();
    screen.click("Wall hook");
    screen.type_text("print('not saved')\n");
    screen.click("Star knob");
    screen.click("Run");
    screen.wait_for("1 solid");
    assert!(screen.shows("not saved"));
    assert_eq!(fs::read_to_string(screen.file("hook")).unwrap(), HOOK);
}

/// The user must see what an assistant does, in the same window and at once. And what the user
/// typed must be there for the assistant, or they work on two different models.
#[test]
fn the_user_and_an_assistant_share_the_window() {
    let mut screen = Screen::new();
    let session = screen.harness.state().session();
    let call = |command| session.call(command).unwrap();
    let model = call(Command::OpenModel { path: screen.file("hook"), line: None });
    screen.harness.run_steps(3);
    assert!(screen.shows("hook.py"));
    screen.type_text("# mine\n");
    // Undo goes back to a moment when nobody typed for a second.
    screen.harness.run_steps(10);
    let model = call(Command::ReadModel { file: model["file"].as_u64().unwrap() });
    let text = model["text"].as_str().unwrap();
    assert!(text.contains("# mine"));
    let file = model["file"].as_u64().unwrap();
    let version = model["version"].as_str().unwrap().into();
    let text = format!("{text}# yours\n");
    call(Command::WriteModel { file, text, version });
    screen.harness.run_steps(3);
    let typed = screen.harness.get_by_role(Role::MultilineTextInput).value().unwrap();
    assert!(typed.contains("# mine") && typed.contains("# yours"));
    call(Command::RunModel { file });
    screen.harness.run_steps(3);
    assert!(screen.shows("20 × 30 × 40"));
    // The user can undo what the assistant wrote, as if it was typed.
    let editor = screen.harness.get_by_role(Role::MultilineTextInput);
    editor.focus();
    screen.harness.run_steps(10);
    screen.harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    screen.harness.run_steps(3);
    let typed = screen.harness.get_by_role(Role::MultilineTextInput).value().unwrap();
    assert!(typed.contains("# mine") && !typed.contains("# yours"), "{typed}");
}

/// The folders of a model are in a file beside it, which opens as every other text. A mistake in it
/// must lead to its line, because the model itself is right.
#[test]
fn the_project_of_a_model_is_a_text() {
    let mut screen = Screen::new();
    screen.click("Wall hook");
    assert!(!screen.shows("hook/proj.yml"));
    screen.click("proj.yml");
    assert!(screen.shows("hook/proj.yml") && screen.shows("Run the model to try them"));
    let file = screen.folder.path().join("hook/proj.yml");
    assert!(fs::read_to_string(&file).unwrap().contains("import_paths:"));

    fs::write(&file, "# mine\nimport_path: [x]\n").unwrap();
    fs::write(screen.file("hook"), "import nothing\nmodel = nothing.model\n").unwrap();
    screen.click("Wall hook");
    screen.click("Run");
    screen.wait_for("only import_paths can be here");
    assert!(!screen.shows("Run the model to try them"));
    screen.harness.get_by_label("proj.yml, line 2").click();
    screen.harness.run_steps(3);
    assert!(screen.shows("Run the model to try them"));
}

/// Each open folder has its own place, so that a model of the workspace and one of the catalog are
/// not mixed up. Removing one from the list must not touch the files in it.
#[test]
fn a_folder_can_be_added_and_removed() {
    let mut screen = Screen::new();
    let more = tempfile::tempdir().unwrap();
    fs::write(more.path().join("clamp.py"), HOOK.replace("Wall hook", "Clamp")).unwrap();
    screen.harness.state_mut().show_folder(more.path().into());
    screen.wait_for("Clamp");
    assert!(screen.shows("Wall hook"));
    screen.harness.get_all_by_label(icons::FOLDER_MINUS).last().unwrap().click();
    screen.harness.run_steps(3);
    assert!(screen.shows("Wall hook") && !screen.shows("Clamp"));
    assert!(more.path().join("clamp.py").exists());
}

/// Nobody gets in, and no settings of another program change, before the user asks for it.
/// Connecting an assistant must also open the door, or it finds a window that refuses.
#[test]
fn assistants_come_in_only_when_the_user_wants() {
    let mut screen = Screen::new();
    let (control, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let settings = other.path().join("claude_desktop_config.json");
    let assistant = Assistant::claude_desktop(settings.clone());
    let find = Box::new(move || vec![assistant.clone()]);
    screen.harness.state_mut().listen(control.path().into(), find);
    let files = |folder: &tempfile::TempDir| fs::read_dir(folder.path()).unwrap().count();
    screen.click(icons::GEAR);
    assert!(screen.shows("Not listening") && screen.shows("Not connected"));
    assert_eq!((files(&control), files(&other)), (0, 0));
    screen.click("Connect");
    assert!(screen.shows("Listening on 127.0.0.1"));
    assert_eq!((files(&control), files(&other)), (1, 1));
    assert!(fs::read_to_string(&settings).unwrap().contains("--mcp"));
    screen.click("Disconnect");
    assert!(!fs::read_to_string(&settings).unwrap().contains("--mcp"));
    let role = by().role(Role::CheckBox);
    screen.harness.get(role).click();
    screen.harness.run_steps(3);
    assert!(screen.shows("Not listening"));
    assert_eq!(files(&control), 0);
}

/// Someone who opens a model wants to see which files belong to it, before a run and also when
/// something in it is wrong. The tree must stay while they look into those files.
#[test]
fn the_files_of_a_model_are_there_without_a_run() {
    let mut screen = Screen::new();
    let shared = screen.folder.path().join("shared");
    fs::create_dir(&shared).unwrap();
    fs::write(shared.join("panel.py"), "import marks\n").unwrap();
    fs::write(shared.join("marks.py"), "width = 3\n").unwrap();
    let text = format!("{HOOK}import away\nimport panel\nraise SystemExit\n");
    fs::write(screen.file("hook"), text).unwrap();
    screen.click("Wall hook");
    screen.wait_for("panel.py");
    assert!(screen.shows("marks.py") && screen.shows("away") && screen.shows("shared"));

    screen.click("marks.py");
    assert!(screen.text().contains("width = 3") && screen.shows("panel.py"));
    // What is wrong leads to its line.
    screen.click("away");
    assert!(screen.text().contains("import away"));
    // Another model in the explorer has its own files.
    screen.click("Star knob");
    screen.wait_for("knob.py");
    assert!(!screen.shows("panel.py"));
}

/// An import that somebody types must be in the tree before it is saved. And two files that use each
/// other must not fill the screen without end.
#[test]
fn the_files_follow_the_text_in_the_editor() {
    let mut screen = Screen::new();
    let ring = screen.folder.path().join("hook/ring.py");
    fs::write(ring, "import hook\n").unwrap();
    screen.click("Wall hook");
    screen.type_text("import ring\n");
    screen.wait_for("ring.py");
}

/// `proj.yml` belongs to its model, so it is behind it and takes no line of its own.
#[test]
fn the_project_is_a_button_behind_the_model() {
    let mut screen = Screen::new();
    fs::write(screen.file("hook").with_file_name("proj.yml"), "import_paths: []\n")
        .unwrap();
    screen.click(icons::ARROWS_CLOCKWISE);
    screen.wait_for(icons::LIST_BULLETS);
    let button = screen.harness.get_by_label(icons::LIST_BULLETS);
    let model = screen.harness.get_by_label_contains("Wall hook");
    assert!((button.rect().center().y - model.rect().center().y).abs() < 2.0);
    button.click();
    screen.harness.run_steps(3);
    assert!(screen.shows("hook/proj.yml"));
    screen.wait_for("hook.py");
}
