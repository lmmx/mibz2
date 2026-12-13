//! Matched driver for Action64 + RegFlat7 + MacroWindow across seq, BzReader, and decode_pooled.
//! Strictly `#![forbid(unsafe_code)]`; identical ordered u64 fold and full-byte parity checks.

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
                "byte mismatch at offset {}",
                self.bytes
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
    (d, scan_ns, decode_ns)
}

fn configure(mode: &str) {
    #[cfg(overlay)]
    {
        use mibz2::mw_consts::*;
        let (dict, walk) = match mode {
            "C" => (DICT_STOCK, WALK_LANES),
            "FT" => (DICT_FLAT, WALK_TOUR),
            "T" => (DICT_STOCK, WALK_TOUR),
            "SA_L" => (DICT_STOCK_A64, WALK_LANES),
            "R0_L" => (DICT_REGFLAT0, WALK_LANES),
            "R1_L" => (DICT_REGFLAT1, WALK_LANES),
            "S_MW1024" => (DICT_STOCK, WALK_MW1024),
            "S_MW2048" => (DICT_STOCK, WALK_MW2048),
            "R0_MW512" => (DICT_REGFLAT0, WALK_MW512),
            "R0_MW1024" => (DICT_REGFLAT0, WALK_MW1024),
            "R0_MW2048" => (DICT_REGFLAT0, WALK_MW2048),
            "R0_MW4096" => (DICT_REGFLAT0, WALK_MW4096),
            "R0_MW1024A32" => (DICT_REGFLAT0, WALK_MW1024_A32),
            "R0_MW2048A32" => (DICT_REGFLAT0, WALK_MW2048_A32),
            "R0_MW1024S2K" => (DICT_REGFLAT0, WALK_MW1024_A32_S2K),
            "R1_MW512" => (DICT_REGFLAT1, WALK_MW512),
            "R1_MW1024" => (DICT_REGFLAT1, WALK_MW1024),
            "R1_MW2048" => (DICT_REGFLAT1, WALK_MW2048),
            "R1_MW4096" => (DICT_REGFLAT1, WALK_MW4096),
            "R1_MW1024A32" => (DICT_REGFLAT1, WALK_MW1024_A32),
            "R1_MW2048A32" => (DICT_REGFLAT1, WALK_MW2048_A32),
            "R1_MW1024S2K" => (DICT_REGFLAT1, WALK_MW1024_A32_S2K),
            "R0_T" => (DICT_REGFLAT0, WALK_TOUR),
            "R1_T" => (DICT_REGFLAT1, WALK_TOUR),
            "SA_T" => (DICT_STOCK_A64, WALK_TOUR),
            _ => panic!("bad overlay mode: {mode}"),
        };
        mibz2::mw_configure(dict, walk);
    }
    #[cfg(not(overlay))]
    assert_eq!(mode, "U", "stock binary only accepts mode U");
}

fn proc_stat() -> (u64, u64) {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<&str> = s.rsplit_once(')').unwrap().1.split_whitespace().collect();
    let minflt: u64 = fields[7].parse().unwrap();
    let ticks: u64 = fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
    (ticks, minflt)
}

fn thread_schedstat() -> (u64, u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let slices = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (run, wait, slices)
}

