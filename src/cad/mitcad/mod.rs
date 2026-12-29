//! MitCAD: find the window that is open, and build in a tab of its own.
//!
//! ---
//! architecture: [ARCH-CAD-01, ARCH-MITCAD-01, ARCH-DESIGN-01]

mod bridge;
mod find;

use super::{Cad, Stopped};
use bridge::Bridge;
use serde_json::{Value, json};
use std::thread;
use std::time::{Duration, Instant};

/// How long a new design may need before it takes commands.
const PATIENCE: Duration = Duration::from_secs(20);

/// The open MitCAD.
pub struct MitCad {
    bridge: Bridge,
}

/// Connect to the MitCAD that was used last.
pub fn connect() -> Result<MitCad, String> {
    let program = find::program();
    find::check_open(&program)?;
    let bridge = Bridge::start(&program)?;
    Ok(MitCad { bridge })
}

impl Cad for MitCad {
    /// The name is not used. With a name, MitCAD can refuse the design because there is a
    /// file with that name already, so a model could run only once.
    fn open_design(&mut self, _: &str, stopped: Stopped) -> Result<(), String> {
        let made = self.bridge.tool("document_new", &json!({}), stopped)?;
        let start = Instant::now();
        while !self.is_ready(&made["document"], stopped)? {
            if start.elapsed() > PATIENCE {
                return Err("MitCAD opened a new design, but it takes no commands.".into());
            }
            thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    /// CBF names the design in every command, so we do not add anything.
    fn run(
        &mut self,
        command: &str,
        params: &Value,
        stopped: Stopped,
    ) -> Result<Value, String> {
        self.bridge.tool(command, params, stopped)
    }
}

impl MitCad {
    /// A new design needs a moment before it takes commands.
    fn is_ready(&mut self, design: &Value, stopped: Stopped) -> Result<bool, String> {
        let list = self.bridge.tool("document_list", &json!({}), stopped)?;
        let all = list["documents"].as_array().ok_or("MitCAD lists no designs.")?;
        let ours = all.iter().find(|one| one["document"] == *design);
        Ok(ours.is_some_and(|one| one["editable"] == true))
    }
}
