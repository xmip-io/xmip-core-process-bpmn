//! Every step of a grid stood in its cell, and every flow between them
//! routed: how wide each lane and how high each rank is, and where in the
//! gap between two ranks each flow turns.
use super::grid::{Grid, Rider};
use super::{Arranged, CAPTION, LANE_GAP, caption, number};
use crate::diagram::{Diagram, Figure};

/// How far beside its lane a boundary's flow goes down.
const BESIDE: f64 = 14.0;
/// Between two flows that turn between the same two ranks.
const TRACK: f64 = 20.0;
/// The last turn above a rank, so the arrow is seen.
const ARROW: f64 = 26.0;

impl Grid {
    /// Every step stood in its cell and every way routed, from 0, 0, onto
    /// `own`. Answers the room they take, across and down.
    pub(super) fn stand(
        &self,
        drawn: &mut Diagram,
        steps: &[usize],
        riders: &[Rider],
        own: &mut Arranged,
    ) -> (f64, f64) {
        let ranks = self.rank.iter().max().map_or(0, |last| last + 1);
        let passed = self.ways.iter().flat_map(|way| &way.lanes);
        let lanes = self.lane.iter().chain(passed).max().map_or(0, |l| l + 1);
        let mut high = vec![0.0_f64; ranks];
        // How far a lane reaches to either side of the line its steps stand on.
        let mut wide = vec![(0.0_f64, 0.0_f64); lanes];
        for (step, &at) in steps.iter().enumerate() {
            let Some(node) = drawn.nodes.get(at) else {
                continue;
            };
            let half = node.width / 2.0;
            let beside = match node.presentation.figure {
                Figure::Box | Figure::Frame => riders
                    .iter()
                    .filter(|(_, host)| *host == at)
                    .filter_map(|(rider, _)| drawn.nodes.get(*rider))
                    .map(|rider| rider.width / 2.0 + CAPTION + caption(rider))
                    .fold(0.0, f64::max),
                _ => CAPTION + caption(node).min(120.0),
            };
            if let Some(high) = high.get_mut(self.rank_of(step)) {
                *high = high.max(node.height);
            }
            if let Some(wide) = wide.get_mut(self.lane_of(step)) {
                *wide = (wide.0.max(half), wide.1.max(half + beside));
            }
        }
        let mut centers = Vec::with_capacity(lanes);
        let mut right = -LANE_GAP;
        for (before, after) in &wide {
            let line = right + LANE_GAP + before;
            centers.push(line);
            right = line + after;
        }
        right += TRACK;
        let turns = self.turns(&centers, &wide, &mut right);
        let (starts, tracks, bottom) = down(&high, &turns);

        for (step, &at) in steps.iter().enumerate() {
            let rank = self.rank_of(step);
            if let Some(node) = drawn.nodes.get_mut(at)
                && let (Some(start), Some(high)) = (starts.get(rank), high.get(rank))
                && let Some(line) = centers.get(self.lane_of(step))
            {
                node.x = line - node.width / 2.0;
                node.y = start + ((high - node.height) / 2.0).floor();
                own.nodes.push(at);
            }
        }
        for (at, way) in self.ways.iter().enumerate() {
            let ends = (steps.get(way.from), steps.get(way.to));
            let (Some(from), Some(to)) = (
                ends.0.and_then(|&at| drawn.nodes.get(at)),
                ends.1.and_then(|&at| drawn.nodes.get(at)),
            ) else {
                continue;
            };
            let leaves = turns
                .iter()
                .find(|turn| turn.way == at)
                .map_or(from.x + from.width / 2.0, |turn| turn.from);
            let mut points = vec![(leaves, from.y + from.height)];
            for (turn, y) in turns.iter().zip(&tracks).filter(|(turn, _)| turn.way == at) {
                if turn.is_made() {
                    points.push((turn.from, *y));
                    points.push((turn.to, *y));
                }
            }
            points.push((to.x + to.width / 2.0, to.y));
            if let Some(flow) = drawn.flows.get_mut(way.flow)
                && flow.waypoints.is_empty()
            {
                flow.waypoints = points;
                own.flows.push(way.flow);
            }
        }
        (right, bottom)
    }

