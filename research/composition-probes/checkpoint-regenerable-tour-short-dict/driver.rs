//! Matched multi-arm driver across serial `OpenCells`, public `BzReader`, and `decode_pooled`.
//! `#![forbid(unsafe_code)]`; verifies byte-exact output and ordered u64 fold.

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
        // Dict: 0=Stock, 1=Flat, 2=SD0 (no short dedup), 3=SD1 (pairs-only short)
        // Walk: 0=Lanes, 1=Tour96, 2=CP_64_8_64, 3=CP_64_12_64, 4=CP_64_12_128,
        //       5=CP_96_12_32, 6=CP_64_8_32, 7=CP_32_8_64
        let (dict, walk) = match mode {
            "C" => (0, 0),
            "F" => (1, 0),
            "T" => (0, 1),
            "FT" => (1, 1),
            "SD0" => (2, 0),
            "SD1" => (3, 0),
            "T_SD0" => (2, 1),
            "T_SD1" => (3, 1),
            "CP_64_8_64" => (0, 2),
            "CP_64_12_64" => (0, 3),
            "CP_64_12_128" => (0, 4),
            "CP_96_12_32" => (0, 5),
            "CP_64_8_32" => (0, 6),
            "CP_32_8_64" => (0, 7),
            "CP_F" => (1, 3),
            "CP_SD0" => (2, 3),
            "CP_SD1" => (3, 3),
            "CP128_F" => (1, 4),
            "CP128_SD0" => (2, 4),
            "CP128_SD1" => (3, 4),
            "CP32_F" => (1, 5),
            "CP32_SD0" => (2, 5),
            _ => panic!("bad overlay mode: {mode}"),
        };
        mibz2::cp_configure(dict, walk);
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
    let n = f.metadata().unwrap().len() as usize;
    let mut bytes = Vec::with_capacity(copies * n);
    assert_eq!(f.read_to_end(&mut bytes).unwrap(), n);
    for _ in 1..copies {
        bytes.extend_from_within(..n);
    }
    let data = Source(Arc::new(bytes));
    let verify = verify_path.map(|p| fs::read(p).unwrap());

    let prior = if verify.is_none() {
        Some(run(data.clone(), route, None).0)
    } else {
        None
    };

    configure(mode);
    let (ticks0, minflt0) = proc_stat();
    let (_, vcsw0, nivcsw0) = proc_status();
    let main_sched0 = thread_schedstat();
    let t0 = Instant::now();
    let (d, scan_ns, decode_ns) = run(data.clone(), route, verify.as_deref());
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let main_sched1 = thread_schedstat();
    let (ticks1, minflt1) = proc_stat();
    let (hwm, vcsw1, nivcsw1) = proc_status();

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
    let vcsw = vcsw1.saturating_sub(vcsw0);
    let nivcsw = nivcsw1.saturating_sub(nivcsw0);
    let main_run_ns = main_sched1.0.saturating_sub(main_sched0.0);
    let main_wait_ns = main_sched1.1.saturating_sub(main_sched0.1);
    let main_slices = main_sched1.2.saturating_sub(main_sched0.2);

    #[cfg(overlay)]
    let st = mibz2::cp_stats();
    #[cfg(not(overlay))]
    let st = [0usize; 11];

    #[cfg(diag)]
    {
        let dg = mibz2::cp_diag_stats();
        println!(
            "DIAG\t{mode}\t{route}\t{wall_ms:.5}\t{ticks}\t{hwm}\t{minflt}\t{vcsw}\t{nivcsw}\t\
            {main_run_ns}\t{main_wait_ns}\t{main_slices}\t{scan_ns}\t{decode_ns}\t\
            {}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t\
            {}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            dg[0], dg[1], dg[2], dg[3], dg[4], dg[5], dg[6], dg[7], dg[8], dg[9], dg[10], dg[11],
            dg[12], dg[13], dg[14], dg[15], dg[16], dg[17],
            st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7], st[8], st[9], st[10]
        );
    }
    #[cfg(not(diag))]
    {
        let _ = (scan_ns, decode_ns);
        println!(
            "OBS\t{mode}\t{route}\t{wall_ms:.5}\t{ticks}\t{hwm}\t{minflt}\t{vcsw}\t{nivcsw}\t\
            {main_run_ns}\t{main_wait_ns}\t{main_slices}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            d.bytes, d.blocks, d.sum,
            st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7], st[8], st[9], st[10]
        );
    }
}
