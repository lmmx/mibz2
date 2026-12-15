#![forbid(unsafe_code)]
use std::{collections::BTreeMap, env, fs, hint::black_box, time::Instant};
#[allow(dead_code)]
mod lengths {
    include!(concat!(env!("CJ"), "/lengths.rs"));
}
use lengths::{Book, Request, Width, GUARD};
include!(concat!(env!("CJ"), "/parts.rs"));

type Key = (usize, usize);
struct Block {
    book: Book,
    copies: Vec<Request>,
    key: Vec<Key>,
    d: Vec<usize>,
    edges: Vec<(usize, usize)>,
}

fn load(book: Book, i: usize, numbers: &mut impl Iterator<Item = usize>) -> Block {
    let f = book.forms();
    let pop = |n: &mut dyn Iterator<Item = usize>| n.next().unwrap();
    assert_eq!(pop(numbers), i);
    assert_eq!(pop(numbers), book.size);
    assert_eq!(pop(numbers), f.copies.len());
    f.check(book.size);
    let mut owner = vec![usize::MAX; book.size];
    let mut d = Vec::new();
    let mut key: Vec<Key> = Vec::new();
    let mut edges = Vec::new();
    for (j, r) in f.copies.iter().enumerate() {
        let (dst, src, n) = (pop(numbers), pop(numbers), pop(numbers));
        assert_eq!((r.dst, r.src, r.n), (dst, src, n));
        let (w, depth) = (pop(numbers), pop(numbers));
        let mut next = 1;
        let mut prev = usize::MAX;
        for &p in &owner[src..src + n] {
            if p != usize::MAX && p != prev {
                assert!(p < j && key[p].0 > w);
                let pred = f.copies[p];
                assert!(pred.dst >= src && pred.dst + pred.n <= src + n);
                edges.push((p, j));
                next = next.max(d[p] + 1);
            }
            prev = p;
        }
        assert_eq!(next, depth);
        assert!(owner[dst..dst + n].iter().all(|&x| x == usize::MAX));
        owner[dst..dst + n].fill(j);
        d.push(depth);
        key.push((w, n));
    }
    Block {
        book,
        copies: f.copies,
        key,
        d,
        edges,
    }
}

fn fixed_keys(blocks: &[Block]) -> BTreeMap<Key, usize> {
    let mut edges = BTreeMap::<Key, Vec<Key>>::new();
    for b in blocks {
        for &k in &b.key {
            edges.entry(k).or_default();
        }
        for &(p, j) in &b.edges {
            edges.get_mut(&b.key[p]).unwrap().push(b.key[j]);
        }
    }
    // Order by decreasing width. Every strict arc already points forward.
    let mut time = BTreeMap::new();
    for (k, uses) in edges.into_iter().rev() {
        let next = *time.entry(k).or_insert(1) + 1;
        for dest in uses {
            assert!(dest.0 < k.0);
            let t = time.entry(dest).or_insert(1);
            *t = (*t).max(next);
        }
    }
    assert_eq!(time.values().max(), Some(&21));
    time
}

struct Sets(Vec<usize>);
impl Sets {
    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }
    fn union(&mut self, x: usize, y: usize) {
        let (a, b) = (self.find(x), self.find(y));
        self.0[a] = b;
    }
}

fn lines(start: usize, n: usize, offset: usize) -> std::ops::RangeInclusive<usize> {
    (start + offset) / 64..=(start + offset + n - 1) / 64
}

// Union all the writers of a line, then all readers of such a line.
// Two readers alone do not need a common worker.
fn components(copies: &[Request], size: usize, offset: usize) -> Vec<usize> {
    let mut writer = vec![None; (offset + size).div_ceil(64)];
    let mut sets = Sets((0..copies.len()).collect());
    for (i, r) in copies.iter().enumerate() {
        for l in lines(r.dst, r.n, offset) {
            if let Some(other) = writer[l].replace(i) {
                sets.union(i, other);
            }
        }
    }
    for (i, r) in copies.iter().enumerate() {
        for l in lines(r.src, r.n, offset) {
            if let Some(other) = writer[l] {
                sets.union(i, other);
            }
        }
    }
    // Separate check of every written line and its readers against the partition.
    let mut unique = vec![None; writer.len()];
    let mut counts = vec![0; copies.len()];
    for (i, r) in copies.iter().enumerate() {
        let g = sets.find(i);
        counts[g] += r.n;
        for l in lines(r.src, r.n, offset).chain(lines(r.dst, r.n, offset)) {
            if writer[l].is_some() {
                assert_eq!(*unique[l].get_or_insert(g), g);
            }
        }
    }
    counts.retain(|&n| n != 0);
    counts
}

