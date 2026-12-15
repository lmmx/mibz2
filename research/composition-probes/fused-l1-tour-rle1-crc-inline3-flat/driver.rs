//! Matched 7-arm x 7-route driver for L1-tiled fused Tour-RLE1-CRC32 + Inline3-CompactFlat.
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
            "PT" => mibz2::MODE_PT,
            "T_L1" => mibz2::MODE_T_L1,
            "IF_PT" => mibz2::MODE_IF_PT,
            "IFT_L1" => mibz2::MODE_IFT_L1,
            _ => panic!("bad overlay mode: {mode}"),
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

fn main_schedstat() -> (u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (run, wait)
}

fn vm_hwm_kib() -> u64 {
    let s = fs::read_to_string("/proc/self/status").unwrap();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|x| x.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: driver <mode> <route> <bz2> <copies> [raw_check]");
        std::process::exit(2);
    }
    let mode = &args[1];
    let route = &args[2];
    let bz2_path = &args[3];
    let copies: usize = args[4].parse().expect("copies");
    let raw_check: Option<Vec<u8>> = args.get(5).map(|p| fs::read(p).expect("read raw check"));

    let one = fs::read(bz2_path).expect("read bz2");
    let mut buf = Vec::with_capacity(one.len() * copies);
    for _ in 0..copies {
        buf.extend_from_slice(&one);
    }
    let src = Source(Arc::new(buf));

    configure(mode);
    let (ticks0, minflt0) = proc_stat();
    let (mrun0, mwait0) = main_schedstat();
    let t0 = Instant::now();
    let (deliv, scan_ns, decode_ns) = run(src, route, raw_check.as_deref());
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (mrun1, mwait1) = main_schedstat();
    let (ticks1, minflt1) = proc_stat();
    let rss_kib = vm_hwm_kib();

    #[cfg(overlay)]
    let st = mibz2::probe_stats();
    #[cfg(not(overlay))]
    let st = [0usize; 15];

    #[cfg(diag)]
    let dg = mibz2::probe_diag_stats();
    #[cfg(not(diag))]
    let dg = [0u64; 23];

    println!(
        "RESULT mode={mode} route={route} copies={copies} bytes={} blocks={} sum={} workers={} lazy={} window={} pool_fb={} wall_ms={:.3} ticks={} minflt={} rss_kib={} main_run_ns={} main_wait_ns={} calls={} flat={} inline3={} ovf={} tours={} fused={} visits={} tour_extra_cap={} paged_live_b={} flat_scr_cap={} spell_cap={} edges_cap={} inline_cap={} lanes={} fb_walk={} scan_ns={} decode_ns={} d_pass1={} d_induce={} d_wire={} d_route={} d_spell={} d_rlecrc={} d_srun={} d_swait={} d_wrun={} d_wwait={} d_mrun={} d_maxc={} d_sumc={} d_maxsp={} d_sumsp={} d_maxscr={} d_puttot={} d_puti3={} d_lseal={} d_lhit={} d_tclean={} d_thit={} d_tseam={}",
        deliv.bytes,
        deliv.blocks,
        deliv.sum,
        deliv.workers,
        u8::from(deliv.lazy),
        deliv.window,
        u8::from(deliv.pool_fallback),
        wall_ns as f64 / 1e6,
        ticks1.saturating_sub(ticks0),
        minflt1.saturating_sub(minflt0),
        rss_kib,
        mrun1.saturating_sub(mrun0),
        mwait1.saturating_sub(mwait0),
        st[0], st[1], st[2], st[3], st[4], st[5], st[6],
        st[7], st[8], st[9], st[10], st[11], st[12], st[13], st[14],
        scan_ns,
        decode_ns,
        dg[0], dg[1], dg[2], dg[3], dg[4], dg[5],
        dg[6], dg[7], dg[8], dg[9], dg[10],
        dg[11], dg[12], dg[13], dg[14], dg[15],
        dg[16], dg[17], dg[18], dg[19], dg[20], dg[21], dg[22],
    );
}
