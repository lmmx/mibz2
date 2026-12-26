//! usage: attack MODE KERNEL CASES [SEED]
//! A candidate front against the shipped one on blocks steered to the seams of `dense` and of the format. Every block that
//! the front may be asked about must have the same result from both.
//!
//! | mode | what it aims at |
//! |---|---|
//! | widths | every string of 0 to 6 run symbols at every place of 64 and about a batch's end (`CASES` and `SEED` unused) |
//! | edges, seams | alphabets and ranks about 32, 64, 96, 128 and 256; queues about the ends of their quarters and chunks; blocks that end about a batch's end; primary rows in and beside strips. `seams`: larger, with multiples of 2^16 retained rows reached exactly, missed by one, or in a strip |
//! | admit | records and retained rows at the borders of what the constructor takes, and up to three rows beside |
//! | packed | batches of literals alone, a strip on a batch's last symbols, every primary row about it |
//! | deep | long blocks whose ranks turn deep and shallow again, for the change to 64 slots |
//! | fresh | small bounds, new fronts for every block: chunks run out |
//! | history | the same after blocks of other bounds, taken or refused early or late: the buffer keeps its size |
//! | short | rows under the bound and literals about the most for them (for a kernel's `-short`) |
//! | long | 16 to 35 run symbols in a row, about the most there can be |
//! | wild | damaged symbols, some outside the alphabet (which alone may be declined alone), and alphabets with a byte twice |
use cfe_kern::made::{rows, run, Made, Rnd};
use cfe_kern::{by_name, differ, reference, Front};
use mibz2::cfe::Syms;
use std::array::from_fn;
use std::collections::BTreeMap;

const BATCH: usize = 2048;
const CHUNK: usize = 1008;
const EPOCH: usize = 1 << 16;

/// Alphabets
const SIZES: [usize; 40] = [
    2, 3, 4, 17, 30, 31, 32, 33, 34, 35, 36, 62, 63, 64, 65, 66, 94, 95, 96, 97, 98, 99, 127, 128, 129, 130, 131, 159, 161, 191, 193, 223, 224,
    225, 226, 227, 253, 254, 255, 256,
];

struct Pair {
    name: String,
    k: Box<dyn Front>,
    s: Box<dyn Front>,
    same: u64,
    refused: u64,
    inadmissible: u64,
    alone: u64,
    kinds: BTreeMap<&'static str, u64>,
}

