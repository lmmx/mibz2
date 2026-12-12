//! Unified verification, timed benchmark, and per-thread diagnostic driver.
//! Zero unsafe code. Uses /proc/self/{stat,status,schedstat} for exact telemetry.
#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block, pooled,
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
}

impl Delivery {
    #[inline(never)]
    fn feed(&mut self, x: &[u8], check: Option<&[u8]>) {
        let bytes = std::hint::black_box(x);
        if let Some(raw) = check {
            let start = self.bytes % raw.len();
            assert_eq!(
                bytes,
                &raw[start..start + bytes.len()],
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

fn run_route(
    data: Source,
    route: &str,
    slots_override: Option<usize>,
    check: Option<&[u8]>,
) -> Delivery {
    let k = Kernels::detect();
    let mut d = Delivery::default();
    if route == "seq" {
        let mut scan = Scanner::new(SliceSource(data.as_ref()));
        let mut worker = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        while let Event::Block { symbols, .. } = scan.next(syms).unwrap() {
            out.clear();
            decode_block(&symbols, k, &mut worker, &mut out).unwrap();
            d.feed(&out, check);
            syms = symbols.syms;
        }
    } else if let Some(rest) = route.strip_prefix("bz_w") {
        let w: usize = rest.parse().expect("worker count");
        let slots = slots_override.unwrap_or(w * mibz2::parallel::SLOTS_PER_THREAD);
        let input = Cursor::new(data);
        let mut rdr = BzReader::parallel_workers(input, w, slots, k, true);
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
    } else if let Some(rest) = route.strip_prefix("bz_d") {
        let t: usize = rest.parse().expect("thread count");
        let input = Cursor::new(data);
        let mut rdr = match slots_override {
            Some(slots) => BzReader::parallel_with(input, t, slots, k),
            None => BzReader::parallel(input, t),
        };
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
    } else if let Some(rest) = route.strip_prefix("pool_w") {
        let w: usize = rest.parse().expect("pool worker count");
        d.workers = w;
        d.lazy = true;
        d.window = (4 * w) as u64;
        pooled::decode_pooled_with(data.as_ref(), w + 1, w, |b| d.feed(b, check)).unwrap();
    } else {
        panic!("unknown route: {route}");
    }
    d
}

fn configure_mode(mode: &str) {
    #[cfg(overlay)]
    {
        #[cfg(flat_mode)]
        {
            assert!(
                mode == "F" || mode == "FT",
                "flat binary accepts F or FT, got {mode}"
            );
            mibz2::configure(mode == "FT");
        }
        #[cfg(not(flat_mode))]
        {
            assert!(
                mode == "C" || mode == "T",
                "expr binary accepts C or T, got {mode}"
            );
            mibz2::configure(mode == "T");
        }
    }
    #[cfg(not(overlay))]
    {
        assert_eq!(mode, "S", "stock binary accepts S, got {mode}");
    }
}

fn get_stats() -> [usize; 5] {
    #[cfg(overlay)]
    {
        mibz2::stats()
    }
    #[cfg(not(overlay))]
    {
        [0; 5]
    }
}

#[derive(Default, Clone, Copy)]
struct ProcSnap {
    utime: u64,
    stime: u64,
    minflt: u64,
    exec_ns: u64,
    run_delay_ns: u64,
    pcount: u64,
    nvcsw: u64,
    nivcsw: u64,
    hwm_kib: usize,
}

fn snap() -> ProcSnap {
    let mut s = ProcSnap::default();
    if let Ok(stat) = fs::read_to_string("/proc/self/stat") {
        if let Some((_, rest)) = stat.rsplit_once(')') {
            let fields: Vec<&str> = rest.split_whitespace().collect();
            // After comm+space: index 0 is state (field 3), so minflt(10)=7, utime(14)=11, stime(15)=12
            if fields.len() > 12 {
                s.minflt = fields[7].parse().unwrap_or(0);
                s.utime = fields[11].parse().unwrap_or(0);
                s.stime = fields[12].parse().unwrap_or(0);
            }
        }
    }
    if let Ok(sched) = fs::read_to_string("/proc/self/schedstat") {
        let mut it = sched.split_whitespace();
        s.exec_ns = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        s.run_delay_ns = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        s.pcount = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    }
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(v) = line.strip_prefix("VmHWM:") {
                s.hwm_kib = v
                    .split_whitespace()
                    .next()
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("voluntary_ctxt_switches:") {
                s.nvcsw = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
                s.nivcsw = v.trim().parse().unwrap_or(0);
            }
        }
    }
    s
}

fn run_damage_checks(bz2_x1: &[u8]) {
    let k = Kernels::detect();
    // 1. Truncated streams at several cut points must return Err identically
    for &cut in &[
        0usize,
        1,
        3,
        4,
        10,
        64,
        1024,
        bz2_x1.len() / 2,
        bz2_x1.len() - 1,
    ] {
        let slice = &bz2_x1[..cut.min(bz2_x1.len())];
        let mut r_bz = BzReader::parallel_workers(Cursor::new(slice.to_vec()), 2, 8, k, true);
        let mut out_bz = Vec::new();
        let e_bz = std::io::Read::read_to_end(&mut r_bz, &mut out_bz);
        assert!(
            e_bz.is_err(),
            "truncated len={cut} should error in BzReader"
        );
        let e_pool = pooled::decode_pooled(slice, 3);
        assert!(
            e_pool.is_err(),
            "truncated len={cut} should error in pooled"
        );
    }
    // 2. Corrupted payload bit must return Err (CRC mismatch)
    let mut bad = bz2_x1.to_vec();
    let mid = bad.len() / 3;
    bad[mid] ^= 0x55;
    let mut r_bz = BzReader::parallel_workers(Cursor::new(bad.clone()), 2, 8, k, true);
    let mut out_bz = Vec::new();
    assert!(std::io::Read::read_to_end(&mut r_bz, &mut out_bz).is_err());
    assert!(pooled::decode_pooled(&bad, 3).is_err());
    println!("DAMAGE_OK");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Usage: driver MODE ROUTE CORPUS_BZ2 [--copies N] [--slots N] [--verify RAW] [--damage] [--trace]
    let mode = &args[1];
    let route = &args[2];
    let corpus_path = &args[3];
    let mut copies: usize = 4;
    let mut slots_override: Option<usize> = None;
    let mut verify_path: Option<String> = None;
    let mut damage = false;
    let mut trace_mode = false;
    let mut i = 4;
    while i < args.len() {
        match args[i].as_str() {
            "--copies" => {
                copies = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--slots" => {
                slots_override = Some(args[i + 1].parse().unwrap());
                i += 2;
            }
            "--verify" => {
                verify_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--damage" => {
                damage = true;
                i += 1;
            }
            "--trace" => {
                trace_mode = true;
                i += 1;
            }
            other => panic!("unknown arg: {other}"),
        }
    }

    configure_mode(mode);
    let raw_bz2 = fs::read(corpus_path).unwrap();
    if damage {
        run_damage_checks(&raw_bz2);
        return;
    }

    let mut bytes = Vec::with_capacity(raw_bz2.len() * copies);
    for _ in 0..copies {
        bytes.extend_from_slice(&raw_bz2);
    }
    let data = Source(Arc::new(bytes));

    if let Some(vp) = verify_path {
        let raw = fs::read(vp).unwrap();
        let d = run_route(data, route, slots_override, Some(&raw));
        let st = get_stats();
        println!(
            "VERIFY_OK\t{mode}\t{route}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            d.bytes, d.blocks, d.sum, st[0], st[1], st[2], st[3], st[4]
        );
        return;
    }

    // Warmup pass (untimed)
    let warm = run_route(data.clone(), route, slots_override, None);

    // Reset stats before timed pass
    configure_mode(mode);
    #[cfg(traced)]
    mibz2::thread_stats::reset();

    let s0 = snap();
    #[cfg(traced)]
    let main_start = mibz2::thread_stats::read_thread_self();
    let t0 = Instant::now();
    let timed = run_route(data, route, slots_override, None);
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    #[cfg(traced)]
    let main_end = mibz2::thread_stats::read_thread_self();
    let s1 = snap();

    assert_eq!(timed, warm, "timed pass diverged from warm pass");
    let st = get_stats();

    println!(
        "TIMED\t{mode}\t{route}\t{}\t{wall_ms:.5}\t{}\t{}\t{:.5}\t{:.5}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        slots_override.map_or_else(|| "def".into(), |s| s.to_string()),
        s1.utime.saturating_sub(s0.utime),
        s1.stime.saturating_sub(s0.stime),
        s1.exec_ns.saturating_sub(s0.exec_ns) as f64 / 1e6,
        s1.run_delay_ns.saturating_sub(s0.run_delay_ns) as f64 / 1e6,
        s1.pcount.saturating_sub(s0.pcount),
        s1.hwm_kib,
        s1.minflt.saturating_sub(s0.minflt),
        s1.nvcsw.saturating_sub(s0.nvcsw),
        s1.nivcsw.saturating_sub(s0.nivcsw),
        timed.bytes,
        timed.blocks,
        timed.sum,
        timed.workers,
        timed.lazy,
        timed.window,
        st[0],
        st[1],
        st[2],
        st[3],
        st[4],
    );

    #[cfg(traced)]
    if trace_mode {
        let recs = mibz2::thread_stats::take_records();
        let stages = mibz2::thread_stats::stage_totals();
        println!(
            "STAGES\t{mode}\t{route}\tscan_work={:.3}\tscan_wait={:.3}\twork_decode={:.3}\twork_wait={:.3}\tpool_scan={:.3}\tpool_decode={:.3}\tpool_wait={:.3}\tpool_finder={:.3}",
            stages[0] as f64 / 1e6,
            stages[1] as f64 / 1e6,
            stages[2] as f64 / 1e6,
            stages[3] as f64 / 1e6,
            stages[4] as f64 / 1e6,
            stages[5] as f64 / 1e6,
            stages[6] as f64 / 1e6,
            stages[7] as f64 / 1e6,
        );
        println!(
            "THREAD\t{mode}\t{route}\tmain\texec_ms={:.3}\tdelay_ms={:.3}\tpcount={}\tnvcsw={}\tnivcsw={}",
            main_end.0.saturating_sub(main_start.0) as f64 / 1e6,
            main_end.1.saturating_sub(main_start.1) as f64 / 1e6,
            main_end.2.saturating_sub(main_start.2),
            main_end.3.saturating_sub(main_start.3),
            main_end.4.saturating_sub(main_start.4),
        );
        for r in recs {
            println!(
                "THREAD\t{mode}\t{route}\t{}\texec_ms={:.3}\tdelay_ms={:.3}\tpcount={}\tnvcsw={}\tnivcsw={}",
                r.role,
                r.exec_ns as f64 / 1e6,
                r.run_delay_ns as f64 / 1e6,
                r.pcount,
                r.nvcsw,
                r.nivcsw,
            );
        }
    }
    let _ = trace_mode;
}
