//! Unified verification, timed benchmark, and per-thread schedstat driver for IdleHelp.
//! Zero unsafe code (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]

use mibz2::{
    idle_help::{self, HelpConfig, HelpMode, HelpStats},
    pooled, BzReader, Kernels,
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
struct ArcSlice(Arc<Vec<u8>>);
impl AsRef<[u8]> for ArcSlice {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

fn configure_kernel(kernel: &str) {
    #[cfg(overlay)]
    {
        #[cfg(flat_mode)]
        {
            assert!(
                kernel == "FT",
                "flat binary accepts kernel FT, got {kernel}"
            );
            mibz2::configure(true);
        }
        #[cfg(not(flat_mode))]
        {
            match kernel {
                "C" => mibz2::configure(false),
                "T" => mibz2::configure(true),
                _ => panic!("expr binary accepts kernel C or T, got {kernel}"),
            }
        }
    }
    #[cfg(not(overlay))]
    {
        assert_eq!(kernel, "C");
    }
}

fn run_route(
    data: ArcSlice,
    arch: &str,
    workers: usize,
    slots_override: Option<usize>,
    check: Option<&[u8]>,
) -> (Delivery, HelpStats) {
    let k = Kernels::detect();
    let slots = slots_override.unwrap_or(workers * mibz2::parallel::SLOTS_PER_THREAD);
    let mut d = Delivery {
        workers,
        window: slots as u64,
        ..Delivery::default()
    };
    let mut hs = HelpStats::default();

    match arch {
        "BZ" => {
            let input = Cursor::new(data);
            let mut rdr = BzReader::parallel_workers(input, workers, slots, k, true);
            loop {
                let x = rdr.fill_buf().unwrap();
                if x.is_empty() {
                    break;
                }
                d.feed(x, check);
                let n = x.len();
                rdr.consume(n);
            }
        }
        "P" => {
            pooled::decode_pooled_with(data.as_ref(), workers + 1, workers, |b| d.feed(b, check))
                .unwrap();
        }
        "H1s" => {
            let cfg = HelpConfig::default_for(HelpMode::ScanOnly, workers, slots);
            hs = idle_help::decode_slice_into(data.as_ref(), cfg, k, |b| d.feed(b, check)).unwrap();
        }
        "H1r" => {
            let cfg = HelpConfig::default_for(HelpMode::ScanOnly, workers, slots);
            hs = idle_help::decode_reader_into(Cursor::new(data), cfg, k, |b| d.feed(b, check))
                .unwrap();
        }
        "H2s" => {
            let cfg = HelpConfig::default_for(HelpMode::TwoStage, workers, slots);
            hs = idle_help::decode_slice_into(data.as_ref(), cfg, k, |b| d.feed(b, check)).unwrap();
        }
        "H2r" => {
            let cfg = HelpConfig::default_for(HelpMode::TwoStage, workers, slots);
            hs = idle_help::decode_reader_into(Cursor::new(data), cfg, k, |b| d.feed(b, check))
                .unwrap();
        }
        "H2e" => {
            let mut cfg = HelpConfig::default_for(HelpMode::TwoStage, workers, slots);
            cfg.trigger_jobs_le = 1;
            hs = idle_help::decode_reader_into(Cursor::new(data), cfg, k, |b| d.feed(b, check))
                .unwrap();
        }
        "H2es" => {
            let mut cfg = HelpConfig::default_for(HelpMode::TwoStage, workers, slots);
            cfg.trigger_jobs_le = 1;
            hs = idle_help::decode_slice_into(data.as_ref(), cfg, k, |b| d.feed(b, check)).unwrap();
        }
        _ => panic!("unknown arch: {arch}"),
    }
    (d, hs)
}

fn read_proc_ticks() -> (u64, u64, u64) {
    let stat = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let end = stat.rfind(')').unwrap_or(0);
    let fields: Vec<&str> = stat[end + 2..].split_whitespace().collect();
    let minflt: u64 = fields.get(7).and_then(|s| s.parse().ok()).unwrap_or(0);
    let utime: u64 = fields.get(11).and_then(|s| s.parse().ok()).unwrap_or(0);
    let stime: u64 = fields.get(12).and_then(|s| s.parse().ok()).unwrap_or(0);
    (utime, stime, minflt)
}

fn read_vmhwm_kb() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(val) = rest.split_whitespace().next() {
                if let Ok(kb) = val.parse::<u64>() {
                    return kb;
                }
            }
        }
    }
    0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 7 {
        eprintln!("usage: driver <kernel:C|T|FT> <arch:BZ|P|H1s|H1r|H2s|H2r|H2e|H2es> <workers> <slots:0=default> <copies> <bz2_path> [raw_check_path]");
        std::process::exit(2);
    }
    let kernel = &args[1];
    let arch = &args[2];
    let workers: usize = args[3].parse().unwrap();
    let slots_raw: usize = args[4].parse().unwrap();
    let slots_override = if slots_raw == 0 { None } else { Some(slots_raw) };
    let copies: usize = args[5].parse().unwrap();
    let bz2_path = &args[6];
    let raw_check = args.get(7).map(|p| fs::read(p).expect("read raw check"));

    let single = fs::read(bz2_path).expect("read bz2");
    let mut full = Vec::with_capacity(single.len() * copies);
    for _ in 0..copies {
        full.extend_from_slice(&single);
    }
    let data = ArcSlice(Arc::new(full));

    configure_kernel(kernel);

    // Warmup 1 pass if NOT verifying raw (actually run timed directly: fresh process per trial,
    // matching PR #3070 where each process runs 1 warmup + 1 timed pass or 1 timed pass!).
    // Wait: let's match PR #3070 exactly: 1 timed pass in fresh process OR check PR #3070!
    // To measure clean timed-pass CPU ticks AND clean peak RSS, run 1 warmup only when copies==1,
    // or 1 timed pass directly (all input already faulted into RAM above).
    #[cfg(traced)]
    {
        mibz2::thread_stats::reset();
    }
    let (u0, s0, f0) = read_proc_ticks();
    #[cfg(traced)]
    let main_start = mibz2::thread_stats::read_thread_self();
    let t0 = Instant::now();
    let (d, hs) = run_route(data, arch, workers, slots_override, raw_check.as_deref());
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    #[cfg(traced)]
    let main_end = mibz2::thread_stats::read_thread_self();
    let (u1, s1, f1) = read_proc_ticks();
    let rss_kb = read_vmhwm_kb();

    let (uticks, sticks, minflt) = (u1.saturating_sub(u0), s1.saturating_sub(s0), f1.saturating_sub(f0));
    #[cfg(overlay)]
    let [open_calls, tour_calls, visits, _peak, flat_fb] = mibz2::stats();
    #[cfg(not(overlay))]
    let [open_calls, tour_calls, visits, _peak, flat_fb] = [0usize; 5];

    println!(
        "RESULT kernel={kernel} arch={arch} w={workers} slots={} bytes={} blocks={} fold={} wall_ms={:.3} uticks={} sticks={} minflt={} rss_kb={} open={} tour={} visits={} flat_fb={} serial_blk={} spec_blk={} hit_inbwt={} hit_ready={} wait_ent={} disc_us={:.1} disc_mb={:.3} mhits={} pref_rej={} end_rej={} over_skip={} false_bwt={} lvl_evict={} stale_evict={} hand_mb={:.2} local_mb={:.2} empty_ms={:.3} empty_ev={}",
        d.window,
        d.bytes,
        d.blocks,
        d.sum,
        wall_ms,
        uticks,
        sticks,
        minflt,
        rss_kb,
        open_calls,
        tour_calls,
        visits,
        flat_fb,
        hs.blocks_serial_scanned,
        hs.blocks_spec_helped,
        hs.blocks_spec_twostage_hit_inbwt,
        hs.blocks_spec_twostage_hit_ready,
        hs.blocks_spec_waited_entropy,
        hs.magic_discover_ns as f64 / 1_000.0,
        hs.magic_discover_bytes as f64 / (1024.0 * 1024.0),
        hs.magic_hits,
        hs.prefilter_rejected,
        hs.endcert_rejected,
        hs.chunk_overrun_skipped,
        hs.false_bwt_wasted,
        hs.level_mismatch_evicted,
        hs.stale_evicted,
        hs.syms_handover_bytes as f64 / (1024.0 * 1024.0),
        hs.syms_local_retained_bytes as f64 / (1024.0 * 1024.0),
        hs.empty_wait_ns as f64 / 1_000_000.0,
        hs.empty_wait_events,
    );

    #[cfg(traced)]
    {
        let main_exec_ms = main_end.0.saturating_sub(main_start.0) as f64 / 1_000_000.0;
        let recs = mibz2::thread_stats::take_records();
        let mut feed_exec = 0u64;
        let mut scan_exec = 0u64;
        let mut scan_delay = 0u64;
        let mut work_exec = 0u64;
        let mut work_delay = 0u64;
        let mut work_nvcsw = 0u64;
        for r in &recs {
            match r.role {
                "feeder" => feed_exec += r.exec_ns,
                "scanner" => {
                    scan_exec += r.exec_ns;
                    scan_delay += r.run_delay_ns;
                }
                "worker" | "pool-worker" => {
                    work_exec += r.exec_ns;
                    work_delay += r.run_delay_ns;
                    work_nvcsw += r.nvcsw;
                }
                _ => {}
            }
        }
        let st = mibz2::thread_stats::stage_totals();
        println!(
            "TRACE main_exec_ms={:.3} feed_exec_ms={:.3} scan_exec_ms={:.3} scan_delay_ms={:.3} work_exec_ms={:.3} work_delay_ms={:.3} work_nvcsw={} scan_work_ms={:.3} scan_wait_ms={:.3} work_decode_ms={:.3} work_wait_ms={:.3} pool_scan_ms={:.3} pool_decode_ms={:.3} pool_wait_ms={:.3} pool_finder_ms={:.3}",
            main_exec_ms,
            feed_exec as f64 / 1_000_000.0,
            scan_exec as f64 / 1_000_000.0,
            scan_delay as f64 / 1_000_000.0,
            work_exec as f64 / 1_000_000.0,
            work_delay as f64 / 1_000_000.0,
            work_nvcsw,
            st[0] as f64 / 1_000_000.0,
            st[1] as f64 / 1_000_000.0,
            st[2] as f64 / 1_000_000.0,
            st[3] as f64 / 1_000_000.0,
            st[4] as f64 / 1_000_000.0,
            st[5] as f64 / 1_000_000.0,
            st[6] as f64 / 1_000_000.0,
            st[7] as f64 / 1_000_000.0,
        );
    }
}
