//! Whole-access-stream census for T (today's order) and P/P2 (places first) at i9 cache
//! geometry (L1d 32 KiB 8-way, L2 256 KiB 4-way, LRU, 64 B lines). Every load and store
//! the price.rs kernels issue is replayed against one shared hierarchy per arm, so T's
//! tour-order gather reads are charged as well as P's row-order scatter writes.
//! Each access is classed sequential (the stream's line is the previous line or the next
//! one: prefetchable) or random. Output: L1/L2 misses by class, and dirty L2 evictions.
//! STREAMS_L2=2048,16 replays the VM geometry (calibration).
//! Usage: streams [corpus | --sample PATH N]
#[path = "../common.rs"]
#[allow(dead_code)]
mod common;
use common::*;

struct Cache {
    sets: usize,
    ways: usize,
    tag: Vec<u64>,
    age: Vec<u64>,
    dirty: Vec<bool>,
    clock: u64,
}
impl Cache {
    fn new(bytes: usize, ways: usize) -> Self {
        let sets = bytes / 64 / ways;
        Cache { sets, ways, tag: vec![u64::MAX; sets * ways], age: vec![0; sets * ways], dirty: vec![false; sets * ways], clock: 0 }
    }
    /// (miss, dirty line evicted)
    fn touch(&mut self, line: u64, store: bool) -> (bool, bool) {
        self.clock += 1;
        let s = (line as usize % self.sets) * self.ways;
        for w in s..s + self.ways {
            if self.tag[w] == line {
                self.age[w] = self.clock;
                self.dirty[w] |= store;
                return (false, false);
            }
        }
        let v = (s..s + self.ways).min_by_key(|&w| self.age[w]).unwrap();
        let ev = self.tag[v] != u64::MAX && self.dirty[v];
        self.tag[v] = line;
        self.age[v] = self.clock;
        self.dirty[v] = store;
        (true, ev)
    }
}

#[derive(Default, Clone, Copy, Debug)]
struct Tally {
    l1_seq: u64,
    l1_rand: u64,
    l2_seq: u64,
    l2_rand: u64,
    l2_rand_store: u64,
    wb: u64,
}

struct Sim {
    l1: Cache,
    l2: Cache,
    last: [u64; 8],
    t: Tally,
}
// regions
const NEXT: usize = 0;
const LEN: usize = 1;
const OFF: usize = 2;
const BYTES: usize = 3;
const CODES: usize = 4;
const POS: usize = 5;
const DST: usize = 6;
const TEXT: usize = 7;
impl Sim {
    fn new() -> Self {
        Sim { l1: Cache::new(32 << 10, 8), l2: Cache::new(l2_kib() << 10, l2_ways()), last: [u64::MAX; 8], t: Tally::default() }
    }
    fn acc(&mut self, region: usize, byte: u64, len: u64, store: bool) {
        // stagger region bases by a few sets so arrays don't alias to set 0 together
        let base = ((region as u64) << 30) + (region as u64) * 1_664;
        for line in (base + byte) / 64..=(base + byte + len.max(1) - 1) / 64 {
            let l = self.last[region];
            let seq = l != u64::MAX && (line == l || line == l + 1);
            self.last[region] = line;
            let (m1, _) = self.l1.touch(line, store);
            if !m1 {
                continue;
            }
            if seq { self.t.l1_seq += 1 } else { self.t.l1_rand += 1 }
            let (m2, wb) = self.l2.touch(line, store);
            self.t.wb += wb as u64;
            if m2 {
                if seq {
                    self.t.l2_seq += 1
                } else {
                    self.t.l2_rand += 1;
                    self.t.l2_rand_store += store as u64;
                }
            }
        }
    }
}

const TILE: u64 = 8 << 10;

fn arm_t(st: &State, s: &mut Sim) {
    let m = st.psi_m.len();
    let mut k = st.s as usize;
    let mut codes = Vec::with_capacity(m);
    for i in 0..m {
        s.acc(NEXT, 4 * k as u64, 4, false);
        s.acc(CODES, 4 * i as u64, 4, true);
        codes.push(k);
        k = st.psi_m[k] as usize;
    }
    let mut d = 0u64;
    let mut tile = 0u64;
    for (i, &k) in codes.iter().enumerate() {
        s.acc(CODES, 4 * i as u64, 4, false);
        s.acc(OFF, 4 * k as u64, 8, false);
        let (a, e) = (st.word_off[k] as u64, st.word_off[k + 1] as u64);
        s.acc(BYTES, a, e - a, false);
        tile += e - a;
        if tile >= TILE {
            s.acc(DST, d, tile, true);
            d += tile;
            tile = 0;
        }
    }
    s.acc(DST, d, tile, true);
}

