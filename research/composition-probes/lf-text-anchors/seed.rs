//! Dense itinerary bounds for direct four-jump construction. No decoder timing.
#![forbid(unsafe_code)]
mod corpus;
#[derive(Default, Clone, Copy)]
struct Edge {
    to: u32,
    left: u32,
    right: u32,
}
fn main() {
    println!("id\tn\tentries\tseeds\tloops\tforward\tqueries");
    corpus::blocks(|b| {
        let n = b.n;
        let mut counts = [0; 256];
        for &x in &b.rec {
            counts[(x >> 8) as usize] += usize::from(x & 255);
        }
        let mut acc = 0;
        for v in &mut counts {
            let w = *v;
            *v = acc;
            acc += w;
        }
        let mut map = vec![Edge::default(); n];
        let mut i = 0;
        let mut y = 0;
        while i < b.rec.len() {
            let c = (b.rec[i] >> 8) as usize;
            let mut len = 0;
            while i < b.rec.len() && (b.rec[i] >> 8) as usize == c {
                len += u32::from(b.rec[i] & 255);
                i += 1;
            }
            for j in 0..len {
                map[counts[c] + j as usize] = Edge {
                    to: y + j,
                    left: j,
                    right: len - j,
                };
            }
            y += len;
            counts[c] += len as usize;
        }
        // Full first power. Track whether a left boundary was touched.
        let mut jump = Vec::with_capacity(n);
        for x in 0..n {
            let (mut l, mut r, mut j, mut w) = (u32::MAX, u32::MAX, x, 0usize);
            for _ in 0..8 {
                let e = map[j];
                l = l.min(e.left);
                r = r.min(e.right);
                w += 1;
                j = e.to as usize;
                if l + r < 4 {
                    break;
                }
            }
            jump.push((j, w, l == 0));
        }
        for _ in 0..2 {
            jump = jump
                .iter()
                .map(|&(y, k, c)| {
                    let (z, d, g) = jump[y];
                    (z, d + k, c || g)
                })
                .collect();
        }
        let mut seen = vec![false; n];
        let (mut seeds, mut loops, mut forward, mut queries, mut entries) = (0, 0, 0, 0, 0);
        for i in 0..n {
            if seen[i] {
                continue;
            }
            let mut first = None;
            let mut tail = false;
            let mut x = i;
            while !seen[x] {
                seen[x] = true;
                let y = map[x].to as usize;
                entries += usize::from(jump[x].2);
                if map[x].left == 0 {
                    first = Some(first.map_or(x, |v: usize| v.min(x)));
                    if !jump[y].2 {
                        tail = true;
                        forward += jump[x].1;
                        seeds += 1;
                    }
                }
                x = y;
            }
            assert_eq!(x, i);
            if let (false, Some(f)) = (tail, first) {
                loops += 1;
                forward += jump[f].1;
                seeds += 1;
            }
        }
        let mut p = b.p as usize;
        let mut pos = 0;
        while pos < n {
            let (y, k, _) = jump[p];
            p = y;
            pos += k;
            queries += 1;
        }
        println!(
            "{}\t{n}\t{entries}\t{seeds}\t{loops}\t{forward}\t{queries}",
            b.id
        );
    });
}
