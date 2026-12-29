//! A CAD program that only pretends, for tests that need no real one.
//!
//! It knows the answers of SolidCraft, as far as a simple box needs them.
//!
//! ---
//! architecture: [ARCH-CAD-01]

// Every test program uses a part of this file.
#![allow(dead_code)]

use cbf_remote::cad::{Built, Cad, Stopped};
use cbf_remote::model::{Job, Run};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Answers every command, and remembers it.
#[derive(Clone, Default)]
pub struct Pretend {
    /// The names of the designs that were opened.
    pub designs: Arc<Mutex<Vec<String>>>,
    /// The designs that were closed, by number.
    pub closed: Arc<Mutex<Vec<String>>>,
    pub commands: Arc<Mutex<Vec<String>>>,
    /// The command that fails, if any.
    pub refuses: Option<&'static str>,
}

impl Pretend {
    /// Start a run with the program that we test, and this CAD program.
    pub fn start(&self, job: Job, ready: impl FnOnce() + Send + 'static) -> Run {
        let program = PathBuf::from(env!("CARGO_BIN_EXE_cbf-remote"));
        let cad = self.clone();
        Run::start_with(program, job, move || Ok(Box::new(cad)), ready)
    }
}

impl Cad for Pretend {
    fn open_design(&mut self, name: &str, _: Stopped) -> Result<(), String> {
        self.designs.lock().unwrap().push(name.into());
        Ok(())
    }

    fn built(&mut self, _: Stopped) -> Option<Built> {
        let id = self.designs.lock().unwrap().len().to_string();
        Some(Built { id, revision: 0 })
    }

    fn close(&mut self, built: &Built, _: Stopped) -> Result<(), String> {
        self.closed.lock().unwrap().push(built.id.clone());
        Ok(())
    }

    fn run(&mut self, command: &str, _: &Value, _: Stopped) -> Result<Value, String> {
        self.commands.lock().unwrap().push(command.into());
        if self.refuses == Some(command) {
            return Err("too thin".into());
        }
        Ok(match command {
            "document.inspect" => {
                json!({"name": "x", "path": null, "dirty": false, "redo": 0, "units": "mm"})
            }
            "inspect.measure" => json!({"bodies": [{
                "name": "Body1", "closed": true, "volume_mm3": 24000.0,
                "bbox": {"min": [-10.0, -15.0, -20.0], "max": [10.0, 15.0, 20.0]},
            }]}),
            _ => json!({"feature": 1, "created_bodies": ["Body1"], "removed_bodies": []}),
        })
    }
}
