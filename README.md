# triskel

A performance-focused Rust implementation of [Triskel's region-based graph layout method](https://triskellib.github.io/). This serves as the layout engine for [Kirin](https://github.com/kirin-re/kirin)'s control flow graph view.

The crate uses Rust edition 2024 and requires Rust 1.85 or newer. It is
`no_std` with `alloc`, has no dependencies, and uses no unsafe code.

## Usage

```rust
use triskel::{Graph, Options, layout};

let mut graph = Graph::new();
let entry = graph.add_node(120.0, 40.0);
let left = graph.add_node(100.0, 60.0);
let right = graph.add_node(100.0, 40.0);
let exit = graph.add_node(120.0, 40.0);

for (a, b) in [(entry, left), (entry, right), (left, exit), (right, exit)] {
    graph.add_edge(a, b)?;
}

let options = Options { entry: Some(entry), ..Options::default() };
let drawing = layout(&graph, &options)?;
let entry_bounds = drawing.nodes[entry.0];
let first_route = drawing.edge_points(triskel::EdgeId(0)).unwrap();
Ok::<(), triskel::Error>(())
```

Node rectangles use top-left origins. Coordinates increase rightward and downward. Edge polylines are orthogonal and run from the source's bottom edge to the target's top edge. Multiple edges have distinct ports, ordered by their approach paths; single edges use the center. Node and edge indices match insertion order. Route points occupy one flat buffer, with an index range for each edge.

The graph accepts cycles, self-loops, parallel edges, multiple sources and sinks, and disconnected components. Dimensions must be finite and positive. Spacings must be finite and positive. The outer margin and `port_stub_length` may be zero. Invalid dimensions, options, and coordinate overflow return errors. An empty graph returns an empty layout with zero size. IDs belong to the graph that created them.

## Entry, ports, and regions

`Options::entry` selects the first block, including when it lies inside a cycle
with lower-numbered blocks. Nodes it cannot reach are placed below the main
flow. Edges from those nodes back into the main flow are preserved. With `None`,
source components use their lowest node IDs, as before. An invalid entry ID
returns `Error::InvalidNode`, including for an empty graph.

`Options::port_stub_length` defaults to 16 coordinate units. Each edge starts
and ends with at least this much vertical space before bending. The engine
increases layer gaps when needed. Ports are distributed within the node width;
it does not measure labels, so callers should widen high-degree nodes if labels
need more horizontal separation. Routes may still share segments farther from
the ports.

`Layout::regions` exposes region bounds and parents. `node_regions` gives each
node's innermost region. `Region::is_loop` marks a region with an internal edge
returning to its entry node; this is not an enumeration of every natural loop.
The root uses `Options::entry` as its header when supplied. Single-node loops
are retained. Region entry and exit IDs are absent for virtual boundaries.

Layer ordering depends on connectivity and IDs, not node dimensions. Resizing
blocks changes coordinates and routing lanes but preserves local layer order.
Adding nodes or edges can change the ordering; incremental layout stability is
not guaranteed.

## Algorithm

1. Find strongly connected components and connect their source and sink
   components to virtual terminals. An explicit entry takes precedence over the
   lowest node ID. This also handles closed loops and disconnected graphs.
2. Compute cycle-equivalence classes with the Johnson bracket-list algorithm.
   Brackets use indexed doubly linked lists, so concatenation and removal take
   constant time.
3. Build the canonical single-entry/single-exit (SESE) region tree. Persistent
   class maps let DFS branches share their history without copying paths.
   Single-node leaf regions without self-loops are folded into their parents.
   Regions spanning both reachable and unreachable nodes are flattened when
   an explicit entry is supplied, so those groups can be positioned separately.
4. Lay out regions from the leaves upward. Each local graph uses DFS cycle
   removal, longest-path ranks, bounded barycenter ordering passes, and
   constrained horizontal alignment. Unbranched paths are aligned as blocks
   when the horizontal constraints permit it without excessive widening.
5. Route edges through region ports and assemble the final coordinates.

This implements the SESE divide-and-conquer method from
[Towards Better CFG Layouts](https://www.ndss-symposium.org/wp-content/uploads/bar2025-final11.pdf).
It is not a coordinate-compatible port of the C++ library. The local layout
uses the heuristics above instead of upstream's network simplex and coordinate
assignment. The paper's sliding-node optimization and randomized ordering are
not implemented. See [NOTICE](NOTICE) for attribution and [LICENSE](LICENSE)
for the MPL-2.0 license.

## Performance

All graph traversals are iterative. Adjacency is stored in compressed arrays. The ordering and alignment pass counts are explicit options.

With fixed option values, preprocessing and layout take `O((V + E) log(V + E))` time and `O(V log(V + E) + E)` auxiliary space. Cycle classification itself is linear (the persistent class maps account for the logarithmic preprocessing factor). Local graph sizes sum to `O(V + E)`, since each region boundary adds one entry and one exit segment.

Long edges are expanded only within a configurable dummy-node budget (four per local edge by default). Edges beyond that budget, feedback edges, and self-loops use exterior lanes. Each lane sits outside the node envelope of the ranks it crosses, on whichever
side is shorter after accounting for occupied lanes. Non-overlapping vertical
intervals reuse lanes. This bounds memory without expanding every edge across every intervening rank. Increasing the dummy budget or pass counts increases work accordingly.

> Tradeoffs: exterior lanes can make dense graphs wide. Ordering is heuristic, so crossings are not globally minimized. Parallel edges and branches may share route segments. Labels, arrowheads, and rendering are left to the caller.

Run the synthetic benchmarks with:

```sh
cargo bench --bench layout
cargo bench --bench bash
```

The synthetic harness reports the mean over at least 300 ms after one warm-up.
The bash harness measures 20 layouts per function and also reports dimensions,
edge length, bends, and proper crossings. The retained corpus and its format are
described in [fixtures/README.md](fixtures/README.md). Graph construction is excluded; each iteration includes a fresh layout allocation and destruction. See [BENCHMARKS.md](BENCHMARKS.md) for local measurements.

## Checks and example

```sh
cargo test
cargo test --release
cargo clippy --all-targets -- -D warnings
cargo run --example svg -- examples/layout.svg
```
