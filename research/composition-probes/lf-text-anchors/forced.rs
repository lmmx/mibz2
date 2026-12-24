//! A relaxation for L: count the mandatory consequence of extending a
//! prefix everywhere that prefix has the same ordered run itinerary.
//! This uses the known tour. It is a bound, never a decoder.
#![forbid(unsafe_code)]
mod corpus;

const MAX: usize = 128;
const H: [usize; 5] = [8, 16, 32, 64, MAX];
const POST: u64 = 2940; // units of 10^-4 ns
const QUERY: u64 = 44500;
const STORE: u64 = 1000;
const BASE: [u64; 4] = [13300, 44500, 13300, 44500];
type Bill = [u64; 4];

#[derive(Clone, Copy, Default, Debug)]
struct Point {
    row: usize,
    left: usize,
    right: usize,
}
fn orbit(rec: &[u16], mut p: usize) -> Option<Vec<Point>> {
    let mut buckets = [0usize; 256];
    for &z in rec {
        buckets[(z >> 8) as usize] += (z & 255) as usize;
    }
    let mut n = 0;
    for count in &mut buckets {
        (n, *count) = (n + *count, n);
    }
    let mut next = vec![0usize; n];
    let mut pt = vec![Point::default(); n];
    let mut i = 0;
    let mut pos = 0;
    while i < rec.len() {
        let b = (rec[i] >> 8) as usize;
        let mut span = 0;
        while i < rec.len() && (rec[i] >> 8) as usize == b {
            span += (rec[i] & 255) as usize;
            i += 1;
        }
        for t in 0..span {
            let row = buckets[b] + t;
            next[row] = pos + t;
            pt[row] = Point {
                row,
                left: t,
                right: span - 1 - t,
            };
        }
        pos += span;
        buckets[b] += span;
    }
    let hit = p;
    let mut order = Vec::with_capacity(n);
    for i in 0..n {
        if i > 0 && hit == p {
            return None;
        }
        order.push(pt[p]);
        p = next[p];
    }
    assert_eq!(hit, p);
    Some(order)
}

// The cost of demanding length > v at one occurrence of a v-step prefix.
// Charges 0,1 pay only for split births. 2,3 also use nearest-D ownership.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Trigger {
    v: u8,
    cost: [u16; 4],
}
fn share(w: usize, splits: usize, nearest: usize) -> [u16; 4] {
    assert!(splits < w && nearest <= w);
    std::array::from_fn(|i| {
        let probes = if i < 2 { splits } else { nearest };
        ((probes as u64 * BASE[i] + splits as u64 * POST) / w as u64)
            .try_into()
            .unwrap()
    })
}
struct Event {
    start: usize,
    width: usize,
    split: bool,
    near: bool,
}
fn triggers(path: &[Point]) -> (usize, Vec<Vec<Trigger>>) {
    let n = path.len();
    let mut inverse = vec![0; n];
    let mut d = Vec::new();
    for (t, p) in path.iter().enumerate() {
        inverse[p.row] = t;
        if p.left == 0 {
            d.push(t);
        }
    }
    let mut all: [Vec<Event>; MAX] = std::array::from_fn(|_| vec![]);
    for j in 0..d.len() {
        let start = d[j];
        let end = d.get(j + 1).copied().unwrap_or(d[0] + n);
        let gap = end - start;
        let mut left = n;
        let mut right = n;
        let mut after = n;
        for v in 1..gap.min(MAX) {
            // Position end-v meets its first D after v steps, at end.
            let p = path[(end - v) % n];
            left = left.min(p.left);
            right = right.min(p.right);
            all[v].push(Event {
                start: p.row - left,
                width: left + right + 1,
                split: true,
                near: 2 * v <= gap,
            });
            if 2 * v < gap {
                // Position start+v is nearer to the preceding D.
                // Its coverage is forced by a demand at start.
                after = after.min(path[(start + v - 1) % n].right);
                all[v].push(Event {
                    start: path[start].row,
                    width: after + 1,
                    split: false,
                    near: true,
                });
            }
        }
    }
    let mut fired = vec![vec![]; n];
    let mut counts = vec![(0usize, 0usize, 0usize); n];
    let mut active = vec![];
    for (v, events) in all.into_iter().enumerate() {
        for event in events {
            let (w, split, near) = &mut counts[event.start];
            if *w == 0 {
                active.push(event.start);
                *w = event.width;
            }
            assert_eq!(*w, event.width);
            *split += event.split as usize;
            *near += event.near as usize;
        }
        for start in active.drain(..) {
            let (w, split, near) = std::mem::take(&mut counts[start]);
            let cost = share(w, split, near);
            if cost != [0; 4] {
                for &i in &inverse[start..start + w] {
                    fired[i].push(Trigger { v: v as u8, cost });
                }
            }
        }
    }
    (d.len(), fired)
}

