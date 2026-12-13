//! Unified exactness-verification, stage-dissection, and timed benchmark driver.
//! Zero unsafe code (`#![forbid(unsafe_code)]`).
//! Emits structured tab-separated metrics including wall ms, timed-pass `/proc/self/stat` CPU
//! ticks, `/proc/self/schedstat` nanosecond CPU/wait, `VmHWM` peak RSS, `minflt`, and exact
//! per-worker retained scratch capacities.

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

#[derive(Default, Clone, Copy)]
struct ProcSnap {
    utime: u64,
    stime: u64,
    minflt: u64,
    exec_ns: u64,
    delay_ns: u64,
    hwm_kib: usize,
}

fn read_proc() -> ProcSnap {
    let mut p = ProcSnap::default();
    if let Ok(s) = fs::read_to_string("/proc/self/stat") {
        if let Some(pos) = s.rfind(')') {
            let fields: Vec<&str> = s[pos + 2..].split_whitespace().collect();
            if fields.len() > 13 {
                p.minflt = fields[7].parse().unwrap_or(0);
                p.utime = fields[11].parse().unwrap_or(0);
                p.stime = fields[12].parse().unwrap_or(0);
            }
        }
    }
    if let Ok(s) = fs::read_to_string("/proc/self/schedstat") {
        let mut it = s.split_whitespace();
        p.exec_ns = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        p.delay_ns = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    }
    if let Ok(s) = fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                p.hwm_kib = rest
                    .split_whitespace()
                    .next()
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(0);
            }
        }
    }
    p
}

fn reset_stats() {
    #[cfg(overlay)]
    mibz2::bounded_reset_stats();
}

fn get_stats() -> [u64; 12] {
    #[cfg(overlay)]
    {
        mibz2::bounded_stats()
    }
    #[cfg(not(overlay))]
    {
        [0; 12]
    }
}

fn get_diag_stats() -> [u64; 19] {
    #[cfg(overlay)]
    {
        mibz2::bounded_diag_stats()
    }
    #[cfg(not(overlay))]
    {
        [0; 19]
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!(
            "usage: driver <verify|bench|diag> <corpus.bz2> <route> [copies] [slots] [raw_ref]"
        );
        std::process::exit(2);
    }
    let cmd = &args[1];
    let corpus_path = &args[2];
    let route = &args[3];
    let copies: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(4);
    let slots_override: Option<usize> =
        args.get(5)
            .and_then(|s| if s == "default" { None } else { s.parse().ok() });
    let raw_path = args.get(6).map(|s| s.as_str());

    let single = fs::read(corpus_path).expect("read corpus");
    let mut repeated = Vec::with_capacity(single.len() * copies);
    for _ in 0..copies {
        repeated.extend_from_slice(&single);
    }
    let data = Source(Arc::new(repeated));
    let single_src = Source(Arc::new(single));

    if cmd == "verify" {
        let raw = fs::read(raw_path.expect("raw_ref required for verify")).expect("read raw");
        reset_stats();
        let d = run_route(data, route, slots_override, Some(&raw));
        let st = get_stats();
        assert_eq!(d.bytes, raw.len() * copies, "total decoded byte mismatch");
        println!(
            "VERIFY_OK\troute={route}\tbytes={}\tblocks={}\tfold={}\topen={}\toverflows={}\ttours={}\tlanes={}\tfallback={}\tvisits={}\ttour_cap={}\tspell_cap={}\tflat_cap={}\tedges_cap={}\tinline_cap={}\ttape_bytes={}",
            d.bytes, d.blocks, d.sum,
            st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7], st[8], st[9], st[10], st[11]
        );
        return;
    }

    // Warmup 1x pass so pages and caches are warm (same across all arms)
    let _ = run_route(single_src, route, slots_override, None);

    reset_stats();
    let p0 = read_proc();
    let t0 = Instant::now();
    let d = run_route(data, route, slots_override, None);
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let p1 = read_proc();
    let st = get_stats();
    let dg = get_diag_stats();

    let dticks = (p1.utime.saturating_sub(p0.utime)) + (p1.stime.saturating_sub(p0.stime));
    let dminflt = p1.minflt.saturating_sub(p0.minflt);
    let dexec_ns = p1.exec_ns.saturating_sub(p0.exec_ns);
    let ddelay_ns = p1.delay_ns.saturating_sub(p0.delay_ns);

    if cmd == "diag" {
        println!(
            "DIAG\troute={route}\twall_ms={wall_ms:.3}\tticks={dticks}\tmain_run_ns={dexec_ns}\tmain_delay_ns={ddelay_ns}\thwm_kib={}\tminflt={dminflt}\tbytes={}\tblocks={}\tfold={}\topen={}\toverflows={}\ttours={}\tlanes={}\tfallback={}\tvisits={}\ttour_cap={}\tspell_cap={}\tflat_cap={}\tedges_cap={}\tinline_cap={}\ttape_bytes={}\tpass1_ns={}\tinduce_ns={}\twire_ns={}\twalk_ns={}\tscan_run_ns={}\tscan_wait_ns={}\twork_run_ns={}\twork_wait_ns={}\tmagic_run_ns={}\tmax_codes={}\tsum_codes={}\tsum_long={}\tmax_spell_used={}\tsum_spell_used={}\tmax_flat_stop={}\tv_lt128={}\tv_lt224={}\tv_lt256={}\tv_ge256={}",
            p1.hwm_kib, d.bytes, d.blocks, d.sum,
            st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7], st[8], st[9], st[10], st[11],
            dg[0], dg[1], dg[2], dg[3], dg[4], dg[5], dg[6], dg[7], dg[8],
            dg[9], dg[10], dg[11], dg[12], dg[13], dg[14], dg[15], dg[16], dg[17], dg[18]
        );
    } else {
        println!(
            "BENCH\troute={route}\twall_ms={wall_ms:.3}\tticks={dticks}\tmain_run_ns={dexec_ns}\tmain_delay_ns={ddelay_ns}\thwm_kib={}\tminflt={dminflt}\tbytes={}\tblocks={}\tfold={}\topen={}\toverflows={}\ttours={}\tlanes={}\tfallback={}\tvisits={}\ttour_cap={}\tspell_cap={}\tflat_cap={}\tedges_cap={}\tinline_cap={}\ttape_bytes={}",
            p1.hwm_kib, d.bytes, d.blocks, d.sum,
            st[0], st[1], st[2], st[3], st[4], st[5], st[6], st[7], st[8], st[9], st[10], st[11]
        );
    }
}
