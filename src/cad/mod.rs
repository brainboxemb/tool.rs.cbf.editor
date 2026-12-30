//! The CAD programs that can build a model.
//!
//! Everything that is special for one program is in its own folder here. The rest of this
//! program only knows [`Cad`] and [`Program`].
//!
//! ---
//! architecture: [ARCH-CAD-01]

mod mitcad;
mod solidcraft;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

/// Says whether the user no longer wants to wait.
pub type Stopped<'a> = &'a dyn Fn() -> bool;

/// A design that a run made, as it was at the end of that run.
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    pub id: String,
    /// The program gives another number after every change.
    pub revision: u64,
}

/// A CAD program that is open. The tests use one that only pretends.
pub trait Cad: Send {
    /// Open an empty design next to the others. Everything after this happens in there.
    fn open_design(&mut self, name: &str, stopped: Stopped) -> Result<(), String>;

    /// Run one command of CBF, and return the answer of the program.
    fn run(
        &mut self,
        command: &str,
        params: &Value,
        stopped: Stopped,
    ) -> Result<Value, String>;

    /// Describe the design that we opened, for [`Cad::close`]. Not every program can close a
    /// design, and then there is nothing to describe.
    fn built(&mut self, _: Stopped) -> Option<Built> {
        None
    }

    /// Close the design of an earlier run, unless the user changed or saved it.
    fn close(&mut self, _: &Built, _: Stopped) -> Result<(), String> {
        Ok(())
    }
}

/// A CAD program that the user can choose.
#[derive(Clone, Copy, Debug, Default, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Program {
    #[default]
    SolidCraft,
    MitCad,
}

impl Program {
    pub const ALL: [Self; 2] = [Self::SolidCraft, Self::MitCad];

    /// The name for the user.
    pub fn name(self) -> &'static str {
        match self {
            Self::SolidCraft => "SolidCraft",
            Self::MitCad => "MitCAD",
        }
    }

    /// The name of its backend in CBF. We also use it to remember the choice.
    pub fn backend(self) -> &'static str {
        match self {
            Self::SolidCraft => "solidcraft",
            Self::MitCad => "mitcad",
        }
    }

    pub fn from_backend(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|program| program.backend() == name)
    }

    /// Connect to the window of this program that is open.
    pub fn connect(self) -> Result<Box<dyn Cad>, String> {
        Ok(match self {
            Self::SolidCraft => Box::new(solidcraft::connect()?),
            Self::MitCad => Box::new(mitcad::connect()?),
        })
    }
}