fn overhead(n: usize, r: usize) -> Bill {
    std::array::from_fn(|b| n as u64 * STORE + r as u64 * (BASE[b] + 2 * POST))
}

// tile[k] at i equals the charge for [i,i+k), updated from the tile
// of length k-1 at i+1 and all its new demands starting exactly at i.
fn solve(tr: &[Vec<Trigger>], r: usize, caps: &[usize; 5]) -> [Bill; 5] {
    let n = tr.len();
    let mut ring = [[[0; 4]; MAX + 1]; 5];
    let mut tile = [[0u64; 4]; MAX + 1];
    for (i, batch) in tr.iter().enumerate().rev() {
        let mut cursor = 0;
        let mut extra = [0u64; 4];
        let mut prev = [0u64; 4];
        let limit = MAX.min(n - i);
        for k in 1..=limit {
            if cursor < batch.len() && batch[cursor].v as usize == k - 1 {
                for b in 0..4 {
                    extra[b] += u64::from(batch[cursor].cost[b]);
                }
                cursor += 1;
            }
            for b in 0..4 {
                (prev[b], tile[k][b]) = (tile[k][b], prev[b] + extra[b]);
            }
        }
        for (cache, &cap) in ring.iter_mut().zip(caps) {
            let mut best = [u64::MAX; 4];
            let mut idx = i % (MAX + 1);
            for entry in &tile[1..=limit.min(cap)] {
                idx = if idx == MAX { 0 } else { idx + 1 };
                for b in 0..4 {
                    best[b] = best[b].min(cache[idx][b] + entry[b]);
                }
            }
            let at = i % (MAX + 1);
            for b in 0..4 {
                cache[at][b] = best[b] + QUERY;
            }
        }
    }
    let base = overhead(n, r);
    std::array::from_fn(|j| std::array::from_fn(|b| ring[j][0][b] + base[b]))
}
fn main() {
    println!("id\tn\tr\tcap\tdemands\tcut_fast\tcut_serial\tnear_fast\tnear_serial");
    corpus::blocks(|b| {
        let path = orbit(&b.rec, b.p as usize).expect("primitive orbit needed");
        let (r, tr) = triggers(&path);
        let events = tr.iter().map(Vec::len).sum::<usize>();
        for (h, v) in H.into_iter().zip(solve(&tr, r, &H)) {
            println!(
                "{}\t{}\t{r}\t{h}\t{events}\t{}\t{}\t{}\t{}",
                b.id, b.n, v[0], v[1], v[2], v[3]
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    // Independent, explicit grouping by each sequence of run identifiers.
    fn groups(path: &[Point], i: usize, v: usize) -> Vec<usize> {
        let n = path.len();
        let id = |t: usize| {
            let p = path[t % n];
            p.row - p.left
        };
        (0..n)
            .filter(|&j| (0..v).all(|k| id(j + k) == id(i + k)))
            .collect()
    }
    fn explicit(path: &[Point], i: usize) -> Vec<Trigger> {
        let n = path.len();
        let gap = |j: usize, step: usize| {
            (0..n)
                .find(|&k| path[(j + k * step) % n].left == 0)
                .unwrap()
        };
        let mut reference = vec![];
        for v in 1..n {
            let eq = groups(path, i, v);
            let mut splits = 0;
            let mut near = 0;
            for &j in &eq {
                if gap(j, 1) == v {
                    splits += 1;
                    near += usize::from(v <= gap(j, n - 1));
                }
                near += usize::from(gap(j + v, n - 1) == v && v < gap(j + v, 1));
            }
            let cost = share(eq.len(), splits, near);
            if cost != [0; 4] {
                reference.push(Trigger { v: v as u8, cost });
            }
        }
        reference
    }
    fn fee(batch: &[Trigger], len: usize, b: usize) -> u64 {
        batch
            .iter()
            .filter(|x| usize::from(x.v) < len)
            .map(|x| u64::from(x.cost[b]))
            .sum()
    }
    // Enumerate all tilings without using the incremental cost recurrence.
    fn all(tr: &[Vec<Trigger>], cap: usize, b: usize) -> u64 {
        if tr.is_empty() {
            return 0;
        }
        (1..=cap.min(tr.len()))
            .map(|k| {
                QUERY + (0..k).map(|j| fee(&tr[j], k - j, b)).sum::<u64>() + all(&tr[k..], cap, b)
            })
            .min()
            .unwrap()
    }
    fn clocks(path: &[Point], r: usize, tr: &[Vec<Trigger>], cost: Bill) -> usize {
        let n = tr.len();
        let admissible: Vec<Vec<Vec<usize>>> = (0..n)
            .map(|i| (0..4).map(|v| groups(path, i, v)).collect())
            .collect();
        let mut valid = 0;
        for mut z in 0..4usize.pow(n as u32) {
            let k: Vec<_> = (0..n)
                .map(|_| {
                    let len = z % 4 + 1;
                    z /= 4;
                    len
                })
                .collect();
            if (0..n).any(|i| k[i] > 1 + k[(i + 1) % n]) {
                continue;
            }
            if (0..n).any(|i| (1..k[i]).any(|v| admissible[i][v].iter().any(|&j| k[j] <= v))) {
                continue;
            }
            valid += 1;
            let cut: Vec<_> = (0..n)
                .map(|i| (0..k[i]).any(|v| path[(i + v) % n].left == 0))
                .collect();
            let entries = cut.iter().filter(|&&x| x).count();
            let forward = (0..n)
                .filter(|&i| cut[i] && !cut[(i + 1) % n])
                .map(|i| k[i])
                .sum::<usize>();
            let mut j = 0;
            let mut actual = overhead(n, r);
            while j < n {
                let len = k[j].min(n - j);
                for b in 0..4 {
                    actual[b] += QUERY + (0..len).map(|h| fee(&tr[j + h], len - h, b)).sum::<u64>();
                }
                j += len;
            }
            for b in 0..4 {
                let charge = (entries - r) as u64 * POST
                    + (entries - r + if b < 2 { 0 } else { forward }) as u64 * BASE[b];
                let demanded = (0..n).map(|i| fee(&tr[i], k[i], b)).sum::<u64>();
                assert!(demanded <= charge);
                assert!(cost[b] <= actual[b]);
            }
        }
        valid
    }
    #[test]
    fn primitive_columns() {
        let caps = [1, 2, 3, 4, MAX];
        let mut orbits = 0;
        let mut checked = 0;
        for (a, bound) in [(2usize, 8), (3, 6)] {
            for n in 1..=bound {
                for mut code in 0..a.pow(n) {
                    let rec: Vec<_> = (0..n)
                        .map(|_| {
                            let c = (code % a) as u16;
                            code /= a;
                            (c << 8) | 1
                        })
                        .collect();
                    for p in 0..n as usize {
                        let Some(path) = orbit(&rec, p) else { break };
                        orbits += 1;
                        let (r, tr) = triggers(&path);
                        for (i, t) in tr.iter().enumerate() {
                            assert_eq!(*t, explicit(&path, i));
                        }
                        let cost = solve(&tr, r, &caps);
                        for b in 0..4 {
                            for j in 0..caps.len() {
                                assert_eq!(
                                    cost[j][b],
                                    overhead(tr.len(), r)[b] + all(&tr, caps[j], b)
                                );
                            }
                        }
                        if n <= 5 || (a == 2 && n == 6) {
                            checked += clocks(&path, r, &tr, cost[3]);
                        }
                    }
                }
            }
        }
        eprintln!("{orbits} marked primitive columns, {checked} admissible clock checks");
        assert!(orbits > 1000 && checked > 10000);
    }
}