    /// Where every way turns, a way's turns in its order; what leads back is
    /// given a line of its own at `right`, which moves past it.
    fn turns(&self, lines: &[f64], wide: &[(f64, f64)], right: &mut f64) -> Vec<Turn> {
        let at = |lane: usize| lines.get(lane).copied().unwrap_or(0.0);
        let mut turns = Vec::new();
        for (index, way) in self.ways.iter().enumerate() {
            let lane = self.lane_of(way.from);
            let leaves = way.rider.map_or_else(
                || at(lane),
                |(_, nth)| {
                    let after = wide.get(lane).map_or(0.0, |wide| wide.1);
                    at(lane) + after + BESIDE + 8.0 * number(nth.min(2))
                },
            );
            let ends = at(self.lane_of(way.to));
            let mut gap = self.rank_of(way.from) + 1;
            let mut from = leaves;
            if way.back {
                turns.push(Turn {
                    way: index,
                    gap,
                    from,
                    to: *right,
                });
                gap = self.rank_of(way.to);
                from = *right;
                *right += TRACK;
            }
            for to in way.lanes.iter().map(|&lane| at(lane)).chain([ends]) {
                turns.push(Turn {
                    way: index,
                    gap,
                    from,
                    to,
                });
                (gap, from) = (gap + 1, to);
            }
        }
        turns
    }

    /// Every way that leaves by a boundary begun at it, once those stand.
    pub(super) fn begin_at_riders(&self, drawn: &mut Diagram) {
        for way in &self.ways {
            if let Some((rider, _)) = way.rider
                && let Some(node) = drawn.nodes.get(rider)
                && let Some(flow) = drawn.flows.get_mut(way.flow)
                && let Some(first) = flow.waypoints.first_mut()
            {
                let y = node.y + node.height / 2.0;
                first.1 = y;
                flow.waypoints.insert(0, (node.x + node.width, y));
            }
        }
    }
}

/// A way going from one line to another in the gap above a rank.
#[derive(Clone, Copy, Debug)]
struct Turn {
    way: usize,
    gap: usize,
    from: f64,
    to: f64,
}

impl Turn {
    /// Whether it turns at all, or goes straight on.
    fn is_made(&self) -> bool {
        !level(self.from, self.to)
    }
}

/// Whether two lines are one: both are a lane's, or neither is.
fn level(one: f64, other: f64) -> bool {
    one.total_cmp(&other).is_eq()
}

/// Where each rank of the height `high` starts, where each turn is made, and
/// where the last gap ends. Ways that come on one line turn together. What
/// goes to the right turns first, the rightmost before the others, and what
/// goes to the left after it, the leftmost first: so few cross.
fn down(high: &[f64], turns: &[Turn]) -> (Vec<f64>, Vec<f64>, f64) {
    let mut starts = Vec::with_capacity(high.len());
    let mut tracks = vec![0.0; turns.len()];
    let mut y = 0.0;
    for gap in 0..=high.len() {
        let mut lines: Vec<(f64, bool)> = Vec::new();
        for turn in turns.iter().filter(|t| t.gap == gap && t.is_made()) {
            let right = turn.to > turn.from;
            match lines.iter_mut().find(|line| level(line.0, turn.from)) {
                Some(line) => line.1 |= right,
                None => lines.push((turn.from, right)),
            }
        }
        let order = |&(line, right): &(f64, bool)| if right { -line } else { line };
        lines.sort_by(|a, b| b.1.cmp(&a.1).then(order(a).total_cmp(&order(b))));
        let lines = apart(lines, |from, line| {
            turns
                .iter()
                .any(|turn| turn.gap == gap && level(turn.from, from) && level(turn.to, line))
        });
        for (turn, track) in turns.iter().zip(&mut tracks).filter(|t| t.0.gap == gap) {
            let nth = lines.iter().position(|&line| level(line, turn.from));
            *track = y + TRACK * number(nth.unwrap_or(0) + 1);
        }
        let outer = gap == 0 || gap == high.len();
        if !(outer && lines.is_empty()) {
            y += TRACK * number(lines.len().max(1)) + ARROW;
        }
        if let Some(high) = high.get(gap) {
            starts.push(y);
            y += high;
        }
    }
    (starts, tracks, y)
}

/// The lines in their order, but one that ways leave from before those whose
/// ways `arrive` at it: else the two would share a stretch and read as one.
/// Where each waits for the other, the order given holds.
fn apart(mut lines: Vec<(f64, bool)>, arrive: impl Fn(f64, f64) -> bool) -> Vec<f64> {
    let mut ordered = Vec::with_capacity(lines.len());
    while !lines.is_empty() {
        let waits = |from: f64| {
            let mut others = lines.iter().filter(|other| !level(other.0, from));
            others.any(|other| arrive(from, other.0))
        };
        let next = lines.iter().position(|line| !waits(line.0));
        ordered.push(lines.remove(next.unwrap_or(0)).0);
    }
    ordered
}
