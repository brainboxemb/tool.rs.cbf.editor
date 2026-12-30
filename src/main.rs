//! Open the window. With an argument, run one model for the window or serve an AI assistant.
//!
//! ---
//! architecture: [ARCH-PROCESS-01, ARCH-MCP-01]

// Without this, Windows opens a black window behind ours.
#![cfg_attr(windows, windows_subsystem = "windows")]

use cbf_editor::api::{assistants, mcp};
use cbf_editor::model::{Run, worker};
use cbf_editor::window::Window;
use eframe::{egui, icon_data};
use std::path::PathBuf;

const TITLE: &str =
    concat!("CBF Editor ", env!("CARGO_PKG_VERSION"), " with CBF ", env!("CBF_VERSION"));

const NAME: &str = "cbf-editor";

/// Where an open window says how to reach it. The variable gives another place.
fn control_folder() -> Option<PathBuf> {
    match std::env::var_os("CBF_EDITOR_CONTROL_DIR") {
        Some(folder) => Some(folder.into()),
        None => Some(eframe::storage_dir(NAME)?.join("control")),
    }
}

fn main() -> eframe::Result {
    let argument = std::env::args_os().nth(1);
    if argument.as_deref() == Some(worker::ARGUMENT.as_ref()) {
        std::process::exit(worker::main());
    }
    if argument.as_deref() == Some(mcp::ARGUMENT.as_ref()) {
        let folder = control_folder().expect("a computer with a folder for settings");
        // Leave at once when the assistant does, also when a call is still waiting.
        std::process::exit(mcp::main(folder).is_err().into());
    }
    let icon = icon_data::from_png_bytes(include_bytes!("../assets/icon.png"));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_icon(icon.expect("the icon is a good file"))
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([640.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native(
        NAME,
        options,
        Box::new(|context| {
            let worker = std::env::current_exe()?;
            let mut window = Window::new(context, worker, Box::new(Run::start));
            // A folder can be given, for example by a shortcut on the desktop.
            if let Some(folder) = argument.map(PathBuf::from).filter(|path| path.is_dir()) {
                window.show_folder(folder);
            }
            if let Some(folder) = control_folder() {
                window.listen(folder, Box::new(assistants::find));
            }
            Ok(Box::new(window))
        }),
    )
}
