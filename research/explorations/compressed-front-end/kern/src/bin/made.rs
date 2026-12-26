//! usage: made KERNEL CASES [SEED] [full | many]
//! A candidate front against the shipped one on blocks made here, for what files hold rarely: alphabets of 1 to 256 bytes,
//! ranks from every part of the list, runs at and about 16 rows, long runs, queues of many chunks, several multiples of
//! 2^16 retained rows, and for each block primary rows at the ends and inside of its strips, beside them, at those
//! multiples, at the block's ends and past them. Both must agree on every one, in what they take and in what they refuse.
//! With `full`: blocks of 900,000 rows whose queues take about as many chunks as the buffer has.
//! With `many`: blocks whose long runs are about as many as the most that is taken.
use cfe_kern::{differ, Front};
use mibz2::cfe::{Shipped, Syms};

struct Rnd(u64);
impl Rnd {
    fn n(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) % n as u64) as usize
    }
}

/// A run of `w` rows after its literal's own
fn run(v: &mut Vec<u8>, mut w: usize) {
    while w > 0 {
        let d = if w % 2 == 1 { 1 } else { 2 };
        v.push(d as u8 - 1);
        w = (w - d) / 2;
    }
}

/// 900,000 rows: runs of 12 to 16 until the queues have `chunks` chunks of 1,008 ranks, then long runs, some of them of
/// `bare` bytes that have no other
fn full(r: &mut Rnd, chunks: usize, bare: usize) -> (Vec<u8>, usize) {
    let mut list: Vec<usize> = (0..256).collect();
    let mut len = [0usize; 256];
    let (mut v, mut n, mut used) = (Vec::new(), 0, 0);
    let deep = [3, 40, 250][r.n(3)];
    while n < 900_000 {
        let strip = used >= chunks || r.n(400) == 0;
        let mut d = 1 + r.n(deep);
        if strip && r.n(3) > 0 {
            d = 1 + r.n(254);
        }
        while !strip && list[d] >= 256 - bare {
            d = 1 + d % 250;
        }
        let a = list.remove(d);
        list.insert(0, a);
        let w = if strip { 17 + r.n(if used >= chunks { 200 } else { 30 }) } else { 12 + r.n(5) }.min(900_000 - n);
        if w <= 16 {
            used += (len[a] + w).div_ceil(1008) - len[a].div_ceil(1008);
            len[a] += w;
        }
        // (symbol 256 has no byte)
        if d > 254 {
            continue;
        }
        v.push(1 + d as u8);
        run(&mut v, w - 1);
        n += w;
    }
    (v, n)
}

