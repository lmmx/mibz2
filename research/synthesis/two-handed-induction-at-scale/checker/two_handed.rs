//! Two-handed free-first largest-cell Rauzy schedule on the Wikidata Open blocks (journal task T13,
//! docs/journal/2026-12-08-routing-and-spelling, 17:01Z). Not built by the crate. Run by run.sh:
//!   cp THIS examples/two_handed.rs
//!   cargo run --release --example two_handed -- corpora/wikidata.bz2 [EVERY] [MIN_ROWS] > data/blocks.jsonl
//!
//! The control arm R is `width_orders.rs.txt` policy 1 (reducing_then_largest_cell), transcribed with
//! the same ready stack, waiting map, heap keys and tie-breaks, and must reproduce its recorded step
//! counts exactly. Arms F2 and T2 add flush-left moves: at a common left end c of a top tile A and a
//! bottom tile B (unequal widths), the narrower tile is deleted and its band re-seated at the left end
//! of the other band's tile. F2 takes free moves of either hand and pays right-handed only; T2 pays
//! with either hand. Candidates are encoded as 2c + side (0 right, 1 left), so on arm R the heap order
//! (cell, 2c) is policy 1's (cell, c).
//!
//! Output per block: steps, paid (non-reducing) steps, floor (r2 - 1), left moves, left paid moves,
//! coincidence tests, heap pushes, wall ns of the arm's run (indicative only).

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::time::Instant;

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

const R: u32 = 0; // right-handed only (control)
const F2: u32 = 1; // free moves either hand, paid right-handed
const T2: u32 = 2; // free and paid moves either hand
                   // post-data attribution arms (README, "Added after the data"): as R and T2, but after every move also
                   // re-test the corners at the current ends of both participants (Proposition 4 of the 17:01Z entry)
const RW: u32 = 3;
const T2W: u32 = 4;