fn arm_p(st: &State, s: &mut Sim, two: bool) {
    let m = st.psi_m.len();
    let mut pos = vec![0u64; m];
    let mut k = st.s as usize;
    let mut acc = 0u64;
    for _ in 0..m {
        s.acc(POS, 4 * k as u64, 4, true);
        s.acc(LEN, 4 * k as u64, 4, false);
        s.acc(NEXT, 4 * k as u64, 4, false);
        pos[k] = acc;
        acc += (st.word_off[k + 1] - st.word_off[k]) as u64;
        k = st.psi_m[k] as usize;
    }
    let target = if two { TEXT } else { DST };
    for k in 0..m {
        s.acc(POS, 4 * k as u64, 4, false);
        s.acc(OFF, 4 * k as u64, 8, false);
        let (a, e) = (st.word_off[k] as u64, st.word_off[k + 1] as u64);
        s.acc(BYTES, a, e - a, false);
        s.acc(target, pos[k], e - a, true);
    }
    let n = acc;
    let mut d = 0;
    while d < n {
        let c = TILE.min(n - d);
        s.acc(target, d, c, false); // CRC (P) or settle read (P2)
        if two {
            s.acc(DST, d, c, true);
        }
        d += c;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (blocks, label) = if args.len() >= 4 && args[1] == "--sample" {
        (load_large_blocks(&args[2], 800_000, args[3].parse().unwrap()), "distinct-sample")
    } else {
        (load_open_blocks(args.get(1).map(|s| s.as_str()).unwrap_or("corpora/wikidata.bz2")), "wikidata-open-233")
    };
    let mut tot = [Tally::default(); 3];
    let (mut n, mut m) = (0u64, 0u64);
    println!("block\tarm\tl1_seq\tl1_rand\tl2_seq\tl2_rand\tl2_rand_store\twb");
    for b in &blocks {
        let st = build(b);
        m += st.psi_m.len() as u64;
        n += st.word_bytes.len() as u64;
        for arm in 0..3 {
            let mut s = Sim::new();
            match arm {
                0 => arm_t(&st, &mut s),
                1 => arm_p(&st, &mut s, false),
                _ => arm_p(&st, &mut s, true),
            }
            let t = s.t;
            println!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", b.id, ["T", "P", "P2"][arm], t.l1_seq, t.l1_rand, t.l2_seq, t.l2_rand, t.l2_rand_store, t.wb);
            let x = &mut tot[arm];
            x.l1_seq += t.l1_seq;
            x.l1_rand += t.l1_rand;
            x.l2_seq += t.l2_seq;
            x.l2_rand += t.l2_rand;
            x.l2_rand_store += t.l2_rand_store;
            x.wb += t.wb;
        }
    }
    eprintln!("# {label}: {} blocks, n={n} m={m}", blocks.len());
    eprintln!("arm\tl1_rand/word\tl2_rand/word\tl2_rand_store/word\tl2_seq/word\twb/word\tl2_rand_total");
    for (i, t) in tot.iter().enumerate() {
        let f = |x: u64| x as f64 / m as f64;
        eprintln!("{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}", ["T", "P", "P2"][i], f(t.l1_rand), f(t.l2_rand), f(t.l2_rand_store), f(t.l2_seq), f(t.wb), t.l2_rand);
    }
}
/// L2 geometry override for calibration against the development VM: STREAMS_L2=KiB,ways
fn l2_kib() -> usize {
    std::env::var("STREAMS_L2").ok().and_then(|v| v.split(',').next()?.parse().ok()).unwrap_or(256)
}
fn l2_ways() -> usize {
    std::env::var("STREAMS_L2").ok().and_then(|v| v.split(',').nth(1)?.parse().ok()).unwrap_or(4)
}