/// About `most` runs of more than 16 rows among `short` others
fn many(r: &mut Rnd, most: usize, short: usize) -> (Vec<u8>, usize) {
    let strips = most - 3 + r.n(7);
    let (mut v, mut n) = (Vec::new(), 0);
    if r.n(2) == 0 {
        n = 14 + r.n(6);
        run(&mut v, n);
    }
    let (mut s, mut t) = (strips, short);
    while s + t > 0 {
        let long = r.n(s + t) < s;
        let w = if long { 17 + r.n(6) } else { 1 + r.n(12) };
        if long { s -= 1 } else { t -= 1 }
        v.push(2 + r.n(40) as u8);
        run(&mut v, w - 1);
        n += w;
    }
    (v, n)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cases: usize = a[1].parse().unwrap();
    let mut r = Rnd(a.get(2).map_or(0x9e37_79b9_7f4a_7c15, |x| x.parse::<u64>().unwrap().wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1));
    let mut k: Box<dyn Front> = cfe_kern::by_name(&a[0]);
    let mut s = Shipped::default();
    let (mut same, mut refused, mut split, mut crossed, mut inadmissible) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let fills = a.get(3).is_some();
    let manys = a.get(3).is_some_and(|x| x == "many");
    for case in 0..cases {
        let bytes = if fills { 256 } else { match r.n(6) {
            0 => 1 + r.n(4),
            1 => 28 + r.n(10),
            2 => 250 + r.n(7),
            _ => 2 + r.n(255),
        } };
        let mut seq: [u8; 256] = std::array::from_fn(|x| x as u8);
        for i in 0..255 {
            seq.swap(i, i + r.n(256 - i));
        }
        // ---- its symbols: how often a run is a strip, how wide a retained one is, how deep a rank
        let (strip, wide, deep) = (r.n(200), 1 + r.n(16), 1 + r.n(bytes));
        let max = [3_000, 20_000, 100_000, 400_000, 900_000][r.n(5)];
        let few = [usize::MAX, 100, 3_000][r.n(3)];
        let long = [20, 40, 300, 4_000][r.n(4)];
        let (mut v, mut n) = (Vec::new(), 0);
        if r.n(3) > 0 {
            n = [r.n(17), 16, 17, r.n(400)][r.n(4)];
            run(&mut v, n);
        }
        if fills {
            let (chunks, bare) = (690 + r.n(8), r.n(6));
            (v, n) = full(&mut r, chunks, bare);
            if manys {
                let (most, short) = [(21_844, 20_000), (16_384, 80_000), (21_844, 50_000)][r.n(3)];
                (v, n) = many(&mut r, most, short);
            }
        }
        while !fills && bytes > 1 && n < max && v.len() < 200_000 {
            let w = match r.n(200) {
                x if x < strip => 17 + r.n(long),
                x if x > 190 => 14 + r.n(5),
                _ => 1 + r.n(wide),
            };
            let w = if v.len() / 64 % few > few / 2 { 16.min(w) } else { w };
            let d = 1 + if r.n(4) == 0 { r.n(bytes - 1) } else { r.n(deep).min(bytes - 2) };
            // (symbol 256 has no byte: its blocks are not admitted)
            v.push((1 + d).min(255) as u8);
            run(&mut v, w - 1);
            n += w;
        }
        if n == 0 {
            continue;
        }
        let max_len = if manys { 900_000.min(n + r.n(3) * 100_000) } else if fills { n } else if r.n(8) == 0 { n - 1 } else { n + [0, 0, r.n(20), r.n(n)][r.n(4)] };
        if max_len == 0 || max_len > 900_000 {
            continue;
        }
        let eob = bytes as u16 + 1;
        let with = |p: usize| Syms::new(v.clone(), seq, eob, p as u32, max_len);
        // ---- primary rows: some anywhere, then by what the first of them shows
        let mut rows = vec![r.n(n), 0, n - 1, n, n + r.n(100)];
        let mut at = 0;
        while at < rows.len() {
            let b = with(rows[at]);
            if !b.admits() {
                inadmissible += 1;
                break;
            }
            let (want, got) = (s.front(&b), k.front(&b));
            if want != got {
                println!("case {case}: {bytes} bytes, {n} rows of {max_len}, primary {}: shipped {want}, {} {got}", rows[at], a[0]);
                std::process::exit(1);
            }
            if want {
                let c = s.canon();
                if let Some(e) = differ(&c, &k.canon()) {
                    println!("case {case}: {bytes} bytes, {n} rows, primary {}: {e}", rows[at]);
                    std::process::exit(1);
                }
                same += 1;
                if at == 0 {
                    let strips: Vec<(usize, usize)> = c.strips.chunks_exact(3).map(|r| (r[0] as usize, (r[2] >> 8) as usize)).collect();
                    for _ in 0..4.min(strips.len()) {
                        let (x, w) = strips[r.n(strips.len())];
                        rows.extend([x, x + w - 1, x + r.n(w), x + w, x.saturating_sub(1)]);
                    }
                    if let (Some(x), Some(y)) = (strips.first(), strips.last()) {
                        rows.extend([x.0, y.0, y.0 + y.1 - 1]);
                    }
                    // the rows about each multiple of 2^16 retained ones
                    let (mut kept, mut row) = (0, 0);
                    for (x, w) in strips.iter().copied().chain([(n, 0)]) {
                        while kept + x - row > 65_536 * (1 + kept / 65_536) {
                            let y = row + 65_536 * (1 + kept / 65_536) - kept;
                            rows.extend([y - 1, y, y + 1]);
                            crossed += 1;
                            (kept, row) = (kept + y - row, y);
                        }
                        (kept, row) = (kept + x - row, x + w);
                    }
                } else if c.strips.len() != 0 {
                    split += u64::from(c.strips.len() / 3 != 0);
                }
            } else {
                refused += 1;
            }
            at += 1;
        }
    }
    println!("{}: {same} the same ({split} of them at a chosen primary row, {crossed} multiples of 2^16), {refused} refused by both, {inadmissible} blocks not admitted", a[0]);
}
