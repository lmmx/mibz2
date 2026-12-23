#![forbid(unsafe_code)]
use crate::block::{CompactSymbols, SymBuf, Symbols};
use crate::runs::{front_compact, Runs};
use crate::stream::{Event, Scanner, SliceSource};
use crate::{mtf, open, Kernels};
use std::hint::black_box;

struct Block {
    symbols: CompactSymbols,
    runs: Runs,
    n: usize,
    retained: usize,
}

fn compact(b: &Symbols) -> CompactSymbols {
    let mut syms = SymBuf::default();
    assert_eq!(b.syms.last(), Some(&b.eob));
    for &v in &b.syms[..b.syms.len() - 1] {
        if v == 256 {
            syms.pos256.push(syms.bytes.len() as u32);
        }
        syms.bytes.push(v.min(255) as u8);
    }
    CompactSymbols {
        syms,
        crc: b.crc,
        orig_ptr: b.orig_ptr,
        seq_to_unseq: b.seq_to_unseq,
        eob: b.eob,
        max_len: b.max_len,
    }
}

fn starts(counts: &[u32; 256]) -> [u32; 256] {
    let mut sum = 0;
    counts.map(|n| {
        let a = sum;
        sum += n;
        a
    })
}

// Source start, image start with byte packed into its low eight bits.
type Piece = (u32, u32);
#[derive(Default)]
struct Affine {
    pieces: Vec<Piece>,
    hints: Vec<u32>,
}
impl Affine {
    fn build<const INVERSE: bool, const MOVE: bool>(&mut self, runs: &Runs) {
        let records = runs.records();
        let mut rows = starts(runs.histogram());
        let mut order = [0u32; 256];
        if INVERSE {
            for &v in records {
                order[(v >> 8) as usize] += 1;
            }
            order = starts(&order);
        }
        let first = order;
        self.pieces.resize(records.len(), (0, 0));
        let mut pos = 0;
        for (i, &v) in records.iter().enumerate() {
            let c = (v >> 8) as usize;
            let w = u32::from(v & 255);
            let f = rows[c];
            if INVERSE {
                self.pieces[order[c] as usize] = (f, pos << 8 | c as u32);
                order[c] += 1;
            } else {
                self.pieces[i] = (pos, f << 8 | c as u32);
            }
            rows[c] += w;
            pos += w;
        }
        if MOVE {
            // Image starts are in L order within each byte. Recover their
            // F slots from the saved cursors, then merge against F starts.
            order = first;
            self.hints.resize(records.len(), 0);
            let mut j = 0;
            for &v in records {
                let c = (v >> 8) as usize;
                let i = order[c] as usize;
                let dest = self.pieces[i].1 >> 8;
                while j + 1 < records.len() && self.pieces[j + 1].0 <= dest {
                    j += 1;
                }
                self.hints[i] = j as u32;
                order[c] += 1;
            }
        }
        black_box(&*self);
    }
    fn verify(&self, psi: &[u32], inverse: bool, hints: bool) {
        assert_eq!(self.pieces[0].0, 0);
        for (i, &(a, b)) in self.pieces.iter().enumerate() {
            let end = self.pieces.get(i + 1).map_or(psi.len() as u32, |p| p.0);
            assert!(a < end);
            if hints {
                let j = self.hints[i] as usize;
                assert!(self.pieces[j].0 <= b >> 8);
                assert!(self.pieces.get(j + 1).is_none_or(|q| q.0 > b >> 8));
            }
            for t in 0..end - a {
                let (f, l) = if inverse {
                    (a + t, (b >> 8) + t)
                } else {
                    ((b >> 8) + t, a + t)
                };
                assert_eq!(psi[f as usize], l << 8 | (b & 255));
            }
        }
    }
}

#[derive(Default)]
struct Wave {
    boundaries: Vec<u32>,
    levels: [Vec<u32>; 8],
    zeros: [usize; 8],
    mass: Vec<u32>,
    bias: Vec<u32>,
    work: [Vec<u16>; 2],
}
impl Wave {
    fn build(&mut self, runs: &Runs) {
        let r = runs.records();
        let mut pos = 0;
        self.boundaries.clear();
        for &v in r {
            self.boundaries.push(pos);
            pos += u32::from(v & 255);
        }
        let [mut src, mut dst] = self.work.each_mut();
        src.clear();
        src.extend_from_slice(r);
        dst.resize(r.len(), 0);
        for (level, rank) in self.levels.iter_mut().enumerate() {
            let bit = 15 - level;
            let mut ones = 0;
            rank.clear();
            for &v in src.iter() {
                let b = u32::from((v >> bit) & 1);
                rank.push(ones << 1 | b);
                ones += b;
            }
            self.zeros[level] = r.len() - ones as usize;
            let mut cur = [0, self.zeros[level]];
            for &v in src.iter() {
                let j = &mut cur[((v >> bit) & 1) as usize];
                dst[*j] = v;
                *j += 1;
            }
            std::mem::swap(&mut src, &mut dst);
        }
        // Final order is bit reversed. Bias converts its mass offsets to F.
        self.mass.clear();
        self.bias.resize(256, 0);
        let base = starts(runs.histogram());
        pos = 0;
        let mut last = 256;
        for &v in src.iter() {
            let c = (v >> 8) as usize;
            if last != c {
                self.bias[c] = base[c].wrapping_sub(pos);
                last = c;
            }
            self.mass.push(pos);
            pos += u32::from(v & 255);
        }
        black_box(&*self);
    }
    fn verify(&self, psi: &[u32]) {
        for (i, &a) in self.boundaries.iter().enumerate() {
            let mut j = i;
            let mut c = 0;
            for (level, rank) in self.levels.iter().enumerate() {
                let p = rank[j] as usize;
                c = (c << 1) | (p & 1);
                j = if p & 1 == 0 {
                    j - (p >> 1)
                } else {
                    self.zeros[level] + (p >> 1)
                };
            }
            let f = self.mass[j].wrapping_add(self.bias[c]);
            let end = self
                .boundaries
                .get(i + 1)
                .copied()
                .unwrap_or(psi.len() as u32);
            for t in 0..end - a {
                assert_eq!(psi[(f + t) as usize], (a + t) << 8 | c as u32);
            }
        }
    }
}

