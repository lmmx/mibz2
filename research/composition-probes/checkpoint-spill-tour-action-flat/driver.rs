//! Matched public-decoder & pooled driver for CheckTour x Action-Split Flat investigation.
//! `#![forbid(unsafe_code)]`; exact byte verification, ordered u64 fold, and physical telemetry.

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
    } else if let Some(rest) = route.strip_prefix("bz_w") {
        let (workers, slots) = if let Some((w_s, s_s)) = rest.split_once("_s") {
            (
                w_s.parse::<usize>().expect("bad bz worker count"),
                s_s.parse::<usize>().expect("bad bz slots"),
            )
        } else {
            let w: usize = rest.parse().expect("bad bz worker count");
            (w, w * mibz2::parallel::SLOTS_PER_THREAD)
        };
        let input = Cursor::new(data);
        let mut rdr = BzReader::parallel_workers(input, workers, slots, k, true);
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
        use mibz2::*;
        let (ind, wlk) = match mode {
            "C" => (INDUCE_STOCK, WALK_LANES),
            "F" => (INDUCE_NAIVE_FLAT, WALK_LANES),
            "T" => (INDUCE_STOCK, WALK_TOUR96),
            "FT" => (INDUCE_NAIVE_FLAT, WALK_TOUR96),
            "SD_L" => (INDUCE_SPLIT_DAG, WALK_LANES),
            "SF_L" => (INDUCE_SPLIT_FLAT, WALK_LANES),
            "SF0_L" => (INDUCE_SPLIT_FLAT_NOPAIRS, WALK_LANES),
            "CT0" => (INDUCE_STOCK, WALK_CHECK_0K),
            "SF_CT0" => (INDUCE_SPLIT_FLAT, WALK_CHECK_0K),
            "SF_CT64" => (INDUCE_SPLIT_FLAT, WALK_CHECK_64K),
            "SF_CT128" => (INDUCE_SPLIT_FLAT, WALK_CHECK_128K),
            "SF_CT256" => (INDUCE_SPLIT_FLAT, WALK_CHECK_256K),
            "SD_CT128" => (INDUCE_SPLIT_DAG, WALK_CHECK_128K),
            "SD_CT256" => (INDUCE_SPLIT_DAG, WALK_CHECK_256K),
            _ => panic!("unknown overlay mode: {mode}"),
        };
        checktour_configure(ind, wlk);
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
    let mut buf = Vec::with_capacity(single.len() * copies);
    for _ in 0..copies {
        buf.extend_from_slice(&single);
    }
    let data = Source(Arc::new(buf));
    let raw_check = verify_path.map(|p| fs::read(p).unwrap());

    let (t0_ticks, m0_flt) = proc_stat();
    let (s0_run, s0_wait) = thread_schedstat();
    let t0 = Instant::now();
    let (d, scan_ns, decode_ns) = run(data, route, raw_check.as_deref());
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (s1_run, s1_wait) = thread_schedstat();
    let (t1_ticks, m1_flt) = proc_stat();
    let (hwm_kib, vcsw, nivcsw) = proc_status();

    #[cfg(overlay)]
    let st = mibz2::checktour_stats();
    #[cfg(not(overlay))]
    let st = [0u64; 16];

    #[cfg(diag)]
    let dg = mibz2::checktour_diag_stats();
    #[cfg(not(diag))]
    let dg = [0u64; 15];

    println!(
        "{{\"mode\":\"{mode}\",\"route\":\"{route}\",\"copies\":{copies},\
         \"bytes\":{},\"blocks\":{},\"sum\":{},\"workers\":{},\"window\":{},\
         \"pool_fallback\":{},\"wall_ns\":{wall_ns},\"ticks\":{},\"minflt\":{},\
         \"main_run_ns\":{},\"main_wait_ns\":{},\"hwm_kib\":{hwm_kib},\
         \"vcsw\":{vcsw},\"nivcsw\":{nivcsw},\"scan_ns\":{scan_ns},\"decode_ns\":{decode_ns},\
         \"calls\":{},\"flat_overflows\":{},\"tours\":{},\"visits\":{},\
         \"lanes_used\":{},\"fallback_used\":{},\
         \"peak_tour_cap\":{},\"peak_spelling_cap\":{},\"peak_scratch_cap\":{},\
         \"peak_edges_cap\":{},\"peak_inline_cap\":{},\
         \"spilled_segs\":{},\"spilled_visits\":{},\"frontier_drains\":{},\
         \"tape_written\":{},\"tape_read\":{},\
         \"d_construct_ns\":{},\"d_induce_ns\":{},\"d_wire_ns\":{},\"d_walk_ns\":{},\
         \"d_scan_run_ns\":{},\"d_scan_wait_ns\":{},\"d_work_run_ns\":{},\"d_work_wait_ns\":{},\
         \"d_magic_run_ns\":{},\"d_max_codes\":{},\"d_sum_codes\":{},\"d_sum_long_codes\":{},\
         \"d_max_spell_live\":{},\"d_sum_spell_live\":{},\"d_max_scratch_live\":{}}}",
        d.bytes,
        d.blocks,
        d.sum,
        d.workers,
        d.window,
        d.pool_fallback,
        t1_ticks.saturating_sub(t0_ticks),
        m1_flt.saturating_sub(m0_flt),
        s1_run.saturating_sub(s0_run),
        s1_wait.saturating_sub(s0_wait),
        st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7], st[8], st[9], st[10],
        st[11], st[12], st[13], st[14], st[15],
        dg[0], dg[1], dg[2], dg[3], dg[4], dg[5], dg[6], dg[7], dg[8],
        dg[9], dg[10], dg[11], dg[12], dg[13], dg[14],
    );
}
