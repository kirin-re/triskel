# Bash control-flow graphs

`bash.cfg` contains the 2,076 edge lists supplied by Kirin's integration review.
They were exported from a 60-second decode of Fedora's `/usr/bin/bash` in the
Kirin checkout at `target/benchmarks/graphs/bash/`. The original files were named
by function start address. Only graph topology and entry IDs are retained; no
instruction bytes, assembly, or decompiled source are included.

Each section begins with `graph ADDRESS NODE_COUNT ENTRY`, followed by directed
`SOURCE TARGET` edges. Node and edge order, duplicate edges, and self-loops are
preserved. Sections are sorted by the original file names.

The export records an entry and edges, but no node count. Counts here are one
plus the largest node ID appearing in either. Gaps between IDs are preserved as
isolated nodes. Trailing isolated blocks absent from both the entry and all
edges cannot be reconstructed from this export.

The test and benchmark loaders use widths `200 + (i % 7) * 40` and heights
`60 + (i % 5) * 30`, with node spacing 48 and layer spacing 64. Entry selection
is explicit. Tests check geometry, distinct ports, label stubs, reachability
placement, and determinism. The benchmark excludes parsing and graph creation.

```sh
cargo test --release bash_corpus_geometry
cargo bench --bench bash
```
