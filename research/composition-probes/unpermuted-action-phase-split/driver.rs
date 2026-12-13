//! Matched benchmark, exactness, and census driver for `unpermuted-action-phase-split`.
//! Supports `seq`, `bz_w1..3`, `bz_w3_s2` (2*W slots), and `pool_w1..3` on Wikidata xN.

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
        let (workers, slot_mult) = if let Some(w_str) = rest.strip_suffix("_s2") {
            (w_str.parse::<usize>().expect("bad bz worker"), 2usize)
        } else {
            (
                rest.parse::<usize>().expect("bad bz worker"),
                mibz2::parallel::SLOTS_PER_THREAD,
            )
        };
        let input = Cursor::new(data);
        let mut rdr = BzReader::parallel_workers(input, workers, workers * slot_mult, k, true);
        let dec = rdr.parallel_decoder().unwrap();
        d.workers = dec.threads();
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
        let workers: usize = w_str.parse().expect("bad pool worker");
        d.workers = workers;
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

fn configure(arm_name: &str, slab: usize, quantum: usize, m_cut: usize) {
    #[cfg(overlay)]
    {
        let code = match arm_name {
            "C" => 0u8,
            "FT" => 1u8,
            "WB_L" => 2u8,
            "UPW_4" => 3u8,
            "UPW_8" => 4u8,
            "HYB" => 5u8,
            _ => panic!("bad arm: {arm_name}"),
        };
        mibz2::probe_configure(code, slab, quantum, m_cut);
    }
    #[cfg(not(overlay))]
    {
        let _ = (slab, quantum, m_cut);
        assert_eq!(arm_name, "U", "stock binary only accepts arm U");
    }
}

fn proc_stat() -> (u64, u64) {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<&str> = s.rsplit_once(')').unwrap().1.split_whitespace().collect();
    let minflt: u64 = fields[7].parse().unwrap();
    let ticks: u64 = fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
    (ticks, minflt)
}

fn read_vm_hwm_kib() -> u64 {
    let s = fs::read_to_string("/proc/self/status").unwrap();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.split_whitespace().next().unwrap().parse().unwrap();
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
    if args.len() < 5 {
        eprintln!(
            "usage: driver ARM ROUTE BZ2_PATH COPIES [RAW_CHECK_PATH] [--slab N] [--quantum N] [--mcut N] [--no-warmup]"
        );
        std::process::exit(2);
    }
    let arm = &args[1];
    let route = &args[2];
    let bz2_path = &args[3];
    let copies: usize = args[4].parse().unwrap();
    let mut raw_path: Option<String> = None;
    let mut slab = 2048usize;
    let mut quantum = 64usize;
    let mut m_cut = 65_536usize;
    let mut warmup = true;

    let mut i = 5;
    while i < args.len() {
        match args[i].as_str() {
            "--slab" => {
                slab = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--quantum" => {
                quantum = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--mcut" => {
                m_cut = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--no-warmup" => {
                warmup = false;
                i += 1;
            }
            other => {
                raw_path = Some(other.to_string());
                i += 1;
            }
        }
    }

    let single = fs::read(bz2_path).expect("read bz2");
    let mut buf = Vec::with_capacity(single.len() * copies);
    for _ in 0..copies {
        buf.extend_from_slice(&single);
    }
    let data = Source(Arc::new(buf));
    let raw_check = raw_path.map(|p| fs::read(p).expect("read raw"));

    // Untimed warmup pass (populates allocator & verifies parity if raw_check given)
    if warmup {
        configure(arm, slab, quantum, m_cut);
        let (w_del, _, _) = run(data.clone(), route, raw_check.as_deref());
        assert!(w_del.bytes > 0);
    }

    // Timed pass
    configure(arm, slab, quantum, m_cut);
    let (t0_ticks, f0) = proc_stat();
    let (m0_run, m0_wait) = read_main_schedstat();
    let t0 = Instant::now();
    let (del, scan_ns, decode_ns) = run(data, route, raw_check.as_deref());
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (m1_run, m1_wait) = read_main_schedstat();
    let (t1_ticks, f1) = proc_stat();
    let hwm = read_vm_hwm_kib();

    #[cfg(overlay)]
    let st = mibz2::probe_stats();
    #[cfg(not(overlay))]
    let st = [0usize; 16];

    #[cfg(overlay)]
    let cd = mibz2::probe_census_and_diag();
    #[cfg(not(overlay))]
    let cd = [0u64; 26];

    println!(
        "RESULT arm={arm} route={route} slab={slab} q={quantum} mcut={m_cut} \
         bytes={} blocks={} fold={} wall_ms={:.3} ticks={} minflt={} rss_kib={} \
         main_run_ns={} main_wait_ns={} scan_ns={} decode_ns={} pool_fb={} \
         open={} wb={} ovf={} wblanes={} upw={} hyb_tour={} ft_tour={} fb={} visits={} \
         tour_cap={} spell_cap={} lscr_cap={} s16_cap={} act_b={} edges_cap={} upw_cap={}",
        del.bytes,
        del.blocks,
        del.sum,
        wall_ns as f64 / 1e6,
        t1_ticks.saturating_sub(t0_ticks),
        f1.saturating_sub(f0),
        hwm,
        m1_run.saturating_sub(m0_run),
        m1_wait.saturating_sub(m0_wait),
        scan_ns,
        decode_ns,
        u8::from(del.pool_fallback),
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
        st[13],
        st[14],
        st[15],
    );
    println!(
        "DIAG sum_codes={} max_codes={} a2={} a3={} a4={} a8={} a16={} along={} \
         ldedup={} lsamenode={} spell_live_sum={} spell_live_max={} act_b_sum={} \
         m_le_64k={} m_le_96k={} pass1_ns={} induce_ns={} wire_ns={} walk_ns={} rle_crc_ns={} \
         sc_run={} sc_wait={} wk_run={} wk_wait={} mg_run={} mg_wait={}",
        cd[0], cd[1], cd[2], cd[3], cd[4], cd[5], cd[6], cd[7], cd[8], cd[9], cd[10], cd[11],
        cd[12], cd[13], cd[14], cd[15], cd[16], cd[17], cd[18], cd[19], cd[20], cd[21], cd[22],
        cd[23], cd[24], cd[25],
    );
}
