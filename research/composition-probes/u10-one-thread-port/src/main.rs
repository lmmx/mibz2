//! One-thread port candidates for U10's shipped-side advantage: `OpenCells` at one thread with
//! the blocks it refuses or would refuse sent to `Cells` instead of `Segmented`.
//!
//! `run <arm> <corpus> [--out]`: read the corpus whole, decode it on the calling thread, print
//! `arm bytes wall_ns fnv64 vmhwm_kib` (with `--out`, the decoded bytes go to stdout instead and
//! the line to stderr, for SHA-256 parity). `census <corpus>`: one line a block with its symbol
//! share, record share and each routed arm's route. `arms`: list arms.
#![forbid(unsafe_code)]

use mibz2::block::Symbols;
use mibz2::bwt::{Cells, InverseBwt, OpenCells};
use mibz2::runs::Runs;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, BzReader, Kernels, Scratch};
use std::cell::Cell;
use std::io::{Read, Write};
use std::time::Instant;

thread_local! {
    /// The symbol pre-route's verdict for the block about to be decoded (set by the driver
    /// from the block's symbols before `decode_block`; read by `Routed::invert_runs`).
    static SYM_OPEN: Cell<bool> = const { Cell::new(true) };
}

/// `OpenCells`' own record-count admission range: `1/64 <= r/n < 0.21` (`open.rs` `cap`).
fn open_records(records: usize, n: usize) -> bool {
    n > 0 && n <= 900_000 && records * 64 >= n && records * 100 < n * 21
}

/// #2483's fast header rule on the block's exact symbol count: a block whose MTF/RLE2 symbols
/// are at least 32% of its bound goes to `Cells` without touching the open kernel.
fn sym_open(b: &Symbols) -> bool {
    b.syms.len() * 100 < b.max_len * 32
}

/// An exact copy of `open.rs`' `within_cap` with `LIMIT = 16` and `Cap::dense(n)`
/// (`m <= min(256_000, 0.27 * n)`, `strips <= 16_384`): whether the open kernel's pre-scan
/// would keep the block
fn within_dense_cap(records: &[u16], p: u32, n: usize) -> bool {
    let cap_m = 256_000u32.min((n as u64 * 27 / 100) as u32);
    let cap_strips = 16_384usize;
    let limit = 16u32;
    let (mut pos, mut m, mut ns) = (0u32, 0u32, 0usize);
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        let c = rec >> 8;
        let mut width = u32::from(rec & 0xFF);
        i += 1;
        while i < records.len() && (records[i] >> 8) == c {
            width += u32::from(records[i] & 0xFF);
            i += 1;
        }
        if width <= limit {
            m += width;
        } else if p.wrapping_sub(pos) >= width {
            ns += 1;
        } else {
            m += 1;
            ns += usize::from(pos < p) + usize::from(p + 1 < pos + width);
        }
        if m > cap_m || ns > cap_strips {
            return false;
        }
        pos += width;
    }
    true
}

/// `OpenCells`' pre-scanned band: `0.15 <= r/n < 0.21` (outside `lazy_counts_admit`)
fn prescanned_band(records: usize, n: usize) -> bool {
    records * 20 >= n * 3 && records * 100 < n * 21
}

/// `OpenCells` on blocks routed to it (its own `Segmented` fallback on the rest of its
/// refusals), `Cells` on every other run-route block and on the column route.
/// `REC`: route by `OpenCells`' record range; `SYM`: also by the symbol pre-route.
#[derive(Default)]
struct Routed<const REC: bool, const SYM: bool, const WC: bool = false> {
    open: OpenCells,
    cells: Cells,
}

impl<const REC: bool, const SYM: bool, const WC: bool> InverseBwt for Routed<REC, SYM, WC> {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], p: u32, out: &mut Vec<u8>) {
        self.cells.invert(ll, counts, p, out)
    }
    fn invert_in_place(&mut self, ll: &mut Vec<u8>, counts: &[u32; 256], p: u32) -> bool {
        self.cells.invert_in_place(ll, counts, p)
    }
    fn reads_runs(&self) -> bool {
        true
    }
    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        let to_open =
            (!REC || open_records(r.records().len(), n)) && (!SYM || SYM_OPEN.with(Cell::get));
        let to_open = to_open
            && !(WC
                && prescanned_band(r.records().len(), n)
                && !within_dense_cap(r.records(), p, n));
        if to_open {
            self.open.invert_runs(r, n, p, out, k)
        } else {
            self.cells.invert_runs(r, n, p, out, k)
        }
    }
}

const ARMS: &[&str] = &[
    "ship_reader",
    "ship_cells",
    "ship_open",
    "R_rec",
    "R_sym",
    "R_rec_sym",
    "R_rec_sym_wc",
];

