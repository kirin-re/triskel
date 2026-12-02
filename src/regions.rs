// SPDX-License-Identifier: MPL-2.0
// Cycle equivalence follows Johnson et al. and Triskel's SESE implementation.
use crate::graph::Adjacency;
use alloc::{vec, vec::Vec};

const NONE: usize = usize::MAX;

#[derive(Clone, Copy)]
struct List {
    first: usize,
    last: usize,
    len: usize,
}
impl Default for List {
    fn default() -> Self {
        Self {
            first: NONE,
            last: NONE,
            len: 0,
        }
    }
}

struct Brackets {
    prev: Vec<usize>,
    next: Vec<usize>,
}
impl Brackets {
    fn push(&mut self, list: &mut List, e: usize) {
        self.prev[e] = list.last;
        self.next[e] = NONE;
        if list.last == NONE {
            list.first = e;
        } else {
            self.next[list.last] = e;
        }
        list.last = e;
        list.len += 1;
    }
    fn remove(&mut self, list: &mut List, e: usize) {
        let (p, n) = (self.prev[e], self.next[e]);
        if p == NONE {
            list.first = n;
        } else {
            self.next[p] = n;
        }
        if n == NONE {
            list.last = p;
        } else {
            self.prev[n] = p;
        }
        list.len -= 1;
    }
    fn append(&mut self, a: &mut List, b: List) {
        if b.len == 0 {
            return;
        }
        if a.len == 0 {
            *a = b;
            return;
        }
        self.next[a.last] = b.first;
        self.prev[b.first] = a.last;
        a.last = b.last;
        a.len += b.len;
    }
}

pub(crate) fn cycle_classes(n: usize, edges: &[(usize, usize)], root: usize) -> Vec<usize> {
    let adj = Adjacency::new(n, edges, false, true);
    let mut number = vec![NONE; n];
    let mut parent_edge = vec![NONE; n];
    let mut children = vec![Vec::new(); n];
    let mut order = vec![root];
    let mut stack = vec![(root, 0)];
    number[root] = 0;
    while let Some((v, next)) = stack.last_mut() {
        if *next == adj.at(*v).len() {
            stack.pop();
            continue;
        }
        let e = adj.at(*v)[*next];
        *next += 1;
        let (a, b) = edges[e];
        let w = if a == *v { b } else { a };
        if number[w] == NONE {
            parent_edge[w] = e;
            children[*v].push(w);
            number[w] = order.len();
            order.push(w);
            stack.push((w, 0));
        }
    }
    let capacity = edges.len() + n;
    let mut classes = vec![NONE; capacity];
    let mut recent_size = vec![0; capacity];
    let mut recent_class = vec![NONE; capacity];
    let mut brackets = Brackets {
        prev: vec![NONE; capacity],
        next: vec![NONE; capacity],
    };
    let mut lists = vec![List::default(); n];
    let mut caps = vec![Vec::new(); n];
    let mut hi = vec![NONE; n];
    let mut next_cap = edges.len();
    let mut next_class = 0;
    for &v in order.iter().rev() {
        let mut hi0 = NONE;
        let mut hi1 = NONE;
        let mut hi2 = NONE;
        let mut list = List::default();
        for &w in &children[v] {
            if hi[w] < hi1 {
                hi2 = hi1;
                hi1 = hi[w];
            } else {
                hi2 = hi2.min(hi[w]);
            }
            brackets.append(&mut list, core::mem::take(&mut lists[w]));
        }
        for &e in adj.at(v) {
            let (a, b) = edges[e];
            let w = if a == v { b } else { a };
            if e == parent_edge[v] || e == parent_edge[w] {
                continue;
            }
            if number[w] < number[v] {
                hi0 = hi0.min(number[w]);
            }
        }
        hi[v] = hi0.min(hi1);
        for &e in &caps[v] {
            brackets.remove(&mut list, e);
        }
        for &e in adj.at(v) {
            let (a, b) = edges[e];
            let w = if a == v { b } else { a };
            if a == b {
                if classes[e] == NONE {
                    classes[e] = next_class;
                    next_class += 1;
                }
                continue;
            }
            if e == parent_edge[v] || e == parent_edge[w] {
                continue;
            }
            if number[w] > number[v] {
                brackets.remove(&mut list, e);
                if classes[e] == NONE {
                    classes[e] = next_class;
                    next_class += 1;
                }
            }
        }
        for &e in adj.at(v) {
            let (a, b) = edges[e];
            let w = if a == v { b } else { a };
            if e != parent_edge[v] && e != parent_edge[w] && number[w] < number[v] {
                brackets.push(&mut list, e);
            }
        }
        // A local cycle must not create a capping edge back to this same node.
        if hi2 < hi0 && hi2 < number[v] {
            caps[order[hi2]].push(next_cap);
            brackets.push(&mut list, next_cap);
            next_cap += 1;
        }
        if v != root {
            let e = parent_edge[v];
            if list.len == 0 {
                classes[e] = next_class;
                next_class += 1;
            } else {
                let b = list.last;
                if recent_size[b] != list.len {
                    recent_size[b] = list.len;
                    recent_class[b] = next_class;
                    next_class += 1;
                }
                classes[e] = recent_class[b];
                if list.len == 1 {
                    classes[b] = classes[e];
                }
            }
        }
        lists[v] = list;
    }
    classes.truncate(edges.len());
    classes
}