struct Geo<'a> {
    ts: Vec<u32>,
    bs: Vec<u32>,
    lam: Vec<u32>,
    len: Vec<u32>,
    hash: Vec<u64>,
    te: HashMap<u32, u32>,
    be: HashMap<u32, u32>,
    tst: HashMap<u32, u32>,
    bst: HashMap<u32, u32>,
    left: usize,
    steps: u64,
    not_reducing: u64,
    left_moves: u64,
    left_paid: u64,
    pw: &'a [u64],
    /// rows whose right status may have changed (policy 1's order), then rows whose left status may have
    fresh: Vec<u32>,
    fresh_left: Vec<u32>,
    /// the two participants of the last move (the surviving ones)
    last: [u32; 2],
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
            te: HashMap::with_capacity(2 * r),
            be: HashMap::with_capacity(2 * r),
            tst: HashMap::with_capacity(2 * r),
            bst: HashMap::with_capacity(2 * r),
            left: r,
            steps: 0,
            not_reducing: 0,
            left_moves: 0,
            left_paid: 0,
            pw,
            fresh: Vec::new(),
            fresh_left: Vec::new(),
            last: [0, 0],
        };
        let mut x = 0u32;
        for i in 0..r {
            g.ts[i] = x;
            g.tst.insert(x, i as u32);
            x += lam[i];
            g.te.insert(x, i as u32);
            let c = byte[i] as usize;
            g.bs[i] = cnt[c];
            g.bst.insert(cnt[c], i as u32);
            cnt[c] += lam[i];
            g.be.insert(cnt[c], i as u32);
        }
        g
    }

    /// right coincidence: (top letter, bottom letter) ending at row c, if both do and they differ
    fn at(&self, c: u32) -> Option<(u32, u32)> {
        match (self.te.get(&c), self.be.get(&c)) {
            (Some(&a), Some(&b)) if a != b => Some((a, b)),
            _ => None,
        }
    }

    /// left coincidence: (top letter, bottom letter) starting at row c, differing, of unequal widths
    /// (equal widths are right-handed ties)
    fn at_left(&self, c: u32) -> Option<(u32, u32)> {
        match (self.tst.get(&c), self.bst.get(&c)) {
            (Some(&a), Some(&b)) if a != b && self.lam[a as usize] != self.lam[b as usize] => {
                Some((a, b))
            }
            _ => None,
        }
    }

    /// would the move lower the boundary count; its cell
    fn reducing(&self, id: u64) -> Option<(bool, u32)> {
        let c = (id >> 1) as u32;
        if id & 1 == 0 {
            let (a, b) = self.at(c)?;
            let (ai, bi) = (a as usize, b as usize);
            let (la, lb) = (self.lam[ai], self.lam[bi]);
            Some(if la > lb {
                (self.te.contains_key(&(self.bs[ai] + la - lb)), lb)
            } else if la < lb {
                (self.be.contains_key(&(self.ts[bi] + lb - la)), la)
            } else {
                (true, la)
            })
        } else {
            let (a, b) = self.at_left(c)?;
            let (ai, bi) = (a as usize, b as usize);
            let (la, lb) = (self.lam[ai], self.lam[bi]);
            Some(if la > lb {
                (self.te.contains_key(&(self.bs[ai] + lb)), lb)
            } else {
                (self.be.contains_key(&(self.ts[bi] + la)), la)
            })
        }
    }

    /// the row whose becoming a boundary of the other tiling makes the move reducing
    fn landing(&self, id: u64) -> Option<u32> {
        let c = (id >> 1) as u32;
        if id & 1 == 0 {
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
        } else {
            let (a, b) = self.at_left(c)?;
            let (ai, bi) = (a as usize, b as usize);
            let (la, lb) = (self.lam[ai], self.lam[bi]);
            Some(if la > lb {
                self.bs[ai] + lb
            } else {
                self.ts[bi] + la
            })
        }
    }

    fn step(&mut self, c: u32) {
        let (a, b) = self.at(c).unwrap();
        let (ai, bi) = (a as usize, b as usize);
        let (la, lb) = (self.lam[ai], self.lam[bi]);
        let h = addmod(
            mulmod(self.hash[ai], self.pw[self.len[bi] as usize]),
            self.hash[bi],
        );
        let ln = self.len[ai] + self.len[bi];
        self.steps += 1;
        self.last = [a, b];
        self.fresh.clear();
        self.fresh_left.clear();
        if la > lb {
            self.hash[bi] = h;
            self.len[bi] = ln;
            // the cell [c - lb, c) goes; A ends at c - lb; B's image is the tail of A's
            self.te.remove(&c);
            self.be.remove(&c);
            self.bst.remove(&(c - lb));
            self.te.insert(c - lb, a);
            let p = self.bs[ai] + la - lb;
            self.not_reducing += !self.te.contains_key(&p) as u64;
            self.lam[ai] = la - lb;
            self.bs[bi] = p;
            self.be.insert(p + lb, b);
            self.be.insert(p, a);
            self.bst.insert(p, b);
            self.fresh.extend_from_slice(&[c - lb, p, p + lb]);
        } else if la < lb {
            self.hash[ai] = h;
            self.len[ai] = ln;
            self.te.remove(&c);
            self.be.remove(&c);
            self.tst.remove(&(c - la));
            self.be.insert(c - la, b);
            let p = self.ts[bi] + lb - la;
            self.not_reducing += !self.be.contains_key(&p) as u64;
            self.lam[bi] = lb - la;
            self.ts[ai] = p;
            self.te.insert(p + la, a);
            self.te.insert(p, b);
            self.tst.insert(p, a);
            self.fresh.extend_from_slice(&[c - la, p, p + la]);
        } else {
            self.hash[bi] = h;
            self.len[bi] = ln;
            self.left -= 1;
            self.te.remove(&c);
            self.be.remove(&c);
            self.tst.remove(&(c - la));
            self.bst.remove(&(c - la));
            self.bs[bi] = self.bs[ai];
            self.be.insert(self.bs[ai] + la, b);
            self.bst.insert(self.bs[ai], b);
            self.fresh.extend_from_slice(&[c - la, self.bs[ai] + la]);
            self.fresh_left.push(self.bs[ai]);
        }
    }

    fn step_left(&mut self, c: u32) {
        let (a, b) = self.at_left(c).unwrap();
        let (ai, bi) = (a as usize, b as usize);
        let (la, lb) = (self.lam[ai], self.lam[bi]);
        let h = addmod(
            mulmod(self.hash[ai], self.pw[self.len[bi] as usize]),
            self.hash[bi],
        );
        let ln = self.len[ai] + self.len[bi];
        self.steps += 1;
        self.left_moves += 1;
        self.last = [a, b];
        self.fresh.clear();
        self.fresh_left.clear();
        if la > lb {
            // B's image [c, c + lb) is the head of A's top; it goes, B re-seated at the head of A's image
            self.hash[bi] = h;
            self.len[bi] = ln;
            let q = self.bs[ai] + lb;
            let paid = !self.te.contains_key(&q);
            self.not_reducing += paid as u64;
            self.left_paid += paid as u64;
            self.tst.remove(&c);
            self.bst.remove(&c);
            self.be.remove(&(c + lb));
            self.tst.insert(c + lb, a);
            let s = self.bs[ai];
            self.bst.insert(s, b);
            self.be.insert(q, b);
            self.bst.insert(q, a);
            self.bs[bi] = s;
            self.bs[ai] = q;
            self.ts[ai] = c + lb;
            self.lam[ai] = la - lb;
            self.fresh.extend_from_slice(&[c + lb, q]);
            self.fresh_left.extend_from_slice(&[c, c + lb, s, q]);
        } else {
            // A's top [c, c + la) is the head of B's image; it goes, A re-seated at the head of B's top
            self.hash[ai] = h;
            self.len[ai] = ln;
            let q = self.ts[bi] + la;
            let paid = !self.be.contains_key(&q);
            self.not_reducing += paid as u64;
            self.left_paid += paid as u64;
            self.tst.remove(&c);
            self.bst.remove(&c);
            self.te.remove(&(c + la));
            self.bst.insert(c + la, b);
            let s = self.ts[bi];
            self.tst.insert(s, a);
            self.te.insert(q, a);
            self.tst.insert(q, b);
            self.ts[ai] = s;
            self.ts[bi] = q;
            self.bs[bi] = c + la;
            self.lam[bi] = lb - la;
            self.fresh.extend_from_slice(&[c + la, q]);
            self.fresh_left.extend_from_slice(&[c, c + la, s, q]);
        }
    }
}

