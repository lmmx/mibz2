//! Deterministic LRU replay of a modelled per-block access stream (overlay-traffic-stack, W2).
//!
//! Input (stdin, text): one directive a line
//!   `B <ord>`                                   start of a block (ord is only echoed)
//!   `S <stage>`                                 start of a stage; its segments are interleaved
//!   `G <group> <kind r|w> <region> <off> <len> <pat s|r>`
//!       a segment: `len` bytes at byte offset `off` of region `region` (u32), touched once a line in
//!       sequential (`s`) or deterministic pseudo-random (`r`) order. `group` is a free label
//!       (structure.function) used only for attribution.
//! Inside a stage all segments are merged by fractional position, so a stage touches its structures
//! in proportion, as a streaming kernel would.
//!
//! Models (both deterministic):
//!   * fully associative LRU by exact stack distance (Fenwick tree over time): a touch misses at
//!     capacity C lines iff the number of distinct lines touched since its previous touch is >= C,
//!     or it is the first touch (compulsory);
//!   * 16-way set-associative LRU at 2 MiB and 16 MiB, with each 4 KiB page mapped to a
//!     pseudo-random physical frame (set index bits above the page offset are random), as a check
//!     on associativity.
//! Output: per group, touches, compulsory misses, and misses at each capacity of CAPS (KiB), for
//! reads and writes separately (Cachegrind's DLmr / DLmw analogue), then the same per stage.
use std::collections::HashMap;
use std::io::{self, BufRead, Write};

const CAPS_KIB: [u64; 12] = [256, 1024, 1536, 1792, 2048, 2304, 2560, 3072, 4096, 8192, 16384, 32768];
const SA_KIB: [u64; 2] = [2048, 16384];

fn splitmix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

struct Fenwick {
    t: Vec<i32>,
}
impl Fenwick {
    fn new(n: usize) -> Self {
        Fenwick { t: vec![0; n + 1] }
    }
    fn add(&mut self, mut i: usize, v: i32) {
        i += 1;
        while i < self.t.len() {
            self.t[i] += v;
            i += i & i.wrapping_neg();
        }
    }
    fn prefix(&self, mut i: usize) -> i64 {
        // sum of [0, i)
        let mut s = 0i64;
        while i > 0 {
            s += self.t[i] as i64;
            i -= i & i.wrapping_neg();
        }
        s
    }
}

struct SetAssoc {
    sets: usize,
    ways: usize,
    tags: Vec<u64>, // sets * ways, MRU first; u64::MAX = empty
}
impl SetAssoc {
    fn new(kib: u64, ways: usize) -> Self {
        let lines = (kib * 1024 / 64) as usize;
        let sets = lines / ways;
        SetAssoc { sets, ways, tags: vec![u64::MAX; sets * ways] }
    }
    /// returns true on hit
    fn touch(&mut self, line: u64) -> bool {
        // physical frame per 4 KiB page: random frame, keep the 64 lines of a page contiguous
        let page = line >> 6;
        let frame = splitmix(page) & 0xFFFF_FFFF;
        let pline = (frame << 6) | (line & 63);
        let s = (pline as usize) % self.sets;
        let w = &mut self.tags[s * self.ways..(s + 1) * self.ways];
        if let Some(p) = w.iter().position(|&t| t == line) {
            w[..=p].rotate_right(1);
            true
        } else {
            w.rotate_right(1);
            w[0] = line;
            false
        }
    }
}

#[derive(Clone, Default)]
struct Acc {
    touches: [u64; 2],
    cold: [u64; 2],
    miss: [[u64; 12]; 2],
    sa: [[u64; 2]; 2],
}

struct Seg {
    group: usize,
    kind: usize, // 0 r, 1 w
    base: u64,   // first line
    n: u64,      // lines
    rnd: bool,
    seed: u64,
}

