//! usage: check RANDOM FILE.bz2... : every table of every block of the files and RANDOM random length sets, with pairs and
//! triples on and off, against the shipped builder and against the slow builder from the definition
use cfe::bz;
use cfe_tables::sets::{cells, kraft, random, Rng};
use cfe_tables::{fast::Maker, slow, Layout, Lean, Lens, Tab, Wide, ROOT};
use mibz2::cfe::Table;

struct Check {
    shipped: Table,
    wide: Box<Tab<Wide>>,
    lean: Box<Tab<Lean>>,
    slow_wide: Box<Tab<Wide>>,
    slow_lean: Box<Tab<Lean>>,
    maker: Maker,
    tables: u64,
    /// tables of sets with more codes than patterns, and of sets that want more than 1,024 cells
    over: u64,
    full: u64,
    kinds: [u64; 6],
}

/// Settings of (pairs, triples): the shipped caller builds triples only with pairs, but the builder takes any
const FLAGS: [(bool, bool); 4] = [(true, true), (true, false), (false, false), (false, true)];

/// A lean entry or cell from the shipped one, by the layouts' definitions alone
fn lean_of(e: u32) -> u32 {
    let n = e >> 30;
    assert!(n > 0 && e >> 4 & 3 == 0);
    let mut x = e & 15 | n << 6;
    for k in 0..n {
        x |= (e >> (6 + 8 * k) & 255) << (8 + 8 * k);
    }
    x
}

impl Check {
    fn new() -> Check {
        Check { shipped: Table::default(), wide: Default::default(), lean: Default::default(), slow_wide: Default::default(), slow_lean: Default::default(), maker: Maker::new().unwrap(), tables: 0, over: 0, full: 0, kinds: [0; 6] }
    }

