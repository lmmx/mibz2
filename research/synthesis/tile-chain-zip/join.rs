//! Standalone reference and cost census. rustc --edition 2021 -O join.rs
#![forbid(unsafe_code)]
use std::{env, fs};
const NIL: usize = usize::MAX;

#[derive(Clone, Debug)]
struct Strip {
    a: usize,
    b: usize,
    w: usize,
    byte: u8,
}

fn arrows(l: &[u8], p: usize, t: usize) -> (Vec<usize>, Vec<usize>, Vec<Strip>) {
    assert!(p < l.len());
    let mut count = [0usize; 256];
    for &c in l {
        count[c as usize] += 1;
    }
    let mut pos = 0;
    for c in &mut count {
        (*c, pos) = (pos, pos + *c);
    }
    let lf: Vec<_> = l
        .iter()
        .map(|&c| {
            let k = &mut count[c as usize];
            *k += 1;
            *k - 1
        })
        .collect();
    let (mut a, mut keep, mut strips) = (0, vec![], vec![]);
    while a < l.len() {
        let mut end = a + 1;
        while end < l.len() && l[end] == l[a] {
            end += 1;
        }
        let mut emit = |i: usize, e| {
            if i < e {
                strips.push(Strip {
                    a: i,
                    b: lf[i],
                    w: e - i,
                    byte: l[i],
                });
            }
        };
        if end - a <= t {
            keep.extend(a..end);
        } else if (a..end).contains(&p) {
            emit(a, p);
            keep.push(p);
            emit(p + 1, end);
        } else {
            emit(a, end);
        }
        a = end;
    }
    (lf, keep, strips)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Arm {
    Stock,
    Bitmap,
    Dense,
    Fold(usize),
}

#[derive(Default)]
struct Meter {
    slots: usize,
    candidates: usize,
    below: usize,
    hits: usize,
    payload: usize,
    longest: usize,
    nodes: usize,
    steps: usize,
    puts: usize,
    copied: usize,
}

// The bitmap ranks refer to domain order (including short exceptions via ids).
fn joins(s: &[Strip], n: usize, t: usize, arm: Arm, m: &mut Meter) -> Vec<usize> {
    let mut next = vec![NIL; s.len()];
    if arm == Arm::Stock {
        return next;
    }
    let q = n.div_ceil(t);
    let short: Vec<_> = (0..s.len()).filter(|&j| s[j].w < t).collect();
    assert!(short.len() <= 2);
    m.below = short.len();
    let mut matched = |i: usize, j: usize| {
        if j != NIL {
            m.candidates += 1;
            if s[i].b == s[j].a && s[i].w == s[j].w {
                next[i] = j;
                m.hits += 1;
            }
        }
    };
    if arm == Arm::Bitmap {
        // Keep only domain starts. Image starts need no second bitmap.
        let mut words = vec![0u64; q.div_ceil(64)];
        m.slots = words.len();
        let mut ids = vec![];
        for (j, y) in s.iter().enumerate().filter(|(_, y)| y.w >= t) {
            let k = y.a / t;
            words[k / 64] |= 1u64 << (k % 64);
            ids.push(j);
        }
        let mut bases = vec![];
        let mut total = 0;
        for &w in &words {
            bases.push(total);
            total += w.count_ones() as usize;
        }
        assert_eq!(total, ids.len());
        for (i, x) in s.iter().enumerate().filter(|(_, x)| x.w >= t) {
            let k = x.b / t;
            let bit = 1u64 << (k % 64);
            let w = words[k / 64];
            if w & bit != 0 {
                let r = bases[k / 64] + (w & (bit - 1)).count_ones() as usize;
                matched(i, ids[r]);
            }
        }
    } else {
        let size = match arm {
            Arm::Dense => q,
            Arm::Fold(k) => k,
            _ => unreachable!(),
        };
        m.slots = size;
        let mut index = vec![NIL; size];
        for (j, y) in s.iter().enumerate().filter(|(_, y)| y.w >= t) {
            index[y.a / t % size] = j;
        }
        for (i, x) in s.iter().enumerate().filter(|(_, x)| x.w >= t) {
            matched(i, index[x.b / t % size]);
        }
    }
    for &i in &short {
        for &j in &short {
            matched(i, j);
        }
    }
    next
}

// Quotient extents are implicit. Retained rank at a chain head/tail is invariant.
#[derive(Default, Clone)]
struct Node {
    w: usize,
    word: Vec<u8>,
    prev: [usize; 2],
    next: [usize; 2],
}
fn insert(nodes: &mut [Node], a: usize, x: usize, side: usize) {
    let b = nodes[a].next[side];
    nodes[b].prev[side] = x;
    nodes[a].next[side] = x;
    nodes[x].prev[side] = a;
    nodes[x].next[side] = b;
}
fn remove(nodes: &mut [Node], x: usize, side: usize) {
    let (a, b) = (nodes[x].prev[side], nodes[x].next[side]);
    nodes[a].next[side] = b;
    nodes[b].prev[side] = a;
}

fn induce(
    s: &[Strip],
    rank: &[usize],
    image: &[usize],
    next: &[usize],
    len: usize,
    m: &mut Meter,
) -> (Vec<Node>, Vec<usize>) {
    let mut incoming = vec![false; s.len()];
    for &j in next {
        if j != NIL {
            assert!(!incoming[j]);
            incoming[j] = true;
        }
    }
    let mut nodes = vec![Node::default()];
    let mut roots = vec![NIL; s.len()];
    let mut exits = vec![NIL; s.len()];
    let mut remaining = len;
    for (i, x) in s.iter().enumerate() {
        if incoming[i] {
            continue;
        }
        let mut j = i;
        let mut word = vec![x.byte];
        while next[j] != NIL {
            j = next[j];
            word.push(s[j].byte);
        }
        if word.len() > 1 {
            m.payload += word.len();
        }
        m.longest = m.longest.max(word.len());
        word.reverse();
        roots[i] = nodes.len();
        exits[j] = nodes.len();
        nodes.push(Node {
            w: x.w,
            word,
            ..Node::default()
        });
        remaining += x.w;
    }
    let mut order = [vec![], vec![]];
    let mut terminal = [vec![], vec![]];
    for (side, labels) in [roots, exits].iter().enumerate() {
        let mut last = 0;
        for k in 0..=s.len() {
            let (r, id) = if k == s.len() {
                (len, NIL)
            } else {
                let i = if side == 0 { k } else { image[k] };
                if labels[i] == NIL {
                    continue;
                }
                (rank[2 * i + side], labels[i])
            };
            if last < r {
                let g = nodes.len();
                nodes.push(Node {
                    w: r - last,
                    ..Node::default()
                });
                order[side].push(g);
                terminal[1 - side].push(g);
            }
            if id != NIL {
                order[side].push(id);
            }
            last = r;
        }
    }
    for side in 0..2 {
        for &id in terminal[side].iter().chain(&order[side]) {
            let last = nodes[0].prev[side];
            insert(&mut nodes, last, id, side);
        }
    }
    m.nodes = nodes.len();
    while remaining > 0 {
        let [x, y] = nodes[0].prev;
        assert!(x != 0 && y != 0);
        let (a, b) = (nodes[x].w, nodes[y].w);
        remaining -= a.min(b);
        m.steps += 1;
        if x == y {
            remove(&mut nodes, x, 0);
            remove(&mut nodes, x, 1);
            continue;
        }
        let (small, big, side) = if a <= b { (x, y, 0) } else { (y, x, 1) };
        if !nodes[x].word.is_empty() && !nodes[y].word.is_empty() {
            m.puts += 1;
            m.copied += nodes[x].word.len() + nodes[y].word.len();
        }
        nodes[small].word = [&nodes[x].word[..], &nodes[y].word[..]].concat();
        remove(&mut nodes, small, side);
        insert(&mut nodes, big, small, side);
        if a == b {
            remove(&mut nodes, big, 0);
            remove(&mut nodes, big, 1);
        } else {
            nodes[big].w -= a.min(b);
        }
    }
    let mut from = vec![NIL; nodes.len()];
    let (mut x, mut k) = (nodes[0].next[0], 0);
    while x != 0 {
        from[x] = k;
        k += nodes[x].w;
        x = nodes[x].next[0];
    }
    assert_eq!(k, len);
    (nodes, from)
}

// Terminal CRC is non-reflected CRC-32/BZIP2. A count byte always resets.
fn sink(data: &[u8], expected: Option<u32>) -> Result<(usize, u32), &'static str> {
    let (mut run, mut prev, mut crc, mut n) = (0, 0, !0u32, 0);
    for &b in data {
        let (c, k) = if run == 4 {
            run = 0;
            (prev, b as usize)
        } else {
            run = if run != 0 && b == prev { run + 1 } else { 1 };
            prev = b;
            (b, 1)
        };
        n += k;
        for _ in 0..k {
            crc ^= (c as u32) << 24;
            for _ in 0..8 {
                crc = (crc << 1) ^ if crc >> 31 != 0 { 0x04c11db7 } else { 0 };
            }
        }
    }
    if run == 4 {
        return Err("count");
    }
    if expected.is_some_and(|v| v != !crc) {
        return Err("crc");
    }
    Ok((n, !crc))
}
fn check(l: &[u8], p: usize, t: usize, real: Option<usize>, crc: Option<u32>) -> usize {
    let n = l.len();
    let (lf, keep, s) = arrows(l, p, t);
    let mut psi = vec![0; n];
    for i in 0..n {
        psi[lf[i]] = i;
    }
    let mut x = p;
    let plain: Vec<_> = (0..n)
        .map(|_| {
            x = psi[x];
            l[x]
        })
        .collect();
    let reference = sink(&plain, crc);
    if real.is_some() {
        reference.unwrap();
    }
    if real.is_none() && reference.is_ok() {
        let bad = reference.unwrap().1 ^ 1;
        assert_eq!(sink(&plain, Some(bad)), Err("crc"));
    }
    let mut kept = vec![false; n];
    for &r in &keep {
        kept[r] = true;
    }
    let queue: Vec<_> = psi.into_iter().filter(|&r| kept[r]).collect();
    let mut image: Vec<_> = (0..s.len()).collect();
    image.sort_unstable_by_key(|&i| s[i].b);
    let (mut a, mut b) = (0, 0);
    let mut rank = vec![0; 2 * s.len()];
    for (i, &j) in image.iter().enumerate() {
        rank[2 * i] = s[i].a - a;
        rank[2 * j + 1] = s[j].b - b;
        a += s[i].w;
        b += s[j].w;
    }
    let mut exact = vec![NIL; s.len()];
    for (i, u) in s.iter().enumerate() {
        if let Ok(j) = s.binary_search_by_key(&u.b, |z| z.a) {
            if u.w == s[j].w {
                exact[i] = j;
            }
        }
    }
    let arms = if real.is_some() {
        [
            Arm::Stock,
            Arm::Bitmap,
            Arm::Dense,
            Arm::Fold(1024),
            Arm::Fold(4096),
        ]
    } else {
        [
            Arm::Stock,
            Arm::Bitmap,
            Arm::Dense,
            Arm::Fold(1),
            Arm::Fold(2),
        ]
    };
    for arm in arms {
        let mut m = Meter::default();
        let next = joins(&s, n, t, arm, &mut m);
        for (i, &j) in next.iter().enumerate() {
            if j != NIL || matches!(arm, Arm::Dense | Arm::Bitmap) {
                assert_eq!(j, exact[i]);
            }
        }
        let (nodes, from) = induce(&s, &rank, &image, &next, keep.len(), &mut m);
        let mut table = vec![(NIL, NIL); n];
        let (mut id, mut dst) = (nodes[0].next[1], 0);
        while id != 0 {
            for j in 0..nodes[id].w {
                let source = queue[from[id] + j];
                let mut r = lf[source];
                for &c in nodes[id].word.iter().rev() {
                    assert!(!kept[r]);
                    assert_eq!(l[r], c);
                    r = lf[r];
                }
                assert_eq!(keep[dst], r);
                table[r] = (source, id);
                dst += 1;
            }
            id = nodes[id].next[1];
        }
        assert_eq!(dst, keep.len());
        let mut out = Vec::new();
        let mut r = p;
        while out.len() < n {
            let (row, k) = table[r];
            out.extend_from_slice(&nodes[k].word);
            out.push(l[row]);
            r = row;
        }
        out.truncate(n);
        assert_eq!(out, plain);
        if real.is_none() {
            assert_eq!(sink(&out, crc), reference);
        }
        if let Some(block) = real {
            println!(
                "{block},{arm:?},{n},{},{},{},{},{},{},{},{},{},{},{},{}",
                keep.len(),
                s.len(),
                m.below,
                m.slots,
                m.candidates,
                m.hits,
                m.payload,
                m.longest,
                m.nodes,
                m.steps,
                m.puts,
                m.copied
            );
        }
    }
    reference.map_or(0, |x| x.0)
}

