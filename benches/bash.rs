#[path = "../tests/support/corpus.rs"]
mod corpus;
#[path = "../tests/support/metrics.rs"]
mod metrics;
use std::{hint::black_box, time::Instant};
use triskel::{Options, layout};

fn main() {
    let functions = corpus::bash();
    let options = Options {
        node_spacing: 48.0,
        layer_spacing: 64.0,
        ..Options::default()
    };
    println!("function,nodes,edges,width,height,length,bends,crossings,mean_us");
    let mut total = 0.0;
    for f in &functions {
        let options = Options {
            entry: Some(f.entry),
            ..options.clone()
        };
        let d = layout(&f.graph, &options).unwrap();
        let mut length = 0.0;
        let mut bends = 0;
        for range in &d.edges {
            let points = &d.points[range.clone()];
            bends += points.len().saturating_sub(2);
            length += points
                .windows(2)
                .map(|p| (p[1].x - p[0].x).abs() + (p[1].y - p[0].y).abs())
                .sum::<f64>();
        }
        let start = Instant::now();
        for _ in 0..20 {
            black_box(layout(black_box(&f.graph), black_box(&options)).unwrap());
        }
        let us = start.elapsed().as_secs_f64() * 1e6 / 20.0;
        total += us;
        println!(
            "{},{},{},{:.3},{:.3},{:.3},{},{},{:.3}",
            f.name,
            f.graph.node_count(),
            f.graph.edge_count(),
            d.size.width,
            d.size.height,
            length,
            bends,
            metrics::crossings(&d),
            us
        );
    }
    eprintln!("{} functions: {:.3} ms", functions.len(), total / 1000.0);
}