    fn one(&mut self, l: &[u8], flags: &[(bool, bool)], stale: u8) {
        let mut lens = Lens([stale; 288]);
        lens.0[..l.len()].copy_from_slice(l);
        for &(pairs, triples) in flags {
            let say = |what: &str| -> ! { panic!("{what}: pairs {pairs} triples {triples} lengths {l:?}") };
            self.shipped.build(l, pairs, triples);
            self.maker.build(&mut self.wide, &lens, l.len(), pairs, triples);
            self.maker.build(&mut self.lean, &lens, l.len(), pairs, triples);
            slow::build(&mut self.slow_wide, l, pairs, triples);
            slow::build(&mut self.slow_lean, l, pairs, triples);
            self.tables += 1;
            if !(self.wide.sound() && self.lean.sound() && self.maker.sound()) {
                say("a write between the fields");
            }
            let (over, want) = (kraft(l) > 1 << 20, cells(l));
            self.over += u64::from(over);
            self.full += u64::from(want > 1024);
            let (s, w) = (&self.shipped, &self.wide);
            for (name, w) in [("fast", w), ("slow", &self.slow_wide)] {
                if s.root() != w.root {
                    let i = (0..ROOT).find(|&i| s.root()[i] != w.root[i]).unwrap();
                    say(&format!("{name} root {i}: {:x} shipped {:x}", w.root[i], s.root()[i]));
                }
                let used = w.cells as usize;
                if s.sub()[..used] != w.sub[..used] {
                    let i = (0..used).find(|&i| s.sub()[i] != w.sub[i]).unwrap();
                    say(&format!("{name} cell {i} of {used}: {:x} shipped {:x}", w.sub[i], s.sub()[i]));
                }
                if s.limit() != &w.limit[..23] || s.base() != &w.base[..23] {
                    say(&format!("{name} limits {:?} {:?} shipped {:?} {:?}", w.limit, w.base, s.limit(), s.base()));
                }
                if !s.perm()[..l.len()].iter().zip(&w.perm).all(|(p, q)| p == q) {
                    say(&format!("{name} order"));
                }
                let n = l.len().min(256);
                if w.lens[..n] != l[..n] || w.lens[n..256].iter().any(|&x| x != 0) {
                    say(&format!("{name} lengths"));
                }
            }
            // every cell that a shipped pointer reaches is among those compared
            let reach = s.root().iter().filter(|e| *e >> 27 == 1).map(|e| (e & 0xffff) + (1 << (e >> 16 & 15))).max();
            if reach.unwrap_or(0) != w.cells || want <= 1024 && w.cells as usize != want {
                say(&format!("cells: {} of {want}", w.cells));
            }
            // the lean table: the slow builder's, and the shipped one's entry by entry
            for (name, t) in [("lean", &self.lean), ("slow lean", &self.slow_lean)] {
                let half = |at: usize| -> u16 { t.sub[at - std::mem::offset_of!(Tab<Lean>, sub) / 2] };
                let end = l.len() as u16 - 1;
                for x in 0..ROOT {
                    let (a, b) = (s.root()[x], t.root[x]);
                    if a >> 30 != 0 {
                        self.kinds[0] += 1;
                        if b != lean_of(a) {
                            say(&format!("{name} root {x}: {b:x} from {a:x}"));
                        }
                        continue;
                    }
                    if b & 255 != 0 {
                        say(&format!("{name} root {x} is exceptional: {b:x}"));
                    }
                    let (shift, from) = (b >> 8 & 255, (b >> 16) as usize);
                    let deep = 64 - shift;
                    let cell_of = |sym: u16, bits: u32| {
                        if sym == end {
                            <Lean as Layout>::special(true, bits)
                        } else if sym == 256 {
                            <Lean as Layout>::special(false, bits)
                        } else {
                            <Lean as Layout>::cell(sym, bits)
                        }
                    };
                    for c in 0..1u64 << deep {
                        // as the slow path finds it: the input's next bits on top, garbage after them
                        let bits = (x as u64) << 54 | c << (54 - deep) | 0x15_5555_5555 >> deep;
                        let got = half(from + ((bits << 10) >> shift) as usize);
                        let (kind, want) = if a >> 27 == 1 {
                            if deep != (a >> 16 & 15) {
                                say(&format!("{name} depth"));
                            }
                            match s.sub()[((a & 0xffff) as u64 + c) as usize] {
                                0xffff => (1, 0),
                                k => (2, cell_of(k >> 6, u32::from(k & 63))),
                            }
                        } else if a >> 29 == 1 {
                            (3, cell_of(end, a & 63))
                        } else if a >> 26 == 1 {
                            (4, cell_of(256, a & 63))
                        } else {
                            (5, 0) // no code, or one whose cells did not fit
                        };
                        self.kinds[kind] += 1;
                        if got != want {
                            say(&format!("{name} root {x} cell {c}: {got:x} not {want:x}"));
                        }
                    }
                }
            }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut c = Check::new();
    for f in &a[1..] {
        let bs = bz::blocks(&std::fs::read(f).unwrap());
        let (t, r) = (c.tables, c.over + c.full);
        for b in &bs {
            for l in &b.lens {
                c.one(l, &FLAGS, 0);
            }
        }
        println!("{f}: {} blocks, {} tables the same, {} of them over-subscribed or without room", bs.len(), c.tables - t, c.over + c.full - r);
    }
    let n: u64 = a[0].parse().unwrap();
    let mut r = Rng(0x9e37_79b9_7f4a_7c15 ^ n);
    let (mut sets, mut sums) = ([0u64; 8], [0u64; 3]);
    let (t, over, full) = (c.tables, c.over, c.full);
    for i in 0..n {
        let l = random(&mut r, i % 8);
        sets[(i % 8) as usize] += 1;
        let k = kraft(&l);
        sums[if k < 1 << 20 { 0 } else if k == 1 << 20 { 1 } else { 2 }] += 1;
        let q = (i % 4) as usize;
        c.one(&l, if i % 16 < 4 { &FLAGS } else { &FLAGS[q..=q] }, r.below(256) as u8);
    }
    println!("random: {n} length sets ({} incomplete, {} complete, {} over-subscribed), {} tables the same, {} of them over-subscribed, {} without room for all cells", sums[0], sums[1], sums[2], c.tables - t, c.over - over, c.full - full);
    println!("room between the fields: {}", if cfe_tables::GUARD > 0 { "looked at after every build" } else { "none (feature guard)" });
    println!("lean entries and cells compared: literals {}, no code in a cell {}, long codes {}, end {}, 256 {}, no code {}", c.kinds[0], c.kinds[1], c.kinds[2], c.kinds[3], c.kinds[4], c.kinds[5]);
}
