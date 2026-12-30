//! Write CBF models and see them in SolidCraft.
//!
//! Each module has one task, and only `window` knows about the screen.
//!
//! ---
//! architecture: [ARCH-COMMAND-01, ARCH-PROCESS-01, ARCH-WINDOW-01]

pub mod api;
pub mod cad;
pub mod document;
pub mod explorer;
pub mod listing;
pub mod model;
pub mod project;
pub mod session;
pub mod window;

/// The CBF inside this program: its version and commit, as `build.rs` tells.
pub const CBF_VERSION: &str = env!("CBF_VERSION");

/// Start a program without a black window next to ours.
#[cfg(windows)]
fn hide_console(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}