#[derive(Debug)]
pub(crate) struct Region {
    pub parent: usize,
    pub entry: usize,
    pub exit: usize,
    pub nodes: Vec<usize>,
    pub children: Vec<usize>,
}

pub(crate) struct Regions {
    pub regions: Vec<Region>,
    pub owner: Vec<usize>,
}

// Each DFS branch keeps its own class map. Truncation restores an older root.
#[derive(Clone, Copy)]
struct MapNode {
    children: [usize; 2],
    value: usize,
}
struct ClassMap {
    arena: Vec<MapNode>,
    width: usize,
}
impl ClassMap {
    fn new(classes: usize) -> Self {
        Self {
            arena: vec![MapNode {
                children: [0; 2],
                value: NONE,
            }],
            width: classes.next_power_of_two(),
        }
    }
    fn get(&self, mut root: usize, key: usize) -> usize {
        let mut bit = self.width / 2;
        while bit != 0 {
            root = self.arena[root].children[usize::from(key & bit != 0)];
            bit /= 2;
        }
        self.arena[root].value
    }
    fn set(&mut self, root: usize, key: usize, value: usize) -> usize {
        let new_root = self.arena.len();
        self.arena.push(self.arena[root]);
        let mut current = new_root;
        let mut bit = self.width / 2;
        while bit != 0 {
            let side = usize::from(key & bit != 0);
            let child = self.arena[current].children[side];
            let next = self.arena.len();
            self.arena.push(self.arena[child]);
            self.arena[current].children[side] = next;
            current = next;
            bit /= 2;
        }
        self.arena[current].value = value;
        new_root
    }
}

pub(crate) fn decompose(n: usize, edges: &[(usize, usize)], root: usize) -> Regions {
    let classes = cycle_classes(n, edges, root);
    let out = Adjacency::new(n, edges, false, false);
    let mut map = ClassMap::new(classes.iter().copied().max().unwrap_or(0) + 1);
    let mut paths = Vec::<(usize, usize)>::new();
    let mut entries = vec![NONE; edges.len()];
    let mut exits = vec![false; edges.len()];
    let mut seen = vec![false; n];
    let mut stack = vec![(root, 0, 0)];
    seen[root] = true;
    while let Some((v, next, version)) = stack.last_mut() {
        if *next == out.at(*v).len() {
            stack.pop();
            continue;
        }
        let e = out.at(*v)[*next];
        *next += 1;
        let w = edges[e].1;
        let mut branch = *version;
        let previous = map.get(branch, classes[e]);
        if previous != NONE {
            let (entry, before) = paths[previous];
            entries[entry] = e;
            exits[e] = true;
            branch = before;
        }
        if !seen[w] {
            seen[w] = true;
            let path = paths.len();
            paths.push((e, branch));
            branch = map.set(branch, classes[e], path);
            stack.push((w, 0, branch));
        }
    }
    let mut regions = vec![Region {
        parent: 0,
        entry: NONE,
        exit: NONE,
        nodes: vec![root],
        children: Vec::new(),
    }];
    let mut owner = vec![NONE; n];
    owner[root] = 0;
    let mut stack = vec![(root, 0)];
    while let Some((v, next)) = stack.last_mut() {
        if *next == out.at(*v).len() {
            stack.pop();
            continue;
        }
        let e = out.at(*v)[*next];
        *next += 1;
        let w = edges[e].1;
        let mut region = owner[*v];
        if exits[e] && region != 0 {
            region = regions[region].parent;
        }
        if entries[e] != NONE {
            let child = regions.len();
            regions.push(Region {
                parent: region,
                entry: e,
                exit: entries[e],
                nodes: Vec::new(),
                children: Vec::new(),
            });
            regions[region].children.push(child);
            region = child;
        }
        if owner[w] == NONE {
            owner[w] = region;
            regions[region].nodes.push(w);
            stack.push((w, 0));
        }
    }
    Regions { regions, owner }
}

