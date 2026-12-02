//! Region-based layouts for directed graphs.
//!
//! Uses `no_std` with `alloc`. An explicit entry places unreachable blocks below
//! the main flow. Routes use distinct ports and leave space for edge labels.
//!
//! ```
//! use triskel::{Graph, Options, layout};
//! let mut graph = Graph::new();
//! let a = graph.add_node(120.0, 40.0);
//! let b = graph.add_node(80.0, 40.0);
//! let edge = graph.add_edge(a, b)?;
//! let drawing = layout(&graph, &Options::default())?;
//! assert!(drawing.nodes[b.0].origin.y > drawing.nodes[a.0].origin.y);
//! assert!(drawing.edge_points(edge).unwrap().len() >= 2);
//! # Ok::<(), triskel::Error>(())
//! ```
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod alignment;
mod graph;
mod layered;
mod regions;

use alloc::{vec, vec::Vec};
use core::{fmt, ops::Range};
pub use graph::Graph;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EdgeId(pub usize);
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

#[derive(Clone, Debug)]
pub struct Options {
    /// Start at this node; blocks it cannot reach are placed below the main flow.
    pub entry: Option<NodeId>,
    /// Minimum vertical space before an edge bends at a node port.
    pub port_stub_length: f64,
    pub node_spacing: f64,
    pub layer_spacing: f64,
    pub edge_spacing: f64,
    pub margin: f64,
    /// Alternating barycenter passes. Zero preserves the initial order.
    pub ordering_sweeps: usize,
    pub alignment_sweeps: usize,
    /// Longer edges use exterior lanes instead of dummy nodes.
    pub max_dummy_span: usize,
    /// Maximum dummy nodes per local edge, shared across each region.
    pub dummy_budget_per_edge: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            entry: None,
            port_stub_length: 16.0,
            node_spacing: 32.0,
            layer_spacing: 48.0,
            edge_spacing: 12.0,
            margin: 16.0,
            ordering_sweeps: 8,
            alignment_sweeps: 4,
            max_dummy_span: 16,
            dummy_budget_per_edge: 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    InvalidNode(NodeId),
    InvalidSize(NodeId),
    InvalidOption(&'static str),
    CoordinateOverflow,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNode(n) => write!(f, "node {} does not exist", n.0),
            Self::InvalidSize(n) => write!(f, "node {} must have finite, positive dimensions", n.0),
            Self::InvalidOption(name) => write!(f, "invalid layout option: {name}"),
            Self::CoordinateOverflow => f.write_str("layout coordinates exceeded the finite range"),
        }
    }
}
impl core::error::Error for Error {}

/// A region's bounds include its descendants. Region zero is the root.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub parent: Option<usize>,
    pub entry: Option<EdgeId>,
    pub exit: Option<EdgeId>,
    pub bounds: Rect,
    /// An internal edge returns to this region's entry node.
    pub is_loop: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Indexed by NodeId.
    pub nodes: Vec<Rect>,
    /// Ranges into `points`, indexed by EdgeId. Routes follow the edge direction.
    pub edges: Vec<Range<usize>>,
    pub points: Vec<Point>,
    pub regions: Vec<Region>,
    /// The innermost region containing each node.
    pub node_regions: Vec<usize>,
    pub size: Size,
}
impl Layout {
    pub fn edge_points(&self, edge: EdgeId) -> Option<&[Point]> {
        self.edges
            .get(edge.0)
            .map(|range| &self.points[range.clone()])
    }
}

#[derive(Default)]
struct Local {
    items: Vec<layered::Item>,
    edges: Vec<(usize, usize)>,
    terminals: Option<(usize, usize)>,
}

