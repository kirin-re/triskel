use triskel::{Graph, NodeId};

pub struct Function {
    pub name: String,
    pub graph: Graph,
    pub entry: NodeId,
}

pub fn bash() -> Vec<Function> {
    let mut functions = Vec::<Function>::new();
    for line in include_str!("../../fixtures/bash.cfg").lines() {
        let mut fields = line.split_whitespace();
        let first = fields.next().unwrap();
        if first == "graph" {
            let name = fields.next().unwrap().to_owned();
            let n: usize = fields.next().unwrap().parse().unwrap();
            let entry = NodeId(fields.next().unwrap().parse().unwrap());
            let mut graph = Graph::with_capacity(n, n * 2);
            for i in 0..n {
                graph.add_node(200.0 + (i % 7) as f64 * 40.0, 60.0 + (i % 5) as f64 * 30.0);
            }
            functions.push(Function { name, graph, entry });
        } else {
            let a = NodeId(first.parse().unwrap());
            let b = NodeId(fields.next().unwrap().parse().unwrap());
            functions.last_mut().unwrap().graph.add_edge(a, b).unwrap();
        }
    }
    functions
}
