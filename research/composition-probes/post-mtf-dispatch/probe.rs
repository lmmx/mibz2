//! Installed only in a private copy of pooled::par_fused. No worker-side file IO.
#![forbid(unsafe_code)]

use super::{decode_into_with_stats, header_level};
use crate::bwt::{self, InverseBwt, RunsInvertResult, Segmented};
use crate::runs::{self, Runs};
use crate::{crc, rle, Kernels, Scratch};
use std::cell::RefCell;
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Copy)]
pub(super) struct Shape {
    pub(super) bit: u64,
    pub(super) n: usize,
    pub(super) syms: usize,
    pub(super) alpha: u16,
    pub(super) records: Option<usize>,
}

struct Row {
    shape: Shape,
    bytes: usize,
    route: &'static str,
    ns: u128,
    thin: usize,
    thin_ns: u128,
}

thread_local! {
    static ROWS: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
    pub(crate) static RESULT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

// Calculate true maximal runs, including neighbours split at CAP. This
// optional statistic is *not* already available at the dispatch point.
fn count_thin(recs: &[u16]) -> usize {
    let mut width = 0;
    let mut byte = 256;
    let mut thin = 0;
    for &rec in recs {
        if rec >> 8 != byte {
            thin += usize::from((1..=16).contains(&width));
            width = 0;
            byte = rec >> 8;
        }
        width += usize::from(rec & 255);
    }
    thin + usize::from((1..=16).contains(&width))
}

pub(super) fn record<I: InverseBwt>(mut shape: Shape, s: &Scratch<I>, bytes: usize, ns: u128) {
    let mut route = "column";
    let (mut thin, mut thin_ns) = (0, 0);
    if shape.records.is_some() {
        let recs = s.runs.records();
        shape.records = Some(recs.len());
        #[cfg(not(feature = "trace"))]
        {
            route = "records";
        }
        if cfg!(feature = "trace") {
            let t = Instant::now();
            for _ in 0..16 {
                thin = black_box(count_thin(black_box(recs)));
            }
            thin_ns = t.elapsed().as_nanos() / 16;
        }
        #[cfg(feature = "trace")]
        {
            route = match (s.inverse.took_cells(), RESULT.get()) {
                (true, 1) => "open-fused",
                (true, 2) => "open-inverted",
                (true, 3) => "open-rebuilt",
                (false, 3) => "segmented-rebuilt",
                (false, 2) => "segmented",
                _ => panic!("unexpected inversion result"),
            };
        }
    }
    ROWS.with_borrow_mut(|v| {
        v.push(Row {
            shape,
            bytes,
            route,
            ns,
            thin,
            thin_ns,
        })
    });
}

#[inline(never)]
fn first(s: &Shape) -> usize {
    black_box(s.n)
}
#[inline(never)]
fn second(s: &Shape) -> usize {
    black_box(s.n.wrapping_add(1))
}

// The same noinline consumer boundary for both arms. Vary inputs in their
// natural order. Time a batch, not an Instant pair per few-ns decision.
fn dispatch<const SELECT: bool>(shapes: &[Shape], laps: usize) -> u128 {
    let t = Instant::now();
    for _ in 0..laps {
        for x in shapes {
            let s = black_box(x);
            let v = if SELECT
                && s.records
                    .is_some_and(|r| 64 * r < s.n || (s.alpha < 32 && s.syms < s.n / 8))
            {
                second(s)
            } else {
                first(s)
            };
            black_box(v);
        }
    }
    t.elapsed().as_nanos()
}

pub fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let files: Vec<_> = args[1..]
        .iter()
        .map(|f| {
            let path = Path::new(f);
            let stem = path.file_stem().unwrap().to_str().unwrap();
            (stem, std::fs::read(path).unwrap())
        })
        .collect();
    for line in io::stdin().lock().lines() {
        let op = line.unwrap();
        assert!(matches!(op.as_str(), "check" | "sweep" | "cost"));
        for (stem, data) in &files {
            let want =
                (op == "check").then(|| std::fs::read(Path::new(&args[0]).join(stem)).unwrap());
            let mut offset = 0;
            let stats = decode_into_with_stats(data, 1, |b| {
                if let Some(ref reference) = want {
                    assert!(
                        b == &reference[offset..offset + b.len()],
                        "{stem} at {offset}"
                    );
                }
                black_box(b);
                offset += b.len();
            })
            .unwrap();
            assert!(!stats.fallback);
            if let Some(reference) = want {
                assert_eq!(offset, reference.len());
            }
            ROWS.with_borrow_mut(|rows| {
                assert_eq!(rows.len(), stats.blocks_delivered as usize);
                if op == "cost" {
                    let shapes: Vec<_> = rows.iter().map(|x| x.shape).collect();
                    let laps = 500_000usize.div_ceil(rows.len());
                    for i in 0..16 {
                        let (direct, select) = if i % 2 == 0 {
                            (dispatch::<false>(&shapes, laps), dispatch::<true>(&shapes, laps))
                        } else {
                            let select = dispatch::<true>(&shapes, laps);
                            (dispatch::<false>(&shapes, laps), select)
                        };
                        println!("{stem}\t{i}\t{}\t{direct}\t{select}", laps * shapes.len());
                    }
                } else {
                    let mut group = 0;
                    for (id, row) in rows.iter().enumerate() {
                        let Shape {bit, n, syms, alpha, records} = row.shape;
                        group += usize::from(id > 0 && header_level(data, bit).is_some());
                        if op == "check" {
                            println!("{stem}\t{id}\t{bit}\t{group}\t{n}\t{syms}\t{alpha}\t{}\t{}\t{}\t{}\t{}",
                                records.unwrap_or(0), row.bytes, row.route, row.thin, row.thin_ns);
                        } else {
                            println!("{stem}\t{id}\t{bit}\t{}", row.ns);
                        }
                    }
                }
                rows.clear();
            });
        }
        println!("done");
        io::stdout().flush().unwrap();
    }
}

