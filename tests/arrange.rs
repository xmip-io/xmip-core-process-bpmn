//! A design whose BPMN DI places nothing, or not everything, as it is
//! drawn: no step on another, no flow through a step, nothing the design
//! places moved, and the first edit of the drawing keeping it as it was seen.

use xmip_core_process_bpmn::diagram::{Diagram, diagram};

use help::{bare, checked, edited, process, step};

const ORDER_APPROVAL: &str = include_str!("design/order-approval.bpmn");
const ORDER_IN_PARTS: &str = include_str!("design/order-in-parts.bpmn");

/// What the tests share, under the tests' rules: a helper's panic is the
/// failure of the test that called it.
#[cfg(test)]
mod help {
    use super::{Diagram, diagram};
    use xmip_core_process_bpmn::diagram::{Flow, Shape};
    use xmip_core_process_bpmn::edit::{Edit, apply};

    pub(super) fn step<'d>(drawn: &'d Diagram, id: &str) -> &'d Shape {
        drawn
            .nodes
            .iter()
            .find(|node| node.id == id)
            .unwrap_or_else(|| panic!("no step {id}"))
    }

    /// `text` without its drawing.
    pub(super) fn bare(text: &str) -> String {
        let start = text
            .find("<bpmndi:BPMNDiagram")
            .expect("the design is drawn");
        let close = "</bpmndi:BPMNDiagram>";
        let end = text.find(close).expect("its drawing ends") + close.len();
        format!("{}{}", &text[..start], &text[end..])
    }

    /// A design of one process holding `inner`, and no drawing.
    pub(super) fn process(inner: &str) -> String {
        format!(
            "<definitions xmlns=\"http://www.omg.org/spec/BPMN/20100524/MODEL\" id=\"D\" \
             targetNamespace=\"urn:example\">\n  <process id=\"P\" isExecutable=\"true\">\
             {inner}</process>\n</definitions>\n"
        )
    }

    pub(super) fn edited(text: &str, edit: &str) -> (String, Diagram) {
        let edit: Edit = serde_json::from_str(edit).expect("the test's edit should read");
        let text = apply(text, &edit).unwrap_or_else(|why| panic!("{why}"));
        let drawn = diagram(&text).unwrap_or_else(|why| panic!("{why}\n{text}"));
        (text, drawn)
    }

    /// `text` drawn, no step standing on another and no flow through one.
    pub(super) fn checked(text: &str) -> Diagram {
        let drawn = diagram(text).unwrap_or_else(|why| panic!("{why}\n{text}"));
        for (at, one) in drawn.nodes.iter().enumerate() {
            assert!(one.x >= 0.0 && one.y >= 0.0, "{} is off the page", one.id);
            for other in drawn.nodes.iter().skip(at + 1) {
                let within = |a: &Shape, b: &Shape| a.parent.as_deref() == Some(&b.id);
                let riding = |a: &Shape, b: &Shape| a.attached.as_deref() == Some(&b.id);
                let related = [within, riding]
                    .iter()
                    .any(|holds| holds(one, other) || holds(other, one));
                let apart = one.x + one.width <= other.x
                    || other.x + other.width <= one.x
                    || one.y + one.height <= other.y
                    || other.y + other.height <= one.y;
                assert!(apart || related, "{} stands on {}", one.id, other.id);
            }
        }
        for flow in &drawn.flows {
            assert!(flow.waypoints.len() >= 2, "{} is not routed", flow.id);
            let holds = step(&drawn, &flow.source).parent.clone();
            for ends in flow.waypoints.windows(2) {
                let [a, b] = ends else { continue };
                assert!(
                    a.0.to_bits() == b.0.to_bits() || a.1.to_bits() == b.1.to_bits(),
                    "{} runs aslant",
                    flow.id
                );
                for node in drawn.nodes.iter().filter(|node| node.parent == holds) {
                    let through = a.0.min(b.0) < node.x + node.width
                        && a.0.max(b.0) > node.x
                        && a.1.min(b.1) < node.y + node.height
                        && a.1.max(b.1) > node.y;
                    let own = node.id == flow.source;
                    assert!(!through || own, "{} runs through {}", flow.id, node.id);
                }
            }
        }
        for (at, one) in drawn.flows.iter().enumerate() {
            for other in drawn.flows.iter().skip(at + 1) {
                let related = one.source == other.source || one.target == other.target;
                assert!(
                    related || !share(one, other),
                    "{} runs over {}",
                    one.id,
                    other.id
                );
            }
        }
        drawn
    }

    /// Whether two flows run over each other for a stretch, not merely cross.
    fn share(one: &Flow, other: &Flow) -> bool {
        let over = |a: (f64, f64), b: (f64, f64)| {
            a.0.max(a.1).min(b.0.max(b.1)) > a.0.min(a.1).max(b.0.min(b.1))
        };
        let same =
            |a: [f64; 2], b: [f64; 2]| a.iter().chain(&b).all(|v| v.to_bits() == a[0].to_bits());
        one.waypoints.windows(2).any(|a| {
            other.waypoints.windows(2).any(|b| {
                let ([a, c], [b, d]) = (a, b) else {
                    return false;
                };
                (same([a.0, c.0], [b.0, d.0]) && over((a.1, c.1), (b.1, d.1)))
                    || (same([a.1, c.1], [b.1, d.1]) && over((a.0, c.0), (b.0, d.0)))
            })
        })
    }
}

