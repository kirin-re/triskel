use triskel::{Error, Graph, Layout, NodeId, Options, layout};

fn make(n: usize, edges: &[(usize, usize)]) -> Graph {
    let mut g = Graph::new();
    for i in 0..n {
        g.add_node(50.0 + (i % 5) as f64 * 13.0, 24.0 + (i % 3) as f64 * 11.0);
    }
    for &(a, b) in edges {
        g.add_edge(NodeId(a), NodeId(b)).unwrap();
    }
    g
}
fn check(g: &Graph, drawing: &Layout) {
    assert_eq!(drawing.nodes.len(), g.node_count());
    assert_eq!(drawing.edges.len(), g.edge_count());
    for (i, a) in drawing.nodes.iter().enumerate() {
        assert!(a.origin.x >= 0.0 && a.origin.y >= 0.0);
        assert!(a.origin.x + a.size.width <= drawing.size.width + 1e-6);
        assert!(a.origin.y + a.size.height <= drawing.size.height + 1e-6);
        for b in &drawing.nodes[i + 1..] {
            assert!(
                a.origin.x + a.size.width <= b.origin.x + 1e-6
                    || b.origin.x + b.size.width <= a.origin.x + 1e-6
                    || a.origin.y + a.size.height <= b.origin.y + 1e-6
                    || b.origin.y + b.size.height <= a.origin.y + 1e-6,
                "overlapping nodes: {a:?}, {b:?}"
            );
        }
    }
    for (e, range) in drawing.edges.iter().enumerate() {
        let route = &drawing.points[range.clone()];
        let (a, b) = g.endpoints(triskel::EdgeId(e)).unwrap();
        let a = drawing.nodes[a.0];
        let b = drawing.nodes[b.0];
        assert!(route.len() >= 2);
        let first = route[0];
        let last = *route.last().unwrap();
        assert!(first.x >= a.origin.x && first.x <= a.origin.x + a.size.width);
        assert!((first.y - a.origin.y - a.size.height).abs() < 1e-6);
        assert!(last.x >= b.origin.x && last.x <= b.origin.x + b.size.width);
        assert!((last.y - b.origin.y).abs() < 1e-6);
        for p in route {
            assert!(
                p.x >= -1e-6
                    && p.y >= -1e-6
                    && p.x <= drawing.size.width + 1e-6
                    && p.y <= drawing.size.height + 1e-6
            );
        }
        for pair in route.windows(2) {
            let [p, q] = [pair[0], pair[1]];
            assert!(
                (p.x - q.x).abs() < 1e-6 || (p.y - q.y).abs() < 1e-6,
                "diagonal edge {e}: {p:?} -> {q:?}"
            );
            for node in &drawing.nodes {
                let left = node.origin.x + 1e-6;
                let right = node.origin.x + node.size.width - 1e-6;
                let top = node.origin.y + 1e-6;
                let bottom = node.origin.y + node.size.height - 1e-6;
                let crosses = if (p.x - q.x).abs() < 1e-6 {
                    p.x > left && p.x < right && p.y.min(q.y) < bottom && p.y.max(q.y) > top
                } else {
                    p.y > top && p.y < bottom && p.x.min(q.x) < right && p.x.max(q.x) > left
                };
                assert!(
                    !crosses,
                    "edge {e} intersects node {node:?}: {p:?} -> {q:?}"
                );
            }
        }
    }
}

#[test]
fn fixtures() {
    for (n, edges) in [
        (0, vec![]),
        (1, vec![]),
        (1, vec![(0, 0)]),
        (2, vec![(0, 1), (0, 1), (1, 0)]),
        (4, vec![(0, 1), (0, 2), (1, 3), (2, 3)]),
        (
            6,
            vec![(0, 1), (1, 2), (1, 3), (2, 4), (3, 4), (4, 1), (4, 5)],
        ),
        (7, vec![(0, 1), (1, 2), (2, 1), (3, 4), (4, 3), (3, 5)]),
        (
            5,
            vec![(0, 1), (0, 2), (1, 3), (2, 3), (3, 1), (3, 2), (3, 4)],
        ),
    ] {
        let g = make(n, &edges);
        let d = layout(&g, &Options::default()).unwrap();
        check(&g, &d);
        assert_eq!(d, layout(&g, &Options::default()).unwrap());
    }
}

