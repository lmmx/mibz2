//! T11 fragmentation census (research/synthesis/fragmentation-census/README.md).
//!
//! The stepping, schedules and block preparation are those of the archived simulator
//! docs/journal/monodromy/2026-11-15-width-orders/width_orders.rs.txt, unchanged; its width
//! counters are dropped and the atom, cell, landing and connection bookkeeping is added.
//! Not built by the crate. To run:
//!   cp THIS examples/fragmentation_census.rs
//!   cargo run --release --example fragmentation_census -- corpora/wikidata.bz2 1 65536 1,0,6
//! One JSON line per block and policy.

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};

const M61: u64 = (1 << 61) - 1;
#[inline]
fn mulmod(a: u64, b: u64) -> u64 {
    let p = a as u128 * b as u128;
    let x = (p & M61 as u128) as u64 + (p >> 61) as u64;
    if x >= M61 {
        x - M61
    } else {
        x
    }
}
#[inline]
fn addmod(a: u64, b: u64) -> u64 {
    let x = a + b;
    if x >= M61 {
        x - M61
    } else {
        x
    }
}
const BASE: u64 = 0x1F3D_5B79_2468_ACE1 % M61;

/// What one move did, for the census
struct Move {
    /// the deleted cell's start (the cell is [start, c))
    cell_start: u32,
    c: u32,
    tie: bool,
    paid: bool,
    /// landing row (not for ties)
    landing: u32,
    /// connection length through s(c) on the exchange before the move (0 for ties)
    ell: u32,
}

struct Geo<'a> {
    ts: Vec<u32>,
    bs: Vec<u32>,
    lam: Vec<u32>,
    len: Vec<u32>,
    hash: Vec<u64>,
    top_end: HashMap<u32, u32>,
    bot_end: HashMap<u32, u32>,
    /// top starts and bottom starts of live letters, ordered
    top_start: BTreeMap<u32, u32>,
    bot_start: BTreeMap<u32, u32>,
    left: usize,
    steps: u64,
    not_reducing: u64,
    pw: &'a [u64],
    fresh: Vec<u32>,
}