impl Pair {
    fn new(name: &str) -> Self {
        Pair { name: name.into(), k: by_name(name), s: reference(name), same: 0, refused: 0, inadmissible: 0, alone: 0, kinds: BTreeMap::new() }
    }
    /// Forget the buffers
    fn renew(&mut self) {
        (self.k, self.s) = (by_name(&self.name), reference(&self.name));
    }
    /// Whether the block was taken. `v` in an allocation of its own size, for a memory checker
    fn block(&mut self, tag: &str, v: &[u8], seq: [u8; 256], bytes: usize, p: usize, max_len: usize) -> bool {
        let b = Syms::new(v.to_vec(), seq, bytes as u16 + 1, p as u32, max_len);
        if !b.admits() {
            self.inadmissible += 1;
            return false;
        }
        let (want, got) = (self.s.front(&b), self.k.front(&b));
        let bad = if want != got {
            Some(format!("shipped {want}, {} {got}", self.name))
        } else if want {
            differ(&self.s.canon(), &self.k.canon())
        } else {
            None
        };
        if let Some(e) = bad {
            println!("{tag}: {bytes} bytes, {} symbols, {} rows of {max_len}, primary {p}: {e}", v.len(), rows(v));
            std::process::exit(1);
        }
        if want {
            self.same += 1;
        } else {
            self.refused += 1;
        }
        want
    }
    fn kind(&mut self, k: &'static str) {
        *self.kinds.entry(k).or_default() += 1;
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (mode, name) = (&a[0][..], &a[1][..]);
    let cases: usize = a.get(2).map_or(1, |x| x.parse().unwrap());
    let r = &mut Rnd::new(a.get(3).map_or(77, |x| x.parse().unwrap()));
    let t = &mut Pair::new(name);
    if mode == "widths" {
        widths(t);
    } else {
        let one: fn(&mut Pair, &mut Rnd, &str) = match mode {
            "edges" => |t, r, tag| steered(t, r, tag, true),
            "seams" => |t, r, tag| steered(t, r, tag, false),
            "admit" => admit,
            "packed" => packed,
            "deep" => deep,
            "fresh" => |t, r, tag| {
                t.renew();
                small(t, r, tag)
            },
            "history" => history,
            "short" => short,
            "long" => long,
            "wild" => wild,
            _ => panic!("no mode {mode}"),
        };
        for case in 0..cases {
            one(t, r, &format!("{mode} {case}"));
        }
    }
    println!("{mode} {name}: {} the same, {} refused by both, {} declined alone, {} not admitted {:?}", t.same, t.refused, t.alone, t.inadmissible, t.kinds);
}

fn widths(t: &mut Pair) {
    for start in (0..64).chain(BATCH - 70..BATCH + 6) {
        for len in 0..=6 {
            for bits in 0..1usize << len {
                if start >= 64 && len > 5 && bits % 7 != 0 {
                    continue;
                }
                // literals of one row up to the place, the run, one more, and rows to be admitted
                let mut v: Vec<u8> = (0..start).map(|j| [2, 3, 4][j % 3]).collect();
                v.push(5);
                v.extend((0..len).map(|q| (bits >> q & 1) as u8));
                v.push(3);
                for q in 0..1 + v.len() / 12 {
                    v.push(2 + (q % 3) as u8);
                    run(&mut v, 200 + q);
                }
                let n = rows(&v);
                for p in [0, n / 2, start.min(n - 1), start + 1] {
                    t.block("widths", &v, from_fn(|x| x as u8), 39, p, n);
                }
            }
        }
    }
}

/// A driver that knows the cursors, the retained rows and the batch, and steers to their ends
fn steered(t: &mut Pair, r: &mut Rnd, tag: &str, small: bool) {
    let bytes = r.of(&SIZES);
    let seq = r.seq();
    let mut b = Made::new(bytes);
    let open = [0, 1 + r.n(20), 16, 17, 1 + r.n(3000)];
    b.open(r.of(&open));
    let target = r.of(if small { &[600, BATCH, 2 * BATCH, 3 * BATCH] } else { &[9_000, 14_000, 25_000, 45_000] });
    let style = r.n(6);
    // few queues, so that they fill
    let few = 1 + r.n(if style < 3 { 3 } else { 40 }).min(bytes - 1);
    let ends = [1008, 1007, 1009, 992, 241, 240, 242, 497, 496, 498, 753, 752, 754];
    while b.v.len() < target {
        let at = b.v.len() % BATCH;
        let mut rank = match r.n(12) {
            0 => r.of(&[30, 31, 32, 33, 34]),
            1 => bytes - 1,
            2 => 1 + r.n(bytes - 1),
            3 => r.of(&[63, 64, 65, 95, 96, 97, 127, 128, 129, 160, 223, 224]),
            _ => 1 + r.n(few),
        };
        if style == 5 {
            rank = bytes - 1 - r.n(3).min(bytes - 2);
        }
        rank = rank.clamp(1, bytes - 1);
        let mut w = match r.n(10) {
            0 => 17 + r.n(3),
            1 => 16,
            2 => 1 + r.n(16),
            3 => 17 + r.n(400),
            4 => 1,
            _ if style % 2 == 0 => 9 + r.n(8),
            _ => 1 + r.n(4),
        };
        // to an end in the byte's chunk
        if r.n(3) > 0 {
            let f = b.len[b.list[rank.min(254)]] % CHUNK;
            if let Some(x) = ends.iter().find(|&&x| x > f && x - f <= 16) {
                w = x - f;
            }
        }
        // to a multiple of 2^16
        let left = EPOCH - b.m % EPOCH;
        if left <= 60 && r.n(5) > 0 {
            w = match r.n(5) {
                0 => left.min(16),
                1 => (left + 1).min(16),
                2 if left > 1 => (left - 1).min(16),
                3 => 17 + r.n(30),
                _ => 1 + r.n(16),
            };
            if left <= 17 {
                b.marks.push(b.n);
            }
        }
        // about the end of a batch
        if at > BATCH - 18 {
            if r.n(3) == 0 {
                w = r.of(&[1, 16, 17, 18, 31, 33, 300, 70_000]);
            }
            b.marks.push(b.n);
        }
        if w == 70_000 && b.n > 600_000 {
            w = 17;
        }
        if b.n + w > 890_000 {
            break;
        }
        b.run(rank, w);
    }
    // rows until it is taken: strips whose widths fall where they may
    let need = (b.lits * 100 / 16).max(b.v.len() * 100 / 31) + 200;
    let mut plus = 2 + r.n(40);
    let more = r.n(2) == 0;
    while b.n < need.min(870_000) && plus > 0 {
        let w = ((need - b.n) / plus).max(17) + r.n(60);
        plus -= 1;
        b.run(1 + r.n(bytes - 1), w.min(880_000 - b.n).max(17));
    }
    if more {
        for _ in 0..r.n(4) {
            b.run(1 + r.n(bytes - 1), 1 + r.n(16));
        }
    }
    // ends at or about a batch's end
    if r.n(3) > 0 {
        let goal = (b.v.len() / BATCH + 1) * BATCH + r.of(&[0, 0, 1, 2, 2047, 64, 63, 127, 128, 129, 130]);
        while (small || goal - b.v.len().min(goal) < 1200) && b.v.len() < goal {
            b.run(1 + r.n(bytes - 1), 1 + r.n(2));
        }
    }
    let n = b.n;
    if n > 900_000 {
        return;
    }
    let max_len = [n, n, n, n + 1, n + r.n(5000), n - 1][r.n(6)].min(900_000);
    let mut ps = vec![0, n - 1, n, r.n(n)];
    for _ in 0..6.min(b.strips.len()) {
        let (x, w) = r.of(&b.strips);
        ps.extend([x, x + w - 1, x + r.n(w), x.saturating_sub(1), x + w]);
    }
    for _ in 0..4.min(b.marks.len()) {
        let x = r.of(&b.marks);
        ps.extend((0..5).map(|d| x + d * r.n(12)));
    }
    // a strip next to a multiple of 2^16
    for &x in &b.marks {
        if let Some(&(y, w)) = b.strips.iter().find(|q| q.0 >= x && q.0 < x + 80) {
            ps.extend([y, y + w - 1, y + w / 2]);
        }
        if ps.len() > 50 {
            break;
        }
    }
    for p in ps {
        t.block(tag, &b.v, seq, bytes, p, max_len);
    }
}

/// A body, and a last strip whose width puts one ratio at its border, or up to three rows beside it
fn admit(t: &mut Pair, r: &mut Rnd, tag: &str) {
    let bytes = r.of(&SIZES);
    let seq = r.seq();
    let mut b = Made::new(bytes);
    if r.n(2) == 0 {
        b.open(1 + r.n(300));
    }
    let lits = 50 + r.n(6000);
    let (strip, wide) = (r.n(80), 1 + r.n(16));
    let long = r.of(&[4, 110, 111, 112, 240, 600]);
    while b.lits < lits {
        let w = if r.n(100) < strip { 17 + r.n(long) } else { 1 + r.n(wide) };
        b.run(1 + r.n(bytes - 1), w);
    }
    let base = b.n;
    if base > 850_000 {
        return;
    }
    let kind = r.n(5);
    for _ in 0..13 {
        // the rows wanted, for the records there will be
        let mut n = base + 17;
        for _ in 0..30 {
            let records = b.records + (n - base).div_ceil(127);
            n = match kind {
                0 => records * 10,
                1 => records * 64,
                2 => (records * 100).div_ceil(21),
                3 => (b.m * 100).div_ceil(27),
                _ => records * 100 / 21,
            }
            .max(base + 17);
        }
        n = (n + r.n(7) - 3).clamp(base + 17, 899_000);
        let mut v = b.v.clone();
        v.push(3.min(bytes as u8));
        run(&mut v, n - base - 1);
        let l = b.lits + 1;
        let max_len = match r.n(4) {
            0 => n,
            1 => (l * 100).div_ceil(16),
            2 => (l * 100 / 16).max(1),
            _ => n + r.n(n),
        }
        .clamp(1, 900_000);
        for p in [r.n(n), base + r.n(n - base), base, n - 1] {
            if t.block(tag, &v, seq, bytes, p, max_len) {
                t.kind(["records at 10%", "records at 1/64", "records at 21%", "retained at 27%", "records under 21%"][kind]);
            }
        }
    }
}

/// Batches of literals alone, a strip on a batch's last symbols with its digits in the next, every primary row about it
fn packed(t: &mut Pair, r: &mut Rnd, tag: &str) {
    let bytes = r.of(&SIZES);
    let seq = r.seq();
    let mut b = Made::new(bytes);
    let goal = BATCH * (1 + r.n(3)) - 1 - r.n(8);
    let deep = r.n(3);
    while b.v.len() < goal {
        let d = match deep {
            0 => 1 + r.n(bytes - 1),
            1 => bytes - 1,
            _ => (30 + r.n(4)).clamp(1, bytes - 1),
        };
        b.run(d, 1);
    }
    let x = b.n;
    let w = r.of(&[16, 17, 18, 31, 33, 127, 128, 5000]);
    b.run(1 + r.n(bytes - 1), w);
    for _ in 0..r.n(4) {
        let w = r.of(&[1, 16, 17, 40]);
        b.run(1 + r.n(bytes - 1), w);
    }
    let need = (b.lits * 100 / 14).max(b.v.len() * 100 / 28) + 2000;
    while b.n < need {
        b.run(1 + r.n(bytes - 1), 200 + r.n(200));
    }
    for p in [x, x + 1, x + w / 2, x + w - 1, x + w, x.saturating_sub(1), b.n - 1, 0] {
        t.block(tag, &b.v, seq, bytes, p, b.n);
    }
}

/// Stretches of a few batches, each with its own depth of ranks, long enough for the change to 64 slots at any batch
fn deep(t: &mut Pair, r: &mut Rnd, tag: &str) {
    let bytes = r.of(&SIZES[4..]).max(33);
    let seq = r.seq();
    let mut b = Made::new(bytes);
    let goal = BATCH * (6 + r.n(20)) + r.n(BATCH);
    let strip = r.of(&[0, 5, 100]);
    while b.v.len() < goal && b.n < 800_000 {
        let (share, most) = (r.of(&[0, 10, 28, 40, 500]), r.of(&[40, 64, 65, 96, 128, 256]).min(bytes));
        let to = b.v.len() + BATCH / 2 + r.n(3 * BATCH);
        while b.v.len() < to && b.n < 800_000 {
            let d = if r.n(1000) < share { 32 + r.n(most - 32) } else { 1 + r.n(31) };
            let w = if r.n(1000) < strip { 17 + r.n(200) } else { 1 + r.n(16) };
            b.run(d.min(bytes - 1), w);
        }
        b.marks.push(b.n);
    }
    // (100 rows for 16 literals, and for 32 symbols)
    while b.n < (b.lits * 100 / 16).max(b.v.len() * 100 / 32) + 100 {
        b.run(1 + r.n(bytes - 1), 2000 + r.n(9000));
    }
    let n = b.n;
    if n > 900_000 {
        return;
    }
    let mut ps = vec![r.n(n), n - 1];
    for _ in 0..4.min(b.strips.len()) {
        let (x, w) = r.of(&b.strips);
        ps.push(x + r.n(w));
    }
    ps.extend(b.marks.iter().take(4));
    for p in ps {
        t.block(tag, &b.v, seq, bytes, p, n);
    }
}

/// About as many chunks as a block's own bound gives, or a few more or less
fn small(t: &mut Pair, r: &mut Rnd, tag: &str) {
    let bytes = r.of(&[200, 250, 254, 255, 256]);
    let seq = r.seq();
    let mut b = Made::new(bytes);
    let max = r.of(&[20_000, 60_000, 90_000, 110_000, 140_000, 200_000, 300_000]);
    let goal = (max + 16 + 524_288) / 2048 + r.n(8) - 3;
    let mut used = 0;
    let bare = r.n(4);
    while b.n < max {
        let mut d = if b.lits < 700 {
            bytes - 1
        } else if r.n(60) == 0 {
            1 + r.n(bytes - 1)
        } else {
            1 + r.n(3)
        };
        let full = used >= goal || r.n(300) == 0;
        while !full && b.list[d.min(254)] < bare {
            d = 1 + d % (bytes - 1);
        }
        let a = b.list[d.min(254)];
        let w = if full { 17 + r.n(60) } else { 12 + r.n(5) }.min(max - b.n);
        let was = b.len[a].div_ceil(CHUNK);
        b.run(d, w);
        used += b.len[a].div_ceil(CHUNK) - was;
    }
    let n = b.n;
    for p in [r.n(n), n - 1, b.strips.first().map_or(0, |x| x.0 + 1), b.strips.last().map_or(0, |x| x.0 + 1)] {
        t.block(tag, &b.v, seq, bytes, p, n);
    }
    t.kind(match used {
        x if x > goal => "more chunks",
        x if x + 4 >= goal => "about as many chunks",
        _ => "fewer chunks",
    });
}

/// New fronts, then blocks of several bounds. Those refused by the shipped front's first tests make its buffer no larger
fn history(t: &mut Pair, r: &mut Rnd, tag: &str) {
    t.renew();
    let seq = r.seq();
    for _ in 0..2 + r.n(3) {
        let bound = r.of(&[150_000, 400_000, 900_000]);
        let mut b = Made::new(100);
        let kind = r.n(5);
        match kind {
            // more strips than are taken, by few literals or by many
            0 => (0..22_300).for_each(|_| b.run(1 + r.n(99), 38)),
            1 => {
                (0..17_000).for_each(|_| b.run(1 + r.n(99), 17));
                (0..75_000).for_each(|_| b.run(1 + r.n(99), 1));
            }
            // more literals than are taken
            2 => (0..bound * 16 / 100 + 1).for_each(|_| b.run(1 + r.n(99), 1 + r.n(6))),
            // taken, or refused at the end for its records or for its primary row
            _ => (0..bound / 20).for_each(|_| b.run(1 + r.n(99), if kind == 3 { 1 + r.n(16) } else { 20 })),
        }
        let p = r.of(&[5, b.n + 5]);
        t.block(tag, &b.v, seq, 100, p, if kind < 2 { 900_000 } else { bound.max(b.n.min(900_000)) });
        t.kind(["too many strips", "too many strips, many literals", "too many literals", "mixed", "strips alone"][kind]);
        small(t, r, tag);
    }
}

/// Fewer rows than the bound, and literals about the most for them. The bound for the shipped test's first part, a sample of the block, or anywhere
fn short(t: &mut Pair, r: &mut Rnd, tag: &str) {
    let bytes = r.of(&SIZES);
    let seq = r.seq();
    let mut b = Made::new(bytes);
    if r.n(2) == 0 {
        let most = r.of(&[30, 3000]);
        b.open(1 + r.n(most));
    }
    let lits = r.of(&[20, 120, 1_000, 5_000, 30_000]) + r.n(200);
    // 100 rows for 16 literals are the border, and the retained ones at most 27 of them. So one literal in 6 to 16 has a strip, and those
    // strips the rows left by the others
    let every = 6 + r.n(11);
    let wide = (every * 25 / 4 - every * 3 / 2) * (80 + r.n(45)) / 100;
    while b.lits < lits && b.n < 800_000 {
        let w = if r.n(every) == 0 { (wide / 2 + r.n(wide)).max(17) } else { 1 + r.n(2) };
        b.run(1 + r.n(bytes - 1), w);
    }
    // an end unlike the rest, which the estimate leaves out or not
    for _ in 0..r.n(100) {
        b.run(1 + r.n(bytes - 1), 1 + r.n(30));
    }
    let n = b.n;
    for _ in 0..12 {
        // (a bound under 100 rows for 32 symbols is not admitted)
        let least = n.max(b.v.len() * 100 / 32 + 4).min(900_000);
        let max_len = [n, n * 4 / 3, n * 4 / 3 - 40 + r.n(80), n * 5 / 4 + r.n(n / 4 + 1), 2 * n, 900_000][r.n(6)].clamp(least, 900_000);
        t.block(tag, &b.v, seq, bytes, r.n(n), max_len);
    }
}

/// Runs of about as many digits as there can be
fn long(t: &mut Pair, r: &mut Rnd, tag: &str) {
    let bytes = r.of(&SIZES);
    let seq = r.seq();
    let mut b = Made::new(bytes);
    let before = r.of(&[0, 1, 31, 32, 2040, 2045, 2046, 2047, 2048, 2049, 3000]);
    while b.v.len() < before {
        b.run(1 + r.n(bytes - 1), 1 + r.n(2));
    }
    let mut v = b.v.clone();
    if !v.is_empty() || r.n(2) == 0 {
        v.push(2);
    }
    v.extend((0..16 + r.n(20)).map(|_| u8::from(r.n(6) == 0)));
    v.extend((0..r.n(90)).map(|_| 2 + r.n((bytes - 1).min(254)) as u8));
    // (a symbol for every 25 rows of the bound, or it is not admitted)
    while v.len() < 36_001 {
        v.push(2);
    }
    let n = rows(&v);
    for max_len in [n.min(900_000), 900_000] {
        for p in [0, n / 2, n - 1, b.n, b.n + 1] {
            t.block(tag, &v, seq, bytes, p.min(1 << 30), max_len);
        }
    }
}

fn wild(t: &mut Pair, r: &mut Rnd, tag: &str) {
    let bytes = r.of(&SIZES);
    let mut seq = r.seq();
    let mut b = Made::new(bytes);
    let goal = 1 + r.n(9000);
    while b.v.len() < goal {
        let w = if r.n(9) == 0 { 17 + r.n(300) } else { 1 + r.n(16) };
        b.run(1 + r.n(bytes - 1), w);
    }
    let mut v = b.v;
    let l = v.len();
    for _ in 0..r.n(5) {
        v[r.n(l)] = r.n(256) as u8;
    }
    if r.n(3) == 0 {
        let (p, q) = (r.n(l), 1 + r.n(60));
        v[p..(p + q).min(l)].fill_with(|| r.n(2) as u8);
    }
    if r.n(3) == 0 {
        v.truncate(r.n(l));
    }
    if r.n(4) == 0 {
        // (more than one place for a byte: not admitted)
        seq = [r.n(256) as u8; 256];
    }
    let n = rows(&v);
    let inside = v.iter().all(|&x| usize::from(x) <= bytes);
    let b = Syms::new(v.into_boxed_slice().into_vec(), seq, bytes as u16 + 1, r.n(n + 2) as u32, (n + r.n(3)).clamp(1, 900_000));
    if !b.admits() {
        assert!(!t.k.front(&b), "{tag}: taken, but not admitted");
        t.inadmissible += 1;
        return;
    }
    match (t.s.front(&b), t.k.front(&b)) {
        (true, true) => {
            assert_eq!(differ(&t.s.canon(), &t.k.canon()), None, "{tag}");
            t.same += 1;
        }
        (false, false) => t.refused += 1,
        // (the Huffman stage makes no symbol outside the alphabet)
        (true, false) if !inside => t.alone += 1,
        (want, got) => panic!("{tag}: shipped {want}, {} {got}", t.name),
    }
}
