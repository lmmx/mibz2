#![forbid(unsafe_code)]
mod fixture;
use fixture::Block;
fn overlap(b: &Block) {
    let ns = b.strips.len();
    let mut z = 0;
    let mut first = b.rows.map(|n| {
        let p = z;
        z += n;
        p
    });
    let mut left = vec![];
    let mut right = vec![];
    for (i, &[x, thin, w]) in b.strips.iter().enumerate() {
        let key = (w & 255) as usize;
        let y = first[key] + thin;
        let w = w >> 8;
        left.push((x, x + w, i));
        right.push((y, y + w, i));
        first[key] += w;
    }
    right.sort_unstable();
    let mut pred = (0..ns).collect::<Vec<_>>();
    let mut candidates = vec![];
    let mut fixed = 0;
    for &(u, v, j) in &right {
        let lo = left.partition_point(|a| a.1 <= u);
        for &(x, y, i) in &left[lo..] {
            if x >= v {
                break;
            }
            if x == u && y == v {
                pred[i] = j;
                fixed += 1;
            } else if x == u || y == v {
                candidates.push((i, j, (y.min(v) - x.max(u)), x == u));
            }
        }
    }
    print!(
        "{},{},{},{},{}",
        b.m,
        ns,
        fixed,
        candidates.len(),
        (fixed + candidates.len()).saturating_sub(ns)
    );
    for only_left in [false, true] {
        let mut blocked = vec![false; ns];
        let (mut count, mut rows) = (0, 0);
        for &(x, mut y, n, left_edge) in &candidates {
            if only_left && !left_edge {
                continue;
            }
            while pred[y] != y {
                y = pred[y];
            }
            assert_eq!(pred[x], x);
            if x == y || blocked[x] || blocked[y] {
                continue;
            }
            blocked[x] = true;
            blocked[y] = true;
            count += 1;
            rows += n;
        }
        print!(",{count},{rows}");
    }
    println!()
}
fn main() {
    println!("m,ns,fixed,candidates,spill,free,width,left,left_width");
    for b in fixture::load() {
        overlap(&b)
    }
}