#[derive(Default)]
struct Totals {
    levels: usize,
    items: usize,
    bytes: usize,
    lower: usize,
    upper: usize,
    peak: usize,
}
impl Totals {
    fn charge(&mut self, mut sizes: Vec<usize>) {
        assert!(!sizes.is_empty());
        let mut lane = [0usize; 8];
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        for &n in &sizes {
            *lane.iter_mut().min().unwrap() += n;
        }
        let bytes = sizes.iter().sum::<usize>();
        let lower = bytes.div_ceil(8).max(sizes[0]);
        let upper = *lane.iter().max().unwrap();
        assert!(lower <= upper && upper <= bytes);
        self.levels += 1;
        self.items += sizes.len();
        self.bytes += bytes;
        self.lower += lower;
        self.upper += upper;
        self.peak = self.peak.max(sizes[0]);
    }
    fn report(&self, rule: &str, model: &str) {
        assert_eq!(self.bytes, 186_630_309);
        eprintln!(
            "{} {} levels={} jobs={} bytes={} lower={} upper={} peak={}",
            rule, model, self.levels, self.items, self.bytes, self.lower, self.upper, self.peak
        );
    }
}

fn legal(edges: &[(usize, usize)], order: &[usize]) -> bool {
    let mut place = vec![usize::MAX; order.len()];
    for (i, &j) in order.iter().enumerate() {
        if j >= order.len() || place[j] != usize::MAX {
            return false;
        }
        place[j] = i;
    }
    edges.iter().all(|&(p, j)| place[p] < place[j])
}

fn arrange(b: &Block, time: &[usize], totals: &mut [Totals; 3]) -> [Vec<u64>; 2] {
    let mut levels = vec![vec![]; time.iter().max().copied().unwrap_or(0)];
    for (j, &t) in time.iter().enumerate() {
        levels[t - 1].push(j);
    }
    assert!(b.edges.iter().all(|&(p, j)| time[p] < time[j]));
    for level in levels.iter().filter(|g| !g.is_empty()) {
        let part: Vec<_> = level.iter().map(|&j| b.copies[j]).collect();
        totals[0].charge(part.iter().map(|r| r.n).collect());
        for (a, off) in [0, 32].into_iter().enumerate() {
            totals[a + 1].charge(components(&part, b.book.size, off));
        }
    }
    let flatten = |groups: &[Vec<usize>]| {
        let order = groups.iter().flatten().copied().collect::<Vec<_>>();
        assert_eq!(order.len(), b.copies.len());
        assert!(legal(&b.edges, &order));
        if let Some(&(p, j)) = b.edges.first() {
            let mut bad = order.clone();
            bad.swap(
                order.iter().position(|&x| x == p).unwrap(),
                order.iter().position(|&x| x == j).unwrap(),
            );
            assert!(!legal(&b.edges, &bad));
        }
        order
            .iter()
            .map(|&j| b.copies[j].pack())
            .collect::<Vec<_>>()
    };
    let natural = flatten(&levels);
    for level in &mut levels {
        level.sort_by_key(|&j| Width::Hybrid.bucket(b.copies[j].n));
    }
    [natural, flatten(&levels)]
}

struct Item {
    book: Book,
    fresh: Vec<u32>,
    streams: [Vec<u64>; 4],
}

fn build(blocks: Vec<Block>) -> Vec<Item> {
    let keys = fixed_keys(&blocks);
    let mut totals: [[Totals; 3]; 2] = Default::default();
    let mut entries = Vec::new();
    let (mut arcs, mut depth, mut copies, mut top, mut short) = (0, 0, 0, 0, 0);
    for b in blocks {
        arcs += b.edges.len();
        depth = depth.max(b.d.iter().max().copied().unwrap_or(0));
        copies += b.copies.len();
        top += b.d.iter().filter(|&&x| x == 11).count();
        short += b.d.iter().filter(|&&x| x <= 2).count();
        let times: Vec<_> = b.key.iter().map(|k| keys[k]).collect();
        let [d, g] = arrange(&b, &b.d, &mut totals[0]);
        let [f, h] = arrange(&b, &times, &mut totals[1]);
        let fresh = b.book.forms().fresh(32);
        entries.push(Item {
            book: b.book,
            fresh,
            streams: [d, f, g, h],
        });
    }
    assert_eq!(
        (arcs, depth, copies, top, short),
        (2_507_784, 11, 1_962_331, 2, 1_065_084)
    );
    eprintln!(
        "{} keys, {arcs} arcs, {copies} copies, {top} at 11, {short} at 1 or 2",
        keys.len()
    );
    for (k, name) in ["D", "F"].into_iter().enumerate() {
        for (a, model) in ["free", "line0", "line32"].into_iter().enumerate() {
            totals[k][a].report(name, model);
        }
    }
    entries
}

