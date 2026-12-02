use crate::{
    Options, Point, Size,
    alignment::{Alignment, port_offset},
    graph::Adjacency,
};
use alloc::{collections::BinaryHeap, vec, vec::Vec};
use core::cmp::Reverse;

#[derive(Clone, Copy, Default)]
pub(crate) struct Item {
    pub size: Size,
    pub input: f64,
    pub output: f64,
    pub node: bool,
    pub band: u8,
}

pub(crate) struct Drawing {
    pub positions: Vec<Point>,
    pub routes: Vec<Vec<Point>>,
    pub size: Size,
}

fn add(points: &mut Vec<Point>, p: Point) {
    if points.last() == Some(&p) {
        return;
    }
    if points.len() >= 2 {
        let a = points[points.len() - 2];
        let b = points[points.len() - 1];
        if (a.x == b.x && b.x == p.x && (b.y - a.y) * (p.y - b.y) >= 0.0)
            || (a.y == b.y && b.y == p.y && (b.x - a.x) * (p.x - b.x) >= 0.0)
        {
            points.pop();
        }
    }
    points.push(p);
}

pub(crate) fn append(points: &mut Vec<Point>, p: Point) {
    add(points, p);
}

pub(crate) fn draw(
    items: &[Item],
    edges: &[(usize, usize)],
    terminals: Option<(usize, usize)>,
    options: &Options,
) -> Drawing {
    let n = items.len();
    let adj = Adjacency::new(n, edges, false, false);
    let mut state = vec![0u8; n];
    let mut back: Vec<_> = edges
        .iter()
        .map(|&(a, b)| items[a].band > items[b].band && Some(b) != terminals.map(|t| t.1))
        .collect();
    let mut order = Vec::with_capacity(n);
    let mut stack = Vec::new();
    let first = terminals.map_or(0, |(a, _)| a);
    for root in core::iter::once(first).chain(0..n) {
        if state[root] != 0 {
            continue;
        }
        state[root] = 1;
        stack.push((root, 0));
        while let Some((v, next)) = stack.last_mut() {
            if *next == adj.at(*v).len() {
                state[*v] = 2;
                order.push(*v);
                stack.pop();
                continue;
            }
            let e = adj.at(*v)[*next];
            *next += 1;
            let w = edges[e].1;
            if back[e] {
                continue;
            }
            if state[w] == 1 {
                back[e] = true;
            } else if state[w] == 0 {
                state[w] = 1;
                stack.push((w, 0));
            }
        }
    }
    let mut rank = vec![0usize; n];
    for &v in order.iter().rev() {
        for &e in adj.at(v) {
            if !back[e] {
                rank[edges[e].1] = rank[edges[e].1].max(rank[v] + 1);
            }
        }
    }
    let main_bottom = (0..n)
        .filter(|&v| items[v].band == 0 && Some(v) != terminals.map(|t| t.1))
        .map(|v| rank[v])
        .max()
        .unwrap_or(0);
    let other_top = (0..n)
        .filter(|&v| items[v].band == 1)
        .map(|v| rank[v])
        .min()
        .unwrap_or(0);
    for v in 0..n {
        if items[v].band == 1 {
            rank[v] = rank[v] - other_top + main_bottom + 1;
        }
    }
    if let Some((_, exit)) = terminals {
        rank[exit] = rank
            .iter()
            .enumerate()
            .filter(|&(v, _)| v != exit)
            .map(|(_, &r)| r)
            .max()
            .unwrap_or(0)
            + 1;
    }
    let layers_count = rank.iter().copied().max().unwrap_or(0) + 1;
    let mut sizes: Vec<_> = items.iter().map(|item| item.size).collect();
    let mut chains = Vec::with_capacity(edges.len());
    let mut expanded = Vec::with_capacity(edges.len());
    let mut budget = edges.len().saturating_mul(options.dummy_budget_per_edge);
    for (e, &(a, b)) in edges.iter().enumerate() {
        let span = rank[b].saturating_sub(rank[a]);
        if back[e]
            || span == 0
            || (span > 1 && (span > options.max_dummy_span || span - 1 > budget))
        {
            chains.push(Vec::new());
            continue;
        }
        let mut chain = vec![a];
        for layer in rank[a] + 1..rank[b] {
            let dummy = sizes.len();
            sizes.push(Size {
                width: options.edge_spacing,
                height: 0.0,
            });
            rank.push(layer);
            expanded.push((*chain.last().unwrap(), dummy));
            chain.push(dummy);
            budget -= 1;
        }
        expanded.push((*chain.last().unwrap(), b));
        chain.push(b);
        chains.push(chain);
    }
    let mut layers = vec![Vec::new(); layers_count];
    for (v, &r) in rank.iter().enumerate() {
        layers[r].push(v);
    }
    let incoming = Adjacency::new(sizes.len(), &expanded, true, false);
    let outgoing = Adjacency::new(sizes.len(), &expanded, false, false);
    let mut position = vec![0.0; sizes.len()];
    let mut score = position.clone();
    for layer in &layers {
        for (i, &v) in layer.iter().enumerate() {
            position[v] = i as f64;
        }
    }
    for pass in 0..options.ordering_sweeps {
        let down = pass % 2 == 0;
        for step in 0..layers_count {
            let r = if down { step } else { layers_count - 1 - step };
            for &v in &layers[r] {
                let neighbors = if down { incoming.at(v) } else { outgoing.at(v) };
                score[v] = if neighbors.is_empty() {
                    position[v]
                } else {
                    neighbors
                        .iter()
                        .map(|&e| position[if down { expanded[e].0 } else { expanded[e].1 }])
                        .sum::<f64>()
                        / neighbors.len() as f64
                };
            }
            layers[r].sort_unstable_by(|&a, &b| {
                score[a]
                    .total_cmp(&score[b])
                    .then_with(|| position[a].total_cmp(&position[b]))
                    .then(a.cmp(&b))
            });
            for (i, &v) in layers[r].iter().enumerate() {
                position[v] = i as f64;
            }
        }
    }
    let mut centers = vec![0.0; sizes.len()];
    for layer in &layers {
        let mut x = 0.0;
        for &v in layer {
            centers[v] = x + sizes[v].width / 2.0;
            x += sizes[v].width + options.node_spacing;
        }
        let width = (x - options.node_spacing).max(0.0);
        for &v in layer {
            centers[v] -= width / 2.0;
        }
    }
    // Isotonic regression keeps each layer ordered and separated.
    let mut blocks = Vec::<(usize, usize, f64, usize)>::new();
    let mut offsets = Vec::new();
    for pass in 0..options.alignment_sweeps {
        let down = pass % 2 == 0;
        for step in 0..layers_count {
            let r = if down { step } else { layers_count - 1 - step };
            let layer = &layers[r];
            blocks.clear();
            offsets.clear();
            let mut offset = 0.0;
            for (i, &v) in layer.iter().enumerate() {
                if i > 0 {
                    offset +=
                        (sizes[layer[i - 1]].width + sizes[v].width) / 2.0 + options.node_spacing;
                }
                offsets.push(offset);
                let neighbors = if down { incoming.at(v) } else { outgoing.at(v) };
                let target = if neighbors.is_empty() {
                    centers[v]
                } else {
                    neighbors
                        .iter()
                        .map(|&e| {
                            if down {
                                let a = expanded[e].0;
                                centers[a] + port_offset(items, a, true)
                                    - port_offset(items, v, false)
                            } else {
                                let b = expanded[e].1;
                                centers[b] + port_offset(items, b, false)
                                    - port_offset(items, v, true)
                            }
                        })
                        .sum::<f64>()
                        / neighbors.len() as f64
                };
                blocks.push((i, i + 1, target - offset, 1));
                while blocks.len() > 1 {
                    let b = blocks[blocks.len() - 1];
                    let a = blocks[blocks.len() - 2];
                    if a.2 / a.3 as f64 <= b.2 / b.3 as f64 {
                        break;
                    }
                    blocks.pop();
                    blocks.pop();
                    blocks.push((a.0, b.1, a.2 + b.2, a.3 + b.3));
                }
            }
            for &(start, end, sum, count) in &blocks {
                for i in start..end {
                    centers[layer[i]] = sum / count as f64 + offsets[i];
                }
            }
        }
    }
    if options.alignment_sweeps > 0 {
        Alignment {
            items,
            sizes: &sizes,
            layers: &layers,
            edges: &expanded,
            incoming: &incoming,
            outgoing: &outgoing,
            original_edges: edges,
        }
        .straighten(&mut centers, options.node_spacing);
    }
    let min_x = (0..sizes.len())
        .map(|v| centers[v] - sizes[v].width / 2.0)
        .fold(f64::INFINITY, f64::min);
    let gap = options
        .layer_spacing
        .max(2.0 * options.port_stub_length + options.edge_spacing);
    let mut heights = vec![0.0f64; layers_count];
    for (v, size) in sizes.iter().enumerate() {
        heights[rank[v]] = heights[rank[v]].max(size.height);
    }
    let mut tops = vec![0.0; layers_count];
    for r in 1..layers_count {
        tops[r] = tops[r - 1] + heights[r - 1] + gap;
    }
    let mut positions = Vec::with_capacity(sizes.len());
    let mut right: f64 = 0.0;
    for v in 0..sizes.len() {
        let x = centers[v] - sizes[v].width / 2.0 - min_x + options.edge_spacing;
        positions.push(Point {
            x,
            y: tops[rank[v]] + (heights[rank[v]] - sizes[v].height) / 2.0,
        });
        right = right.max(x + sizes[v].width);
    }
    let center = |v: usize| positions[v].x + sizes[v].width / 2.0;
    let mut envelope = Envelope::new(layers_count);
    for v in 0..sizes.len() {
        envelope.include(rank[v], positions[v].x, positions[v].x + sizes[v].width);
    }
    envelope.build();
    let mut exterior = Vec::new();
    for (e, chain) in chains.iter().enumerate() {
        if chain.is_empty() {
            let (a, b) = edges[e];
            let from_y = tops[rank[a]] + heights[rank[a]] + options.port_stub_length.max(gap / 3.0);
            let to_y = tops[rank[b]] - options.port_stub_length.max(gap / 3.0);
            exterior.push((from_y.min(to_y), from_y.max(to_y), e, from_y, to_y));
        }
    }
    exterior.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    let mut lanes = [Lanes::default(), Lanes::default()];
    let mut lane_x = vec![0.0; edges.len()];
    for &(low, high, e, _, _) in &exterior {
        let (a, b) = edges[e];
        let (left, right) = envelope.query(rank[a].min(rank[b]), rank[a].max(rank[b]) + 1);
        let candidates = [
            left - (lanes[0].next(low, options.edge_spacing) + 1) as f64 * options.edge_spacing,
            right + (lanes[1].next(low, options.edge_spacing) + 1) as f64 * options.edge_spacing,
        ];
        let cost = |x: f64| (x - center(a)).abs() + (x - center(b)).abs();
        let side = usize::from(cost(candidates[1]) <= cost(candidates[0]));
        lanes[side].occupy(high);
        lane_x[e] = candidates[side];
    }
    let incoming_edges = Adjacency::new(n, edges, true, false);
    let mut start_x = vec![0.0; edges.len()];
    let mut end_x = start_x.clone();
    let mut sorted = Vec::new();
    for v in 0..n {
        for output in [true, false] {
            let incident = if output {
                adj.at(v)
            } else {
                incoming_edges.at(v)
            };
            sorted.clear();
            sorted.extend_from_slice(incident);
            let neighbor_x = |e: usize| {
                let chain = &chains[e];
                if chain.is_empty() {
                    lane_x[e]
                } else {
                    center(chain[if output { 1 } else { chain.len() - 2 }])
                }
            };
            sorted
                .sort_unstable_by(|&a, &b| neighbor_x(a).total_cmp(&neighbor_x(b)).then(a.cmp(&b)));
            for (i, &e) in sorted.iter().enumerate() {
                let offset = if items[v].node && sorted.len() > 1 {
                    sizes[v].width * ((i + 1) as f64 / (sorted.len() + 1) as f64)
                } else if output {
                    items[v].output
                } else {
                    items[v].input
                };
                if output {
                    start_x[e] = positions[v].x + offset;
                } else {
                    end_x[e] = positions[v].x + offset;
                }
            }
        }
    }
    let port = |v: usize, e: usize, output: bool| Point {
        x: if v < n {
            if output { start_x[e] } else { end_x[e] }
        } else {
            center(v)
        },
        y: positions[v].y + if output { sizes[v].height } else { 0.0 },
    };
    let mut routes = vec![Vec::new(); edges.len()];
    for (e, chain) in chains.iter().enumerate() {
        for pair in chain.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let start = port(a, e, true);
            let end = port(b, e, false);
            let mid = (tops[rank[a]] + heights[rank[a]] + tops[rank[b]]) / 2.0;
            for p in [
                start,
                Point { x: start.x, y: mid },
                Point { x: end.x, y: mid },
                end,
            ] {
                add(&mut routes[e], p);
            }
        }
    }
    let mut min_y: f64 = 0.0;
    let mut max_y = tops[layers_count - 1] + heights[layers_count - 1];
    let mut left: f64 = 0.0;
    for (low, high, e, from_y, to_y) in exterior {
        let (a, b) = edges[e];
        let x = lane_x[e];
        let start = port(a, e, true);
        let end = port(b, e, false);
        for p in [
            start,
            Point {
                x: start.x,
                y: from_y,
            },
            Point { x, y: from_y },
            Point { x, y: to_y },
            Point { x: end.x, y: to_y },
            end,
        ] {
            add(&mut routes[e], p);
        }
        min_y = min_y.min(low);
        max_y = max_y.max(high);
        left = left.min(x - options.edge_spacing);
        right = right.max(x);
    }
    for p in &mut positions {
        p.x -= left;
        p.y -= min_y;
    }
    for route in &mut routes {
        for p in route {
            p.x -= left;
            p.y -= min_y;
        }
    }
    positions.truncate(n);
    Drawing {
        positions,
        routes,
        size: Size {
            width: right - left + options.edge_spacing,
            height: max_y - min_y,
        },
    }
}

