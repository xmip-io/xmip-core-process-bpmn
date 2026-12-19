//! The design format owns the palette, figures and editable properties.

use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Figure {
    #[default]
    Box,
    Frame,
    Circle,
    Terminal,
    Boundary,
    Diamond,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Property {
    Call,
    Batch,
    Correlation,
    Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Presentation {
    pub figure: Figure,
    pub glyph: &'static str,
    pub properties: &'static [Property],
}

use Figure::{Boundary, Box, Circle, Diamond, Frame, Terminal};
use Property::{Batch, Call, Correlation, Duration};

type Kind = (
    &'static str,
    &'static str,
    Figure,
    &'static str,
    &'static [Property],
);

/// In palette order. Each entry supplies both the palette and the drawing.
const STEPS: [Kind; 14] = [
    ("startEvent", "Start", Circle, "", &[Correlation]),
    ("endEvent", "End", Terminal, "", &[]),
    ("task", "Task", Box, "", &[]),
    ("serviceTask", "Call a unit", Box, "⚙", &[Call]),
    ("sendTask", "Publish", Box, "✉", &[]),
    (
        "receiveTask",
        "Wait for a Message",
        Box,
        "☐",
        &[Batch, Correlation],
    ),
    ("timerCatch", "Wait for a time", Circle, "", &[Duration]),
    (
        "messageCatch",
        "Wait for a Message event",
        Circle,
        "",
        &[Correlation],
    ),
    ("intermediateThrowEvent", "Throw", Circle, "", &[]),
    ("exclusiveGateway", "Decide", Diamond, "×", &[]),
    ("parallelGateway", "Split or join", Diamond, "+", &[]),
    ("subProcess", "Subprocess", Frame, "", &[]),
    ("errorBoundary", "Catch an error", Boundary, "", &[]),
    ("timerBoundary", "Time out", Boundary, "", &[Duration]),
];

/// The element names and labels available to the designer.
pub const KINDS: [(&str, &str); STEPS.len()] = {
    let mut kinds = [("", ""); STEPS.len()];
    let mut index = 0;
    while index < STEPS.len() {
        kinds[index] = (STEPS[index].0, STEPS[index].1);
        index += 1;
    }
    kinds
};

impl Presentation {
    pub(super) fn of(kind: &str) -> Self {
        if let Some(&(_, _, figure, glyph, properties)) = STEPS.iter().find(|entry| entry.0 == kind)
        {
            return Self {
                figure,
                glyph,
                properties,
            };
        }
        // Keep unsupported imported shapes visible alongside their diagnostic.
        let figure = if kind.ends_with("Gateway") {
            Diamond
        } else if kind.ends_with("Event") {
            Circle
        } else {
            Box
        };
        Self {
            figure,
            ..Self::default()
        }
    }

    pub(super) fn size(self) -> (f64, f64) {
        match self.figure {
            Diamond => (50.0, 50.0),
            Circle | Terminal | Boundary => (36.0, 36.0),
            Frame => (350.0, 200.0),
            Box => (100.0, 80.0),
        }
    }
}
