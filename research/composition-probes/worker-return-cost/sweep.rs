// Executable semantic oracle. Keep the original graph for the independent checker and refusal.
#![forbid(unsafe_code)]
use super::{long_word, Band, Kernel, LONG};

thread_local! {pub(crate) static PLACE: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };}

const MASK: u64 = (1 << 20) - 1;
// Low 20 bits are the continuation, then format, then up to five payload bytes.
// Formats 0..4 have 1..5 literal bytes. The rest have k literals and a u16
// command after b of them, at format 5 + k(k+1)/2 + b.
#[derive(Clone, Copy, Debug)]
struct Packet(u64);

impl Packet {
    fn new(dst: usize, code: u16) -> Self {
        assert!(dst <= MASK as usize);
        let tag = if code < 256 { 0 } else { 5 };
        Self((code as u64) << 24 | tag << 20 | dst as u64)
    }

    fn dst(self) -> usize {
        (self.0 & MASK) as usize
    }

    fn shape(self) -> (usize, Option<usize>) {
        let tag = (self.0 >> 20 & 15) as usize;
        match tag {
            0..=4 => (tag + 1, None),
            5 => (0, Some(0)),
            6..=7 => (1, Some(tag - 6)),
            8..=10 => (2, Some(tag - 8)),
            11..=14 => (3, Some(tag - 11)),
            _ => unreachable!(),
        }
    }

    fn prepend(self, c: u16) -> Option<Self> {
        let (k, b) = self.shape();
        let (fmt, shift) = match (c < 256, b) {
            (true, None) if k < 5 => (k, 8),
            (true, Some(i)) if k < 3 => (5 + (k + 1) * (k + 2) / 2 + i + 1, 8),
            (false, None) if k <= 3 => (5 + k * (k + 1) / 2, 16),
            _ => return None,
        };
        let data = (self.0 >> 24) << shift | c as u64;
        Some(Self(data << 24 | (fmt as u64) << 20 | self.0 & MASK))
    }

    fn each(self, mut f: impl FnMut(u16)) {
        let (k, b) = self.shape();
        let mut data = self.0 >> 24;
        for i in 0..k + usize::from(b.is_some()) {
            if b == Some(i) {
                f(data as u16);
                data >>= 16;
            } else {
                f(data as u8 as u16);
                data >>= 8;
            }
        }
        assert_eq!(data, 0);
    }
}

struct ResultMap {
    packets: Vec<Option<Packet>>,
    free: usize,
    roots: usize,
    joins: usize,
    peak: usize,
    overflow: usize,
}

fn resolve(next: &[usize], labels: &[u16], protected: &[bool], order: &[usize]) -> ResultMap {
    let n = next.len();
    let mut packets = vec![None::<Packet>; n];
    let (mut peak, mut live, mut joins, mut overflow, mut free) = (0, 0, 0, 0, 0);
    for &x in order {
        let y = next[x];
        let mut p = Packet::new(y, labels[x]);
        if protected[y] || x == y || (y < x && next[y] > y) {
            free += 1;
        } else {
            let old = packets[y].expect("the unique consumer must see a resolved suffix");
            if let Some(v) = old.prepend(labels[x]) {
                p = v;
                packets[y] = None;
                live -= 1;
                joins += 1;
            } else {
                overflow += 1;
            }
        }
        assert!(packets[x].is_none());
        packets[x] = Some(p);
        live += 1;
        peak = peak.max(live);
    }
    assert_eq!(live, free + overflow);
    assert_eq!(live + joins, n);
    for i in 0..n {
        if protected[i] {
            assert!(packets[i].is_some());
        }
    }
    ResultMap {
        packets,
        free,
        roots: live,
        joins,
        peak,
        overflow,
    }
}

// Compare a disjoint partition of the whole original graph, even for disconnected inputs.
fn audit(map: &ResultMap, next: &[usize], labels: &[u16]) {
    let mut seen = vec![false; next.len()];
    for (i, p) in map.packets.iter().enumerate() {
        if let Some(p) = p {
            let mut x = i;
            p.each(|c| {
                assert!(!std::mem::replace(&mut seen[x], true));
                assert_eq!(labels[x], c);
                x = next[x];
            });
            assert_eq!(p.dst(), x);
            assert!(map.packets[x].is_some());
        }
    }
    assert!(seen.into_iter().all(|x| x));
}

