# Local benchmarks

Measured on an Intel Core Ultra 7 258V, Linux x86-64, using rustc 1.100.1,
the release profile in Cargo.toml, and default layout options. The engine uses
one thread. These are synthetic workloads, not application latency guarantees.

Command: `cargo bench --bench layout`

| Graph family | 1,000 nodes | 5,000 nodes | 10,000 nodes |
| --- | ---: | ---: | ---: |
| Chain | 0.304 ms | 1.569 ms | 3.269 ms |
| Sequential diamonds | 0.390 ms | 2.034 ms | 4.350 ms |
| Loops | 0.519 ms | 2.506 ms | 5.480 ms |
| Wide fan-out/fan-in | 0.450 ms | 2.461 ms | 5.462 ms |
| Long edges | 0.401 ms | 2.072 ms | 4.306 ms |
| Nested regions | 0.985 ms | 4.901 ms | 10.400 ms |
| Irreducible | 0.593 ms | 3.231 ms | 7.024 ms |
| Isolated nodes | 0.400 ms | 2.299 ms | 4.535 ms |

The harness constructs each graph once, warms up once, then repeatedly lays
it out for at least 300 ms. The reported mean includes allocation and dropping
each result. Default options are used throughout. The PRNG seed is fixed.

The families cover long paths, repeated branches, feedback edges, wide ranks,
long-edge expansion pressure, deep region trees, unstructured cycles, and
many disconnected components. Edge counts and iteration counts are printed
by the harness. There is no comparison against upstream C++ performance.