fn tiny() {
    assert_eq!(sink(b"123456789", None), Ok((9, 0xfc891918)));
    assert_eq!(sink(b"aaaa", None), Err("count"));
    assert_eq!(sink(b"aaaa\x00", None).unwrap().0, 4);
    assert_eq!(sink(b"aaaa\xff", None).unwrap().0, 259);
    let mut witnesses = [false; 3];
    let mut cases = 0;
    for (alpha, max_n) in [(2usize, 8), (3, 6)] {
        for n in 1..=max_n {
            for mut k in 0..alpha.pow(n) {
                let l: Vec<_> = (0..n)
                    .map(|_| {
                        let x = k % alpha;
                        k /= alpha;
                        x as u8
                    })
                    .collect();
                for p in 0..l.len() {
                    for t in 1..=3 {
                        let (_, _, s) = arrows(&l, p, t);
                        for (i, x) in s.iter().enumerate() {
                            for (j, y) in s.iter().enumerate() {
                                let weak = [
                                    x.w >= t && x.w == y.w && x.b / t == y.a / t && x.b != y.a,
                                    x.b == y.a && x.w != y.w,
                                    i != j && x.a / t == y.a / t,
                                ];
                                for key in 0..3 {
                                    if weak[key] && !witnesses[key] {
                                        println!("witness {key}: L={l:?} p={p} t={t} {x:?} {y:?}");
                                        witnesses[key] = true;
                                    }
                                }
                            }
                        }
                        check(&l, p, t, None, None);
                        cases += 1;
                    }
                }
            }
        }
    }
    assert!(witnesses.iter().all(|&v| v));
    println!("{cases} marked cases, five arms each");
}