#[test]
fn random_multigraphs() {
    let mut seed = 123456789u64;
    for case in 0..500 {
        let n = 1 + case % 35;
        let mut edges = Vec::new();
        for _ in 0..case % (n * 3 + 1) {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let a = seed as usize % n;
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            edges.push((a, seed as usize % n));
        }
        let g = make(n, &edges);
        let options = Options {
            entry: (case % 3 != 0).then_some(NodeId(case % n)),
            max_dummy_span: if case % 2 == 0 { 0 } else { 16 },
            ..Options::default()
        };
        let d = layout(&g, &options).unwrap();
        check(&g, &d);
        check_ports(&g, &d, options.port_stub_length);
        if let Some(entry) = options.entry {
            check_entry(&g, &d, entry);
        }
    }
}

#[test]
fn nested_regions() {
    let g = make(
        10,
        &[
            (0, 1),
            (1, 2),
            (1, 8),
            (2, 3),
            (3, 4),
            (3, 5),
            (4, 6),
            (5, 6),
            (6, 7),
            (7, 8),
            (8, 9),
        ],
    );
    let d = layout(&g, &Options::default()).unwrap();
    check(&g, &d);
    assert!(
        d.regions
            .iter()
            .any(|r| r.entry == Some(triskel::EdgeId(3)) && r.exit == Some(triskel::EdgeId(8)))
    );
    for (id, region) in d.regions.iter().enumerate().skip(1) {
        let contains = |v: usize| {
            let mut r = d.node_regions[v];
            loop {
                if r == id {
                    return true;
                }
                match d.regions[r].parent {
                    Some(p) => r = p,
                    None => return false,
                }
            }
        };
        let mut incoming = Vec::new();
        let mut outgoing = Vec::new();
        for e in 0..g.edge_count() {
            let (a, b) = g.endpoints(triskel::EdgeId(e)).unwrap();
            match (contains(a.0), contains(b.0)) {
                (false, true) => incoming.push(triskel::EdgeId(e)),
                (true, false) => outgoing.push(triskel::EdgeId(e)),
                _ => {}
            }
        }
        if let Some(e) = region.entry {
            assert_eq!(incoming, [e]);
        }
        if let Some(e) = region.exit {
            assert_eq!(outgoing, [e]);
        }
    }
}

#[test]
fn validation() {
    let mut g = Graph::new();
    assert_eq!(
        g.add_edge(NodeId(0), NodeId(0)),
        Err(Error::InvalidNode(NodeId(0)))
    );
    g.add_node(f64::NAN, 1.0);
    assert_eq!(
        layout(&g, &Options::default()),
        Err(Error::InvalidSize(NodeId(0)))
    );
    let g = make(1, &[]);
    assert!(matches!(
        layout(
            &g,
            &Options {
                layer_spacing: 0.0,
                ..Options::default()
            }
        ),
        Err(Error::InvalidOption(_))
    ));
    let mut g = Graph::new();
    g.add_node(f64::MAX, f64::MAX);
    g.add_node(f64::MAX, f64::MAX);
    g.add_edge(NodeId(0), NodeId(1)).unwrap();
    assert_eq!(
        layout(&g, &Options::default()),
        Err(Error::CoordinateOverflow)
    );
}

