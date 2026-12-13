//! Matched multi-arm public-decoder benchmark & census driver for PriorityRingTour + SplitFlat.
//! Supports `seq`, `bz_w<W>`, `bz_w<W>_s<SLOTS>`, and `pool_w<W>`, with exact byte verification,
//! ordered u64 fold, `/proc/self/stat` ticks+minflt, `VmHWM`, and per-thread `schedstat`.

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
    slots: usize,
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
        let (workers, slots) = if let Some((w_str, s_str)) = rest.split_once("_s") {
            (w_str.parse::<usize>().unwrap(), s_str.parse::<usize>().unwrap())
        } else {
            let w: usize = rest.parse().expect("bad bz worker count");
            (w, w * mibz2::parallel::SLOTS_PER_THREAD)
        };
        let input = Cursor::new(data);
        let mut rdr = BzReader::parallel_workers(input, workers, slots, k, true);
        let dec = rdr.parallel_decoder().unwrap();
        d.workers = dec.threads();
        d.slots = slots;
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
        d.slots = workers * 4;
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

#[cfg(overlay)]
fn parse_arm(mode: &str) -> (u8, u8) {
    // (induce_mode, walk_mode)
    // induce: 0=StockElim, 1=RefFlat512, 2=SplitFlatNoShort, 3=SplitFlatShort4, 4=SplitFlatShortAll
    // walk:   0=StockLanes, 1=RefVecTour, 2=PrU16Cap128, 3=PrU16Cap192, 4=PrP12Cap128,
    //         5=PrThrotCap128, 6=PrU16Cap64, 7=PrL6Cap128, 8=PrL4Cap128, 9=PrU16Cap256
    match mode {
        "C" => (0, 0),
        "T_REF" => (0, 1),
        "FT" => (1, 1),
        "PR128_STOCK" => (0, 2),
        "PR192_STOCK" => (0, 3),
        "PR64" => (2, 6),
        "PR128" => (2, 2),
        "PR192" => (2, 3),
        "PR256" => (2, 9),
        "PR128_P12" => (2, 4),
        "PR128_TH" => (2, 5),
        "PR128_L6" => (2, 7),
        "PR128_L4" => (2, 8),
        "PR128_SF4" => (3, 2),
        "PR192_SF4" => (3, 3),
        "PR128_P12_SF4" => (3, 4),
        "PR192_SFA" => (4, 3),
        "SF0_LANES" => (2, 0),
        "SF4_LANES" => (3, 0),
        "SFA_LANES" => (4, 0),
        "PR192_REFFLAT" => (1, 3),
        _ => panic!("unknown arm mode: {mode}"),
    }
}

fn configure(mode: &str) {
    #[cfg(overlay)]
    {
        let (induce, walk) = parse_arm(mode);
        mibz2::pr_configure(induce, walk);
    }
    #[cfg(not(overlay))]
    assert_eq!(mode, "S", "stock binary only accepts mode S");
}

fn proc_stat() -> (u64, u64, u64) {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<&str> = s.rsplit_once(')').unwrap().1.split_whitespace().collect();
    let minflt: u64 = fields[7].parse().unwrap();
    let utime: u64 = fields[11].parse().unwrap();
    let stime: u64 = fields[12].parse().unwrap();
    (utime, stime, minflt)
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

fn proc_hwm_kib() -> usize {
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
    let verify_path = args.get(5).filter(|s| *s != "-");
    let no_warmup = args.get(6).map(|s| s == "--no-warmup").unwrap_or(false);

    configure(mode);
    let mut f = fs::File::open(bz2_path).unwrap();
    let n = f.metadata().unwrap().len() as usize;
    let mut bytes = Vec::with_capacity(copies * n);
    assert_eq!(f.read_to_end(&mut bytes).unwrap(), n);
    for _ in 1..copies {
        bytes.extend_from_within(..n);
    }
    let data = Source(Arc::new(bytes));
    let verify = verify_path.map(|p| fs::read(p).unwrap());

    let prior = if verify.is_none() && !no_warmup {
        Some(run(data.clone(), route, None).0)
    } else {
        None
    };

    configure(mode);
    let (u0, s0, mf0) = proc_stat();
    let main_sched0 = thread_schedstat();
    let t0 = Instant::now();
    let (d, scan_ns, decode_ns) = run(data.clone(), route, verify.as_deref());
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let main_sched1 = thread_schedstat();
    let (u1, s1, mf1) = proc_stat();
    let hwm = proc_hwm_kib();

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

    let uticks = u1.saturating_sub(u0);
    let sticks = s1.saturating_sub(s0);
    let ticks = uticks + sticks;
    let minflt = mf1.saturating_sub(mf0);
    let main_run_ns = main_sched1.0.saturating_sub(main_sched0.0);
    let main_wait_ns = main_sched1.1.saturating_sub(main_sched0.1);

    #[cfg(overlay)]
    let st = mibz2::pr_stats();
    #[cfg(not(overlay))]
    let st = [0u64; 34];

    println!(
        "arm={mode} route={route} copies={copies} wall_ms={wall_ms:.3} ticks={ticks} uticks={uticks} sticks={sticks} \
hwm_kib={hwm} minflt={minflt} main_run_ns={main_run_ns} main_wait_ns={main_wait_ns} scan_ns={scan_ns} decode_ns={decode_ns} \
open={o0} tour={o1} visits={o2} lanes={o3} fallbacks={o4} ind_ovf={o5} \
ws_cap={o6} spell_cap={o7} edges_cap={o8} inline_cap={o9} ref_tour_cap={o10} \
sum_peak_pages={o11} max_peak_pages={o12} evicted={o13} regen_visits={o14} stream_flushes={o15} \
phase_sw={o16} throt_q={o17} sum_codes={o18} max_codes={o19} sum_long={o20} \
sum_spell_live={o21} max_spell_live={o22} sum_scratch={o23} max_scratch={o24} \
d_constr={o25} d_induce={o26} d_wire={o27} d_walk={o28} \
d_scan_r={o29} d_scan_w={o30} d_work_r={o31} d_work_w={o32} d_magic_r={o33}",
        o0 = st[0], o1 = st[1], o2 = st[2], o3 = st[3], o4 = st[4], o5 = st[5],
        o6 = st[6], o7 = st[7], o8 = st[8], o9 = st[9], o10 = st[10],
        o11 = st[11], o12 = st[12], o13 = st[13], o14 = st[14], o15 = st[15],
        o16 = st[16], o17 = st[17], o18 = st[18], o19 = st[19], o20 = st[20],
        o21 = st[21], o22 = st[22], o23 = st[23], o24 = st[24],
        o25 = st[25], o26 = st[26], o27 = st[27], o28 = st[28],
        o29 = st[29], o30 = st[30], o31 = st[31], o32 = st[32], o33 = st[33],
    );
}