impl<'a> Geo<'a> {
    fn new(lam: &[u32], byte: &[u8], pw: &'a [u64]) -> Geo<'a> {
        let r = lam.len();
        let mut cnt = [0u32; 257];
        for (i, &b) in byte.iter().enumerate() {
            cnt[b as usize + 1] += lam[i];
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let mut g = Geo {
            ts: vec![0; r],
            bs: vec![0; r],
            lam: lam.to_vec(),
            len: vec![1; r],
            hash: byte.iter().map(|&b| b as u64 + 1).collect(),
            top_end: HashMap::with_capacity(2 * r),
            bot_end: HashMap::with_capacity(2 * r),
            top_start: BTreeMap::new(),
            bot_start: BTreeMap::new(),
            left: r,
            steps: 0,
            not_reducing: 0,
            pw,
            fresh: Vec::new(),
        };
        let mut x = 0u32;
        for i in 0..r {
            g.ts[i] = x;
            g.top_start.insert(x, i as u32);
            x += lam[i];
            g.top_end.insert(x, i as u32);
            let c = byte[i] as usize;
            g.bs[i] = cnt[c];
            g.bot_start.insert(cnt[c], i as u32);
            cnt[c] += lam[i];
            g.bot_end.insert(cnt[c], i as u32);
        }
        g
    }

    fn at(&self, c: u32) -> Option<(u32, u32)> {
        match (self.top_end.get(&c), self.bot_end.get(&c)) {
            (Some(&a), Some(&b)) if a != b => Some((a, b)),
            _ => None,
        }
    }

    fn reducing(&self, c: u32) -> Option<(bool, u32)> {
        let (a, b) = self.at(c)?;
        let (ai, bi) = (a as usize, b as usize);
        let (la, lb) = (self.lam[ai], self.lam[bi]);
        Some(if la > lb {
            (self.top_end.contains_key(&(self.bs[ai] + la - lb)), lb)
        } else if la < lb {
            (self.bot_end.contains_key(&(self.ts[bi] + lb - la)), la)
        } else {
            (true, la)
        })
    }

    fn landing(&self, c: u32) -> Option<u32> {
        let (a, b) = self.at(c)?;
        let (ai, bi) = (a as usize, b as usize);
        let (la, lb) = (self.lam[ai], self.lam[bi]);
        if la > lb {
            Some(self.bs[ai] + la - lb)
        } else if la < lb {
            Some(self.ts[bi] + lb - la)
        } else {
            None
        }
    }

    /// If gap g is interior to a live letter's top interval, that letter
    fn top_interior(&self, g: u32) -> Option<usize> {
        let (&s, &x) = self.top_start.range(..g).next_back()?;
        (g < s + self.lam[x as usize]).then_some(x as usize)
    }
    fn bot_interior(&self, g: u32) -> Option<usize> {
        let (&s, &x) = self.bot_start.range(..g).next_back()?;
        (g < s + self.lam[x as usize]).then_some(x as usize)
    }

    /// Gaps of the connection through s, forwards (pi) from a bottom start to the first top
    /// cut, or backwards (pi^-1) from a top start to the first bottom cut.
    fn connection(&self, s: u32, forwards: bool) -> u32 {
        let mut g = s;
        let mut ell = 1u32;
        loop {
            let x = if forwards { self.top_interior(g) } else { self.bot_interior(g) };
            let Some(x) = x else { return ell };
            g = if forwards {
                self.bs[x] + (g - self.ts[x])
            } else {
                self.ts[x] + (g - self.bs[x])
            };
            ell += 1;
        }
    }

    fn step(&mut self, c: u32) -> Move {
        let (a, b) = self.at(c).unwrap();
        let (ai, bi) = (a as usize, b as usize);
        let (la, lb) = (self.lam[ai], self.lam[bi]);
        // connection through s(c), on the exchange before the move
        let ell = if la > lb {
            self.connection(c - lb, true)
        } else if la < lb {
            self.connection(c - la, false)
        } else {
            0
        };
        let h = addmod(mulmod(self.hash[ai], self.pw[self.len[bi] as usize]), self.hash[bi]);
        let ln = self.len[ai] + self.len[bi];
        self.steps += 1;
        self.fresh.clear();
        let mv;
        if la > lb {
            self.hash[bi] = h;
            self.len[bi] = ln;
            self.top_end.remove(&c);
            self.bot_end.remove(&c);
            self.top_end.insert(c - lb, a);
            let p = self.bs[ai] + la - lb;
            let paid = !self.top_end.contains_key(&p);
            self.not_reducing += paid as u64;
            self.lam[ai] = la - lb;
            self.bot_start.remove(&self.bs[bi]);
            self.bs[bi] = p;
            self.bot_start.insert(p, b);
            self.bot_end.insert(p + lb, b);
            self.bot_end.insert(p, a);
            self.fresh.extend_from_slice(&[c - lb, p, p + lb]);
            mv = Move { cell_start: c - lb, c, tie: false, paid, landing: p, ell };
        } else if la < lb {
            self.hash[ai] = h;
            self.len[ai] = ln;
            self.top_end.remove(&c);
            self.bot_end.remove(&c);
            self.bot_end.insert(c - la, b);
            let p = self.ts[bi] + lb - la;
            let paid = !self.bot_end.contains_key(&p);
            self.not_reducing += paid as u64;
            self.lam[bi] = lb - la;
            self.top_start.remove(&self.ts[ai]);
            self.ts[ai] = p;
            self.top_start.insert(p, a);
            self.top_end.insert(p + la, a);
            self.top_end.insert(p, b);
            self.fresh.extend_from_slice(&[c - la, p, p + la]);
            mv = Move { cell_start: c - la, c, tie: false, paid, landing: p, ell };
        } else {
            self.hash[bi] = h;
            self.len[bi] = ln;
            self.left -= 1;
            self.top_end.remove(&c);
            self.bot_end.remove(&c);
            self.top_start.remove(&self.ts[ai]);
            self.bot_start.remove(&self.bs[bi]);
            self.bot_start.remove(&self.bs[ai]);
            self.bs[bi] = self.bs[ai];
            self.bot_start.insert(self.bs[bi], b);
            self.bot_end.insert(self.bs[ai] + la, b);
            self.fresh.extend_from_slice(&[c - la, self.bs[ai] + la]);
            mv = Move { cell_start: c - la, c, tie: true, paid: false, landing: 0, ell: 0 };
        }
        mv
    }
}

#[derive(Default)]
struct Census {
    /// per atom: width, cells, paid landings
    width: Vec<u32>,
    cells: Vec<u32>,
    landings: Vec<u32>,
    /// connection length of each paid move; of each free non-tie move
    ell_paid: Vec<u32>,
    ell_free_ne2: u64,
    free_nontie: u64,
    ties: u64,
    /// width of the atom each paid landing falls in
    landing_atom_width: Vec<u32>,
    dstar: usize,
}

fn run(policy: u32, lam: &[u32], byte: &[u8], pw: &[u64], rots: &HashSet<u64>, n: usize) -> (u64, u64, u64, Census, Vec<u32>) {
    let mut g = Geo::new(lam, byte, pw);
    let mut coin: BTreeSet<u32> = BTreeSet::new();
    let mut bounds: HashSet<u32> = HashSet::new();
    for &c in g.top_end.keys() {
        bounds.insert(c);
        if g.at(c).is_some() {
            coin.insert(c);
        }
    }
    for &c in g.bot_end.keys() {
        bounds.insert(c);
    }
    let floor = bounds.len() as u64 - 1;
    // atoms: [abound[i], abound[i+1])
    let mut abound: Vec<u32> = bounds.iter().copied().collect();
    abound.push(0);
    abound.sort_unstable();
    abound.dedup();
    assert_eq!(*abound.last().unwrap() as usize, n);
    let natoms = abound.len() - 1;
    assert_eq!(natoms as u64, floor + 1, "atoms = r2");
    let atom = |x: u32| -> usize { abound.partition_point(|&b| b <= x) - 1 };
    // the initial connections, from every bottom start that is a gap (not 0)
    let init_ell: Vec<u32> = {
        let mut v = Vec::new();
        for (&s, _) in g.bot_start.iter() {
            if s != 0 {
                v.push(g.connection(s, true));
            }
        }
        v
    };
    let mut cs = Census {
        width: (0..natoms).map(|i| abound[i + 1] - abound[i]).collect(),
        cells: vec![0; natoms],
        landings: vec![0; natoms],
        ..Default::default()
    };
    let mut ready: Vec<u32> = coin.iter().copied().collect();
    let mut waiting: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut heap: BinaryHeap<(u64, u32)> = BinaryHeap::new();
    let key = |g: &Geo, c: u32| -> u64 {
        let cell = g.reducing(c).unwrap().1 as u64;
        match policy {
            1 | 4 | 5 => cell,
            2 => u64::MAX - cell,
            _ => 0,
        }
    };
    if matches!(policy, 1 | 2 | 4 | 5) {
        for &c in &coin {
            heap.push((key(&g, c), c));
        }
    }
    while g.left > 1 {
        let mut pick = None;
        while let Some(c) = ready.pop() {
            if matches!(policy, 4 | 6 | 7 | 8 | 9) {
                continue;
            }
            match g.reducing(c) {
                Some((true, _)) => {
                    pick = Some(c);
                    break;
                }
                Some((false, _)) => {
                    let p = g.landing(c).unwrap();
                    waiting.entry(p).or_default().push(c);
                }
                None => {}
            }
        }
        let c = match pick {
            Some(c) => c,
            None => match policy {
                0 | 6 => *coin.iter().next_back().unwrap(),
                3 | 7 => *coin.iter().next().unwrap(),
                _ => loop {
                    let (k0, c) = heap.pop().unwrap();
                    if g.at(c).is_none() {
                        continue;
                    }
                    let k1 = key(&g, c);
                    if k1 != k0 {
                        heap.push((k1, c));
                        continue;
                    }
                    break c;
                },
            },
        };
        let mv = g.step(c);
        // census
        let d = atom(mv.cell_start);
        assert_eq!(d, atom(mv.c - 1), "a cell crosses an atom boundary");
        cs.cells[d] += 1;
        if mv.tie {
            cs.ties += 1;
        } else if mv.paid {
            assert!(mv.ell > 2, "paid move with connection length {}", mv.ell);
            let e = atom(mv.landing);
            assert_eq!(e, atom(mv.landing - 1), "a landing at an atom boundary");
            cs.landings[e] += 1;
            cs.ell_paid.push(mv.ell);
            cs.landing_atom_width.push(cs.width[e]);
        } else {
            cs.free_nontie += 1;
            cs.ell_free_ne2 += (mv.ell != 2) as u64;
        }
        coin.remove(&c);
        let fresh = g.fresh.clone();
        for &p in &fresh {
            if g.at(p).is_some() {
                coin.insert(p);
                ready.push(p);
                if matches!(policy, 1 | 2 | 4 | 5) {
                    heap.push((key(&g, p), p));
                }
            } else {
                coin.remove(&p);
            }
            if let Some(v) = waiting.remove(&p) {
                ready.extend(v);
            }
        }
    }
    let a = *g.top_end.values().next().unwrap() as usize;
    assert!(g.top_end.len() == 1 && g.len[a] as usize == n && rots.contains(&g.hash[a]), "policy {policy}: not a rotation of the block");
    assert!(g.steps == floor + g.not_reducing);
    assert_eq!(g.lam[a], 1);
    cs.dstar = atom(g.ts[a]);
    assert_eq!(cs.ell_free_ne2, 0, "a free move with connection length other than 2");
    // Theorem 2 and the per-atom identity
    let mut u = 0u64;
    for d in 0..natoms {
        let k = cs.cells[d] as u64;
        u += if d == cs.dstar { k } else { k - 1 };
        assert!(d == cs.dstar || k >= 1, "atom {d} has no cell");
        assert_eq!(k + (d == cs.dstar) as u64, 1 + cs.landings[d] as u64, "atom {d}: pieces against landings");
    }
    assert_eq!(u, g.not_reducing, "Theorem 2");
    (g.steps, g.not_reducing, floor, cs, init_ell)
}

fn log2b(x: u32) -> usize {
    (32 - x.leading_zeros()) as usize - 1
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("read");
    let every: usize = args.get(2).map_or(1, |s| s.parse().unwrap());
    let min: usize = args.get(3).map_or(65536, |s| s.parse().unwrap());
    let only: Vec<u32> = args.get(4).map_or(vec![1, 0, 6], |s| s.split(',').map(|x| x.parse().unwrap()).collect());
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts, mut tt) = (Vec::new(), [0u32; 256], TVector::new());
    let mut syms = Vec::new();
    let mut walked = Vec::new();
    let mut pw: Vec<u64> = vec![1];
    let mut i = 0;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if ll.len() >= min {
            if i % every == 0 {
                let n = ll.len();
                build(&ll, &counts, &mut tt);
                walked.clear();
                walk(&tt, b.orig_ptr, &mut walked);
                while pw.len() <= n {
                    pw.push(mulmod(*pw.last().unwrap(), BASE));
                }
                let mut pre = vec![0u64; n + 1];
                for j in 0..n {
                    pre[j + 1] = addmod(mulmod(pre[j], BASE), walked[j] as u64 + 1);
                }
                let mut rots = HashSet::with_capacity(n);
                for s0 in 0..n {
                    let tail = addmod(pre[n], M61 - mulmod(pre[s0], pw[n - s0]));
                    rots.insert(addmod(mulmod(tail, pw[s0]), pre[s0]));
                }
                let (mut lam, mut byte) = (Vec::new(), Vec::new());
                let mut x = 0;
                while x < n {
                    let mut y = x + 1;
                    while y < n && ll[y] == ll[x] {
                        y += 1;
                    }
                    lam.push((y - x) as u32);
                    byte.push(ll[x]);
                    x = y;
                }
                let r = lam.len();
                for &p in &only {
                    let (steps, u, floor, cs, init_ell) = run(p, &lam, &byte, &pw, &rots, n);
                    let natoms = cs.width.len();
                    // k histogram (pieces = cells + [d*]), width buckets
                    let mut khist: BTreeMap<u32, u64> = BTreeMap::new();
                    let mut wb_atoms = [0u64; 21];
                    let mut wb_split = [0u64; 21];
                    let mut wb_extra = [0u64; 21];
                    let mut wb_rows = [0u64; 21];
                    let mut wb_split_rows = [0u64; 21];
                    let mut split_atoms = 0u64;
                    let mut split_rows = 0u64;
                    for d in 0..natoms {
                        let pieces = cs.cells[d] + (d == cs.dstar) as u32;
                        *khist.entry(pieces).or_default() += 1;
                        let w = cs.width[d];
                        let bkt = log2b(w).min(20);
                        wb_atoms[bkt] += 1;
                        wb_rows[bkt] += w as u64;
                        if pieces > 1 {
                            split_atoms += 1;
                            split_rows += w as u64;
                            wb_split[bkt] += 1;
                            wb_split_rows[bkt] += w as u64;
                            wb_extra[bkt] += (pieces - 1) as u64;
                        }
                    }
                    let mut ell_hist: BTreeMap<u32, u64> = BTreeMap::new();
                    for &e in &cs.ell_paid {
                        *ell_hist.entry(e).or_default() += 1;
                    }
                    let mut init_hist: BTreeMap<u32, u64> = BTreeMap::new();
                    for &e in &init_ell {
                        *init_hist.entry(e).or_default() += 1;
                    }
                    let mut lw_hist = [0u64; 21];
                    // joint: log2(ell) (rows, 0..15) x log2(landing atom width) (columns, 0..20)
                    let mut grid = vec![0u64; 16 * 21];
                    for (&w, &e) in cs.landing_atom_width.iter().zip(&cs.ell_paid) {
                        lw_hist[log2b(w).min(20)] += 1;
                        grid[log2b(e).min(15) * 21 + log2b(w).min(20)] += 1;
                    }
                    let j = |m: &BTreeMap<u32, u64>| -> String {
                        let v: Vec<String> = m.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
                        format!("{{{}}}", v.join(","))
                    };
                    let a = |v: &[u64]| -> String { format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")) };
                    println!(
                        "{{\"block\":{i},\"policy\":{p},\"n\":{n},\"r\":{r},\"r2\":{natoms},\"floor\":{floor},\"S\":{steps},\"U\":{u},\"ties\":{},\"free_nontie\":{},\"paid\":{},\"split_atoms\":{split_atoms},\"split_rows\":{split_rows},\"dstar_width\":{},\"dstar_cells\":{},\"k_hist\":{},\"ell_paid_hist\":{},\"ell_init_hist\":{},\"wb_atoms\":{},\"wb_rows\":{},\"wb_split\":{},\"wb_split_rows\":{},\"wb_extra\":{},\"landing_wb\":{},\"ell_width_grid\":{}}}",
                        cs.ties,
                        cs.free_nontie,
                        cs.ell_paid.len(),
                        cs.width[cs.dstar],
                        cs.cells[cs.dstar],
                        j(&khist),
                        j(&ell_hist),
                        j(&init_hist),
                        a(&wb_atoms),
                        a(&wb_rows),
                        a(&wb_split),
                        a(&wb_split_rows),
                        a(&wb_extra),
                        a(&lw_hist),
                        a(&grid)
                    );
                }
            }
            i += 1;
        }
        syms = b.syms;
    }
}