#[test]
fn a_design_with_no_drawing_is_arranged_from_top_to_bottom() {
    let text = process(
        r#"<startEvent id="S"/><task id="A"/><task id="B"/><endEvent id="E"/>
        <sequenceFlow id="1" sourceRef="S" targetRef="A"/>
        <sequenceFlow id="2" sourceRef="A" targetRef="B"/>
        <sequenceFlow id="3" sourceRef="B" targetRef="E"/>"#,
    );
    let drawn = checked(&text);
    let middle = |id: &str| step(&drawn, id).x + step(&drawn, id).width / 2.0;
    assert!(
        ["A", "B", "E"]
            .iter()
            .all(|id| middle(id).to_bits() == middle("S").to_bits())
    );
    assert!(step(&drawn, "S").y < step(&drawn, "A").y);
    assert!(step(&drawn, "B").y < step(&drawn, "E").y);
    assert!(drawn.flows.iter().all(|flow| flow.waypoints.len() == 2));
}

#[test]
fn what_branches_stands_apart_and_what_skips_a_step_runs_beside_it() {
    let text = process(
        r#"<startEvent id="S"/><exclusiveGateway id="G"/><task id="A"/><task id="B"/>
        <task id="C"/><exclusiveGateway id="J"/><endEvent id="E"/>
        <sequenceFlow id="skip" sourceRef="G" targetRef="J"/>
        <sequenceFlow id="1" sourceRef="S" targetRef="G"/>
        <sequenceFlow id="2" sourceRef="G" targetRef="A"/>
        <sequenceFlow id="3" sourceRef="G" targetRef="B"/>
        <sequenceFlow id="4" sourceRef="A" targetRef="C"/>
        <sequenceFlow id="5" sourceRef="B" targetRef="J"/>
        <sequenceFlow id="6" sourceRef="C" targetRef="J"/>
        <sequenceFlow id="7" sourceRef="J" targetRef="E"/>
        <sequenceFlow id="again" sourceRef="C" targetRef="A"/>"#,
    );
    let drawn = checked(&text);
    let (a, b) = (step(&drawn, "A"), step(&drawn, "B"));
    assert_eq!(a.y, b.y);
    assert!(a.x < b.x, "the longest way goes down the first lane");
    let last = drawn
        .nodes
        .iter()
        .map(|n| n.x + n.width)
        .fold(0.0, f64::max);
    let back = drawn.flows.iter().find(|flow| flow.id == "again");
    let deepest = back.into_iter().flat_map(|flow| &flow.waypoints);
    assert!(deepest.map(|at| at.0).fold(0.0, f64::max) > last);
    assert!(drawn.width > last + 40.0, "the way back is on the page");
}