// Alternative *complete* consumers of the identical compact-front state.
// 0 = plain reverse LF walk (or Plain on columns)
// 1 = Segmented to reusable scratch, then ordinary out-of-place unrle
// 2 = Segmented + verified clean CRC, normal in-place expansion on a hit
// 3 = plain reverse LF walk with out-of-place expansion
#[derive(Default)]
#[allow(dead_code)]
pub(super) struct Other<const MODE: u8> {
    segmented: Segmented,
    plain: bwt::Plain,
    tt: bwt::TVector,
    raw: Vec<u8>,
}

impl<const MODE: u8> InverseBwt for Other<MODE> {
    fn reads_runs(&self) -> bool {
        true
    }

    fn invert(&mut self, l: &[u8], c: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.plain.invert(l, c, p, out);
    }

    fn invert_in_place(&mut self, l: &mut Vec<u8>, c: &[u32; 256], p: u32) -> bool {
        MODE != 0 && self.segmented.invert_in_place(l, c, p)
    }

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        self.segmented.invert_runs(r, n, p, out, k)
    }

    fn invert_and_unrle_runs(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        _runs: &mut Vec<rle::Run>,
        k: Kernels,
    ) -> RunsInvertResult {
        use RunsInvertResult::*;
        let staged = MODE == 1 || MODE == 3;
        let raw = if staged { &mut self.raw } else { &mut *out };
        if MODE == 0 || MODE == 3 {
            if !runs::fill(r, n, &mut self.tt, k) {
                return NotHandled;
            }
            bwt::walk_back(&self.tt, p, raw);
        } else if !self.segmented.invert_runs(r, n, p, raw, k) {
            return NotHandled;
        }
        if staged {
            out.clear();
            if rle::unrle(&self.raw, out, k).is_err() {
                return NotHandled;
            }
            return FinishedCrc(crc::crc32(out, k));
        }
        if MODE == 2 {
            if let Some(c) = crc::try_update_clean_rle1_with(!0, out, k) {
                return FinishedCrc(!c);
            }
        }
        Inverted
    }
}
