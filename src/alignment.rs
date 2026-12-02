use crate::{Size, graph::Adjacency, layered::Item};
use alloc::{vec, vec::Vec};

pub(crate) fn port_offset(items: &[Item], v: usize, output: bool) -> f64 {
    items.get(v).map_or(0.0, |item| {
        (if output { item.output } else { item.input }) - item.size.width / 2.0
    })
}

pub(crate) struct Alignment<'a> {
    pub items: &'a [Item],
    pub sizes: &'a [Size],
    pub layers: &'a [Vec<usize>],
    pub edges: &'a [(usize, usize)],
    pub incoming: &'a Adjacency,
    pub outgoing: &'a Adjacency,
    pub original_edges: &'a [(usize, usize)],
}

impl Alignment<'_> {
    /// Align unbranched paths while preserving the order within every layer.
    pub fn straighten(&self, centers: &mut [f64], spacing: f64) {
        let &Self {
            items,
            sizes,
            layers,
            edges,
            incoming,
            outgoing,
            original_edges,
        } = self;
        let original_in = Adjacency::new(items.len(), original_edges, true, false);
        let original_out = Adjacency::new(items.len(), original_edges, false, false);
        let n = sizes.len();
        let mut group = vec![0; n];
        let mut offset = vec![0.0; n];
        let mut count = 0;
        for layer in layers {
            for &v in layer {
                let parent = incoming.at(v).first().map(|&e| edges[e].0);
                if let Some(p) = parent.filter(|&p| {
                    incoming.at(v).len() == 1
                        && outgoing.at(p).len() == 1
                        && (v >= items.len() || original_in.at(v).len() == 1)
                        && (p >= items.len() || original_out.at(p).len() == 1)
                }) {
                    group[v] = group[p];
                    offset[v] =
                        offset[p] + port_offset(items, p, true) - port_offset(items, v, false);
                } else {
                    group[v] = count;
                    count += 1;
                }
            }
        }
        if count == n {
            return;
        }
        let mut constraints = Vec::with_capacity(n);
        let mut distance = Vec::with_capacity(n);
        let mut degree = vec![0; count];
        for layer in layers {
            for pair in layer.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                constraints.push((group[a], group[b]));
                distance.push(
                    (sizes[a].width + sizes[b].width) / 2.0 + spacing + offset[a] - offset[b],
                );
                degree[group[b]] += 1;
            }
        }
        let adjacency = Adjacency::new(count, &constraints, false, false);
        let mut queue: Vec<_> = (0..count).filter(|&g| degree[g] == 0).collect();
        let mut x = vec![f64::NEG_INFINITY; count];
        for v in 0..n {
            x[group[v]] = x[group[v]].max(sizes[v].width / 2.0 - offset[v]);
        }
        let mut next = 0;
        while next < queue.len() {
            let a = queue[next];
            next += 1;
            for &e in adjacency.at(a) {
                let b = constraints[e].1;
                x[b] = x[b].max(x[a] + distance[e]);
                degree[b] -= 1;
                if degree[b] == 0 {
                    queue.push(b);
                }
            }
        }
        // Conflicting chains can form a cycle of horizontal constraints.
        if queue.len() == count {
            let width = (0..n)
                .map(|v| x[group[v]] + offset[v] + sizes[v].width / 2.0)
                .fold(0.0f64, f64::max);
            let old_left = (0..n)
                .map(|v| centers[v] - sizes[v].width / 2.0)
                .fold(f64::INFINITY, f64::min);
            let old_right = (0..n)
                .map(|v| centers[v] + sizes[v].width / 2.0)
                .fold(f64::NEG_INFINITY, f64::max);
            if width > old_right - old_left + spacing {
                return;
            }
            let mut latest = vec![f64::INFINITY; count];
            for v in 0..n {
                latest[group[v]] = latest[group[v]].min(width - offset[v] - sizes[v].width / 2.0);
            }
            for &a in queue.iter().rev() {
                for &e in adjacency.at(a) {
                    latest[a] = latest[a].min(latest[constraints[e].1] - distance[e]);
                }
            }
            for v in 0..n {
                centers[v] = (x[group[v]] + latest[group[v]]) / 2.0 + offset[v];
            }
        }
    }
}