impl Regions {
    pub fn compact(&mut self, reachable: &[bool], edges: &[(usize, usize)]) {
        let mut self_loop = vec![false; self.owner.len()];
        for &(a, b) in edges {
            if a == b {
                self_loop[a] = true;
            }
        }
        let mut bands = vec![0u8; self.regions.len()];
        for (v, &r) in self.owner.iter().enumerate().take(reachable.len()) {
            bands[r] |= if reachable[v] { 1 } else { 2 };
        }
        // Keep the shared exit outside both the main flow and the unreachable band.
        if reachable.iter().any(|&seen| !seen) {
            bands[self.owner[reachable.len() + 1]] |= 4;
        }
        for r in (1..self.regions.len()).rev() {
            bands[self.regions[r].parent] |= bands[r];
        }
        let mut remap = vec![0; self.regions.len()];
        let mut compact = Vec::<Region>::new();
        for (r, region) in self.regions.iter().enumerate() {
            let parent = remap[region.parent];
            if r != 0
                && ((bands[r] & 3) == 3
                    || (bands[r] & 4) != 0
                    || (region.children.is_empty()
                        && region.nodes.len() <= 1
                        && !region.nodes.iter().any(|&v| self_loop[v])))
            {
                remap[r] = parent;
                compact[parent].nodes.extend_from_slice(&region.nodes);
            } else {
                let id = compact.len();
                remap[r] = id;
                compact.push(Region {
                    parent,
                    entry: region.entry,
                    exit: region.exit,
                    nodes: region.nodes.clone(),
                    children: Vec::new(),
                });
                if r != 0 {
                    compact[parent].children.push(id);
                }
            }
        }
        for r in &mut self.owner {
            *r = remap[*r];
        }
        self.regions = compact;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connected_without(n: usize, edges: &[(usize, usize)], a: usize, b: usize) -> bool {
        let mut seen = vec![false; n];
        let mut stack = vec![0];
        seen[0] = true;
        while let Some(v) = stack.pop() {
            for (e, &(s, t)) in edges.iter().enumerate() {
                if e == a || e == b {
                    continue;
                }
                let w = if s == v {
                    t
                } else if t == v {
                    s
                } else {
                    continue;
                };
                if !seen[w] {
                    seen[w] = true;
                    stack.push(w);
                }
            }
        }
        seen.into_iter().all(|v| v)
    }

    #[test]
    fn cycle_equivalence_matches_two_edge_cuts() {
        let mut seed = 853u64;
        for case in 0..300 {
            let n = 1 + case % 9;
            let mut edges = Vec::new();
            for _ in 0..case % (3 * n) {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let a = seed as usize % n;
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                edges.push((a, seed as usize % n));
            }
            crate::graph::normalize(n, &mut edges, None);
            let classes = cycle_classes(n + 2, &edges, n);
            for a in 0..edges.len() {
                for b in a + 1..edges.len() {
                    assert_eq!(
                        classes[a] == classes[b],
                        !connected_without(n + 2, &edges, a, b),
                        "edges {a}, {b} in {edges:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn regions_have_exactly_one_entry_and_exit() {
        let mut seed = 907u64;
        for case in 0..500 {
            let n = 1 + case % 19;
            let mut edges = Vec::new();
            for _ in 0..case % (3 * n) {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let a = seed as usize % n;
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                edges.push((a, seed as usize % n));
            }
            crate::graph::normalize(n, &mut edges, None);
            let tree = decompose(n + 2, &edges, n);
            for (r, region) in tree.regions.iter().enumerate().skip(1) {
                let contains = |v: usize| {
                    let mut owner = tree.owner[v];
                    loop {
                        if owner == r {
                            return true;
                        }
                        if owner == 0 {
                            return false;
                        }
                        owner = tree.regions[owner].parent;
                    }
                };
                let mut incoming = Vec::new();
                let mut outgoing = Vec::new();
                for (e, &(a, b)) in edges.iter().enumerate() {
                    match (contains(a), contains(b)) {
                        (false, true) => incoming.push(e),
                        (true, false) => outgoing.push(e),
                        _ => {}
                    }
                }
                assert_eq!(incoming, [region.entry], "region {r} in {edges:?}");
                assert_eq!(outgoing, [region.exit], "region {r} in {edges:?}");
            }
        }
    }
}
