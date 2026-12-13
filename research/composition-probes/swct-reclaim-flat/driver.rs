//! Matched driver for SWCT + RC-Flat across seq, public BzReader, and decode_pooled.
//! `#![forbid(unsafe_code)]`; uses identical ordered u64 fold and full-byte verification.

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
    } else if route == "bz_w8_s16" {
        let workers = 8usize;
        let input = Cursor::new(data);
        let mut rdr = BzReader::parallel_workers(input, workers, 16, k, true);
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

fn configure(mode: &str, rc_cap: usize, swct_max_pages: usize) {
    #[cfg(overlay)]
    {
        let arm = mibz2::ProbeArm::from_name(mode);
        mibz2::probe_configure(arm, rc_cap, swct_max_pages);
    }
    #[cfg(not(overlay))]
    {
        let _ = (rc_cap, swct_max_pages);
        assert_eq!(mode, "U", "stock binary only accepts mode U");
    }
}

fn proc_stat() -> (u64, u64) {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<&str> = s.rsplit_once(')').unwrap().1.split_whitespace().collect();
    let minflt: u64 = fields[7].parse().unwrap();
    let ticks: u64 = fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
    (ticks, minflt)
}

fn thread_schedstat() -> (u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (run, wait)
}

fn proc_status() -> usize {
    let s = fs::read_to_string("/proc/self/status").unwrap();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.split_whitespace().next().unwrap().parse().unwrap();
        }
    }
    0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = &args[1];
    let route = &args[2];
    let bz2_path = &args[3];
    let copies: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(4);
    let verify_path = args.get(5).filter(|s| s.as_str() != "-");
    let rc_cap: usize = args.get(6).map(|s| s.parse().unwrap()).unwrap_or(1 << 17);
    let swct_max_pages: usize = args.get(7).map(|s| s.parse().unwrap()).unwrap_or(192);

    configure(mode, rc_cap, swct_max_pages);
    let mut f = fs::File::open(bz2_path).unwrap();
    let n = f.metadata().unwrap().len() as usize;
    let mut bytes = Vec::with_capacity(copies * n);
    assert_eq!(f.read_to_end(&mut bytes).unwrap(), n);
    for _ in 1..copies {
        bytes.extend_from_within(..n);
    }
    let data = Source(Arc::new(bytes));
    let verify = verify_path.map(|p| fs::read(p).unwrap());

    // Untimed warmup when timing (no verification buffer)
    let prior = if verify.is_none() {
        Some(run(data.clone(), route, None).0)
    } else {
        None
    };

    configure(mode, rc_cap, swct_max_pages);
    let (ticks0, minflt0) = proc_stat();
    let main_sched0 = thread_schedstat();
    let t0 = Instant::now();
    let (d, scan_ns, decode_ns) = run(data.clone(), route, verify.as_deref());
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let main_sched1 = thread_schedstat();
    let (ticks1, minflt1) = proc_stat();
    let hwm = proc_status();

    if let Some(w) = prior {
        assert_eq!(d, w, "warmup vs timed mismatch");
    }
    assert!(!d.pool_fallback, "unexpected pool fallback");
    if copies == 4 {
        assert_eq!(
            (d.bytes, d.blocks, d.sum),
            (838_800_784, 1_724, 2_207_528_678_264_994_632)
        );
    } else if copies == 1 {
        assert_eq!(d.bytes, 209_700_196);
        assert_eq!(d.blocks, 431);
    }

    let ticks = ticks1.saturating_sub(ticks0);
    let minflt = minflt1.saturating_sub(minflt0);
    let main_run_ns = main_sched1.0.saturating_sub(main_sched0.0);
    let main_wait_ns = main_sched1.1.saturating_sub(main_sched0.1);

    #[cfg(overlay)]
    let st = mibz2::probe_stats();
    #[cfg(not(overlay))]
    let st = [0u64; 19];

    #[cfg(overlay)]
    let rc = mibz2::probe_rc_stats();
    #[cfg(not(overlay))]
    let rc = [0usize; 14];

    #[cfg(overlay)]
    let dg = mibz2::probe_diag_stats();
    #[cfg(not(overlay))]
    let dg = [0u64; 11];

    println!(
        "mode={mode} route={route} copies={copies} wall_ms={wall_ms:.3} ticks={ticks} \
         hwm_kib={hwm} minflt={minflt} main_run_ns={main_run_ns} main_wait_ns={main_wait_ns} \
         calls={} flat_used={} flat_ovf={} tours={} swct_fb={} visits={} \
         tour_cap={} spell_cap={} edges_cap={} inline_cap={} lanes={} fb_walk={} \
         swct_bytes={} swct_peak_blk={} swct_peak_pg={} lit_steps={} word_steps={} \
         all_lit_q={} tot_q={} \
         rc_comp={} rc_lifo_app={} rc_lifo_shf={} rc_lifo_rew={} rc_puts={} \
         rc_ldedup={} rc_lbands={} rc_pstop={} rc_plive={} rc_fb={} \
         act_s7={} act_m15={} act_lng={} act_peak_b={} \
         scan_ns={scan_ns} decode_ns={decode_ns} p1_ns={} ind_ns={} wire_ns={} \
         wp1_ns={} wp2_ns={} wtot_ns={} sc_run_ns={} sc_wait_ns={} wk_run_ns={} wk_wait_ns={} mg_run_ns={}",
        st[0], st[1], st[2], st[3], st[4], st[5],
        st[6], st[7], st[8], st[9], st[10], st[11],
        st[12], st[13], st[14], st[15], st[16], st[17], st[18],
        rc[0], rc[1], rc[2], rc[3], rc[4], rc[5], rc[6], rc[7], rc[8], rc[9],
        rc[10], rc[11], rc[12], rc[13],
        dg[0], dg[1], dg[2], dg[3], dg[4], dg[5], dg[6], dg[7], dg[8], dg[9], dg[10],
    );
}