#[test]
fn a_boundary_stands_on_its_activity_and_a_subprocess_holds_its_steps() {
    let text = process(
        r#"<startEvent id="S"/><subProcess id="Sub"><startEvent id="IS"/><task id="IT"/>
        <endEvent id="IE"/><sequenceFlow id="i1" sourceRef="IS" targetRef="IT"/>
        <sequenceFlow id="i2" sourceRef="IT" targetRef="IE"/></subProcess>
        <boundaryEvent id="Late" attachedToRef="Sub"><timerEventDefinition/></boundaryEvent>
        <boundaryEvent id="Bad" attachedToRef="Sub"><errorEventDefinition/></boundaryEvent>
        <task id="Tell"/><task id="Mend"/><endEvent id="E"/>
        <sequenceFlow id="1" sourceRef="S" targetRef="Sub"/>
        <sequenceFlow id="2" sourceRef="Sub" targetRef="E"/>
        <sequenceFlow id="3" sourceRef="Late" targetRef="Tell"/>
        <sequenceFlow id="4" sourceRef="Bad" targetRef="Mend"/>"#,
    );
    let drawn = checked(&text);
    let sub = step(&drawn, "Sub");
    for id in ["IS", "IT", "IE"] {
        let node = step(&drawn, id);
        assert!(node.x > sub.x && node.x + node.width < sub.x + sub.width);
        assert!(node.y > sub.y && node.y + node.height < sub.y + sub.height);
    }
    for id in ["Late", "Bad"] {
        let node = step(&drawn, id);
        assert_eq!(node.x + node.width / 2.0, sub.x + sub.width);
        assert!(node.y >= sub.y && node.y + node.height < sub.y + sub.height);
    }
    assert!(step(&drawn, "Tell").x > sub.x + sub.width);
}

#[test]
fn a_drawn_design_without_its_drawing_is_arranged_whole() {
    for text in [ORDER_APPROVAL, ORDER_IN_PARTS] {
        let drawn = checked(&bare(text));
        assert!(drawn.problems.is_empty(), "{:?}", drawn.problems);
        assert_eq!(drawn.nodes.len(), diagram(text).expect("draws").nodes.len());
    }
}

#[test]
fn what_the_design_places_stays_and_the_rest_stands_beneath_it() {
    let extra = "<bpmn:task id=\"New\"/></bpmn:process>";
    let text = ORDER_APPROVAL.replacen("</bpmn:process>", extra, 1);
    let (before, after) = (diagram(ORDER_APPROVAL), diagram(&text));
    let (before, after) = (before.expect("draws"), after.expect("draws"));
    for node in &before.nodes {
        assert_eq!(step(&after, &node.id), node);
    }
    let lowest = before.nodes.iter().map(|n| n.y + n.height);
    assert!(step(&after, "New").y > lowest.fold(0.0, f64::max));
}

#[test]
fn the_first_edit_of_the_drawing_keeps_what_was_seen() {
    let text = bare(ORDER_APPROVAL);
    let seen = checked(&text);
    let (moved, drawn) = edited(&text, r#"{"edit":"move","id":"Check","x":500,"y":900}"#);
    assert_eq!(
        (step(&drawn, "Check").x, step(&drawn, "Check").y),
        (500.0, 900.0)
    );
    for node in seen.nodes.iter().filter(|node| node.id != "Check") {
        assert_eq!(step(&drawn, &node.id), node);
    }
    for flow in &seen.flows {
        if flow.source != "Check" && flow.target != "Check" {
            assert!(drawn.flows.contains(flow), "{} moved", flow.id);
        }
    }
    let (again, _) = edited(&moved, r#"{"edit":"move","id":"Check","x":500,"y":900}"#);
    assert_eq!(again, moved, "the drawing is written once");
    let (_, drawn) = edited(
        &text,
        r#"{"edit":"connect","source":"Check","target":"Done"}"#,
    );
    assert_eq!(drawn.nodes, seen.nodes);
    let (renamed, _) = edited(&text, r#"{"edit":"rename","id":"Check","name":"Vet"}"#);
    assert!(!renamed.contains("BPMNShape"), "a name writes no drawing");
}

#[test]
fn a_design_that_makes_no_sense_is_still_drawn() {
    // Every step in a ring, a step in itself, an unknown end, one name twice.
    let text = process(
        r#"<task id="A"/><task id="B"/><task id="B"/><subProcess id="X"><task id="X"/></subProcess>
        <boundaryEvent id="N" attachedToRef="Nowhere"/><boundaryEvent id="O" attachedToRef="O"/>
        <sequenceFlow id="1" sourceRef="A" targetRef="B"/>
        <sequenceFlow id="2" sourceRef="B" targetRef="A"/>
        <sequenceFlow id="3" sourceRef="A" targetRef="A"/>
        <sequenceFlow id="4" sourceRef="A" targetRef="Nowhere"/>"#,
    );
    let drawn = diagram(&text).expect("it draws");
    assert_eq!(drawn.nodes.len(), 7);
    assert!(drawn.width.is_finite() && drawn.height.is_finite());
}