fn ship_blocks<I: InverseBwt>(data: &[u8], hint: bool, mut sink: impl FnMut(&[u8])) -> u64 {
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(data));
    let mut s = Scratch::<I>::default();
    let mut out = Vec::new();
    let mut syms = Vec::new();
    let mut total = 0u64;
    loop {
        match sc.next(syms).expect("scan") {
            Event::Block { symbols, .. } => {
                if hint {
                    SYM_OPEN.with(|c| c.set(sym_open(&symbols)));
                }
                out.clear();
                decode_block(&symbols, k, &mut s, &mut out).expect("block");
                total += out.len() as u64;
                sink(&out);
                syms = symbols.syms;
            }
            Event::Done => return total,
        }
    }
}

fn census(data: &[u8]) {
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(data));
    let mut runs = Runs::default();
    let mut syms = Vec::new();
    println!("blk\tmax_len\tsyms\tsym_pm\ttakes_runs\tn\trecords\trec_pm\tR_rec\tR_sym\tR_rec_sym");
    let mut i = 0usize;
    loop {
        match sc.next(syms).expect("scan") {
            Event::Block { symbols: b, .. } => {
                let tr = mibz2::runs::takes_runs(&b);
                let so = sym_open(&b);
                let (n, recs) = if tr {
                    let n = mibz2::runs::front(&b, &mut runs, k).expect("front");
                    (n, runs.records().len())
                } else {
                    (0, 0)
                };
                let ro = tr && open_records(recs, n);
                let route = |open: bool| {
                    if !tr {
                        "column"
                    } else if open {
                        "open"
                    } else {
                        "cells"
                    }
                };
                println!(
                    "{i}\t{}\t{}\t{}\t{tr}\t{n}\t{recs}\t{}\t{}\t{}\t{}",
                    b.max_len,
                    b.syms.len(),
                    b.syms.len() * 1000 / b.max_len,
                    if n > 0 { recs * 1000 / n } else { 0 },
                    route(ro),
                    route(so),
                    route(ro && so),
                );
                i += 1;
                syms = b.syms;
            }
            Event::Done => return,
        }
    }
}

fn vmhwm_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok()))
        })
        .unwrap_or(0)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("arms") => {
            for n in ARMS {
                println!("{n}");
            }
            return;
        }
        Some("census") => {
            census(&std::fs::read(&a[2]).expect("corpus"));
            return;
        }
        _ => {}
    }
    assert!(
        a.len() >= 4 && a[1] == "run",
        "usage: run <arm> <corpus> [--out] | census <corpus> | arms"
    );
    let arm = a[2].as_str();
    let to_out = a.iter().any(|x| x == "--out");
    let stdout = std::io::stdout();
    let mut o = stdout.lock();
    let (mut h, mut len) = (0xcbf29ce484222325u64, 0u64);
    let mut sink = |s: &[u8]| {
        if to_out {
            o.write_all(s).expect("stdout");
        } else {
            let mut it = s.chunks_exact(8);
            for c in &mut it {
                h = (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x100000001b3);
            }
            for &b in it.remainder() {
                h = (h ^ b as u64).wrapping_mul(0x100000001b3);
            }
        }
        len += s.len() as u64;
    };
    let t0 = Instant::now();
    let data = std::fs::read(&a[3]).expect("corpus");
    let bytes = match arm {
        "ship_reader" => {
            let mut r = BzReader::new(&data[..]);
            let mut buf = vec![0u8; 256 * 1024];
            let mut t = 0u64;
            loop {
                let n = r.read(&mut buf).expect("read");
                if n == 0 {
                    break t;
                }
                t += n as u64;
                sink(&buf[..n]);
            }
        }
        "ship_cells" => ship_blocks::<Cells>(&data, false, &mut sink),
        "ship_open" => ship_blocks::<OpenCells>(&data, false, &mut sink),
        "R_rec" => ship_blocks::<Routed<true, false>>(&data, false, &mut sink),
        "R_sym" => ship_blocks::<Routed<false, true>>(&data, true, &mut sink),
        "R_rec_sym" => ship_blocks::<Routed<true, true>>(&data, true, &mut sink),
        "R_rec_sym_wc" => ship_blocks::<Routed<true, true, true>>(&data, true, &mut sink),
        p => panic!("unknown arm {p}"),
    };
    let wall = t0.elapsed().as_nanos();
    drop(sink);
    let line = format!("{arm} {bytes} {wall} {h:016x} {}", vmhwm_kib());
    if to_out {
        eprintln!("{line}");
    } else {
        println!("{line}");
    }
}
