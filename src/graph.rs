use crate::{EdgeId, Error, NodeId, Size};
use alloc::{vec, vec::Vec};

/// A directed multigraph. IDs remain stable as nodes and edges are added.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub(crate) nodes: Vec<Size>,
    pub(crate) edges: Vec<(usize, usize)>,
}

impl Graph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(nodes: usize, edges: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(nodes),
            edges: Vec::with_capacity(edges),
        }
    }

    /// Dimensions are checked when computing a layout.
    pub fn add_node(&mut self, width: f64, height: f64) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Size { width, height });
        id
    }

    pub fn add_edge(&mut self, source: NodeId, target: NodeId) -> Result<EdgeId, Error> {
        for node in [source, target] {
            if node.0 >= self.nodes.len() {
                return Err(Error::InvalidNode(node));
            }
        }
        let id = EdgeId(self.edges.len());
        self.edges.push((source.0, target.0));
        Ok(id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }
    pub fn node_size(&self, node: NodeId) -> Option<Size> {
        self.nodes.get(node.0).copied()
    }
    pub fn endpoints(&self, edge: EdgeId) -> Option<(NodeId, NodeId)> {
        self.edges.get(edge.0).map(|&(a, b)| (NodeId(a), NodeId(b)))
    }
}

pub(crate) struct Adjacency {
    offsets: Vec<usize>,
    edges: Vec<usize>,
}

impl Adjacency {
    pub fn new(n: usize, edges: &[(usize, usize)], reverse: bool, undirected: bool) -> Self {
        let mut offsets = vec![0; n + 1];
        for &(a, b) in edges {
            offsets[if reverse { b } else { a } + 1] += 1;
            if undirected {
                offsets[b + 1] += 1;
            }
        }
        for i in 1..=n {
            offsets[i] += offsets[i - 1];
        }
        let mut cursor = offsets[..n].to_vec();
        let mut ids = vec![0; offsets[n]];
        for (e, &(a, b)) in edges.iter().enumerate() {
            let v = if reverse { b } else { a };
            ids[cursor[v]] = e;
            cursor[v] += 1;
            if undirected {
                ids[cursor[b]] = e;
                cursor[b] += 1;
            }
        }
        Self {
            offsets,
            edges: ids,
        }
    }
    pub fn at(&self, node: usize) -> &[usize] {
        &self.edges[self.offsets[node]..self.offsets[node + 1]]
    }
}

/// Connect source and sink SCCs to virtual terminals, including closed loops.
pub(crate) fn normalize(n: usize, edges: &mut Vec<(usize, usize)>, entry: Option<usize>) {
    let out = Adjacency::new(n, edges, false, false);
    let incoming = Adjacency::new(n, edges, true, false);
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    let mut stack = Vec::new();
    for root in 0..n {
        if seen[root] {
            continue;
        }
        seen[root] = true;
        stack.push((root, 0));
        while let Some((v, next)) = stack.last_mut() {
            if *next == out.at(*v).len() {
                order.push(*v);
                stack.pop();
            } else {
                let w = edges[out.at(*v)[*next]].1;
                *next += 1;
                if !seen[w] {
                    seen[w] = true;
                    stack.push((w, 0));
                }
            }
        }
    }
    let mut component = vec![usize::MAX; n];
    let mut reps = Vec::new();
    let mut pending = Vec::new();
    for &root in order.iter().rev() {
        if component[root] != usize::MAX {
            continue;
        }
        let id = reps.len();
        let mut rep = root;
        component[root] = id;
        pending.push(root);
        while let Some(v) = pending.pop() {
            rep = rep.min(v);
            for &e in incoming.at(v) {
                let w = edges[e].0;
                if component[w] == usize::MAX {
                    component[w] = id;
                    pending.push(w);
                }
            }
        }
        reps.push(rep);
    }
    let mut source = vec![true; reps.len()];
    let mut sink = source.clone();
    for &(a, b) in edges.iter() {
        if component[a] != component[b] {
            source[component[b]] = false;
            sink[component[a]] = false;
        }
    }
    if let Some(entry) = entry {
        reps[component[entry]] = entry;
        edges.push((n, entry));
    }
    for (c, &v) in reps.iter().enumerate() {
        if source[c] && Some(v) != entry {
            edges.push((n, v));
        }
        if sink[c] {
            edges.push((v, n + 1));
        }
    }
    edges.push((n + 1, n));
}

pub(crate) fn reachable(n: usize, edges: &[(usize, usize)], entry: usize) -> Vec<bool> {
    let out = Adjacency::new(n, edges, false, false);
    let mut reached = vec![false; n];
    let mut stack = vec![entry];
    reached[entry] = true;
    while let Some(v) = stack.pop() {
        for &e in out.at(v) {
            let w = edges[e].1;
            if !reached[w] {
                reached[w] = true;
                stack.push(w);
            }
        }
    }
    reached
}
