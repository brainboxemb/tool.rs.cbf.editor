//! All tests that use the program from the outside.
//!
//! They are one program. Every file directly in `tests` would become a program of its own, with
//! its own copy of Python, and building those takes longer than running the tests.
//!
//! ---
//! architecture: [ARCH-BUILD-01]

mod assistant;
mod headers;
mod open_program;
mod pretend;
mod run;
mod window;