fn proc_status() -> (usize, u64, u64) {
    let s = fs::read_to_string("/proc/self/status").unwrap();
    let mut hwm = 0usize;
    let mut vcsw = 0u64;
    let mut nivcsw = 0u64;
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            hwm = rest.split_whitespace().next().unwrap().parse().unwrap();
        } else if let Some(rest) = line.strip_prefix("voluntary_ctxt_switches:") {
            vcsw = rest.split_whitespace().next().unwrap().parse().unwrap();
        } else if let Some(rest) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
            nivcsw = rest.split_whitespace().next().unwrap().parse().unwrap();
        }
    }
    (hwm, vcsw, nivcsw)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = &args[1];
    let route = &args[2];
    let bz2_path = &args[3];
    let copies: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(4);
    let verify_path = args.get(5);

    configure(mode);
    let mut f = fs::File::open(bz2_path).unwrap();
    let mut single = Vec::new();
    f.read_to_end(&mut single).unwrap();
    let mut packed = Vec::with_capacity(single.len() * copies);
    for _ in 0..copies {
        packed.extend_from_slice(&single);
    }
    drop(single);
    let data = Source(Arc::new(packed));

    if let Some(raw_path) = verify_path {
        let raw = fs::read(raw_path).unwrap();
        let (d, _, _) = run(data, route, Some(&raw));
        #[cfg(overlay)]
        let st = mibz2::mw_stats();
        #[cfg(not(overlay))]
        let st = [0usize; 13];
        #[cfg(census)]
        let cen = mibz2::mw_census_stats();
        #[cfg(not(census))]
        let cen = [0u64; 12];
        println!(
            "VERIFY mode={mode} route={route} bytes={} blocks={} fold={} workers={} lazy={} window={} fallback={} calls={} regflat={} overflows={} tours={} mw={} lanes={} walk_fb={} visits={} peak_walk={} peak_spell={} peak_scratch={} peak_dict={} peak_edges={} c1={} c2_7={} c8_16={} c17p={} v1={} v2_7={} v8_16={} v17p={} b1={} b2_7={} b8_16={} b17p={}",
            d.bytes, d.blocks, d.sum, d.workers, d.lazy, d.window, d.pool_fallback,
            st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7],
            st[8], st[9], st[10], st[11], st[12],
            cen[0], cen[1], cen[2], cen[3], cen[4], cen[5], cen[6], cen[7],
            cen[8], cen[9], cen[10], cen[11],
        );
        return;
    }

    // Warm pass (untimed, resets counters afterwards)
    let (warm, _, _) = run(data.clone(), route, None);
    configure(mode);

    let (ticks0, minflt0) = proc_stat();
    let (mrun0, mwait0, mslices0) = thread_schedstat();
    let (_, vcsw0, nivcsw0) = proc_status();
    let t0 = Instant::now();
    let (timed, scan_ns, decode_ns) = run(data, route, None);
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (ticks1, minflt1) = proc_stat();
    let (mrun1, mwait1, mslices1) = thread_schedstat();
    let (hwm_kib, vcsw1, nivcsw1) = proc_status();

    assert_eq!(warm, timed, "warm vs timed delivery mismatch");

    #[cfg(overlay)]
    let st = mibz2::mw_stats();
    #[cfg(not(overlay))]
    let st = [0usize; 13];

    #[cfg(diag)]
    let dg = mibz2::mw_diag_stats();
    #[cfg(not(diag))]
    let dg = [0u64; 19];

    println!(
        "RUN mode={mode} route={route} wall_ns={wall_ns} ticks={} minflt={} hwm_kib={hwm_kib} vcsw={} nivcsw={} main_run_ns={} main_wait_ns={} main_slices={} bytes={} blocks={} fold={} workers={} lazy={} window={} fallback={} calls={} regflat={} overflows={} tours={} mw={} lanes={} walk_fb={} visits={} peak_walk={} peak_spell={} peak_scratch={} peak_dict={} peak_edges={} scan_ns={scan_ns} decode_ns={decode_ns} p1_ns={} ind_ns={} wire_ns={} walk_ns={} sc_run={} sc_wait={} sc_sl={} wk_run={} wk_wait={} wk_sl={} mg_run={} mg_wait={} mg_sl={} max_codes={} sum_codes={} max_spell={} sum_spell={} max_scratch={} sum_scratch={}",
        ticks1 - ticks0,
        minflt1 - minflt0,
        vcsw1 - vcsw0,
        nivcsw1 - nivcsw0,
        mrun1 - mrun0,
        mwait1 - mwait0,
        mslices1 - mslices0,
        timed.bytes,
        timed.blocks,
        timed.sum,
        timed.workers,
        timed.lazy,
        timed.window,
        timed.pool_fallback,
        st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7],
        st[8], st[9], st[10], st[11], st[12],
        dg[0], dg[1], dg[2], dg[3],
        dg[4], dg[5], dg[6], dg[7], dg[8], dg[9], dg[10], dg[11], dg[12],
        dg[13], dg[14], dg[15], dg[16], dg[17], dg[18],
    );
}
