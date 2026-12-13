//! Monomorphized arm driver for `affix-flat-direct-chunk-nostitch`.
//! Supports `seq`, `bz_w1..w8`, and `pool_w1..w3`, measuring wall time, `/proc/self/stat` CPU
//! ticks, `/proc/thread-self/schedstat` ns (on `seq`), `VmHWM` peak RSS, and optional census/diag.
//! `#![forbid(unsafe_code)]`.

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
    io::{BufRead, Cursor},
    sync::Arc,
    time::Instant,
};

#[derive(Default, PartialEq, Debug)]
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
            assert!(
                bytes == &raw[start..start + bytes.len()],
                "byte mismatch at offset {} (block {})",
                self.bytes,
                self.blocks
            );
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

fn read_proc_cpu_ticks() -> u64 {
    let Ok(s) = fs::read_to_string("/proc/self/stat") else {
        return 0;
    };
    let Some(pos) = s.rfind(')') else {
        return 0;
    };
    let fields: Vec<&str> = s[pos + 2..].split_whitespace().collect();
    let utime: u64 = fields.get(11).and_then(|x| x.parse().ok()).unwrap_or(0);
    let stime: u64 = fields.get(12).and_then(|x| x.parse().ok()).unwrap_or(0);
    utime + stime
}

fn read_thread_schedstat() -> (u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (run, wait)
}

fn read_vmhwm_kib() -> u64 {
    let Ok(s) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(num) = rest.split_whitespace().next() {
                return num.parse().unwrap_or(0);
            }
        }
    }
    0
}

fn read_minflt() -> u64 {
    let Ok(s) = fs::read_to_string("/proc/self/stat") else {
        return 0;
    };
    let Some(pos) = s.rfind(')') else {
        return 0;
    };
    let fields: Vec<&str> = s[pos + 2..].split_whitespace().collect();
    fields.get(7).and_then(|x| x.parse().ok()).unwrap_or(0)
}

fn run(data: Source, route: &str, check: Option<&[u8]>) -> Delivery {
    let k = Kernels::detect();
    let mut d = Delivery::default();
    if route == "seq" {
        let mut scan = Scanner::new(SliceSource(data.as_ref()));
        let mut worker = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        loop {
            let ev = scan.next(syms).unwrap();
            let Event::Block { symbols, .. } = ev else {
                break;
            };
            out.clear();
            decode_block(&symbols, k, &mut worker, &mut out).unwrap();
            d.feed(&out, check);
            syms = symbols.syms;
        }
    } else if let Some(w_str) = route.strip_prefix("bz_w") {
        let workers: usize = w_str.parse().expect("bad bz worker count");
        let input = Cursor::new(data);
        let mut rdr = BzReader::parallel_workers(
            input,
            workers,
            workers * mibz2::parallel::SLOTS_PER_THREAD,
            k,
            true,
        );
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
        let workers: usize = w_str.parse().expect("bad pool worker count");
        d.workers = workers;
        d.lazy = true;
        d.window = (workers * 4) as u64;
        let reuse = decode_pooled_with_reuse(data.as_ref(), workers + 1, workers, false, |blk| {
            d.feed(blk, check);
        })
        .unwrap();
        d.pool_fallback = reuse.fallback;
    } else {
        panic!("unknown route: {route}");
    }
    d
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: driver <bz2_path> <copies> <route> [--verify <raw_path>] [--warmup <n>] [--census]");
        std::process::exit(2);
    }
    let bz2_path = &args[1];
    let copies: usize = args[2].parse().expect("bad copies");
    let route = &args[3];

    let mut raw_path: Option<String> = None;
    let mut warmup: usize = 1;
    let mut print_census = false;
    let mut i = 4;
    while i < args.len() {
        match args[i].as_str() {
            "--verify" => {
                raw_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--warmup" => {
                warmup = args[i + 1].parse().expect("bad warmup");
                i += 2;
            }
            "--census" => {
                print_census = true;
                i += 1;
            }
            other => panic!("unknown arg: {other}"),
        }
    }

    let one = fs::read(bz2_path).expect("read bz2");
    let mut multi = Vec::with_capacity(one.len() * copies);
    for _ in 0..copies {
        multi.extend_from_slice(&one);
    }
    let data = Source(Arc::new(multi));
    let raw = raw_path.map(|p| fs::read(p).expect("read raw"));

    #[cfg(ft_ref_arm)]
    mibz2::factorial_configure(true, true);

    for _ in 0..warmup {
        let d = run(data.clone(), route, raw.as_deref());
        assert!(d.bytes > 0);
    }

    #[cfg(overlay_stats)]
    {
        mibz2::open::endpoint::affix_flat::reset_census();
        mibz2::open::endpoint::compact_flat::reset_census();
        mibz2::open::direct_slice::reset_stats();
    }

    let t0 = Instant::now();
    let ticks0 = read_proc_cpu_ticks();
    let flt0 = read_minflt();
    let sched0 = read_thread_schedstat();

    let d = run(data, route, raw.as_deref());

    let sched1 = read_thread_schedstat();
    let flt1 = read_minflt();
    let ticks1 = read_proc_cpu_ticks();
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let hwm_kib = read_vmhwm_kib();

    println!(
        "RESULT route={} bytes={} blocks={} fold={} wall_ms={:.3} cpu_ticks={} main_run_ms={:.3} main_wait_ms={:.3} vmhwm_kib={} minflt={} pool_fallback={}",
        route,
        d.bytes,
        d.blocks,
        d.sum,
        wall_ns as f64 / 1e6,
        ticks1.saturating_sub(ticks0),
        sched1.0.saturating_sub(sched0.0) as f64 / 1e6,
        sched1.1.saturating_sub(sched0.1) as f64 / 1e6,
        hwm_kib,
        flt1.saturating_sub(flt0),
        d.pool_fallback,
    );

    if print_census {
        #[cfg(overlay_stats)]
        {
            let ac = mibz2::open::endpoint::affix_flat::census_snapshot();
            let cf = mibz2::open::endpoint::compact_flat::census_snapshot();
            let ds = mibz2::open::direct_slice::stats();
            println!(
                "AFFIX_CENSUS blocks={} short_joins={} short_to_long={} affix_hits={} long_spills={} long_base_bands={} long_base_dedup_hits={} long_code_dedup_hits={} short_bands={} short_dedup_hits={} sum_temp_b={} max_temp_b={} sum_final_b={} max_final_b={} sum_codes={} max_codes={} overflows={}",
                ac[0], ac[1], ac[2], ac[3], ac[4], ac[5], ac[6], ac[7], ac[8], ac[9],
                ac[10], ac[11], ac[12], ac[13], ac[14], ac[15], ac[16]
            );
            println!(
                "CF_CENSUS blocks={} overflows={} sum_stop={} max_stop={} sum_spelling={} max_spelling={} sum_codes={} max_codes={} long_bands={} long_hits={} short_bands={} short_hits={}",
                cf[0], cf[1], cf[2], cf[3], cf[4], cf[5], cf[6], cf[7], cf[8], cf[9], cf[10], cf[11]
            );
            println!(
                "DS_STATS tours={} visits={} spans={} peak_stage_cap={} peak_slack={} rle_straddles={} fallbacks={}",
                ds[0], ds[1], ds[2], ds[3], ds[4], ds[5], ds[6]
            );
        }
    }
}