// The verifier uses stock materialized links as a checked observation of Q.
// A direct constructor would need random access or reindexing of the chunked queues.
fn order(next: &[usize], bands: &[Band]) -> (Vec<usize>, usize, usize) {
    let mut pieces = Vec::new();
    let (mut k, mut probes) = (0, 0);
    for &b in bands {
        let end = b.end() as usize;
        let a = b.dst() as usize;
        let e = a + (end - k);
        let ys = &next[a..e];
        assert!(ys.windows(2).all(|w| w[0] < w[1]));
        let mut boundary = |equal: bool| {
            let (mut lo, mut hi) = (a, e);
            while lo < hi {
                let mid = (lo + hi) / 2;
                probes += 1;
                if next[mid] < mid || (equal && next[mid] == mid) {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            lo
        };
        let lo = boundary(false);
        let hi = boundary(true);
        if a < lo {
            pieces.push((a, lo, 0));
        }
        if lo < hi {
            pieces.push((lo, hi, 1));
        }
        if hi < e {
            pieces.push((hi, e, 2));
        }
        k = end;
    }
    assert_eq!(k, next.len());
    pieces.sort_unstable();
    let mut sorted = Vec::with_capacity(k);
    let mut at = 0;
    for &(a, e, d) in &pieces {
        assert_eq!(at, a);
        at = e;
        if d != 2 {
            sorted.extend(a..e);
        }
    }
    for &(a, e, d) in pieces.iter().rev() {
        if d == 2 {
            sorted.extend((a..e).rev());
        }
    }
    assert_eq!(sorted.len(), k);
    (sorted, pieces.len(), probes)
}

pub(super) fn oracle(g: &Kernel, m: usize, root: usize, bits: u32, n: usize) -> Option<Vec<u8>> {
    if m < 96 || m > 1 << 20 || bits > 20 || root >= m || g.lens.len() > 65536 {
        return None;
    }
    let next: Vec<_> = g.edges[..m]
        .iter()
        .map(|x| (x & ((1 << bits) - 1)) as usize)
        .collect();
    let labels: Vec<_> = g.edges[..m].iter().map(|x| (x >> bits) as u16).collect();
    let mut protected = vec![false; m];
    for i in 0..96 {
        protected[(root + i * m / 96) % m] = true;
    }
    let (schedule, pieces, probes) = order(&next, &g.bands);
    let map = resolve(&next, &labels, &protected, &schedule);
    audit(&map, &next, &labels);
    let word = |code: u16| {
        let i = code as usize;
        if g.lens[i] == LONG {
            long_word(&g.inline16[i], &g.spelling)
        } else {
            &g.inline16[i][..g.lens[i] as usize]
        }
    };
    let (mut x, mut visits) = (root, 0);
    let mut out = Vec::with_capacity(n);
    let mut longs = 0;
    loop {
        let p = map.packets[x].unwrap();
        p.each(|c| {
            assert_eq!(labels[x], c);
            longs += usize::from(g.lens[c as usize] == LONG);
            out.extend_from_slice(word(c));
            x = next[x];
        });
        assert_eq!(x, p.dst());
        visits += 1;
        if x == root {
            break;
        }
        assert!(visits < map.roots);
    }
    // Protect every anchor, and abandon to the original unmodified walk if disconnected.
    let accepted = visits == map.roots && out.len() == n;
    if let Some(place) = PLACE.get() {
        let ResultMap {
            free,
            roots,
            joins,
            peak,
            overflow,
            ..
        } = map;
        let bands = g.bands.len();
        eprintln!("GRAPH {place} {n} {m} {bands} {pieces} {probes} {free} {roots} {joins} {peak} {overflow} {longs} {visits} {accepted}");
    }
    accepted.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extrema() {
        fn perm(v: &mut [usize], i: usize) {
            if i < v.len() {
                for j in i..v.len() {
                    v.swap(i, j);
                    perm(v, i + 1);
                    v.swap(i, j);
                }
                return;
            }
            let n = v.len();
            let bands: Vec<_> = (0..n)
                .map(|x| Band::new(x as u32 + 1, x as u32, 0))
                .collect();
            let (s, _, _) = order(v, &bands);
            for p in 0..n {
                for mode in 0..3 {
                    let labels: Vec<_> = (0..n)
                        .map(|x| {
                            if mode == 1 && x % 2 == 0 {
                                65535
                            } else {
                                x as u16
                            }
                        })
                        .collect();
                    let pins: Vec<_> = (0..n)
                        .map(|x| x == p || (mode == 2 && x % 3 == 0))
                        .collect();
                    let map = resolve(v, &labels, &pins, &s);
                    audit(&map, v, &labels);
                    let (mut x, mut y) = (p, p);
                    for _ in 0..n * 2 {
                        let packet = map.packets[x].unwrap();
                        packet.each(|c| {
                            assert_eq!(c, labels[y]);
                            y = v[y];
                        });
                        x = packet.dst();
                        assert_eq!(x, y);
                    }
                }
            }
        }
        for n in 1..=7 {
            perm(&mut (0..n).collect::<Vec<_>>(), 0);
        }
    }
    #[test]
    fn every_format() {
        for n in 1..=6 {
            for i in 0..=n {
                let a: Vec<u16> = (0..n)
                    .map(|j| if i == j { 65535 } else { 255 - j as u16 })
                    .collect();
                let mut p = Some(Packet::new(MASK as usize, a[n - 1]));
                for c in a[..n - 1].iter().rev() {
                    p = p.and_then(|q| q.prepend(*c));
                }
                assert_eq!(p.is_some(), n + usize::from(i < n) <= 5);
                if let Some(q) = p {
                    let mut b = vec![];
                    q.each(|c| b.push(c));
                    assert_eq!(a, b);
                    assert_eq!(q.dst(), MASK as usize);
                }
            }
        }
    }
}
