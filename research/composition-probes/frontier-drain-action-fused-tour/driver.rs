//! Matched multi-arm driver across `seq`, public `BzReader` (`bz_w*`), and archived `decode_pooled` (`pool_w*`).
//! `#![forbid(unsafe_code)]`; verifies exact ordered LE `u64` fold and optional byte-for-byte parity.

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
        let m = match mode {
            "C" => mibz2::MODE_C,
            "FT" => mibz2::MODE_FT,
            "FD_64" => mibz2::MODE_FD_64,
            "FD_128" => mibz2::MODE_FD_128,
            "FD_SF" => mibz2::MODE_FD_SF,
            "FD_AM" => mibz2::MODE_FD_AM,
            "FD_SF_AF" => mibz2::MODE_FD_SF_AF,
            "FD_AM_AF" => mibz2::MODE_FD_AM_AF,
            _ => panic!("unknown overlay mode: {mode}"),
        };
        mibz2::probe_configure(m);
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

fn thread_schedstat() -> (u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (run, wait)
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
            vcsw = rest.trim().parse().unwrap();
        } else if let Some(rest) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
            nivcsw = rest.trim().parse().unwrap();
        }
    }
    (hwm, vcsw, nivcsw)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        args.len() >= 5,
        "usage: driver MODE ROUTE BZ2 COPIES [RAW_VERIFY]"
    );
    let mode = &args[1];
    let route = &args[2];
    let bz2 = fs::read(&args[3]).expect("read bz2");
    let copies: usize = args[4].parse().expect("copies");
    let verify: Option<Vec<u8>> = args.get(5).map(|p| fs::read(p).expect("read raw"));

    let mut data = Vec::with_capacity(bz2.len() * copies);
    for _ in 0..copies {
        data.extend_from_slice(&bz2);
    }
    let src = Source(Arc::new(data));

    if verify.is_some() {
        configure(mode);
        let (d, _, _) = run(src, route, verify.as_deref());
        assert!(!d.pool_fallback, "unexpected pool fallback on {mode} {route}");
        #[cfg(overlay)]
        let st = mibz2::probe_stats();
        #[cfg(not(overlay))]
        let st = [0usize; 21];
        println!(
            "VERIFY_OK\t{mode}\t{route}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            d.bytes,
            d.blocks,
            d.sum,
            st[0], // calls
            st[1], // flat_used
            st[2], // flat_overflows
            st[3], // tours
            st[4], // fused_blocks
            st[5], // visits
            st[6], // peak_tour_cap
            st[7], // peak_spelling_cap
            st[9], // peak_shared_cap
            st[13], // drain_events
            st[14], // direct_reliefs
        );
        return;
    }

    // 1 untimed warmup pass (populates pools/allocator, checks exact fold)
    configure(mode);
    let (warm, _, _) = run(src.clone(), route, None);
    assert!(!warm.pool_fallback, "unexpected pool fallback in warmup");

    // 1 timed pass (counters reset cleanly)
    configure(mode);
    let (t0_ticks, t0_flt) = proc_stat();
    let (s0_run, _) = thread_schedstat();
    let t0 = Instant::now();
    let (d, scan_ns, decode_ns) = run(src, route, None);
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let (s1_run, _) = thread_schedstat();
    let (t1_ticks, t1_flt) = proc_stat();
    let (hwm_kib, vcsw, nivcsw) = proc_status();

    assert_eq!(d.bytes, warm.bytes);
    assert_eq!(d.blocks, warm.blocks);
    assert_eq!(d.sum, warm.sum);
    assert!(!d.pool_fallback, "unexpected pool fallback in timed pass");

    #[cfg(overlay)]
    let st = mibz2::probe_stats();
    #[cfg(not(overlay))]
    let st = [0usize; 21];

    #[cfg(diag)]
    {
        let ds = mibz2::probe_diag_stats();
        println!(
            "{mode}\t{route}\t{wall_ms:.3}\t{}\t{}\t{hwm_kib}\t{}\t{vcsw}\t{nivcsw}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            t1_ticks - t0_ticks,
            s1_run.saturating_sub(s0_run),
            t1_flt - t0_flt,
            scan_ns,
            decode_ns,
            st[0], st[1], st[2], st[3], st[4], st[5],
            st[6], st[7], st[8], st[9], st[10],
            st[11], st[12], st[13], st[14],
            st[15], st[16], st[17], st[18], st[19], st[20],
            ds[0], ds[1], ds[2], ds[3], ds[4],
            ds[10], ds[11], ds[12], ds[13],
        );
    }
    #[cfg(not(diag))]
    {
        let _ = (scan_ns, decode_ns);
        println!(
            "{mode}\t{route}\t{wall_ms:.3}\t{}\t{}\t{hwm_kib}\t{}\t{vcsw}\t{nivcsw}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            t1_ticks - t0_ticks,
            s1_run.saturating_sub(s0_run),
            t1_flt - t0_flt,
            d.bytes,
            d.blocks,
            d.sum,
            st[0], st[1], st[2], st[3], st[4], st[5],
            st[6], st[7], st[8], st[9], st[10],
            st[11], st[12], st[13], st[14],
            st[15], st[16], st[17], st[18], st[19], st[20],
        );
    }
}
