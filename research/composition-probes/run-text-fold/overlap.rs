//! Offline counts for shared-window lifetimes. A full orbit and full row
//! arrays are allowed only to measure bounds, never as a constructor.
use super::{halo::levels, Run};
#[derive(Clone, Copy, Debug)]
struct Path {
    len: u32,
    s: i32,
    w: u32,
}
#[derive(Default, Clone, Copy)]
struct Range {
    first: u32,
    stop: u32,
}
fn trace(seq: &[usize], paths: &[Path], ranges: &[Range], first: u32, policy: usize) -> [usize; 5] {
    let mut counts = [0usize; 5];
    let mut i = 0;
    while i < seq.len() {
        let x = seq[i];
        let range = ranges[x];
        let a = range.first as usize;
        let b = range.stop as usize;
        let len = if a == b {
            if i == 0 {
                first
            } else {
                assert_eq!(policy, 3);
                0
            }
        } else if policy == 0 {
            let p = paths[b - 1];
            if p.s + p.w as i32 > x as i32 {
                p.len
            } else {
                assert_eq!(i, 0);
                first
            }
        } else if policy == 1 {
            paths[a].len
        } else {
            paths[a..b].iter().map(|z| z.len).max().unwrap()
        };
        let advance = len as usize + usize::from(policy != 3 || len == 0);
        let actual = advance.min(seq.len() - i);
        counts[0] += 1;
        counts[1] += usize::from(actual == 1);
        counts[2] += usize::from(actual > 16);
        counts[3] += usize::from(actual > 16) * actual;
        counts[4] += usize::from(len > 0);
        i += advance;
    }
    counts
}
fn one(seq: &[usize], f: &[u32], r: &[Run], id: usize, b: usize, work: &[super::halo::Work; 9]) {
    let n = seq.len();
    let mut right = vec![0u32; n + b];
    let mut starts = vec![true; n + b];
    let mut blocks = n;
    for a in r {
        if a.w < b {
            continue;
        }
        let w = a.w - b + 1;
        blocks -= w;
        for j in 0..w {
            right[a.t + j] = (w - j) as u32
        }
        starts[a.s..a.s + w].fill(false);
    }
    let mut empty = vec![0u32; n + b + 1];
    for i in (0..n).rev() {
        if right[i] == 0 {
            empty[i] = empty[i + 1] + 1
        }
    }
    let mut paths = Vec::new();
    let (mut unused, mut positive, mut material, mut height, mut area) = (0, 0, 0, 0, 0);
    let mut lo = 1 - b as i32;
    while lo < n as i32 {
        if lo >= 0 && !starts[lo as usize] {
            lo += 1;
            continue;
        }
        let mut end = lo + 1;
        while end < n as i32 && (end < 0 || starts[end as usize]) {
            end += 1
        }
        while lo < end {
            let mut w = (end - lo) as u32;
            let mut x = lo;
            let mut len = 0;
            while x >= 0 && right[x as usize] > 0 {
                let i = x as usize;
                w = w.min(right[i]);
                x = f[i] as i32;
                len += 1;
                assert!(len <= n)
            }
            let free = if x >= 0 {
                empty[x as usize]
            } else {
                empty[0] + (-x) as u32
            };
            w = w.min(free);
            assert!(w > 0);
            paths.push(Path {
                s: lo,
                w,
                len: len as u32,
            });
            material += len;
            height = height.max(len);
            area += len * w as usize;
            unused += w as usize;
            positive += usize::from(len != 0);
            lo += w as i32;
        }
    }
    assert_eq!(unused, blocks + b - 1);
    assert_eq!(area, n - blocks);
    let mut ranges = vec![Range::default(); n];
    let (mut options, mut covered) = (0, 0);
    for (i, &z) in paths.iter().enumerate() {
        let l = z.s.max(0) as usize;
        let h = n.min((z.s + (z.w as i32) + b as i32 - 1) as usize);
        for v in &mut ranges[l..h] {
            if v.stop == 0 {
                v.first = i as u32;
                covered += 1
            }
            v.stop = i as u32 + 1;
            options += 1
        }
    }
    let mut first = 0;
    let mut x = seq[0];
    while right[x] > 0 {
        first += 1;
        x = f[x] as usize;
        assert!(first as usize <= n)
    }
    let methods = [0, 1, 2, 3].map(|mode| trace(seq, &paths, &ranges, first, mode));
    let mut dp = vec![u32::MAX / 2; n + 1];
    dp[n] = 0;
    for i in (0..n).rev() {
        let t = ranges[seq[i]];
        if t.stop == 0 {
            if i == 0 {
                dp[i] = 1 + dp[n.min(i + 1 + first as usize)]
            }
            continue;
        }
        let mut best = u32::MAX / 2;
        for z in &paths[t.first as usize..t.stop as usize] {
            best = best.min(dp[n.min(i + 1 + z.len as usize)])
        }
        assert!(best < n as u32 + 1);
        dp[i] = 1 + best
    }
    for y in &methods[..3] {
        assert!(dp[0] as usize <= y[0])
    }
    let mut line = vec![
        id,
        n,
        b,
        r.len(),
        work[0].nodes,
        blocks,
        paths.len(),
        positive,
        material,
        height,
        first as usize,
        options,
        covered,
        dp[0] as usize,
    ];
    for a in methods {
        line.extend(a)
    }
    for k in [4, 6, 8] {
        let hit = paths.iter().map(|z| (z.len >> k) as usize).sum::<usize>();
        let lower = paths
            .iter()
            .map(|z| (z.len & ((1 << k) - 1)).count_ones() as usize)
            .sum::<usize>();
        let nodes = work[..=k].iter().map(|z| z.nodes).sum::<usize>();
        let words = work[..=k].iter().map(|z| z.letters).sum::<usize>();
        let cost = work[..k].iter().map(|z| z.contacts).sum::<usize>();
        let probes = paths.len() * (k + 1) + hit;
        let starts = positive * (k + 1) + hit;
        line.extend([nodes, words, cost, probes, starts, hit + lower])
    }
    println!(
        "{}",
        line.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    )
}
pub fn stats(r: &[Run], id: usize, open: bool, p: usize) {
    if !open {
        return;
    }
    let n: usize = r.iter().map(|a| a.w).sum();
    let mut f = vec![0u32; n];
    for a in r {
        for j in 0..a.w {
            f[a.t + j] = (a.s + j) as u32
        }
    }
    let mut x = p;
    let mut seq = Vec::with_capacity(n);
    for _ in 0..n {
        seq.push(x);
        x = f[x] as usize;
        if x == p {
            break;
        }
    }
    assert_eq!(seq.len(), n);
    for (e, work) in levels(r, true, 4).iter().enumerate() {
        one(&seq, &f, r, id, 4 << e, work)
    }
}
pub fn header() {
    let mut names =
        String::from("id,n,b,r,k,blocked,paths,positive,H,max,seed,choices,covered,opt");
    for p in ["fixed", "left", "long", "chain"] {
        for s in ["visits", "single", "long", "area", "positive"] {
            names += &format!(",{p}_{s}")
        }
    }
    for p in [16, 64, 256] {
        for s in ["nodes", "letters", "contacts", "probes", "nonzero", "hits"] {
            names += &format!(",{s}{p}")
        }
    }
    println!("{names}")
}
