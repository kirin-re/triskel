use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use triskel::{Graph, NodeId, Options, layout};

fn graph(n: usize, kind: &str) -> Graph {
    let mut g = Graph::with_capacity(n, n * 3);
    for _ in 0..n {
        g.add_node(100.0, 40.0);
    }
    let mut edge = |a, b| {
        g.add_edge(NodeId(a), NodeId(b)).unwrap();
    };
    match kind {
        "chain" => {
            for i in 1..n {
                edge(i - 1, i);
            }
        }
        "diamonds" => {
            for i in (0..n.saturating_sub(3)).step_by(3) {
                edge(i, i + 1);
                edge(i, i + 2);
                edge(i + 1, i + 3);
                edge(i + 2, i + 3);
            }
        }
        "loops" => {
            for i in 1..n {
                edge(i - 1, i);
                if i % 8 == 0 {
                    edge(i, i - 7);
                }
            }
        }
        "long_edges" => {
            for i in 1..n {
                edge(i - 1, i);
                if i > n / 2 {
                    edge(i - n / 2, i);
                }
            }
        }
        "nested" => {
            for i in 1..n {
                edge(i - 1, i);
            }
            for i in 0..n / 2 {
                edge(i, n - 1 - i);
            }
        }
        "irreducible" => {
            for i in 1..n {
                edge(i - 1, i);
            }
            let mut seed = 937u64;
            for i in 0..n {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                edge(i, seed as usize % n);
            }
        }
        "isolated" => {}
        "wide" => {
            for i in 1..n - 1 {
                edge(0, i);
                edge(i, n - 1);
            }
        }
        _ => unreachable!(),
    }
    g
}
fn main() {
    println!("family,nodes,edges,iterations,mean_ms");
    for kind in [
        "chain",
        "diamonds",
        "loops",
        "wide",
        "long_edges",
        "nested",
        "irreducible",
        "isolated",
    ] {
        for n in [1_000, 5_000, 10_000] {
            let g = graph(n, kind);
            let options = Options::default();
            black_box(layout(&g, &options).unwrap());
            let start = Instant::now();
            let mut iterations = 0;
            while start.elapsed() < Duration::from_millis(300) {
                black_box(layout(black_box(&g), black_box(&options)).unwrap());
                iterations += 1;
            }
            println!(
                "{kind},{n},{},{iterations},{:.3}",
                g.edge_count(),
                start.elapsed().as_secs_f64() * 1000.0 / iterations as f64
            );
        }
    }
}