/// [steps, paid, floor, left moves, left paid, tests, heap pushes, ns]
fn run(arm: u32, lam: &[u32], byte: &[u8], pw: &[u64], rots: &HashSet<u64>, n: usize) -> [u64; 8] {
    let t0 = Instant::now();
    let mut g = Geo::new(lam, byte, pw);
    let two = matches!(arm, F2 | T2 | T2W);
    let heap_left = matches!(arm, T2 | T2W);
    let wake = matches!(arm, RW | T2W);
    let (mut tests, mut pushes) = (0u64, 0u64);
    let mut bounds: HashSet<u32> = HashSet::new();
    let mut coin: Vec<u32> = Vec::new();
    for &c in g.te.keys() {
        bounds.insert(c);
        if g.at(c).is_some() {
            coin.push(c);
        }
    }
    for &c in g.be.keys() {
        bounds.insert(c);
    }
    coin.sort_unstable();
    let floor = bounds.len() as u64 - 1;
    // policy 1 iterates its BTreeSet of coincidences in increasing row order
    let mut ready: Vec<u64> = coin.iter().map(|&c| (c as u64) << 1).collect();
    let mut heap: BinaryHeap<(u64, u64)> = BinaryHeap::new();
    for &c in &coin {
        heap.push((
            g.reducing((c as u64) << 1).unwrap().1 as u64,
            (c as u64) << 1,
        ));
        pushes += 1;
    }
    if two {
        let mut lc: Vec<u32> = g
            .tst
            .keys()
            .copied()
            .filter(|&c| g.at_left(c).is_some())
            .collect();
        lc.sort_unstable();
        for &c in &lc {
            let id = ((c as u64) << 1) | 1;
            ready.push(id);
            if heap_left {
                heap.push((g.reducing(id).unwrap().1 as u64, id));
                pushes += 1;
            }
        }
    }
    let mut waiting: HashMap<u32, Vec<u64>> = HashMap::new();
    while g.left > 1 {
        let mut pick = None;
        while let Some(id) = ready.pop() {
            tests += 1;
            match g.reducing(id) {
                Some((true, _)) => {
                    pick = Some(id);
                    break;
                }
                Some((false, _)) => {
                    let p = g.landing(id).unwrap();
                    waiting.entry(p).or_default().push(id);
                }
                None => {}
            }
        }
        let id = match pick {
            Some(id) => id,
            None => loop {
                let (k0, id) = heap.pop().unwrap();
                let Some((_, k1)) = g.reducing(id) else {
                    continue;
                };
                if k1 as u64 != k0 {
                    heap.push((k1 as u64, id));
                    pushes += 1;
                    continue;
                }
                break id;
            },
        };
        let c = (id >> 1) as u32;
        if id & 1 == 0 {
            g.step(c);
        } else {
            g.step_left(c);
        }
        if wake {
            // the surviving participants' current ends and starts, both tilings (a deleted band's
            // entries are gone from the maps, so its stale coordinates test as no coincidence)
            for &x in &g.last {
                let x = x as usize;
                for e in [g.ts[x] + g.lam[x], g.bs[x] + g.lam[x]] {
                    ready.push((e as u64) << 1);
                }
                if two {
                    for s0 in [g.ts[x], g.bs[x]] {
                        ready.push(((s0 as u64) << 1) | 1);
                    }
                }
            }
        }
        let fresh = g.fresh.clone();
        for &p in &fresh {
            let rid = (p as u64) << 1;
            if g.at(p).is_some() {
                ready.push(rid);
                heap.push((g.reducing(rid).unwrap().1 as u64, rid));
                pushes += 1;
            }
            if let Some(v) = waiting.remove(&p) {
                ready.extend(v);
            }
        }
        if two {
            let mut fl = g.fresh_left.clone();
            fl.extend_from_slice(&fresh);
            fl.sort_unstable();
            fl.dedup();
            for &p in &fl {
                let lid = ((p as u64) << 1) | 1;
                if g.at_left(p).is_some() {
                    ready.push(lid);
                    if heap_left {
                        heap.push((g.reducing(lid).unwrap().1 as u64, lid));
                        pushes += 1;
                    }
                }
                if !fresh.contains(&p) {
                    if let Some(v) = waiting.remove(&p) {
                        ready.extend(v);
                    }
                }
            }
        }
    }
    let a = *g.te.values().next().unwrap() as usize;
    assert!(
        g.te.len() == 1 && g.len[a] as usize == n && rots.contains(&g.hash[a]),
        "arm {arm}: not a rotation of the block"
    );
    assert!(
        g.steps == floor + g.not_reducing,
        "arm {arm}: steps {} != floor {floor} + paid {}",
        g.steps,
        g.not_reducing
    );
    [
        g.steps,
        g.not_reducing,
        floor,
        g.left_moves,
        g.left_paid,
        tests,
        pushes,
        t0.elapsed().as_nanos() as u64,
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("read");
    let every: usize = args.get(2).map_or(1, |s| s.parse().unwrap());
    let min: usize = args.get(3).map_or(65536, |s| s.parse().unwrap());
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
                let mut out = format!("{{\"block\":{i},\"n\":{n},\"runs\":{r}");
                for (name, arm) in [("R", R), ("F2", F2), ("T2", T2), ("RW", RW), ("T2W", T2W)] {
                    let v = run(arm, &lam, &byte, &pw, &rots, n);
                    out += &format!(
                        ",\"{name}\":[{},{},{},{},{},{},{},{}]",
                        v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]
                    );
                }
                println!("{out}}}");
            }
            i += 1;
        }
        syms = b.syms;
    }
}
