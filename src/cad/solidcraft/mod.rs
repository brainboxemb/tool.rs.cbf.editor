//! SolidCraft: find the window that is open, and build in a tab of its own.
//!
//! ---
//! architecture: [ARCH-CAD-01, ARCH-SOLIDCRAFT-01, ARCH-DESIGN-01]

mod connection;
mod find;

use super::{Built, Cad, Stopped};
use connection::Connection;
use serde_json::{Value, json};

/// The open SolidCraft, and the design that we build in.
pub struct SolidCraft {
    connection: Connection,
    design: Option<String>,
}

/// Connect to the SolidCraft that was opened last.
pub fn connect() -> Result<SolidCraft, String> {
    Ok(SolidCraft { connection: find::connect()?, design: None })
}

impl Cad for SolidCraft {
    fn open_design(&mut self, name: &str, stopped: Stopped) -> Result<(), String> {
        let params = json!({"name": name, "new_tab": true});
        let made = self.connection.run("file.new", &params, None, stopped)?;
        let id = made["document_id"].as_str();
        self.design = Some(id.ok_or("SolidCraft did not open a new design.")?.into());
        Ok(())
    }

    fn run(
        &mut self,
        command: &str,
        params: &Value,
        stopped: Stopped,
    ) -> Result<Value, String> {
        // Without a design, the command would change the tab that the user looks at.
        let design = self.design.as_deref().ok_or("There is no new design.")?;
        self.connection.run(command, params, Some(design), stopped)
    }

    fn built(&mut self, stopped: Stopped) -> Option<Built> {
        let id = self.design.clone()?;
        let revision = self.revision(&id, stopped).ok()?;
        Some(Built { id, revision })
    }

    fn close(&mut self, built: &Built, stopped: Stopped) -> Result<(), String> {
        // This also fails when the user already closed the design.
        let is_same = self.revision(&built.id, stopped)? == built.revision;
        let design = Some(built.id.as_str());
        let state = self.connection.run("document.inspect", &json!({}), design, stopped)?;
        if is_same && state["path"].is_null() {
            // We never saved it, so SolidCraft wants to hear that this may be lost.
            let params = json!({"document_id": built.id, "discard": true});
            self.connection.run("document.close", &params, design, stopped)?;
        }
        Ok(())
    }
}

impl SolidCraft {
    fn revision(&mut self, design: &str, stopped: Stopped) -> Result<u64, String> {
        let command = "document.revision";
        let state = self.connection.run(command, &json!({}), Some(design), stopped)?;
        state["revision"].as_u64().ok_or("SolidCraft gave no revision.".into())
    }
}
