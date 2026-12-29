//! Run a model: a process with Python builds it, and the open CAD program does the work.
//!
//! ---
//! architecture: [ARCH-PROCESS-01]

mod run;
pub mod worker;

pub use run::{Exchange, Job, Problem, Report, Run, Solid};
