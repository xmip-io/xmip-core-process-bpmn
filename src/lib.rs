#![forbid(unsafe_code)]

//! BPMN 2.0, the default Work Process design format (ADR-0066, amendment
//! 2026-10-22).
//!
//! The owner, 2026-10-22: *there are BPEL solutions out there, no need to
//! invent the wheel unless we have to*, then *go with the best
//! functionality agreeing with Xmip licensing*; and of the choice, *It can
//! not be the only choice, just the default one.* BPMN 2.0 is OMG's
//! standard, whose license lets anyone build software on it, and its XML
//! with BPMN DI is what every BPMN tool opens: a design drawn in Xmip's
//! VS Code designer is a standard `.bpmn` file, and one drawn elsewhere
//! compiles here.
//!
//! [`Bpmn`] reads a design ([`document`]), resolves what it names of other
//! documents on this machine alone ([`resources`], [`schema`]), and
//! compiles its one executable process to the Work Process program
//! ([`compile`]): what it does not compile is refused in words
//! ([`refused`]), and what Xmip adds is in BPMN's extension elements
//! ([`extension`]). [`diagram`] draws a design and [`edit`] edits it, a view
//! and an edit JSON as they cross the C ABI. Nothing here opens a connection.

pub mod compile;
pub mod diagram;
pub mod document;
pub mod edit;
pub mod extension;
mod leads;
pub mod refused;
pub mod resources;
pub mod schema;
pub mod splice;
pub mod timer;

use process::{DesignFormat, LocalResources, Program, Refusal};

/// The BPMN 2.0 design format.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bpmn;

/// The word a design names this format by.
pub const FORMAT: &str = "bpmn";

xcore::declare_error!(
    /// Why an edit of a design is refused, in words.
    BpmnError
);

/// A design that does not read ([`document::read`]), refused as it says.
impl From<String> for BpmnError {
    fn from(message: String) -> Self {
        Self::new(message)
    }
}

impl DesignFormat for Bpmn {
    fn format(&self) -> &'static str {
        FORMAT
    }

    fn provider(&self) -> &'static str {
        "core"
    }

    fn version(&self) -> (u32, u32, u32) {
        (0, 1, 0)
    }

    fn view(&self, design: &str) -> Result<String, String> {
        let drawn = diagram::diagram(design)?;
        serde_json::to_string(&drawn).map_err(|cause| cause.to_string())
    }

    fn edit(&self, design: &str, edit: &str) -> Result<String, String> {
        let edit: edit::Edit =
            serde_json::from_str(edit).map_err(|cause| format!("not a design edit: {cause}"))?;
        edit::apply(design, &edit)
    }

    fn compile(&self, design: &str, local: &dyn LocalResources) -> Result<Program, Vec<Refusal>> {
        compile::compile(design, local)
    }
}
