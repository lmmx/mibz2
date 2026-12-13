//! Matched benchmark & diagnostic driver across seq, public BzReader (4*W & 2*W slots), and decode_pooled.
//! `#![forbid(unsafe_code)]`; verifies ordered u64 fold and optional byte-for-byte parity.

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

fn configure_mode(mode: &str) {
    #[cfg(overlay)]
    {
        let (base, cut_override) = match mode.split_once(':') {
            Some((b, c)) => (b, Some(c.parse::<usize>().expect("bad cut"))),
            None => (mode, None),
        };
        let (flat, walk, def_cut) = match base {
            "C" => (0u8, 0u8, 0usize),
            "FT" => (1, 1, 0),
            "IPF_Bare_Tour" => (2, 1, 0),
            "F_IPF_Lanes" => (3, 0, 0),
            "T_IPF" => (3, 1, 0),
            "T_IPF_Act" => (4, 1, 0),
            "SKD_Stock" => (0, 2, 0),
            "SKW_Stock" => (0, 3, 0),
            "SKD_IPF" => (3, 2, 0),
            "SKW_IPF" => (3, 3, 0),
            "SKW_Act" => (4, 3, 0),
            "HYB_L2_Lanes" => (3, 4, 65536),
            "HYB_L2_Tour" => (3, 5, 65536),
            _ => panic!("unknown overlay mode: {mode}"),
        };
        mibz2::skel_configure(flat, walk, cut_override.unwrap_or(def_cut));
    }
    #[cfg(not(overlay))]
    {
        assert_eq!(mode, "S", "stock binary only accepts mode S");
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
    } else if let Some(w_str) = route.strip_prefix("bz2w_w") {
        let workers: usize = w_str.parse().expect("bad bz2w worker count");
        let input = Cursor::new(data);
        let mut rdr = BzReader::parallel_workers(input, workers, workers * 2, k, true);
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

fn proc_stat() -> (u64, u64) {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<&str> = s.rsplit_once(')').unwrap().1.split_whitespace().collect();
    let minflt: u64 = fields[7].parse().unwrap();
    let ticks: u64 = fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
    (ticks, minflt)
}

fn vm_hwm_kib() -> u64 {
    let s = fs::read_to_string("/proc/self/status").unwrap();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .unwrap()
                .parse::<u64>()
                .unwrap();
        }
    }
    0
}

fn read_main_schedstat() -> (u64, u64) {
    let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") else {
        return (0, 0);
    };
    let mut it = s.split_whitespace();
    let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    (run, wait)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("usage: driver <bz2_path> <copies> <route> <mode> <warmups> [raw_check_path]");
        std::process::exit(2);
    }
    let bz2_path = &args[1];
    let copies: usize = args[2].parse().unwrap();
    let route = &args[3];
    let mode = &args[4];
    let warmups: usize = args[5].parse().unwrap();
    let raw_check = args.get(6).map(|p| fs::read(p).unwrap());

    let one = fs::read(bz2_path).unwrap();
    let mut buf = Vec::with_capacity(one.len() * copies);
    for _ in 0..copies {
        buf.extend_from_slice(&one);
    }
    let data = Source(Arc::new(buf));

    for _ in 0..warmups {
        configure_mode(mode);
        let (dw, _, _) = run(data.clone(), route, None);
        assert!(dw.bytes > 0);
    }

    configure_mode(mode);
    let (t0_ticks, t0_minflt) = proc_stat();
    let (m0_run, m0_wait) = read_main_schedstat();
    let t0 = Instant::now();
    let (d, scan_ns, decode_ns) = run(data.clone(), route, raw_check.as_deref());
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (m1_run, m1_wait) = read_main_schedstat();
    let (t1_ticks, t1_minflt) = proc_stat();
    let hwm = vm_hwm_kib();

    let ticks = t1_ticks.saturating_sub(t0_ticks);
    let minflt = t1_minflt.saturating_sub(t0_minflt);
    let main_run_ns = m1_run.saturating_sub(m0_run);
    let main_wait_ns = m1_wait.saturating_sub(m0_wait);

    #[cfg(overlay)]
    let st = mibz2::skel_stats();
    #[cfg(not(overlay))]
    let st = [0usize; 13];

    print!(
        "RESULT mode={} route={} copies={} bytes={} blocks={} sum={} wall_ns={} ticks={} minflt={} hwm_kib={} main_run_ns={} main_wait_ns={} workers={} lazy={} window={} fallback={} calls={} flat_used={} flat_ovf={} tours={} skel={} lanes={} fb_walk={} visits={} tour_cap={} spell_cap={} scratch_cap={} edges_cap={} inline_cap={}",
        mode,
        route,
        copies,
        d.bytes,
        d.blocks,
        d.sum,
        wall_ns,
        ticks,
        minflt,
        hwm,
        main_run_ns,
        main_wait_ns,
        d.workers,
        d.lazy as u8,
        d.window,
        d.pool_fallback as u8,
        st[0],
        st[1],
        st[2],
        st[3],
        st[4],
        st[5],
        st[6],
        st[7],
        st[8],
        st[9],
        st[10],
        st[11],
        st[12],
    );

    #[cfg(diag)]
    {
        let ds = mibz2::skel_diag_stats();
        print!(
            " scan_ns={} decode_ns={} pass1_ns={} induce_ns={} wire_ns={} walk_ns={} walk_p1_ns={} walk_p2_ns={} scan_run_ns={} scan_wait_ns={} work_run_ns={} work_wait_ns={} magic_run_ns={} magic_wait_ns={} sum_tape_stop={} max_tape_peak={} sum_final_spell={} max_final_spell={} tail_ext={} tail_recl={} bytes_saved={} long_bands={} long_dedup={} long_shares={} sum_codes={} max_codes={} waves={} b0_c={} b0_ns={} b0_m={} b1_c={} b1_ns={} b1_m={} b2_c={} b2_ns={} b2_m={} b3_c={} b3_ns={} b3_m={}",
            scan_ns,
            decode_ns,
            ds[0], ds[1], ds[2], ds[3], ds[4], ds[5],
            ds[6], ds[7], ds[8], ds[9], ds[10], ds[11],
            ds[12], ds[13], ds[14], ds[15], ds[16], ds[17], ds[18],
            ds[19], ds[20], ds[21], ds[22], ds[23], ds[24],
            ds[25], ds[26], ds[27],
            ds[28], ds[29], ds[30],
            ds[31], ds[32], ds[33],
            ds[34], ds[35], ds[36],
        );
    }
    let _ = (scan_ns, decode_ns);
    println!();
}
