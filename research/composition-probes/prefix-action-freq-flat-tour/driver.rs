//! Matched benchmark & verification driver for `prefix-action-freq-flat-tour`.
//! `#![forbid(unsafe_code)]`; identical ordered u64 fold and full-byte verification.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    pooled::decode_pooled_with_reuse,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::{
    fs,
    io::{BufRead, Cursor, Read},
    sync::Arc,
    time::Instant,
};

#[derive(Default)]
struct Delivery {
    bytes: usize,
    blocks: usize,
    sum: u64,
    workers: usize,
    lazy: bool,
    window: u64,
    pool_fallback: bool,
}

impl Delivery {
    #[inline(never)]
    fn feed(&mut self, x: &[u8], check: Option<&[u8]>) {
        let bytes = std::hint::black_box(x);
        if let Some(raw) = check {
            let start = self.bytes % raw.len();
            let mut rem = bytes;
            let mut pos = start;
            while !rem.is_empty() {
                let take = rem.len().min(raw.len() - pos);
                assert!(
                    rem[..take] == raw[pos..pos + take],
                    "byte mismatch at offset {}",
                    self.bytes
                );
                rem = &rem[take..];
                pos = (pos + take) % raw.len();
            }
        }
        self.blocks += 1;
        self.bytes += bytes.len();
        let mut words = bytes.chunks_exact(8);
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

#[derive(Clone)]
struct Source(Arc<Vec<u8>>);
impl AsRef<[u8]> for Source {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

fn read_proc_cpu_ticks() -> (u64, u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/self/stat") else {
        return (0, 0, 0);
    };
    let Some(rparen) = s.rfind(')') else {
        return (0, 0, 0);
    };
    let f: Vec<&str> = s[rparen + 2..].split_whitespace().collect();
    let minflt = f.get(7).and_then(|x| x.parse().ok()).unwrap_or(0);
    let utime = f.get(11).and_then(|x| x.parse().ok()).unwrap_or(0);
    let stime = f.get(12).and_then(|x| x.parse().ok()).unwrap_or(0);
    (utime, stime, minflt)
}

fn read_vmhwm_kib() -> u64 {
    let Ok(s) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn read_main_schedstat() -> (u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0);
    };
    let mut it = s.split_whitespace();
    let r = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let w = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    (r, w)
}

fn run(data: Source, route: &str, check: Option<&[u8]>) -> (Delivery, u64, u64) {
    let k = Kernels::detect();
    let mut d = Delivery::default();
    #[allow(unused_mut)]
    let mut scan_ns = 0u64;
    #[allow(unused_mut)]
    let mut decode_ns = 0u64;

    if route == "seq" {
        let mut scan = Scanner::new(SliceSource(data.as_ref()));
        let mut worker = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        loop {
            #[cfg(diag)]
            let t0 = Instant::now();
            let ev = scan.next(syms).unwrap();
            #[cfg(diag)]
            {
                scan_ns += t0.elapsed().as_nanos() as u64;
            }
            let Event::Block { symbols, .. } = ev else {
                break;
            };
            out.clear();
            #[cfg(diag)]
            let t1 = Instant::now();
            decode_block(&symbols, k, &mut worker, &mut out).unwrap();
            #[cfg(diag)]
            {
                decode_ns += t1.elapsed().as_nanos() as u64;
            }
            d.feed(&out, check);
            syms = symbols.syms;
        }
    } else if let Some(rest) = route.strip_prefix("bz_w") {
        let (w_str, slots_mult) = match rest.split_once("_s") {
            Some((w, sm)) => (w, sm.parse::<usize>().expect("bad slots mult")),
            None => (rest, mibz2::parallel::SLOTS_PER_THREAD),
        };
        let workers: usize = w_str.parse().expect("bad bz workers");
        let input = Cursor::new(data);
        let mut rdr = BzReader::parallel_workers(input, workers, workers * slots_mult, k, true);
        let dec = rdr.parallel_decoder().unwrap();
        d.workers = dec.threads();
        d.lazy = dec.is_lazy();
        d.window = dec.window();
        loop {
            let x = rdr.fill_buf().unwrap();
            if x.is_empty() {
                break;
            }
            d.feed(x, check);
            let n = x.len();
            rdr.consume(n);
        }
    } else if let Some(w_str) = route.strip_prefix("pool_w") {
        let workers: usize = w_str.parse().expect("bad pool workers");
        let mut out = Vec::new();
        let mut pool_fallback = false;
        let res = decode_pooled_with_reuse(data.as_ref(), workers, k, &mut out);
        match res {
            Ok(()) => {
                d.workers = workers;
                d.feed(&out, check);
            }
            Err(_) => {
                pool_fallback = true;
                let mut rdr = BzReader::new(Cursor::new(data.as_ref()));
                out.clear();
                rdr.read_to_end(&mut out).unwrap();
                d.feed(&out, check);
            }
        }
        d.pool_fallback = pool_fallback;
    } else {
        panic!("unknown route: {route}");
    }
    (d, scan_ns, decode_ns)
}

fn parse_arm(name: &str) -> u8 {
    match name {
        "S" | "C" => 0,
        "FT" => 1,
        "PA_MS1" => 2,
        "PA_MS2" => 3,
        "PA_PT" => 4,
        "PA_FB" => 5,
        _ => panic!("unknown arm: {name}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: driver ARM ROUTE BZ2_PATH COPIES [RAW_VERIFY_PATH]");
        std::process::exit(2);
    }
    let arm_name = &args[1];
    let route = &args[2];
    let bz2_path = &args[3];
    let copies: usize = args[4].parse().expect("copies");
    let raw_check = args.get(5).map(|p| fs::read(p).expect("read raw"));

    let one = fs::read(bz2_path).expect("read bz2");
    let mut buf = Vec::with_capacity(one.len() * copies);
    for _ in 0..copies {
        buf.extend_from_slice(&one);
    }
    let data = Source(Arc::new(buf));

    #[cfg(overlay)]
    mibz2::pa_configure(parse_arm(arm_name));
    #[cfg(not(overlay))]
    let _ = parse_arm(arm_name);

    // Warmup pass (1x unless verifying)
    if raw_check.is_none() {
        let _ = run(data.clone(), route, None);
    }

    #[cfg(overlay)]
    mibz2::pa_configure(parse_arm(arm_name));

    let (u0, s0, f0) = read_proc_cpu_ticks();
    let (mr0, mw0) = read_main_schedstat();
    let t0 = Instant::now();
    let (d, scan_ns, decode_ns) = run(data, route, raw_check.as_deref());
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (mr1, mw1) = read_main_schedstat();
    let (u1, s1, f1) = read_proc_cpu_ticks();
    let vmhwm = read_vmhwm_kib();

    #[cfg(overlay)]
    let st = mibz2::pa_stats();
    #[cfg(not(overlay))]
    let st = [0usize; 13];

    #[cfg(diag)]
    let dg = mibz2::pa_diag_stats();
    #[cfg(not(diag))]
    let dg = [0u64; 12];

    println!(
        "arm={} route={} bytes={} blocks={} fold={} wall_ms={:.3} uticks={} sticks={} cpu_ticks={} minflt={} vmhwm_kib={} main_run_ms={:.3} main_wait_ms={:.3} calls={} engaged={} overflows={} tours={} visits={} tour_cap={} tape_cap={} long_cap={} slots_cap={} edges_cap={} fallbacks={} live_max={} live_sum={} scan_ms={:.3} decode_ms={:.3} construct_ms={:.3} induce_ms={:.3} finalize_ms={:.3} wire_ms={:.3} walk_ms={:.3} p1_ms={:.3} p2_ms={:.3} scan_run_ms={:.3} scan_wait_ms={:.3} work_run_ms={:.3} work_wait_ms={:.3} magic_run_ms={:.3} pool_fb={}",
        arm_name,
        route,
        d.bytes,
        d.blocks,
        d.sum,
        wall_ns as f64 / 1e6,
        u1.saturating_sub(u0),
        s1.saturating_sub(s0),
        (u1.saturating_sub(u0)) + (s1.saturating_sub(s0)),
        f1.saturating_sub(f0),
        vmhwm,
        mr1.saturating_sub(mr0) as f64 / 1e6,
        mw1.saturating_sub(mw0) as f64 / 1e6,
        st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7], st[8], st[9], st[10], st[11], st[12],
        scan_ns as f64 / 1e6,
        decode_ns as f64 / 1e6,
        dg[0] as f64 / 1e6,
        dg[1] as f64 / 1e6,
        dg[2] as f64 / 1e6,
        dg[3] as f64 / 1e6,
        dg[4] as f64 / 1e6,
        dg[5] as f64 / 1e6,
        dg[6] as f64 / 1e6,
        dg[7] as f64 / 1e6,
        dg[8] as f64 / 1e6,
        dg[9] as f64 / 1e6,
        dg[10] as f64 / 1e6,
        dg[11] as f64 / 1e6,
        u8::from(d.pool_fallback),
    );
}
