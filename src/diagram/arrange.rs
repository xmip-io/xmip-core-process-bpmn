//! Where the steps stand that a design's BPMN DI does not place: a design
//! written by hand, or by a tool that saves no drawing. The flow goes from
//! top to bottom, as an orchestration's does (the owner,
//! 2026-12-29): each step stands one rank beneath the last that leads to it,
//! the longest way straight down the first lane, what branches off in lanes
//! to its right, and a boundary's way beside its activity. A flow goes past
//! the steps between its ends in a lane of its own, turns only between
//! ranks, and one that leads back goes to the right of them all. What the
//! design places is never moved: the rest is arranged beneath it.
use std::collections::BTreeMap;

mod grid;
mod stand;

use self::grid::Grid;
use super::{Diagram, Figure, Shape};

/// The free edge around the drawing.
const MARGIN: f64 = 40.0;
/// Between two lanes, and beneath what the design places.
const LANE_GAP: f64 = 50.0;
/// Between an event, a gateway or a boundary and the caption beside it.
const CAPTION: f64 = 8.0;
/// A task arranged here: wide enough for its name in a line or two.
const TASK: (f64, f64) = (180.0, 50.0);
/// Between two boundaries on one activity, and beneath the last.
const RIDER_GAP: f64 = 4.0;
/// The room a subprocess's frame leaves its steps: at its sides, and above.
const FRAME: (f64, f64) = (20.0, 30.0);

/// How one of the drawing's nodes came to stand where it does.
#[derive(Clone, Copy, Debug)]
pub(super) struct Standing {
    /// The subprocess it stands in, by its place among the nodes.
    pub(super) parent: Option<usize>,
    /// Whether the design's BPMN DI places it.
    pub(super) placed: bool,
}

/// What was arranged, by its place among the drawing's nodes and flows.
#[derive(Clone, Debug, Default)]
pub(crate) struct Arranged {
    pub(crate) nodes: Vec<usize>,
    pub(crate) flows: Vec<usize>,
}

/// Every node of `drawn` its design does not place, arranged, and the flows
/// between them routed; `standing` says how each node stands.
pub(super) fn arrange(drawn: &mut Diagram, standing: &[Standing]) -> Arranged {
    let below = drawn
        .nodes
        .iter()
        .zip(standing)
        .filter(|(_, how)| how.placed && how.parent.is_none())
        .map(|(node, _)| node.y + node.height + LANE_GAP)
        .fold(MARGIN, f64::max);
    let mut all = Arranged::default();
    inside(drawn, standing, None, (MARGIN, below), &mut all);
    all
}

/// The steps standing in `parent` arranged from `origin`, onto `all`.
/// Answers the room they take.
fn inside(
    drawn: &mut Diagram,
    standing: &[Standing],
    parent: Option<usize>,
    origin: (f64, f64),
    all: &mut Arranged,
) -> (f64, f64) {
    let mut own = Arranged::default();
    let (placed, free): (Vec<usize>, Vec<usize>) = (0..drawn.nodes.len())
        .filter(|&at| standing.get(at).is_some_and(|how| how.parent == parent))
        .partition(|&at| standing.get(at).is_some_and(|how| how.placed));
    for &at in &placed {
        if let Some(frame) = drawn.nodes.get(at).filter(|n| is_frame(n)) {
            let origin = (frame.x + FRAME.0, frame.y + FRAME.1);
            inside(drawn, standing, Some(at), origin, all);
        }
    }
    // What is in a frame says how large it is, before it is placed itself.
    let mut held = BTreeMap::new();
    for &at in &free {
        let mut content = Arranged::default();
        if drawn.nodes.get(at).is_some_and(is_frame) {
            let room = inside(drawn, standing, Some(at), (0.0, 0.0), &mut content);
            if let Some(frame) = drawn.nodes.get_mut(at)
                && !content.nodes.is_empty()
            {
                frame.width = room.0 + 2.0 * FRAME.0;
                frame.height = room.1 + FRAME.0 + FRAME.1;
            }
        } else if let Some(node) = drawn.nodes.get_mut(at)
            && node.presentation.figure == Figure::Box
        {
            (node.width, node.height) = TASK;
        }
        held.insert(at, content);
    }
    let on = |at: usize| {
        let host = drawn.nodes.get(at)?.attached.as_deref()?;
        let same = |&&other: &&usize| {
            other != at && drawn.nodes.get(other).is_some_and(|node| node.id == host)
        };
        free.iter().chain(&placed).find(same).copied()
    };
    let (riders, steps): (Vec<usize>, Vec<usize>) = free.iter().partition(|&&at| on(at).is_some());
    let riders: Vec<(usize, usize)> = riders
        .into_iter()
        .filter_map(|at| on(at).map(|host| (at, host)))
        .collect();
    // An activity is as high as the boundaries on its side need.
    for &(rider, host) in &riders {
        let on = riders.iter().filter(|(_, other)| *other == host).count();
        let high = drawn.nodes.get(rider).map_or(0.0, |node| node.height) + RIDER_GAP;
        if let Some(host) = drawn.nodes.get_mut(host).filter(|_| free.contains(&host)) {
            host.height = host.height.max(number(on) * high + RIDER_GAP);
        }
    }
    let grid = Grid::of(drawn, &steps, &riders);
    let room = grid.stand(drawn, &steps, &riders, &mut own);
    shift(drawn, &own, origin);
    // A boundary stands on its activity's right edge, the first at the bottom.
    let mut count = BTreeMap::new();
    for &(rider, host) in &riders {
        let nth = count.entry(host).or_insert(0_usize);
        if let Some((x, y)) = drawn
            .nodes
            .get(host)
            .map(|host| (host.x + host.width, host.y + host.height))
            && let Some(node) = drawn.nodes.get_mut(rider)
        {
            node.x = x - node.width / 2.0;
            node.y = y - number(*nth + 1) * (node.height + RIDER_GAP);
            own.nodes.push(rider);
        }
        *nth += 1;
    }
    grid.begin_at_riders(drawn);
    for (at, content) in held {
        if let Some((x, y)) = drawn.nodes.get(at).map(|frame| (frame.x, frame.y)) {
            shift(drawn, &content, (x + FRAME.0, y + FRAME.1));
        }
        own.nodes.extend(content.nodes);
        own.flows.extend(content.flows);
    }
    all.nodes.extend(own.nodes);
    all.flows.extend(own.flows);
    room
}

fn is_frame(node: &Shape) -> bool {
    node.presentation.figure == Figure::Frame
}

/// About how wide a step's caption is written.
fn caption(node: &Shape) -> f64 {
    let words = if node.name.is_empty() {
        &node.id
    } else {
        &node.name
    };
    7.0 * number(words.chars().count())
}

fn number(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// `arranged` moved by `by`.
fn shift(drawn: &mut Diagram, arranged: &Arranged, by: (f64, f64)) {
    for &at in &arranged.nodes {
        if let Some(node) = drawn.nodes.get_mut(at) {
            node.x += by.0;
            node.y += by.1;
        }
    }
    for &at in &arranged.flows {
        if let Some(flow) = drawn.flows.get_mut(at) {
            for point in &mut flow.waypoints {
                point.0 += by.0;
                point.1 += by.1;
            }
        }
    }
}