#[derive(Default)]
struct Lanes {
    occupied: BinaryHeap<Reverse<(OrderedFloat, usize)>>,
    free: BinaryHeap<Reverse<usize>>,
    count: usize,
}
impl Lanes {
    fn next(&mut self, low: f64, spacing: f64) -> usize {
        while self
            .occupied
            .peek()
            .is_some_and(|Reverse((end, _))| end.0 + spacing < low)
        {
            let Reverse((_, lane)) = self.occupied.pop().unwrap();
            self.free.push(Reverse(lane));
        }
        self.free.peek().map_or(self.count, |Reverse(lane)| *lane)
    }
    fn occupy(&mut self, high: f64) {
        let lane = self.free.pop().map_or_else(
            || {
                let lane = self.count;
                self.count += 1;
                lane
            },
            |Reverse(lane)| lane,
        );
        self.occupied.push(Reverse((OrderedFloat(high), lane)));
    }
}

struct Envelope {
    width: usize,
    ranges: Vec<(f64, f64)>,
}
impl Envelope {
    fn new(n: usize) -> Self {
        let width = n.next_power_of_two();
        Self {
            width,
            ranges: vec![(f64::INFINITY, f64::NEG_INFINITY); width * 2],
        }
    }
    fn include(&mut self, rank: usize, left: f64, right: f64) {
        let range = &mut self.ranges[self.width + rank];
        range.0 = range.0.min(left);
        range.1 = range.1.max(right);
    }
    fn build(&mut self) {
        for i in (1..self.width).rev() {
            let (a, b) = (self.ranges[i * 2], self.ranges[i * 2 + 1]);
            self.ranges[i] = (a.0.min(b.0), a.1.max(b.1));
        }
    }
    fn query(&self, mut start: usize, mut end: usize) -> (f64, f64) {
        start += self.width;
        end += self.width;
        let mut result = (f64::INFINITY, f64::NEG_INFINITY);
        while start < end {
            if start % 2 == 1 {
                result.0 = result.0.min(self.ranges[start].0);
                result.1 = result.1.max(self.ranges[start].1);
                start += 1;
            }
            if end % 2 == 1 {
                end -= 1;
                result.0 = result.0.min(self.ranges[end].0);
                result.1 = result.1.max(self.ranges[end].1);
            }
            start /= 2;
            end /= 2;
        }
        result
    }
}

#[derive(Clone, Copy, PartialEq)]
struct OrderedFloat(f64);
impl Eq for OrderedFloat {}
impl PartialOrd for OrderedFloat {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for OrderedFloat {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}