#[derive(Default)]
struct Worker {
    parent: open::Kernel,
    front: Runs,
    out: Vec<u8>,
    a: Affine,
    w: Wave,
    tt: Vec<u32>,
}
const ARMS: [&str; 7] = ["parent", "A", "Q", "M", "W", "front_parent", "D"];
impl Worker {
    fn build(&mut self, arm: &str, b: &Block, k: Kernels) {
        match arm {
            "parent" | "front_parent" => {
                let r = if arm == "parent" {
                    &b.runs
                } else {
                    assert_eq!(front_compact(&b.symbols, &mut self.front, k).unwrap(), b.n);
                    &self.front
                };
                assert_eq!(
                    self.parent
                        .programme_parent(r, b.n, b.symbols.orig_ptr, &mut self.out, k),
                    Some(b.retained)
                );
            }
            "A" => self.a.build::<false, false>(&b.runs),
            "Q" => self.a.build::<true, false>(&b.runs),
            "M" => self.a.build::<true, true>(&b.runs),
            "W" => self.w.build(&b.runs),
            "D" => {
                let mut counts = [0; 256];
                let n = mtf::mtf_compact(&b.symbols, &mut self.out, &mut counts, k).unwrap();
                assert_eq!(n, b.n);
                self.tt.resize(n, 0);
                catalogue_kernels::run_lanes_scatter(&self.out[..n], &counts, &mut self.tt);
                black_box(&self.tt);
            }
            _ => unreachable!(),
        }
    }
}

pub fn run() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 4);
    let k = Kernels::detect();
    let data = std::fs::read(&args[1]).unwrap();
    let grid = std::fs::read_to_string(&args[2]).unwrap();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut blocks = Vec::new();
    let mut worker = Worker::default();
    let mut total = 0;
    let mut records = 0;
    let mut max_r = 0;
    for (id, line) in grid.lines().skip(1).enumerate() {
        let Event::Block { symbols: b, .. } = scanner.next(Vec::new()).unwrap() else {
            panic!("short input")
        };
        let row: Vec<usize> = line
            .split('\t')
            .take(7)
            .map(|x| x.parse().unwrap())
            .collect();
        assert_eq!(row[0], id);
        if row[1] == 0 {
            continue;
        }
        let symbols = compact(&b);
        let mut runs = Runs::default();
        let n = front_compact(&symbols, &mut runs, k).unwrap();
        assert_eq!((n, runs.records().len()), (row[2], row[5]));
        let mut ll = Vec::new();
        let mut counts = [0; 256];
        mtf::mtf_scalar(&b, &mut ll, &mut counts).unwrap();
        assert_eq!(&counts, runs.histogram());
        assert_eq!(ll.len(), n);
        let mut psi = vec![0; n];
        catalogue_kernels::reference::run_lanes_scatter(&ll, &counts, &mut psi);
        let block = Block {
            symbols,
            runs,
            n,
            retained: row[6],
        };
        for arm in ARMS {
            worker.build(arm, &block, k);
            match arm {
                "A" | "Q" | "M" => worker.a.verify(&psi, arm != "A", arm == "M"),
                "W" => worker.w.verify(&psi),
                "D" => assert_eq!(worker.tt, psi),
                _ => (),
            }
        }
        total += n;
        records += row[5];
        max_r = max_r.max(row[5]);
        blocks.push(block);
    }
    assert!(!matches!(
        scanner.next(Vec::new()).unwrap(),
        Event::Block { .. }
    ));
    assert_eq!((blocks.len(), total, records), (233, 209697662, 16320934));
    eprintln!(
        "exact blocks={} rows={total} records={records} max_records={max_r}",
        blocks.len()
    );
    if args[3] == "check" {
        return;
    }
    assert_eq!(args[3], "measure");
    let mut workers: Vec<_> = ARMS.iter().map(|_| Worker::default()).collect();
    let mut sweep = |i: usize| {
        for b in &blocks {
            workers[i].build(ARMS[i], black_box(b), k);
        }
    };
    for i in 0..ARMS.len() {
        sweep(i);
    }
    println!("round\tslot\tarm\tns");
    for round in 0..14 {
        for slot in 0..7 {
            let i = (round / 2 + if round % 2 == 0 { slot } else { 6 - slot }) % 7;
            let t = std::time::Instant::now();
            sweep(i);
            println!("{round}\t{slot}\t{}\t{}", ARMS[i], t.elapsed().as_nanos());
        }
    }
}
