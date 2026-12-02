# triskel

A performance-focused Rust implementation of [Triskel's region-based graph layout method](https://triskellib.github.io/). This serves as the layout engine for [Kirin](https://github.com/kirin-re/kirin)'s control flow graph view.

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

let drawing = layout(&graph, &Options::default())?;
let entry_bounds = drawing.nodes[entry.0];
let first_route = drawing.edge_points(triskel::EdgeId(0)).unwrap();
Ok::<(), triskel::Error>(())
```

Node rectangles use top-left origins. Coordinates increase rightward and downward. Edge polylines are orthogonal and run from the source's bottom center to the target's top center. Node and edge indices match insertion order. Route points occupy one flat buffer, with an index range for each edge.

The graph accepts cycles, self-loops, parallel edges, multiple sources and sinks, and disconnected components. Dimensions must be finite and positive. Spacings must be finite and positive (the outer margin may be zero). Invalid dimensions, options, and coordinate overflow return errors. An empty graph returns an empty layout with zero size. IDs belong to the graph that created them.

## Algorithm

1. Find strongly connected components and connect their source and sink
   components to virtual terminals. The lowest node ID represents each such
   component. This also handles closed loops and disconnected graphs.
2. Compute cycle-equivalence classes with the Johnson bracket-list algorithm.
   Brackets use indexed doubly linked lists, so concatenation and removal take
   constant time.
3. Build the canonical single-entry/single-exit (SESE) region tree. Persistent
   class maps let DFS branches share their history without copying paths.
   Single-node leaf regions are folded into their parents.
4. Lay out regions from the leaves upward. Each local graph uses DFS cycle
   removal, longest-path ranks, bounded barycenter ordering passes, and
   constrained horizontal alignment.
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

Long edges are expanded only within a configurable dummy-node budget (four per local edge by default). Edges beyond that budget, feedback edges, and self-loops use exterior lanes. Non-overlapping vertical intervals reuse lanes. This bounds memory without expanding every edge across every intervening rank. Increasing the dummy budget or pass counts increases work accordingly.

> Tradeoffs: exterior lanes can make dense graphs wide. Ordering is heuristic, so crossings are not globally minimized. Parallel edges and branches may share route segments. Labels, arrowheads, and rendering are left to the caller.

Run the synthetic benchmarks with:

```sh
cargo bench --bench layout
```

Each row reports the mean over at least 300 ms after one warm-up. Graph construction is excluded; each iteration includes a fresh layout allocation and destruction. See [BENCHMARKS.md](BENCHMARKS.md) for local measurements.

## Checks and example

```sh
cargo test
cargo test --release
cargo clippy --all-targets -- -D warnings
cargo run --example svg -- examples/layout.svg
```