fn run(arm: usize, items: &[Item], buf: &mut [u8], truth: Option<&[u8]>) -> (usize, u64) {
    let (mut bytes, mut sum) = (0, 0);
    for item in items {
        let b = &item.book;
        let mem = &mut buf[..GUARD + b.size];
        spread::<32>(&item.fresh, &b.literal, mem);
        let out = &mut mem[GUARD..];
        for &op in &item.streams[arm] {
            let r = Request::unpack(op);
            out.copy_within(r.src..r.src + r.n, r.dst);
        }
        if let Some(raw) = truth {
            assert!(out == &raw[bytes..bytes + b.size], "bad output at {bytes}");
        }
        bytes += b.size;
        sum = fold(sum, black_box(out));
    }
    (bytes, sum)
}

fn main() {
    let paths: Vec<_> = env::args().skip(1).collect();
    let compact = fs::read(&paths[0]).unwrap();
    let truth = fs::read(&paths[1]).unwrap();
    let stamped = fs::read_to_string(&paths[2]).unwrap();
    let mut cursor = &compact[..];
    let mut numbers = stamped.split_whitespace().map(|s| s.parse().unwrap());
    let blocks = (0..431)
        .map(|i| load(Book::load(&mut cursor, i), i, &mut numbers))
        .collect();
    assert!(cursor.is_empty() && numbers.next().is_none());
    let items = build(blocks);
    let mut buf = vec![0; GUARD + items.iter().map(|i| i.book.size).max().unwrap()];
    let expected = (209_700_196, 9_775_254_206_421_024_466);
    assert_eq!(truth.len(), expected.0);
    for a in 0..4 {
        buf.fill(0x40 + a as u8);
        assert_eq!(run(a, &items, &mut buf, Some(&truth)), expected);
    }
    eprintln!(
        "431 blocks, four exact outputs, fold {}, guard+output {}",
        expected.1,
        buf.len()
    );
    if paths.len() == 4 && paths[3] == "audit" {
        return;
    }
    assert_eq!(paths.len(), 3);
    println!("round\tposition\tarm\tns\tbytes\tfold");
    for round in 0..12 {
        for (position, offset) in [0, 1, 3, 2].into_iter().enumerate() {
            let arm = (round + offset) % 4;
            let start = Instant::now();
            let answer = run(black_box(arm), &items, &mut buf, None);
            let ns = start.elapsed().as_nanos();
            assert_eq!(answer, expected);
            println!(
                "{round}\t{position}\t{}\t{ns}\t{}\t{}",
                b"DFGH"[arm] as char, answer.0, answer.1
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(dst: usize, src: usize, n: usize) -> Request {
        Request { dst, src, n }
    }

    #[test]
    fn read_sharing_alone_is_free() {
        let x = [r(0, 128, 32), r(64, 128, 32)];
        assert_eq!(components(&x, 160, 0), [32, 32]);
    }

    #[test]
    fn line_assignment_is_transitive() {
        // Two writers of line 1. One reads line 2 which the third writes.
        let x = [r(64, 320, 32), r(96, 128, 32), r(160, 256, 32)];
        assert_eq!(components(&x, 352, 0), [96]);
        assert_eq!(components(&x, 352, 32), [32, 32, 32]);
    }

    #[test]
    fn arbitrary_independent_grouping_must_preserve_arcs() {
        let arcs = [(1, 3), (0, 3)];
        assert!(legal(&arcs, &[1, 0, 3, 2]));
        assert!(!legal(&arcs, &[1, 2, 3, 0]));
        assert!(!legal(&arcs, &[1, 2, 0, 0]));
    }

    #[test]
    fn parallel_lower_bound_includes_the_longest_piece() {
        let mut t = Totals::default();
        t.charge(vec![100, 1, 1, 1, 1, 1, 1, 1, 1]);
        assert_eq!((t.lower, t.upper), (100, 100));
    }
}