fn main() {
    let Some(path) = env::args().nth(1) else {
        return tiny();
    };
    let bytes = fs::read(path).unwrap();
    let mut data = bytes.as_slice();
    let mut total = 0;
    let mut count = 0;
    let lines = include_str!("../../cost-map/results/all-corpora-blocks.tsv");
    println!(
        "block,arm,n,m,strips,short,slots,candidates,hits,payload,longest,nodes,steps,puts,copied"
    );
    for line in lines
        .lines()
        .skip(1)
        .filter(|l| l.starts_with("wikidata\t"))
    {
        let f: Vec<_> = line.split('\t').collect();
        let mut read = || {
            let (a, b) = data.split_at(4);
            data = b;
            u32::from_le_bytes(a.try_into().unwrap())
        };
        let (n, p, crc) = (read() as usize, read() as usize, read());
        let (l, rest) = data.split_at(n);
        data = rest;
        assert_eq!(
            (count, p, n),
            (
                f[1].parse().unwrap(),
                f[3].parse().unwrap(),
                f[12].parse().unwrap()
            )
        );
        let size = if f[18] == "1" {
            check(l, p, 16, Some(count), Some(crc))
        } else {
            let (lf, _, _) = arrows(l, p, 16);
            let mut plain = vec![0; n];
            let mut r = p;
            for v in plain.iter_mut().rev() {
                *v = l[r];
                r = lf[r];
            }
            sink(&plain, Some(crc)).unwrap().0
        };
        assert_eq!(size, f[13].parse().unwrap());
        total += size;
        count += 1;
    }
    assert!(data.is_empty());
    assert_eq!((count, total), (431, 209700196));
    eprintln!("{count} blocks, {total} decoded bytes, CRCs checked");
}