fn main() {
    let stdin = io::stdin();
    let mut groups: Vec<String> = Vec::new();
    let mut gid: HashMap<String, usize> = HashMap::new();
    let mut stages: Vec<String> = Vec::new();
    let mut sid: HashMap<String, usize> = HashMap::new();
    // expanded event stream: (line, group, kind, stage)
    let mut ev: Vec<(u64, u32, u8, u16)> = Vec::new();
    let mut cur: Vec<Seg> = Vec::new();
    let mut cur_stage = 0usize;
    let mut blocks = 0u64;
    let flush = |cur: &mut Vec<Seg>, ev: &mut Vec<(u64, u32, u8, u16)>, stage: usize| {
        if cur.is_empty() {
            return;
        }
        let mut keyed: Vec<(f64, u64, u32, u8)> = Vec::new();
        for s in cur.iter() {
            for i in 0..s.n {
                keyed.push(((i as f64 + 0.5) / s.n as f64, s.base + i, s.group as u32, s.kind as u8));
            }
            if s.rnd {
                // reorder this segment's lines randomly while keeping its fractional slots
                let start = keyed.len() - s.n as usize;
                let mut lines: Vec<(u64, u64)> =
                    (0..s.n).map(|i| (splitmix(s.seed ^ i), s.base + i)).collect();
                lines.sort_unstable();
                for (k, (_, l)) in lines.into_iter().enumerate() {
                    keyed[start + k].1 = l;
                }
            }
        }
        keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (_, l, g, k) in keyed {
            ev.push((l, g, k, stage as u16));
        }
        cur.clear();
    };
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.is_empty() {
            continue;
        }
        match f[0] {
            "B" => {
                flush(&mut cur, &mut ev, cur_stage);
                blocks += 1;
            }
            "S" => {
                flush(&mut cur, &mut ev, cur_stage);
                let n = stages.len();
                cur_stage = *sid.entry(f[1].to_string()).or_insert_with(|| {
                    stages.push(f[1].to_string());
                    n
                });
            }
            "G" => {
                let n = groups.len();
                let g = *gid.entry(f[1].to_string()).or_insert_with(|| {
                    groups.push(f[1].to_string());
                    n
                });
                let kind = if f[2] == "w" { 1 } else { 0 };
                let region: u64 = f[3].parse().unwrap();
                let off: u64 = f[4].parse().unwrap();
                let len: u64 = f[5].parse().unwrap();
                if len == 0 {
                    continue;
                }
                let first = (region << 30) | (off >> 6); // region spans 64 GiB of lines
                let last = (region << 30) | ((off + len - 1) >> 6);
                cur.push(Seg {
                    group: g,
                    kind,
                    base: first,
                    n: last - first + 1,
                    rnd: f[6] == "r",
                    seed: splitmix(first ^ (ev.len() as u64)),
                });
            }
            _ => panic!("bad directive {line}"),
        }
    }
    flush(&mut cur, &mut ev, cur_stage);
    let nev = ev.len();
    let caps: Vec<i64> = CAPS_KIB.iter().map(|k| (k * 1024 / 64) as i64).collect();
    let mut fw = Fenwick::new(nev);
    let mut last: HashMap<u64, usize> = HashMap::with_capacity(1 << 20);
    let mut sa: Vec<SetAssoc> = SA_KIB.iter().map(|&k| SetAssoc::new(k, 16)).collect();
    let mut by_g = vec![Acc::default(); groups.len()];
    let mut by_s = vec![Acc::default(); stages.len()];
    let mut tot = Acc::default();
    for (t, &(l, g, k, s)) in ev.iter().enumerate() {
        let k = k as usize;
        let dist: Option<i64> = match last.get(&l) {
            Some(&p) => {
                let d = fw.prefix(t) - fw.prefix(p + 1);
                fw.add(p, -1);
                Some(d)
            }
            None => None,
        };
        fw.add(t, 1);
        last.insert(l, t);
        let mut sah = [false; 2];
        for (i, c) in sa.iter_mut().enumerate() {
            sah[i] = c.touch(l);
        }
        for acc in [&mut by_g[g as usize], &mut by_s[s as usize], &mut tot] {
            acc.touches[k] += 1;
            match dist {
                None => {
                    acc.cold[k] += 1;
                    for c in 0..caps.len() {
                        acc.miss[k][c] += 1;
                    }
                }
                Some(d) => {
                    for (c, &cap) in caps.iter().enumerate() {
                        if d >= cap {
                            acc.miss[k][c] += 1;
                        }
                    }
                }
            }
            for i in 0..2 {
                if !sah[i] {
                    acc.sa[k][i] += 1;
                }
            }
        }
    }
    let out = io::stdout();
    let mut o = out.lock();
    write!(o, "#blocks\t{blocks}\tevents\t{nev}\tlines\t{}\n", last.len()).unwrap();
    write!(o, "level\tname\tkind\ttouches\tcold").unwrap();
    for k in CAPS_KIB.iter() {
        write!(o, "\tfa{k}").unwrap();
    }
    for k in SA_KIB.iter() {
        write!(o, "\tsa{k}").unwrap();
    }
    writeln!(o).unwrap();
    let mut dump = |lvl: &str, name: &str, a: &Acc| {
        for k in 0..2 {
            if a.touches[k] == 0 {
                continue;
            }
            write!(o, "{lvl}\t{name}\t{}\t{}\t{}", if k == 1 { "w" } else { "r" }, a.touches[k], a.cold[k]).unwrap();
            for c in 0..CAPS_KIB.len() {
                write!(o, "\t{}", a.miss[k][c]).unwrap();
            }
            for i in 0..2 {
                write!(o, "\t{}", a.sa[k][i]).unwrap();
            }
            writeln!(o).unwrap();
        }
    };
    for (i, g) in groups.iter().enumerate() {
        dump("group", g, &by_g[i]);
    }
    for (i, s) in stages.iter().enumerate() {
        dump("stage", s, &by_s[i]);
    }
    dump("total", "all", &tot);
}
