//! The steps arranged together, in ranks from top to bottom and lanes from
//! left to right, and the lane each flow passes a rank in.
use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::Diagram;

/// A boundary a flow leaves by: its node, and which of its activity's it is.
pub(super) type Rider = (usize, usize);

/// One flow between two of the steps arranged together.
#[derive(Debug)]
pub(super) struct Way {
    /// The flow, by its place among the drawing's.
    pub(super) flow: usize,
    pub(super) from: usize,
    pub(super) to: usize,
    /// The boundary it leaves by.
    pub(super) rider: Option<Rider>,
    /// Whether it leads back to a step before it.
    pub(super) back: bool,
    /// The lane it takes in each rank between its ends.
    pub(super) lanes: Vec<usize>,
}

/// Steps in ranks and lanes. A step here is its place among those arranged.
#[derive(Debug)]
pub(super) struct Grid {
    pub(super) ways: Vec<Way>,
    pub(super) rank: Vec<usize>,
    pub(super) lane: Vec<usize>,
}

/// A step or a passing flow that wants a lane in the rank being filled.
struct Wanting {
    lane: usize,
    /// By a boundary, passing by, the shorter way, and as written: later.
    after: (bool, bool, Reverse<usize>, usize),
    who: Who,
}

enum Who {
    Step(usize),
    Way(usize),
}

impl Grid {
    pub(super) fn of(drawn: &Diagram, steps: &[usize], riders: &[(usize, usize)]) -> Self {
        let mut places: BTreeMap<&str, (usize, Option<Rider>)> = BTreeMap::new();
        for (step, &at) in steps.iter().enumerate() {
            if let Some(node) = drawn.nodes.get(at) {
                places.entry(&node.id).or_insert((step, None));
            }
        }
        let mut count = BTreeMap::new();
        for &(rider, host) in riders {
            let nth = count.entry(host).or_insert(0_usize);
            if let Some(step) = steps.iter().position(|&at| at == host)
                && let Some(node) = drawn.nodes.get(rider)
            {
                places
                    .entry(&node.id)
                    .or_insert((step, Some((rider, *nth))));
            }
            *nth += 1;
        }
        let ways = drawn
            .flows
            .iter()
            .enumerate()
            .filter_map(|(flow, drawn)| {
                let &(from, rider) = places.get(drawn.source.as_str())?;
                let &(to, _) = places.get(drawn.target.as_str())?;
                Some(Way {
                    flow,
                    from,
                    to,
                    rider,
                    back: false,
                    lanes: Vec::new(),
                })
            })
            .collect();
        let mut grid = Self {
            ways,
            rank: vec![0; steps.len()],
            lane: vec![0; steps.len()],
        };
        let left = grid.ranks();
        grid.lanes(&left);
        grid
    }

    /// The rank each step stands in, and which ways lead back. Answers how
    /// many steps the longest way from each still takes.
    fn ranks(&mut self) -> Vec<usize> {
        let steps = self.rank.len();
        let mut out = vec![Vec::new(); steps];
        let mut entered = vec![false; steps];
        for (at, way) in self.ways.iter().enumerate() {
            if let Some(out) = out.get_mut(way.from) {
                out.push((at, way.to));
            }
            if let Some(entered) = entered.get_mut(way.to) {
                *entered = true;
            }
        }
        let (starts, others): (Vec<usize>, Vec<usize>) =
            (0..steps).partition(|&step| entered.get(step) == Some(&false));
        // Depth first: a way to a step still being walked leads back.
        let mut seen = vec![false; steps];
        let mut walking = vec![false; steps];
        let mut done = Vec::with_capacity(steps);
        for start in starts.into_iter().chain(others) {
            let mut path = vec![(start, 0_usize)];
            while let Some((step, next)) = path.last_mut() {
                let step = *step;
                if *next == 0 {
                    if seen.get(step) == Some(&true) {
                        path.pop();
                        continue;
                    }
                    mark(&mut seen, step, true);
                    mark(&mut walking, step, true);
                }
                let following = out.get(step).and_then(|out| out.get(*next)).copied();
                *next += 1;
                match following {
                    Some((way, to)) if walking.get(to) == Some(&true) => {
                        if let Some(way) = self.ways.get_mut(way) {
                            way.back = true;
                        }
                    }
                    Some((_, to)) if seen.get(to) == Some(&false) => path.push((to, 0)),
                    Some(_) => {}
                    None => {
                        mark(&mut walking, step, false);
                        done.push(step);
                        path.pop();
                    }
                }
            }
        }
        let mut left = vec![0; steps];
        let ahead = |way: usize| self.ways.get(way).is_some_and(|way| !way.back);
        for &step in &done {
            let longest = out
                .get(step)
                .into_iter()
                .flatten()
                .filter(|&&(way, _)| ahead(way))
                .filter_map(|&(_, to)| left.get(to).map(|left: &usize| left + 1))
                .max();
            mark(&mut left, step, longest.unwrap_or(0));
        }
        for &step in done.iter().rev() {
            let next = self.rank.get(step).map_or(0, |rank| rank + 1);
            for &(way, to) in out.get(step).into_iter().flatten() {
                if ahead(way)
                    && let Some(rank) = self.rank.get_mut(to)
                {
                    *rank = next.max(*rank);
                }
            }
        }
        left
    }

    /// The lane each step stands in, and each way passes a rank in, one
    /// rank after the other: each as near the lane it comes from as is free.
    fn lanes(&mut self, left: &[usize]) {
        let ranks = self.rank.iter().max().map_or(0, |last| last + 1);
        for rank in 0..ranks {
            let mut wanting = Vec::new();
            for (step, _) in self.rank.iter().enumerate().filter(|c| *c.1 == rank) {
                let nearest = self
                    .ways
                    .iter()
                    .filter(|way| way.to == step && !way.back)
                    .map(|way| (self.coming(way), way.rider.is_some()))
                    .min()
                    .unwrap_or((0, false));
                let left = left.get(step).copied().unwrap_or(0);
                wanting.push(Wanting {
                    lane: nearest.0,
                    after: (nearest.1, false, Reverse(left), step),
                    who: Who::Step(step),
                });
            }
            for (at, way) in self.ways.iter().enumerate() {
                if !way.back && self.rank_of(way.from) < rank && rank < self.rank_of(way.to) {
                    wanting.push(Wanting {
                        lane: self.coming(way),
                        after: (way.rider.is_some(), true, Reverse(0), at),
                        who: Who::Way(at),
                    });
                }
            }
            wanting.sort_by_key(|one| (one.lane, one.after));
            let mut free = 0;
            for one in wanting {
                let lane = one.lane.max(free);
                free = lane + 1;
                match one.who {
                    Who::Step(step) => mark(&mut self.lane, step, lane),
                    Who::Way(way) => {
                        if let Some(way) = self.ways.get_mut(way) {
                            way.lanes.push(lane);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn rank_of(&self, step: usize) -> usize {
        self.rank.get(step).copied().unwrap_or(0)
    }

    pub(super) fn lane_of(&self, step: usize) -> usize {
        self.lane.get(step).copied().unwrap_or(0)
    }

    /// The lane `way` comes from: a boundary's is the one beside its activity.
    fn coming(&self, way: &Way) -> usize {
        way.lanes
            .last()
            .copied()
            .unwrap_or_else(|| self.lane_of(way.from) + usize::from(way.rider.is_some()))
    }
}

/// `marks` with `step`'s made `value`.
fn mark<T>(marks: &mut [T], step: usize, value: T) {
    if let Some(mark) = marks.get_mut(step) {
        *mark = value;
    }
}
