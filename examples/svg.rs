use std::{fmt::Write, fs};
use triskel::{Graph, NodeId, Options, layout};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut graph = Graph::new();
    let labels = [
        "entry",
        "condition",
        "left",
        "inner test",
        "then",
        "else",
        "join",
        "loop test",
        "exit",
    ];
    for _ in labels {
        graph.add_node(110.0, 42.0);
    }
    for (a, b) in [
        (0, 1),
        (1, 2),
        (1, 3),
        (3, 4),
        (3, 5),
        (4, 6),
        (5, 6),
        (2, 7),
        (6, 7),
        (7, 1),
        (7, 8),
    ] {
        graph.add_edge(NodeId(a), NodeId(b))?;
    }
    let options = Options {
        entry: Some(NodeId(0)),
        ..Options::default()
    };
    let drawing = layout(&graph, &options)?;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}"><defs><marker id="arrow" viewBox="0 0 10 10" refX="10" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M 0 0 L 10 5 L 0 10 z" fill="#475569"/></marker></defs><rect width="100%" height="100%" fill="#f8fafc"/>"##,
        drawing.size.width, drawing.size.height, drawing.size.width, drawing.size.height
    );
    for region in drawing.regions.iter().skip(1) {
        let r = region.bounds;
        let stroke = if region.is_loop { "#a78bfa" } else { "#93c5fd" };
        write!(
            svg,
            r##"<rect x="{}" y="{}" width="{}" height="{}" rx="8" fill="#dbeafe" fill-opacity="0.2" stroke="{stroke}" stroke-dasharray="4 4"/>"##,
            r.origin.x, r.origin.y, r.size.width, r.size.height
        )?;
    }
    for range in &drawing.edges {
        svg.push_str(r##"<polyline fill="none" stroke="#475569" stroke-width="1.5" marker-end="url(#arrow)" points=""##);
        for p in &drawing.points[range.clone()] {
            write!(svg, "{},{} ", p.x, p.y)?;
        }
        svg.push_str("\"/>");
    }
    for (i, r) in drawing.nodes.iter().enumerate() {
        write!(
            svg,
            r##"<rect x="{}" y="{}" width="{}" height="{}" rx="5" fill="white" stroke="#334155"/><text x="{}" y="{}" text-anchor="middle" dominant-baseline="central" font-family="sans-serif" font-size="14" fill="#0f172a">{}</text>"##,
            r.origin.x,
            r.origin.y,
            r.size.width,
            r.size.height,
            r.origin.x + r.size.width / 2.0,
            r.origin.y + r.size.height / 2.0,
            labels[i]
        )?;
    }
    svg.push_str("</svg>");
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "examples/layout.svg".into());
    fs::write(&path, svg)?;
    println!("Wrote {path}");
    Ok(())
}
