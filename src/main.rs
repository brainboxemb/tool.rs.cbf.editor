//! Open the window, or run one model when this program starts itself for that.
//!
//! ---
//! architecture: [ARCH-PROCESS-01]

// Without this, Windows opens a black window behind ours.
#![cfg_attr(windows, windows_subsystem = "windows")]

use cbf_remote::model::{Run, worker};
use cbf_remote::window::Window;
use eframe::{egui, icon_data};
use std::path::PathBuf;

const TITLE: &str = concat!("CBF Remote ", env!("CARGO_PKG_VERSION"));

fn main() -> eframe::Result {
    let argument = std::env::args_os().nth(1);
    if argument.as_deref() == Some(worker::ARGUMENT.as_ref()) {
        std::process::exit(worker::main());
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
        "cbf-remote",
        options,
        Box::new(|context| {
            let mut window = Window::new(context, Box::new(Run::start));
            // A folder can be given, for example by a shortcut on the desktop.
            if let Some(folder) = argument.map(PathBuf::from).filter(|path| path.is_dir()) {
                window.show_folder(folder, &context.egui_ctx);
            }
            Ok(Box::new(window))
        }),
    )
}
