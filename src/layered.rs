use crate::{Options, Point, Size, graph::Adjacency};
use alloc::{collections::BinaryHeap, vec, vec::Vec};
use core::cmp::Reverse;

#[derive(Clone, Copy, Default)]
pub(crate) struct Item {
    pub size: Size,
    pub input: f64,
    pub output: f64,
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
    let mut back = vec![false; edges.len()];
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
    if let Some((_, exit)) = terminals {
        rank[exit] = rank.iter().copied().max().unwrap_or(0) + 1;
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
                        .map(|&e| centers[if down { expanded[e].0 } else { expanded[e].1 }])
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
    let min_x = (0..sizes.len())
        .map(|v| centers[v] - sizes[v].width / 2.0)
        .fold(f64::INFINITY, f64::min);
    let mut heights = vec![0.0f64; layers_count];
    for (v, size) in sizes.iter().enumerate() {
        heights[rank[v]] = heights[rank[v]].max(size.height);
    }
    let mut tops = vec![0.0; layers_count];
    for r in 1..layers_count {
        tops[r] = tops[r - 1] + heights[r - 1] + options.layer_spacing;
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
    let port = |v: usize, output: bool| Point {
        x: positions[v].x
            + if v < n {
                if output {
                    items[v].output
                } else {
                    items[v].input
                }
            } else {
                sizes[v].width / 2.0
            },
        y: positions[v].y + if output { sizes[v].height } else { 0.0 },
    };
    let mut routes = vec![Vec::new(); edges.len()];
    let mut exterior = Vec::new();
    for (e, chain) in chains.iter().enumerate() {
        let (a, b) = edges[e];
        if chain.is_empty() {
            let from_y = tops[rank[a]] + heights[rank[a]] + options.layer_spacing / 3.0;
            let to_y = tops[rank[b]] - options.layer_spacing / 3.0;
            exterior.push((from_y.min(to_y), from_y.max(to_y), e, from_y, to_y));
        } else {
            for pair in chain.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let start = port(a, true);
                let end = port(b, false);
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
    }
    exterior.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    let mut occupied = BinaryHeap::<Reverse<(OrderedFloat, usize)>>::new();
    let mut free = BinaryHeap::<Reverse<usize>>::new();
    let mut lanes = 0;
    let mut min_y: f64 = 0.0;
    let mut max_y = tops[layers_count - 1] + heights[layers_count - 1];
    for (low, high, e, from_y, to_y) in exterior {
        while occupied
            .peek()
            .is_some_and(|Reverse((end, _))| end.0 + options.edge_spacing < low)
        {
            let Reverse((_, lane)) = occupied.pop().unwrap();
            free.push(Reverse(lane));
        }
        let lane = free.pop().map_or_else(
            || {
                let lane = lanes;
                lanes += 1;
                lane
            },
            |Reverse(lane)| lane,
        );
        occupied.push(Reverse((OrderedFloat(high), lane)));
        let x = right + (lane + 1) as f64 * options.edge_spacing;
        let (a, b) = edges[e];
        let start = port(a, true);
        let end = port(b, false);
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
    }
    // Terminals have no feedback edges, so their ports stay on the box boundary.
    if min_y < 0.0 {
        for p in &mut positions {
            p.y -= min_y;
        }
        for route in &mut routes {
            for p in route {
                p.y -= min_y;
            }
        }
    }
    positions.truncate(n);
    Drawing {
        positions,
        routes,
        size: Size {
            width: right + (lanes + 1) as f64 * options.edge_spacing,
            height: max_y - min_y,
        },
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
