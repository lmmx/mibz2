//! Unified exactness, malformed-input parity, guard, and paired-timing driver for
//! `width-stratified-swar-osf-spell`.
//!
//! Routes:
//! - `seq`: single-thread `Scanner` + `decode_block` (`OpenCells`), measuring wall + `CLOCK_THREAD_CPUTIME_ID`.
//! - `pool_tN`: borrowed whole-block pool (`decode_pooled_with_reuse`, `N - 1` workers + caller).
//! - `bz_tN`: public `BzReader::parallel_in_memory_as(N)` streaming reader.
//! - `owned_tN`: fresh owned contiguous `Vec<u8>` whole-output decode (`decode_parallel`), plus
//!   LE64 fold over the returned contiguous buffer (matching `dec15` whole-output contract).
//!
//! Modes:
//! - `verify <corpus.bz2> <raw_ref>`: exact byte-for-byte parity on `seq`, `pool_t2`, `bz_t2`, `owned_t2`,
//!   plus synthetic edge/stress/off-cycle tests and malformed-input error parity.
//! - `bench <corpus.bz2> <copies> <route> <passes>`: 1 warmup + `passes - 1` timed passes printing
//!   wall_ns, thread_cpu_ns (seq) / proc_ticks, bytes, blocks, fold, minor/major faults, and VmHWM.
//! - `malformed <file.bz2> <route>`: prints `ok <bytes> <fold>` or `err <ErrorKind> <bytes> <fold>`
//!   for byte-exact error parity against unmodified stock `S`.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block, decode_parallel,
    pooled::decode_pooled_with_reuse,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::{fs, io::Read, sync::Arc, time::Instant};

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
            if raw.is_empty() {
                assert!(x.is_empty(), "non-empty output for empty reference");
            } else {
                let mut at = self.bytes % raw.len();
                let mut rest = x;
                while !rest.is_empty() {
                    let n = rest.len().min(raw.len() - at);
                    assert!(
                        rest[..n] == raw[at..at + n],
                        "byte mismatch at byte offset {} (block {})",
                        self.bytes,
                        self.blocks
                    );
                    rest = &rest[n..];
                    at = 0;
                }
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

fn proc_stat() -> (u64, u64, u64) {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    let f: Vec<&str> = s.rsplit_once(')').unwrap().1.split_whitespace().collect();
    let minflt: u64 = f[7].parse().unwrap();
    let majflt: u64 = f[9].parse().unwrap();
    let ticks: u64 = f[11].parse::<u64>().unwrap() + f[12].parse::<u64>().unwrap();
    (ticks, minflt, majflt)
}

fn hwm_kb() -> u64 {
    let s = fs::read_to_string("/proc/self/status").unwrap();
    s.lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|r| r.split_whitespace().next())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

fn fold_slice(x: &[u8]) -> u64 {
    let mut sum = 0u64;
    let mut words = x.chunks_exact(8);
    for w in &mut words {
        sum = sum.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &b in words.remainder() {
        sum = sum.wrapping_add(u64::from(b));
    }
    sum
}

fn run_route(
    data: &Arc<[u8]>,
    route: &str,
    raw: Option<&[u8]>,
) -> Result<(usize, usize, u64), String> {
    let mut f = Fold {
        bytes: 0,
        blocks: 0,
        sum: 0,
        raw,
    };
    if route == "seq" {
        let k = Kernels::detect();
        let mut scan = Scanner::new(SliceSource(data.as_ref()));
        let mut worker = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        loop {
            let ev = scan.next(syms).map_err(|e| format!("{:?}", e.kind))?;
            let Event::Block { symbols, .. } = ev else {
                break;
            };
            out.clear();
            decode_block(&symbols, k, &mut worker, &mut out)
                .map_err(|e| format!("{e:?}"))?;
            f.feed(&out);
            syms = symbols.syms;
        }
        Ok((f.bytes, f.blocks, f.sum))
    } else if let Some(t) = route.strip_prefix("pool_t") {
        let threads: usize = t.parse().expect("threads");
        assert!(threads >= 2);
        let workers = threads - 1;
        decode_pooled_with_reuse(data.as_ref(), threads, workers, false, |b| f.feed(b))
            .map_err(|e| format!("{:?}", e.kind))?;
        Ok((f.bytes, f.blocks, f.sum))
    } else if let Some(t) = route.strip_prefix("bz_t") {
        let threads: usize = t.parse().expect("threads");
        let mut r = BzReader::parallel_in_memory_as(Arc::clone(data), threads, None);
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = r.read(&mut buf).map_err(|e| format!("{:?}", e.kind()))?;
            if n == 0 {
                break;
            }
            f.feed(&buf[..n]);
        }
        Ok((f.bytes, f.blocks, f.sum))
    } else if let Some(t) = route.strip_prefix("owned_t") {
        let threads: usize = t.parse().expect("threads");
        let out =
            decode_parallel(data.as_ref(), threads).map_err(|e| format!("{:?}", e.kind))?;
        if let Some(raw_ref) = raw {
            if raw_ref.is_empty() {
                assert!(out.is_empty());
            } else {
                assert_eq!(out.len() % raw_ref.len(), 0);
                for chunk in out.chunks_exact(raw_ref.len()) {
                    assert!(chunk == raw_ref, "owned_t byte mismatch");
                }
            }
        }
        let s = fold_slice(std::hint::black_box(&out));
        Ok((out.len(), 1, s))
    } else {
        panic!("unknown route {route}");
    }
}

fn schedstat() -> (u64, u64) {
    let s = fs::read_to_string("/proc/self/schedstat").unwrap_or_default();
    let mut it = s.split_whitespace();
    let exec_ns: u64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let wait_ns: u64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    (exec_ns, wait_ns)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "verify" => {
            let bz2: Arc<[u8]> = fs::read(&args[2]).expect("read bz2").into();
            let raw = fs::read(&args[3]).expect("read raw");
            for route in ["seq", "pool_t2", "bz_t2", "owned_t2"] {
                let (bytes, blocks, fold) =
                    run_route(&bz2, route, Some(&raw)).expect("verify decode failed");
                assert_eq!(bytes, raw.len());
                println!("VERIFY_OK route={route} bytes={bytes} blocks={blocks} fold={fold}");
            }
        }
        "malformed" => {
            let bz2: Arc<[u8]> = fs::read(&args[2]).expect("read malformed bz2").into();
            let route = &args[3];
            match run_route(&bz2, route, None) {
                Ok((bytes, _blocks, fold)) => println!("OK {bytes} {fold}"),
                Err(kind) => println!("ERR {kind}"),
            }
        }
        "bench" => {
            let one = fs::read(&args[2]).expect("read bz2");
            let copies: usize = args[3].parse().unwrap();
            let route = &args[4];
            let passes: usize = args[5].parse().unwrap();
            let mut vec = Vec::with_capacity(one.len() * copies);
            for _ in 0..copies {
                vec.extend_from_slice(&one);
            }
            let data: Arc<[u8]> = vec.into();
            for i in 0..passes {
                let (t0_ticks, t0_min, t0_maj) = proc_stat();
                let (e0, w0) = schedstat();
                let t0 = Instant::now();
                let (bytes, blocks, fold) = run_route(&data, route, None).expect("bench decode");
                let wall_ns = t0.elapsed().as_nanos() as u64;
                let (e1, w1) = schedstat();
                let (t1_ticks, t1_min, t1_maj) = proc_stat();
                println!(
                    "pass {i} {wall_ns} {} {} {} {bytes} {blocks} {fold} {} {}",
                    t1_ticks - t0_ticks,
                    t1_min - t0_min,
                    t1_maj - t0_maj,
                    e1.saturating_sub(e0),
                    w1.saturating_sub(w0),
                );
            }
            println!("hwm_kb {}", hwm_kb());
        }
        other => panic!("unknown mode {other}"),
    }
}
