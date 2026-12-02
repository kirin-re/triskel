use triskel::Layout;

/// Counts proper crossings. Shared endpoints and collinear overlaps are excluded.
pub fn crossings(layout: &Layout) -> usize {
    let mut xs = Vec::new();
    let mut events = Vec::new();
    for range in &layout.edges {
        for pair in layout.points[range.clone()].windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (a.x - b.x).abs() < 1e-7 && (a.y - b.y).abs() < 1e-7 {
                continue;
            }
            if (a.x - b.x).abs() < 1e-7 {
                xs.push(a.x);
                events.push((a.y.min(b.y), 2u8, a.x, a.x));
                events.push((a.y.max(b.y), 0u8, a.x, a.x));
            } else {
                events.push((a.y, 1u8, a.x.min(b.x), a.x.max(b.x)));
            }
        }
    }
    xs.sort_unstable_by(f64::total_cmp);
    xs.dedup();
    events.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut tree = vec![0isize; xs.len() + 1];
    let mut count = 0isize;
    for (_, kind, left, right) in events {
        if kind == 1 {
            let a = xs.partition_point(|&x| x <= left);
            let b = xs.partition_point(|&x| x < right);
            let sum = |mut i: usize| {
                let mut value = 0;
                while i > 0 {
                    value += tree[i];
                    i &= i - 1;
                }
                value
            };
            count += sum(b) - sum(a);
        } else {
            let mut i = xs.binary_search_by(|x| x.total_cmp(&left)).unwrap() + 1;
            while i < tree.len() {
                tree[i] += if kind == 2 { 1 } else { -1 };
                i += i & i.wrapping_neg();
            }
        }
    }
    // The sweep also counts a route crossing itself.
    for range in &layout.edges {
        let route = &layout.points[range.clone()];
        for (i, a) in route.windows(2).enumerate() {
            if (a[0].x - a[1].x).abs() >= 1e-7 {
                continue;
            }
            for b in route.windows(2).skip(i + 1).chain(route.windows(2).take(i)) {
                if (b[0].y - b[1].y).abs() < 1e-7
                    && b[0].x.min(b[1].x) < a[0].x
                    && a[0].x < b[0].x.max(b[1].x)
                    && a[0].y.min(a[1].y) < b[0].y
                    && b[0].y < a[0].y.max(a[1].y)
                {
                    count -= 1;
                }
            }
        }
    }
    usize::try_from(count).expect("crossing count cannot be negative")
}
