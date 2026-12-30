//! Run a model: a process with Python builds it, and the open CAD program does the work.
//!
//! ---
//! architecture: [ARCH-PROCESS-01]

mod files;
mod run;
pub mod worker;

pub use files::{Import, Look, UsedFile, list_files};
pub use run::{Exchange, Job, Problem, Report, Run, Solid};
