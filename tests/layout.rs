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
        assert!((first.x - a.origin.x - a.size.width / 2.0).abs() < 1e-6);
        assert!((first.y - a.origin.y - a.size.height).abs() < 1e-6);
        assert!((last.x - b.origin.x - b.size.width / 2.0).abs() < 1e-6);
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
            max_dummy_span: if case % 2 == 0 { 0 } else { 16 },
            ..Options::default()
        };
        let d = layout(&g, &options).unwrap();
        check(&g, &d);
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