#[test]
fn deep_graph_uses_no_recursion() {
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| {
            let n = 20_000;
            let g = make(n, &(1..n).map(|i| (i - 1, i)).collect::<Vec<_>>());
            let d = layout(&g, &Options::default()).unwrap();
            assert_eq!(d.nodes.len(), n);
            assert!(d.nodes[n - 1].origin.y > d.nodes[0].origin.y);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn deep_nested_geometry() {
    let n = 120;
    let mut edges: Vec<_> = (1..n).map(|i| (i - 1, i)).collect();
    edges.extend((0..n / 2).map(|i| (i, n - 1 - i)));
    let g = make(n, &edges);
    check(&g, &layout(&g, &Options::default()).unwrap());
}

#[test]
fn zero_sweeps_and_no_dummies() {
    let g = make(
        6,
        &[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (4, 5),
            (0, 5),
            (4, 1),
            (2, 2),
        ],
    );
    let options = Options {
        ordering_sweeps: 0,
        alignment_sweeps: 0,
        dummy_budget_per_edge: 0,
        ..Options::default()
    };
    check(&g, &layout(&g, &options).unwrap());
}

#[path = "support/corpus.rs"]
mod corpus;

fn reached(g: &Graph, entry: NodeId) -> Vec<bool> {
    let mut out = vec![Vec::new(); g.node_count()];
    for e in 0..g.edge_count() {
        let (a, b) = g.endpoints(triskel::EdgeId(e)).unwrap();
        out[a.0].push(b.0);
    }
    let mut seen = vec![false; g.node_count()];
    seen[entry.0] = true;
    let mut stack = vec![entry.0];
    while let Some(v) = stack.pop() {
        for &w in &out[v] {
            if !seen[w] {
                seen[w] = true;
                stack.push(w);
            }
        }
    }
    seen
}

fn check_entry(g: &Graph, d: &Layout, entry: NodeId) {
    let seen = reached(g, entry);
    let mut bottom = 0.0f64;
    for (v, rect) in d.nodes.iter().enumerate() {
        if seen[v] {
            assert!(
                rect.origin.y + 1e-6 >= d.nodes[entry.0].origin.y,
                "node {v} above entry {}",
                entry.0
            );
            bottom = bottom.max(rect.origin.y + rect.size.height);
        }
    }
    for (v, rect) in d.nodes.iter().enumerate() {
        if !seen[v] {
            assert!(
                rect.origin.y + 1e-6 >= bottom,
                "unreachable node {v} at {} above main bottom {bottom}",
                rect.origin.y
            );
        }
    }
}

fn check_ports(g: &Graph, d: &Layout, stub: f64) {
    let mut incoming = vec![Vec::new(); g.node_count()];
    let mut outgoing = incoming.clone();
    for e in 0..g.edge_count() {
        let (a, b) = g.endpoints(triskel::EdgeId(e)).unwrap();
        let points = d.edge_points(triskel::EdgeId(e)).unwrap();
        let start = points[0];
        let end = *points.last().unwrap();
        assert!((points[1].x - start.x).abs() < 1e-6 && points[1].y - start.y >= stub - 1e-6);
        assert!(
            (points[points.len() - 2].x - end.x).abs() < 1e-6
                && end.y - points[points.len() - 2].y >= stub - 1e-6
        );
        incoming[b.0].push(end.x);
        outgoing[a.0].push(start.x);
    }
    for ports in incoming.iter_mut().chain(&mut outgoing) {
        ports.sort_by(f64::total_cmp);
        assert!(
            ports.windows(2).all(|p| p[0] < p[1]),
            "duplicate ports: {ports:?}"
        );
    }
}

#[test]
fn entry_inside_loop_and_unreachable_predecessors() {
    let g = make(
        8,
        &[
            (3, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (0, 1),
            (5, 6),
            (6, 5),
            (6, 4),
        ],
    );
    let options = Options {
        entry: Some(NodeId(3)),
        ..Options::default()
    };
    let d = layout(&g, &options).unwrap();
    check(&g, &d);
    check_entry(&g, &d, NodeId(3));
    check_ports(&g, &d, 16.0);
}

#[test]
fn ports_on_parallel_edges_and_switches() {
    let g = make(
        6,
        &[
            (0, 1),
            (0, 2),
            (0, 3),
            (0, 4),
            (1, 5),
            (2, 5),
            (3, 5),
            (4, 5),
            (0, 1),
            (5, 0),
            (5, 5),
        ],
    );
    let options = Options {
        layer_spacing: 4.0,
        port_stub_length: 24.0,
        ..Options::default()
    };
    let d = layout(&g, &options).unwrap();
    check(&g, &d);
    check_ports(&g, &d, 24.0);
}

#[test]
fn invalid_entry_and_stub() {
    for g in [Graph::new(), make(2, &[])] {
        let entry = NodeId(g.node_count());
        assert_eq!(
            layout(
                &g,
                &Options {
                    entry: Some(entry),
                    ..Options::default()
                }
            ),
            Err(Error::InvalidNode(entry))
        );
    }
    for stub in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            layout(
                &make(1, &[]),
                &Options {
                    port_stub_length: stub,
                    ..Options::default()
                }
            ),
            Err(Error::InvalidOption("port_stub_length"))
        );
    }
}

#[test]
fn bash_corpus_geometry() {
    for f in corpus::bash() {
        let options = Options {
            entry: Some(f.entry),
            node_spacing: 48.0,
            layer_spacing: 64.0,
            ..Options::default()
        };
        let result = std::panic::catch_unwind(|| {
            let d = layout(&f.graph, &options).unwrap();
            check(&f.graph, &d);
            check_entry(&f.graph, &d, f.entry);
            check_ports(&f.graph, &d, 16.0);
            assert_eq!(d, layout(&f.graph, &options).unwrap());
        });
        assert!(result.is_ok(), "bash function {}", f.name);
    }
}

#[test]
fn loop_regions_and_single_node_loops() {
    let g = make(
        7,
        &[
            (0, 1),
            (1, 2),
            (2, 1),
            (1, 3),
            (3, 4),
            (4, 4),
            (4, 5),
            (5, 6),
        ],
    );
    let d = layout(
        &g,
        &Options {
            entry: Some(NodeId(0)),
            ..Options::default()
        },
    )
    .unwrap();
    check(&g, &d);
    let headers: Vec<_> = d
        .regions
        .iter()
        .filter(|r| r.is_loop)
        .filter_map(|r| r.entry)
        .map(|e| g.endpoints(e).unwrap().1)
        .collect();
    assert!(headers.contains(&NodeId(1)), "{headers:?}");
    assert!(headers.contains(&NodeId(4)), "{headers:?}");
    assert!(!d.regions[0].is_loop);
    let g = make(3, &[(0, 1), (2, 0)]);
    let d = layout(
        &g,
        &Options {
            entry: Some(NodeId(0)),
            ..Options::default()
        },
    )
    .unwrap();
    assert!(d.regions.iter().all(|r| !r.is_loop));
}

#[test]
fn straight_fallthrough_with_variable_sizes() {
    let g = make(20, &(1..20).map(|i| (i - 1, i)).collect::<Vec<_>>());
    let d = layout(&g, &Options::default()).unwrap();
    check(&g, &d);
    for range in &d.edges {
        assert_eq!(range.len(), 2);
    }
}

#[test]
fn resizing_does_not_reorder_a_layer() {
    let edges = [
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
        (4, 8),
        (5, 9),
        (6, 9),
        (7, 9),
        (8, 9),
    ];
    let mut g = Graph::new();
    for _ in 0..10 {
        g.add_node(100.0, 50.0);
    }
    for &(a, b) in &edges {
        g.add_edge(NodeId(a), NodeId(b)).unwrap();
    }
    let d = layout(&g, &Options::default()).unwrap();
    for changed in 0..10 {
        let mut resized = Graph::new();
        for v in 0..10 {
            resized.add_node(
                if v == changed { 600.0 } else { 100.0 },
                if v == changed { 300.0 } else { 50.0 },
            );
        }
        for &(a, b) in &edges {
            resized.add_edge(NodeId(a), NodeId(b)).unwrap();
        }
        let r = layout(&resized, &Options::default()).unwrap();
        check(&resized, &r);
        for layer in [&[1usize, 2, 3, 4][..], &[5usize, 6, 7, 8][..]] {
            for &a in layer {
                for &b in layer {
                    assert_eq!(
                        d.nodes[a].origin.x.total_cmp(&d.nodes[b].origin.x),
                        r.nodes[a].origin.x.total_cmp(&r.nodes[b].origin.x)
                    );
                }
            }
        }
    }
}

#[test]
fn feedback_lanes_ignore_wide_nodes_above_the_loop() {
    let mut g = Graph::new();
    for v in 0..5 {
        g.add_node(if v == 0 { 2000.0 } else { 100.0 }, 50.0);
    }
    for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 4), (4, 2), (4, 2)] {
        g.add_edge(NodeId(a), NodeId(b)).unwrap();
    }
    let d = layout(&g, &Options::default()).unwrap();
    check(&g, &d);
    let left = d.nodes[2..]
        .iter()
        .map(|n| n.origin.x)
        .fold(f64::INFINITY, f64::min);
    let right = d.nodes[2..]
        .iter()
        .map(|n| n.origin.x + n.size.width)
        .fold(f64::NEG_INFINITY, f64::max);
    let a = d.edge_points(triskel::EdgeId(4)).unwrap();
    let b = d.edge_points(triskel::EdgeId(5)).unwrap();
    assert!(
        a.iter()
            .chain(b)
            .all(|p| p.x >= left - 24.0 && p.x <= right + 24.0)
    );
    assert!(a.iter().chain(b).any(|p| p.x < left));
}

#[path = "support/metrics.rs"]
mod metrics;

#[test]
fn crossing_metric_ignores_shared_endpoints() {
    use triskel::Point;
    let d = Layout {
        points: vec![
            Point { x: 5.0, y: 0.0 },
            Point { x: 5.0, y: 10.0 },
            Point { x: 0.0, y: 5.0 },
            Point { x: 10.0, y: 5.0 },
            Point { x: 0.0, y: 10.0 },
            Point { x: 5.0, y: 10.0 },
            Point { x: 5.0, y: 5.0 },
            Point {
                x: 5.0 + 1e-10,
                y: 5.0,
            },
        ],
        edges: vec![0..2, 2..4, 4..6, 6..8],
        ..Layout::default()
    };
    assert_eq!(metrics::crossings(&d), 1);
}
