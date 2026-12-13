//! The composed run's driver (`osf-production-port/composed`), `pshl-flat-tour-i9`'s driver plus one
//! switch: an arm whose shim answers `pshl_arm_window() == w > 0` runs the pool through
//! `pooled_inc::decode_pooled_levers` with incremental discovery and a window of `w * workers`
//! (`pshl-memory-relief`'s PI4 at 4, PI2 at 2); 0 is the stock pool, as before.
//!
//! Originally: one driver for every arm of `pshl-flat-tour-i9`. Each arm is the same driver linked
//! against a scratch `mibz2` whose `src/` carries that campaign's overlay; the arm's mode is
//! selected once, before any decode, by the `pshl_arm_configure` shim the builder appends to
//! the scratch `lib.rs` (a no-op on the stock arm). Routes:
//!
//! - `pool_tN`: the whole-block pool, `N` threads in all (`N - 1` workers and the calling
//!   thread delivering), every block's bytes lent to the sink by reference and folded: the
//!   shape of the fully paid PSHL cell (`fully-paid-pool-x4`, 10 threads) on today's decoder;
//! - `seq`: one thread, the stream scanner and `decode_block`, for the single-worker view.
//!
//! Usage: `driver <corpus.bz2> <copies> <route> <passes> [raw]`. With `raw`, one untimed
//! pass compares every delivered byte with `raw` repeated `copies` times and nothing is
//! timed. Without it, `passes` passes run, the first untimed, each later one timed and
//! reported. Every pass prints `pass <i> <wall_ns> <cpu_ticks> <bytes> <blocks> <fold>
//! <fallback>`; the process ends with `hwm_kb <VmHWM>`. A decode error (damaged input)
//! prints `err <error> after <bytes> <fold>` and exits 3, for exact parity with the stock arm.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    pooled::decode_pooled_with_reuse,
    pooled_inc::{decode_pooled_levers, Levers},
    stream::{Event, Scanner, SliceSource},
    Kernels, Scratch,
};
use std::{fs, time::Instant};

struct Fold<'a> {
    bytes: usize,
    blocks: usize,
    sum: u64,
    raw: Option<&'a [u8]>,
}

impl Fold<'_> {
    #[inline(never)]
    fn feed(&mut self, x: &[u8]) {
        let x = std::hint::black_box(x);
        if let Some(raw) = self.raw {
            let mut at = self.bytes % raw.len();
            let mut rest = x;
            while !rest.is_empty() {
                let n = rest.len().min(raw.len() - at);
                assert!(
                    rest[..n] == raw[at..at + n],
                    "byte mismatch at {}",
                    self.bytes
                );
                rest = &rest[n..];
                at = 0;
            }
        }
        self.blocks += 1;
        self.bytes += x.len();
        let mut words = x.chunks_exact(8);
        let mut sum = self.sum;
        for w in &mut words {
            sum = sum.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        for &b in words.remainder() {
            sum = sum.wrapping_add(u64::from(b));
        }
        self.sum = sum;
    }
}

fn cpu_ticks() -> u64 {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    let f: Vec<&str> = s.rsplit_once(')').unwrap().1.split_whitespace().collect();
    f[11].parse::<u64>().unwrap() + f[12].parse::<u64>().unwrap()
}

fn hwm_kb() -> u64 {
    let s = fs::read_to_string("/proc/self/status").unwrap();
    s.lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|r| r.split_whitespace().next())
        .and_then(|v| v.parse().ok())
        .unwrap()
}

/// One decode of `data` on `route`; returns whether the pool fell back to the stream
/// decoder (the pool's chain hands everything it does not accept to `decode_parallel`)
fn decode(data: &[u8], route: &str, f: &mut Fold) -> bool {
    if route == "seq" {
        let k = Kernels::detect();
        let mut scan = Scanner::new(SliceSource(data));
        let mut worker = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        loop {
            let ev = scan.next(syms).unwrap_or_else(|e| {
                println!("err {e:?} after {} {}", f.bytes, f.sum);
                std::process::exit(3);
            });
            let Event::Block { symbols, .. } = ev else {
                break;
            };
            out.clear();
            decode_block(&symbols, k, &mut worker, &mut out).unwrap_or_else(|e| {
                println!("err {e:?} after {} {}", f.bytes, f.sum);
                std::process::exit(3);
            });
            f.feed(&out);
            syms = symbols.syms;
        }
        false
    } else if let Some(t) = route.strip_prefix("pool_t") {
        let threads: usize = t.parse().expect("thread count");
        assert!(threads >= 2, "the pool needs a worker beside the caller");
        let workers = threads - 1;
        let w = mibz2::pshl_arm_window();
        let result = if w > 0 {
            let levers = Levers {
                window: w * workers,
                incremental: true,
            };
            decode_pooled_levers(data, threads, workers, levers, |b| f.feed(b)).map(|s| s.fallback)
        } else {
            decode_pooled_with_reuse(data, threads, workers, false, |b| f.feed(b))
                .map(|s| s.fallback)
        };
        match result {
            Ok(fallback) => fallback,
            Err(e) => {
                // only the damaged-input parity mode reaches here on purpose (passes == 0)
                println!("err {e:?} after {} {}", f.bytes, f.sum);
                std::process::exit(3);
            }
        }
    } else {
        panic!("unknown route {route}");
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    assert!(
        a.len() == 5 || a.len() == 6,
        "usage: driver CORPUS COPIES ROUTE PASSES [RAW]"
    );
    let one = fs::read(&a[1]).expect("corpus");
    let copies: usize = a[2].parse().unwrap();
    let route = a[3].as_str();
    let passes: usize = a[4].parse().unwrap();
    let mut data = Vec::with_capacity(one.len() * copies);
    for _ in 0..copies {
        data.extend_from_slice(&one);
    }
    drop(one);
    mibz2::pshl_arm_configure();
    let raw = a.get(5).map(|p| fs::read(p).expect("raw"));
    if let Some(raw) = raw.as_deref() {
        let mut f = Fold {
            bytes: 0,
            blocks: 0,
            sum: 0,
            raw: Some(raw),
        };
        let fb = decode(&data, route, &mut f);
        assert_eq!(f.bytes, raw.len() * copies, "length");
        println!(
            "pass 0 0 0 {} {} {} {}",
            f.bytes,
            f.blocks,
            f.sum,
            u8::from(fb)
        );
    } else {
        for i in 0..passes {
            let mut f = Fold {
                bytes: 0,
                blocks: 0,
                sum: 0,
                raw: None,
            };
            let c0 = cpu_ticks();
            let t0 = Instant::now();
            let fb = decode(&data, route, &mut f);
            let ns = t0.elapsed().as_nanos();
            let c1 = cpu_ticks();
            println!(
                "pass {i} {ns} {} {} {} {} {}",
                c1 - c0,
                f.bytes,
                f.blocks,
                f.sum,
                u8::from(fb)
            );
        }
    }
    println!("hwm_kb {}", hwm_kb());
}