/// Computes a deterministic top-to-bottom layout without modifying the graph.
/// Self-loops, parallel edges, disconnected components and closed cycles are supported.
pub fn layout(graph: &Graph, options: &Options) -> Result<Layout, Error> {
    if let Some(entry) = options.entry {
        if entry.0 >= graph.node_count() {
            return Err(Error::InvalidNode(entry));
        }
    }
    for (i, size) in graph.nodes.iter().enumerate() {
        if !size.width.is_finite()
            || !size.height.is_finite()
            || size.width <= 0.0
            || size.height <= 0.0
        {
            return Err(Error::InvalidSize(NodeId(i)));
        }
    }
    for (name, value, allow_zero) in [
        ("node_spacing", options.node_spacing, false),
        ("layer_spacing", options.layer_spacing, false),
        ("edge_spacing", options.edge_spacing, false),
        ("margin", options.margin, true),
        ("port_stub_length", options.port_stub_length, true),
    ] {
        if !value.is_finite() || value < 0.0 || (!allow_zero && value == 0.0) {
            return Err(Error::InvalidOption(name));
        }
    }
    if graph.nodes.is_empty() {
        return Ok(Layout::default());
    }
    let n = graph.nodes.len();
    let mut edges = graph.edges.clone();
    let reachable = options.entry.map_or_else(
        || vec![true; n],
        |entry| graph::reachable(n, &edges, entry.0),
    );
    graph::normalize(n, &mut edges, options.entry.map(|e| e.0));
    let mut tree = regions::decompose(n + 2, &edges, n);
    tree.compact(&reachable, &edges);
    let count = tree.regions.len();
    let mut local: Vec<_> = (0..count).map(|_| Local::default()).collect();
    let mut node_index = vec![0; n + 2];
    let mut child_index = vec![0; count];
    let mut depth = vec![0; count];
    let mut region_band = vec![0; count];
    for (v, &r) in tree.owner.iter().enumerate().take(n) {
        region_band[r] = u8::from(!reachable[v]);
    }
    for r in (1..count).rev() {
        if region_band[r] != 0 {
            region_band[tree.regions[r].parent] = 1;
        }
    }
    for (r, region) in tree.regions.iter().enumerate() {
        if r > 0 {
            depth[r] = depth[region.parent] + 1;
        }
        for &v in &region.nodes {
            node_index[v] = local[r].items.len();
            let size = graph.nodes.get(v).copied().unwrap_or_default();
            local[r].items.push(layered::Item {
                size,
                input: size.width / 2.0,
                output: size.width / 2.0,
                node: v < n,
                band: if r == 0 && v < n {
                    u8::from(!reachable[v])
                } else {
                    0
                },
            });
        }
        for &child in &region.children {
            child_index[child] = local[r].items.len();
            local[r].items.push(layered::Item::default());
        }
        if r > 0 {
            let input = local[r].items.len();
            local[r].items.extend([layered::Item::default(); 2]);
            local[r].terminals = Some((input, input + 1));
        }
    }
    let mut exit_region = tree.owner[n + 1];
    while exit_region != 0 && tree.regions[exit_region].parent != 0 {
        exit_region = tree.regions[exit_region].parent;
    }
    let exit_item = if exit_region == 0 {
        node_index[n + 1]
    } else {
        child_index[exit_region]
    };
    local[0].terminals = Some((node_index[n], exit_item));
    let mut parts = vec![Vec::<(usize, usize)>::new(); edges.len()];
    let mut tail = Vec::new();
    for (e, &(a, b)) in edges.iter().enumerate() {
        let (mut ra, mut rb) = (tree.owner[a], tree.owner[b]);
        let (mut ia, mut ib) = (node_index[a], node_index[b]);
        tail.clear();
        while ra != rb {
            if depth[ra] >= depth[rb] {
                let exit = local[ra].terminals.unwrap().1;
                parts[e].push((ra, local[ra].edges.len()));
                local[ra].edges.push((ia, exit));
                ia = child_index[ra];
                ra = tree.regions[ra].parent;
            } else {
                let entry = local[rb].terminals.unwrap().0;
                tail.push((rb, local[rb].edges.len()));
                local[rb].edges.push((entry, ib));
                ib = child_index[rb];
                rb = tree.regions[rb].parent;
            }
        }
        if e + 1 != edges.len() {
            parts[e].push((ra, local[ra].edges.len()));
            local[ra].edges.push((ia, ib));
        }
        parts[e].extend(tail.iter().rev().copied());
    }
    let mut drawings: Vec<Option<layered::Drawing>> = (0..count).map(|_| None).collect();
    for r in (0..count).rev() {
        let drawing = layered::draw(
            &local[r].items,
            &local[r].edges,
            local[r].terminals,
            options,
        );
        if r > 0 {
            let (input, output) = local[r].terminals.unwrap();
            let parent = tree.regions[r].parent;
            local[parent].items[child_index[r]] = layered::Item {
                size: drawing.size,
                input: drawing.positions[input].x,
                output: drawing.positions[output].x,
                node: false,
                band: if parent == 0 { region_band[r] } else { 0 },
            };
        }
        drawings[r] = Some(drawing);
    }
    let mut last_descendant: Vec<_> = (0..count).collect();
    for r in (1..count).rev() {
        let p = tree.regions[r].parent;
        last_descendant[p] = last_descendant[p].max(last_descendant[r]);
    }
    let incoming = graph::Adjacency::new(n, &graph.edges, true, false);
    let mut result = Layout {
        nodes: vec![Rect::default(); n],
        edges: Vec::with_capacity(graph.edges.len()),
        points: Vec::with_capacity(graph.edges.len() * 4),
        regions: Vec::with_capacity(count),
        node_regions: tree.owner[..n].to_vec(),
        size: drawings[0].as_ref().unwrap().size,
    };
    result.size.width += 2.0 * options.margin;
    result.size.height += 2.0 * options.margin;
    let mut origins = vec![
        Point {
            x: options.margin,
            y: options.margin
        };
        count
    ];
    for r in 0..count {
        let region = &tree.regions[r];
        let drawing = drawings[r].as_ref().unwrap();
        let origin = origins[r];
        let header = if r == 0 {
            options.entry.map(|e| e.0)
        } else {
            edges.get(region.entry).map(|e| e.1)
        };
        let is_loop = header.filter(|&v| v < n).is_some_and(|v| {
            incoming.at(v).iter().any(|&e| {
                let owner = tree.owner[graph.edges[e].0];
                owner >= r && owner <= last_descendant[r] && (r != 0 || reachable[graph.edges[e].0])
            })
        });
        result.regions.push(Region {
            is_loop,
            parent: (r != 0).then_some(region.parent),
            entry: (region.entry < graph.edges.len()).then_some(EdgeId(region.entry)),
            exit: (region.exit < graph.edges.len()).then_some(EdgeId(region.exit)),
            bounds: Rect {
                origin,
                size: drawing.size,
            },
        });
        for &v in &region.nodes {
            if v < n {
                let p = drawing.positions[node_index[v]];
                result.nodes[v] = Rect {
                    origin: Point {
                        x: origin.x + p.x,
                        y: origin.y + p.y,
                    },
                    size: graph.nodes[v],
                };
            }
        }
        for &child in &region.children {
            let p = drawing.positions[child_index[child]];
            origins[child] = Point {
                x: origin.x + p.x,
                y: origin.y + p.y,
            };
        }
    }
    let mut route = Vec::new();
    for edge_parts in parts.iter().take(graph.edges.len()) {
        route.clear();
        for &(r, e) in edge_parts {
            for p in &drawings[r].as_ref().unwrap().routes[e] {
                layered::append(
                    &mut route,
                    Point {
                        x: p.x + origins[r].x,
                        y: p.y + origins[r].y,
                    },
                );
            }
        }
        let start = result.points.len();
        result.points.extend_from_slice(&route);
        result.edges.push(start..result.points.len());
    }
    if !result.size.width.is_finite()
        || !result.size.height.is_finite()
        || result
            .nodes
            .iter()
            .any(|n| !n.origin.x.is_finite() || !n.origin.y.is_finite())
        || result
            .points
            .iter()
            .any(|p| !p.x.is_finite() || !p.y.is_finite())
    {
        return Err(Error::CoordinateOverflow);
    }
    Ok(result)
}
