//! E8. Exhaustive search of positive-domain common cuts, with exact winning tape.
#![forbid(unsafe_code)]
#[allow(dead_code)]
mod tape;
use std::{env, fs, path::Path};
use tape::*;

type Cut = [usize; 2];
#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Work {
    steps: usize,
    joins: usize,
    cold: usize,
    stop: usize,
}
impl Work {
    fn price(self) -> usize {
        23 * self.steps + 7 * self.joins + 40 * self.cold
    }
}
fn boundary(a: &[Node], d: usize, retained: u32, mass: u32) -> Vec<(u32, usize)> {
    let mut total = 0;
    let mut r = Vec::new();
    for id in indices(a, d) {
        if total >= retained {
            r.push((total, id));
        }
        total += a[id][2];
    }
    assert_eq!(total, mass + retained);
    assert_eq!(r[0].0, retained);
    r
}
fn common(a: &[Node], retained: u32, mass: u32) -> Vec<Cut> {
    let u = boundary(a, 0, retained, mass);
    let v = boundary(a, 1, retained, mass);
    let mut r = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < u.len() && j < v.len() {
        let x = u[i].0;
        let y = v[j].0;
        if x == y {
            r.push([u[i].1, v[j].1]);
        }
        i += (x <= y) as usize;
        j += (y <= x) as usize;
    }
    assert!(!r.is_empty());
    r
}
fn rotate(a: &mut [Node], zero: Cut, start: Cut) {
    if zero == start {
        return;
    }
    for d in 0..2 {
        let base = prev(a, zero[d], d);
        let tail = prev(a, 0, d);
        let cut = prev(a, start[d], d);
        link(a, base, d, start[d]);
        link(a, tail, d, zero[d]);
        link(a, cut, d, 0);
    }
}
#[inline(never)]
fn solve<const COPY: bool>(
    a: &mut [Node],
    mut mass: u32,
    limit: usize,
    t: &mut Vec<u8>,
) -> Option<Work> {
    let mut cost = Work {
        stop: 256,
        ..Work::default()
    };
    if COPY {
        t.clear();
        t.extend(0..=255);
    }
    while mass != 0 {
        let (x, y) = (prev(a, 0, 0), prev(a, 0, 1));
        let ([_, _, aw, wx], [_, _, bw, wy]) = (a[x], a[y]);
        let w = aw.min(bw);
        assert!(w > 0 && w <= mass);
        mass -= w;
        cost.steps += 1;
        if x == y {
            pop(a, 0, x);
            pop(a, 1, y);
            continue;
        }
        let word = if wx == 0 || wy == 0 {
            wx | wy
        } else {
            let ((pa, m), (pb, n)) = if COPY {
                (split(t, wx), split(t, wy))
            } else {
                ((0, wx as usize), (0, wy as usize))
            };
            cost.joins += 1;
            cost.cold += (m.max(n) > 32) as usize;
            let size = m + n;
            let pos = cost.stop + if size >= ESC { 4 } else { 0 };
            cost.stop = pos + size;
            if cost.stop > limit {
                return None;
            }
            if COPY {
                if size >= ESC {
                    t.extend_from_slice(&(size as u32).to_le_bytes());
                }
                t.extend_from_within(pa..pa + m);
                t.extend_from_within(pb..pb + n);
                ((size.min(ESC) as u32) << 19) | pos as u32
            } else {
                size as u32
            }
        };
        if aw <= bw {
            pop(a, 0, x);
            let after = next(a, y, 0);
            let before = if aw < bw { y } else { prev(a, y, 0) };
            link(a, before, 0, x);
            link(a, x, 0, after);
            a[x][3] = word;
            a[y][2] = bw - aw;
        }
        if aw >= bw {
            pop(a, 1, y);
            if aw > bw {
                let after = next(a, x, 1);
                link(a, x, 1, y);
                link(a, y, 1, after);
                a[y][3] = word;
                a[x][2] = aw - bw;
            }
        }
    }
    Some(cost)
}
fn compare(a: &mut [Node], t: &[u8], target: &[Node], reference: &[u8], retained: u32) {
    let mut at = 0;
    for y in indices(a, 1) {
        a[y][1] = at;
        at += a[y][2];
    }
    assert_eq!(at, retained);
    let (mut x, mut y) = (next(a, 0, 0), next(target, 0, 0));
    let (mut dx, mut dy, mut total) = (0, 0, 0);
    while x != 0 {
        assert_ne!(y, 0);
        let [_, bx, wx, cx] = a[x];
        let [_, by, wy, cy] = target[y];
        let ((p, m), (q, n)) = (split(t, cx), split(reference, cy));
        assert_eq!(bx + dx, by + dy);
        assert_eq!(&t[p..p + m], &reference[q..q + n]);
        let w = (wx - dx).min(wy - dy);
        assert!(w > 0);
        total += w;
        dx += w;
        dy += w;
        if dx == wx {
            x = next(a, x, 0);
            dx = 0;
        }
        if dy == wy {
            y = next(target, y, 0);
            dy = 0;
        }
    }
    assert_eq!((y, total), (0, retained));
}
fn search(file: &Path) -> [usize; 14] {
    let b = fs::read(file).unwrap();
    let mut input = b.chunks_exact(4).map(load);
    let [_, mass, retained, nodes, initial, stop, limit, steps] =
        std::array::from_fn(|_| input.next().unwrap());
    assert!(initial == 256 && stop <= limit && limit as usize <= SPACE && nodes <= 65536);
    let mut list = || {
        (0..nodes)
            .map(|_| std::array::from_fn(|_| input.next().unwrap()))
            .collect::<Vec<Node>>()
    };
    let raw = list();
    let target = list();
    let reference = &b[32 + 32 * nodes as usize..];
    let cuts = common(&raw, retained, mass);
    let mut initial = raw.clone();
    for node in &mut initial {
        node[3] >>= 19;
        assert!(node[3] <= 1);
    }
    let (mut a, mut t) = (initial.clone(), Vec::with_capacity(limit as usize));
    let base = solve::<false>(&mut a, mass, limit as usize, &mut t).unwrap();
    assert_eq!((base.steps, base.stop), (steps as usize, stop as usize));
    a.copy_from_slice(&raw);
    assert_eq!(
        solve::<true>(&mut a, mass, limit as usize, &mut t),
        Some(base)
    );
    assert_eq!(t, reference);
    compare(&mut a, &t, &target, reference, retained);
    let (mut best, mut choice, mut fail, mut better, mut min_steps) =
        (base, cuts[0], 0, 0, base.steps);
    for &cut in &cuts[1..] {
        a.copy_from_slice(&initial);
        rotate(&mut a, cuts[0], cut);
        if let Some(alt) = solve::<false>(&mut a, mass, limit as usize, &mut t) {
            better += (alt.price() < base.price()) as usize;
            min_steps = min_steps.min(alt.steps);
            if alt.price() < best.price() {
                best = alt;
                choice = cut;
            }
        } else {
            fail += 1;
        }
    }
    a.copy_from_slice(&raw);
    rotate(&mut a, cuts[0], choice);
    assert_eq!(
        solve::<true>(&mut a, mass, limit as usize, &mut t),
        Some(best)
    );
    compare(&mut a, &t, &target, reference, retained);
    [
        cuts.len(),
        fail,
        better,
        min_steps,
        base.steps,
        base.joins,
        base.cold,
        base.stop,
        base.price(),
        best.steps,
        best.joins,
        best.cold,
        best.stop,
        best.price(),
    ]
}
fn main() {
    let mut input: Vec<_> = fs::read_dir(env::args().nth(1).unwrap())
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    input.sort();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut rows = std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let mut local = Vec::new();
                    while let Some(f) =
                        input.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        local.push(search(f));
                    }
                    local
                })
            })
            .collect();
        jobs.into_iter()
            .flat_map(|j| j.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(rows.len(), input.len());
    println!("cuts failed better min_steps steps joins cold stop price new_steps new_joins new_cold new_stop new_price");
    rows.sort();
    for r in rows {
        println!("{}", r.map(|x| x.to_string()).join(" "));
    }
}
