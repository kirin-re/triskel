# Local benchmarks

Measured on an Intel Core Ultra 7 258V, Linux x86-64, using rustc 1.100.1,
the release profile in Cargo.toml, and default layout options. The engine uses
one thread. These are synthetic workloads, not application latency guarantees.

Command: `cargo bench --bench layout`

| Graph family | 1,000 nodes | 5,000 nodes | 10,000 nodes |
| --- | ---: | ---: | ---: |
| Chain | 0.361 ms | 1.748 ms | 3.772 ms |
| Sequential diamonds | 0.427 ms | 2.272 ms | 4.786 ms |
| Loops | 0.541 ms | 2.758 ms | 5.613 ms |
| Wide fan-out/fan-in | 0.505 ms | 2.778 ms | 5.719 ms |
| Long edges | 0.445 ms | 2.424 ms | 5.140 ms |
| Nested regions | 1.010 ms | 5.136 ms | 11.253 ms |
| Irreducible | 0.734 ms | 4.029 ms | 8.354 ms |
| Isolated nodes | 0.438 ms | 2.388 ms | 4.934 ms |

The harness constructs each graph once, warms up once, then repeatedly lays
it out for at least 300 ms. The reported mean includes allocation and dropping
each result. Default options are used throughout. The PRNG seed is fixed.

The families cover long paths, repeated branches, feedback edges, wide ranks,
long-edge expansion pressure, deep region trees, unstructured cycles, and
many disconnected components. Edge counts and iteration counts are printed
by the harness. There is no comparison against upstream C++ performance.

## Kirin's bash corpus

Command: `cargo bench --bench bash`

The retained corpus contains 2,076 functions, with dimensions and spacing
specified in [fixtures/README.md](fixtures/README.md). Each function receives
one warm-up followed by 20 timed layouts. Parsing, graph construction, and
quality measurements are excluded from timing; result allocation and destruction
are included. The harness prints CSV to stdout.

The baseline below is the local checkout at `dfcb5ad`, before these integration
changes, measured with the same harness and machine. It inferred entries. The
updated engine uses the supplied entry and puts unreachable blocks below the
main flow. This comparison therefore includes the cost and visual effects of
that placement policy. It is not a comparison against the flat 0.1.0 layout
mentioned in Kirin's review.

| Measurement | Baseline | Updated |
| --- | ---: | ---: |
| All 2,076 functions, sum of mean times | 52.87 ms | 67.41 ms |
| Largest function, 1,091 nodes | 1.26 ms | 1.49 ms |
| Total proper segment crossings | 226,935 | 102,063 |
| Total edge length | 244,488,754 | 192,243,522 |
| Total bends | 282,938 | 260,216 |
| Width of `0x85ca0` | 5,537 px | 4,392 px |

For the 1,208 functions with at least ten nodes, median updated/baseline ratios:

| Area | Width | Height | Edge length | Bends | Crossings |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1.25 | 1.16 | 1.06 | 1.15 | 0.96 | 0.62 |

The crossing ratio includes only the 803 functions with nonzero baseline
crossings. Counts are proper horizontal/vertical segment intersections;
shared endpoints, collinear overlaps, near-zero segments, and self-crossings
of one route are excluded. They may differ from Kirin's crossing metric.

Total crossings and edge length improve, but the median graph is larger and
its edges are longer. Of the larger functions, 1,154 contain unreachable nodes.
Putting them below the main flow, and flattening regions spanning both groups,
trades compactness for a clear entry and reading order. The pass does not promise
fewer bends or less area on every graph. Synthetic graphs remain roughly linear
at the tested sizes; the engine still uses one thread and no dependencies.
