//! Matched first-touch probe (research only; copied into a throwaway copy of the pinned source as
//! examples/ft_probe.rs, never into src/). One JSON line on stdout per run.
//!
//!   ft_probe micro W MAP PAGES PACE_NS DUMP     W workers write the Wikidata x4 output (same total bytes, same
//!                                               block-sized segments) into fresh or already populated pages
//!   ft_probe insitu THREADS INPUT [drop]                 the public `mibz2::decode_parallel` once (a first call), the
//!                                               result dropped afterwards
//!
//!   MAP    shared    one mapping from the global allocator, `alloc_zeroed`, exactly as `demand_zero::try_zeroed`
//!                    does for the direct route; segment k sits at the prefix sum of the sizes before it
//!          separate  one mapping per worker (mmap, a PROT_NONE guard behind each so no two merge), the worker's
//!                    segments contiguous in its own mapping, in the same order
//!   PAGES  fresh     the pages are not touched before the bracket
//!          populated every page was written once by the main thread before the bracket
//!   PACE_NS  0: workers do nothing but write. N > 0: before each segment a worker spins N ns per 4 KiB of that
//!          segment, jittered by a fixed pseudo-random factor of +-15% per segment (the same in every arm), the
//!          way a block's decode precedes its spelling. This is a stand-in for compute that touches no memory.
//!   DUMP   a lv_capture dump of Wikidata x1: only each block's output length is read; x4 is that list four times
//!
//! Env: FT_CPUS (comma list, one logical CPU per worker, distinct physical cores), FT_MAIN_CPU,
//!   FT_X (repeat count of the block list, default 4), FT_BLOCKS (use only the first N blocks of x1, default all),
//!   FT_PERF_CTL / FT_PERF_ACK (perf stat or perf record --control fifos: only the bracket is counted).
use std::alloc::{alloc_zeroed, dealloc, Layout};
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

extern "C" {
    fn mmap(a: *mut u8, l: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut u8;
    fn munmap(a: *mut u8, l: usize) -> i32;
    fn mprotect(a: *mut u8, l: usize, p: i32) -> i32;
    fn sched_setaffinity(pid: i32, size: usize, mask: *const u64) -> i32;
    fn getrusage(who: i32, ru: *mut Ru) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Ru {
    ut_s: i64,
    ut_us: i64,
    st_s: i64,
    st_us: i64,
    maxrss: i64,
    ixrss: i64,
    idrss: i64,
    isrss: i64,
    minflt: i64,
    majflt: i64,
    nswap: i64,
    inblock: i64,
    oublock: i64,
    msgsnd: i64,
    msgrcv: i64,
    nsignals: i64,
    nvcsw: i64,
    nivcsw: i64,
}

fn ru(who: i32) -> Ru {
    let mut r = Ru::default();
    // SAFETY: `r` is a properly sized, writable struct rusage (x86_64 Linux layout) that outlives the call.
    let rc = unsafe { getrusage(who, &mut r) };
    assert_eq!(rc, 0, "getrusage");
    r
}
fn us(s: i64, u: i64) -> f64 {
    s as f64 * 1e6 + u as f64
}
/// (user us, system us, minor faults, major faults, voluntary and involuntary switches) between two readings
fn delta(a: &Ru, b: &Ru) -> (f64, f64, i64, i64, i64) {
    (
        us(b.ut_s, b.ut_us) - us(a.ut_s, a.ut_us),
        us(b.st_s, b.st_us) - us(a.st_s, a.st_us),
        b.minflt - a.minflt,
        b.majflt - a.majflt,
        (b.nvcsw + b.nivcsw) - (a.nvcsw + a.nivcsw),
    )
}

fn pin(cpu: usize) {
    let mut mask = [0u64; 16];
    mask[cpu / 64] |= 1 << (cpu % 64);
    // SAFETY: `mask` is a 128-byte CPU set that outlives the call; pid 0 is the calling thread.
    let rc = unsafe { sched_setaffinity(0, std::mem::size_of_val(&mask), mask.as_ptr()) };
    assert_eq!(rc, 0, "sched_setaffinity({cpu})");
}

struct Ctl {
    ctl: Option<std::fs::File>,
    ack: Option<std::io::BufReader<std::fs::File>>,
}
impl Ctl {
    fn open() -> Self {
        match (std::env::var("FT_PERF_CTL"), std::env::var("FT_PERF_ACK")) {
            (Ok(c), Ok(a)) => Ctl {
                ctl: Some(std::fs::OpenOptions::new().write(true).open(c).expect("open ctl fifo")),
                ack: Some(std::io::BufReader::new(std::fs::File::open(a).expect("open ack fifo"))),
            },
            _ => Ctl { ctl: None, ack: None },
        }
    }
    fn send(&mut self, cmd: &[u8]) {
        if let (Some(c), Some(a)) = (&mut self.ctl, &mut self.ack) {
            c.write_all(cmd).expect("write ctl");
            c.flush().expect("flush ctl");
            let mut line = String::new();
            let _ = a.read_line(&mut line);
        }
    }
}

fn read_u32(d: &[u8], i: &mut usize) -> usize {
    let v = u32::from_le_bytes(d[*i..*i + 4].try_into().unwrap());
    *i += 4;
    v as usize
}
/// Each block's output length, from a lv_capture dump (the same record layout lv_pmu reads).
fn block_lens(path: &str) -> Vec<usize> {
    let d = std::fs::read(path).expect("read dump");
    let (mut i, mut out) = (0, vec![]);
    while i < d.len() {
        out.push(read_u32(&d, &mut i));
        let sl = read_u32(&d, &mut i);
        i += sl;
        let ns = read_u32(&d, &mut i);
        i += 6 * ns;
        let np = read_u32(&d, &mut i);
        i += 2 * np;
        let nsl = read_u32(&d, &mut i);
        i += 16 * nsl;
        let nw = read_u32(&d, &mut i);
        i += nw;
        let nl = read_u32(&d, &mut i);
        i += nl;
    }
    out
}

fn env_usize(k: &str, d: usize) -> usize {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}
fn cpus(k: &str, n: usize) -> Vec<usize> {
    match std::env::var(k) {
        Ok(s) => {
            let v: Vec<usize> = s.split(',').map(|x| x.trim().parse().expect("cpu")).collect();
            assert!(v.len() >= n, "{k} lists {} CPUs, {n} needed", v.len());
            v
        }
        Err(_) => (0..n).collect(),
    }
}

fn smaps_kb(key: &str) -> i64 {
    std::fs::read_to_string("/proc/self/smaps_rollup")
        .ok()
        .and_then(|t| t.lines().find(|l| l.starts_with(key)).and_then(|l| l.split_whitespace().nth(1).and_then(|x| x.parse().ok())))
        .unwrap_or(-1)
}
fn vmas() -> usize {
    std::fs::read_to_string("/proc/self/maps").map(|t| t.lines().count()).unwrap_or(0)
}
fn thp_enabled() -> String {
    std::fs::read_to_string("/sys/kernel/mm/transparent_hugepage/enabled").unwrap_or_default().trim().to_string()
}

/// Fixed per-segment jitter in [-1, 1): the same sequence in every arm.
fn jitter(k: usize) -> f64 {
    let h = (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40;
    (h as f64 / (1u64 << 23) as f64) - 1.0
}

fn spin_ns(ns: f64) {
    if ns <= 0.0 {
        return;
    }
    let t = Instant::now();
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    loop {
        for _ in 0..32 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        }
        std::hint::black_box(x);
        if t.elapsed().as_nanos() as f64 >= ns {
            break;
        }
    }
}

struct Ptr(*mut u8);
// SAFETY: each worker writes only the segments assigned to it, which are disjoint byte ranges of the mappings.
unsafe impl Send for Ptr {}
unsafe impl Sync for Ptr {}

struct Seg {
    k: usize,
    base: usize, // index into the mapping list
    off: usize,
    len: usize,
}

struct WorkerOut {
    end_us: f64,
    ut_us: f64,
    st_us: f64,
    minflt: i64,
    spin_us: f64,
}

fn micro(args: &[String]) {
    let w: usize = args[0].parse().unwrap();
    let separate = match args[1].as_str() {
        "shared" => false,
        "separate" => true,
        m => panic!("map {m}"),
    };
    let populated = match args[2].as_str() {
        "fresh" => false,
        "populated" => true,
        m => panic!("pages {m}"),
    };
    let pace_ns: f64 = args[3].parse().unwrap();
    let mut lens = block_lens(&args[4]);
    let nb = env_usize("FT_BLOCKS", lens.len()).min(lens.len());
    lens.truncate(nb);
    let x = env_usize("FT_X", 4);
    let sizes: Vec<usize> = (0..x).flat_map(|_| lens.iter().copied()).collect();
    let total: usize = sizes.iter().sum();
    let cpu = cpus("FT_CPUS", w);
    let main_cpu = env_usize("FT_MAIN_CPU", cpu[0]);
    pin(main_cpu);

    // layout: segment k belongs to worker k % w; where it lives depends on the mapping arm
    let mut segs: Vec<Vec<Seg>> = (0..w).map(|_| vec![]).collect();
    let mut map_len = vec![0usize; if separate { w } else { 1 }];
    if separate {
        for (k, &len) in sizes.iter().enumerate() {
            let wk = k % w;
            segs[wk].push(Seg { k, base: wk, off: map_len[wk], len });
            map_len[wk] += len;
        }
    } else {
        for (k, &len) in sizes.iter().enumerate() {
            segs[k % w].push(Seg { k, base: 0, off: map_len[0], len });
            map_len[0] += len;
        }
    }
    let pages_of = |l: usize| l.div_ceil(4096);
    let map_pages: usize = map_len.iter().map(|&l| pages_of(l)).sum();

    let r0 = ru(0);
    let (mut ptrs, mut layouts): (Vec<Ptr>, Vec<Option<Layout>>) = (vec![], vec![]);
    for &l in &map_len {
        let l = pages_of(l) * 4096;
        if separate {
            // SAFETY: anonymous private mapping, owned here and unmapped by `release` below. The guard that
            // follows is made PROT_NONE so adjacent mappings cannot merge into one VMA.
            unsafe {
                let p = mmap(std::ptr::null_mut(), l + (2 << 20), 3, 0x22, -1, 0);
                assert!(p as isize != -1, "mmap");
                assert_eq!(mprotect(p.add(l), 2 << 20, 0), 0, "mprotect guard");
                ptrs.push(Ptr(p));
            }
            layouts.push(None);
        } else {
            let lay = Layout::from_size_align(l, 1).unwrap();
            // SAFETY: nonzero size; the pointer is freed with the same layout in `release`. Untouched
            // zero pages, as demand_zero::try_zeroed obtains them for the direct route.
            let p = unsafe { alloc_zeroed(lay) };
            assert!(!p.is_null(), "alloc_zeroed");
            ptrs.push(Ptr(p));
            layouts.push(Some(lay));
        }
    }
    let r_alloc = ru(0);
    if populated {
        for (i, p) in ptrs.iter().enumerate() {
            let pages = pages_of(map_len[i]);
            for pg in 0..pages {
                // SAFETY: inside this mapping; a one-byte store populates the page, the workers rewrite it.
                unsafe { p.0.add(pg * 4096).write_volatile(0xA5) };
            }
        }
    }
    let r_pre = ru(0);
    let vma_count = vmas();

    let ready = AtomicUsize::new(0);
    let go = AtomicBool::new(false);
    let mut ctl = Ctl::open();
    let t0_cell = std::sync::OnceLock::<Instant>::new();
    let (mut outs, wall_us, rb, ra) = std::thread::scope(|s| {
        let hs: Vec<_> = (0..w)
            .map(|i| {
                let (ptrs, segs, ready, go, t0_cell) = (&ptrs, &segs[i], &ready, &go, &t0_cell);
                let cpu_i = cpu[i];
                s.spawn(move || {
                    pin(cpu_i);
                    let src: Vec<u8> = (0..65536u32).map(|v| (v.wrapping_mul(31) ^ i as u32) as u8).collect();
                    ready.fetch_add(1, Ordering::Release);
                    while !go.load(Ordering::Acquire) {
                        std::hint::spin_loop();
                    }
                    let t0 = *t0_cell.get().unwrap();
                    let a = ru(1);
                    let mut spin_us = 0.0;
                    let mut sp = 0usize;
                    for sg in segs {
                        if pace_ns > 0.0 {
                            let ns = pace_ns * pages_of(sg.len) as f64 * (1.0 + 0.15 * jitter(sg.k));
                            let t = Instant::now();
                            spin_ns(ns);
                            spin_us += t.elapsed().as_secs_f64() * 1e6;
                        }
                        let mut o = 0;
                        while o < sg.len {
                            let n = (sg.len - o).min(4096);
                            // SAFETY: [sg.off + o, +n) lies inside mapping `sg.base` (offsets are prefix sums of
                            // the sizes, mappings are rounded up to pages) and inside no other worker's segment;
                            // `src` holds at least n bytes from `sp` as sp + n <= 65536.
                            unsafe { std::ptr::copy_nonoverlapping(src.as_ptr().add(sp), ptrs[sg.base].0.add(sg.off + o), n) };
                            o += n;
                            sp = (sp + 4096) & 65535;
                        }
                    }
                    let end = t0.elapsed().as_secs_f64() * 1e6;
                    let b = ru(1);
                    let (ut, st, mf, _, _) = delta(&a, &b);
                    WorkerOut { end_us: end, ut_us: ut, st_us: st, minflt: mf, spin_us }
                })
            })
            .collect();
        while ready.load(Ordering::Acquire) < w {
            std::thread::yield_now();
        }
        ctl.send(b"enable\n");
        let rb = ru(0);
        let t0 = Instant::now();
        t0_cell.set(t0).ok();
        go.store(true, Ordering::Release);
        let outs: Vec<WorkerOut> = hs.into_iter().map(|h| h.join().unwrap()).collect();
        let wall = t0.elapsed().as_secs_f64() * 1e6;
        let ra = ru(0);
        ctl.send(b"disable\n");
        (outs, wall, rb, ra)
    });
    let huge_kb = smaps_kb("AnonHugePages");
    let rss_kb = smaps_kb("Rss");
    let (ut, st, mf, maj, sw) = delta(&rb, &ra);

    let t_free = Instant::now();
    let rf0 = ru(0);
    for (p, lay) in ptrs.iter().zip(&layouts) {
        match lay {
            // SAFETY: allocated above with this layout and not freed before.
            Some(l) => unsafe { dealloc(p.0, *l) },
            None => {
                let l = pages_of(map_len[ptrs.iter().position(|q| std::ptr::eq(q, p)).unwrap()]) * 4096;
                // SAFETY: the mapping made above, `l` plus its guard.
                unsafe { munmap(p.0, l + (2 << 20)) };
            }
        }
    }
    let free_us = t_free.elapsed().as_secs_f64() * 1e6;
    let rf1 = ru(0);
    let (_, free_st, _, _, _) = delta(&rf0, &rf1);

    outs.sort_by(|a, b| a.end_us.partial_cmp(&b.end_us).unwrap());
    let ends: Vec<String> = outs.iter().map(|o| format!("{:.0}", o.end_us)).collect();
    let (a_ut, a_st, a_mf, _, _) = delta(&r0, &r_alloc);
    let (p_ut, p_st, p_mf, _, _) = delta(&r_alloc, &r_pre);
    println!(
        "{{\"mode\":\"micro\",\"w\":{w},\"map\":\"{}\",\"pages\":\"{}\",\"pace_ns\":{pace_ns},\"bytes\":{total},\"map_pages\":{map_pages},\
\"segments\":{},\"wall_us\":{wall_us:.0},\"ut_us\":{ut:.0},\"st_us\":{st:.0},\"minflt\":{mf},\"majflt\":{maj},\"switches\":{sw},\
\"worker_end_us\":[{}],\"worker_ut_us\":{:.0},\"worker_st_us\":{:.0},\"worker_minflt\":{},\"spin_us\":{:.0},\
\"alloc_minflt\":{a_mf},\"alloc_ut_us\":{a_ut:.0},\"alloc_st_us\":{a_st:.0},\"pre_minflt\":{p_mf},\"pre_ut_us\":{p_ut:.0},\"pre_st_us\":{p_st:.0},\
\"free_us\":{free_us:.0},\"free_st_us\":{free_st:.0},\"anon_huge_kb\":{huge_kb},\"rss_kb\":{rss_kb},\"vmas\":{vma_count},\"thp\":\"{}\"}}",
        args[1],
        args[2],
        sizes.len(),
        ends.join(","),
        outs.iter().map(|o| o.ut_us).sum::<f64>(),
        outs.iter().map(|o| o.st_us).sum::<f64>(),
        outs.iter().map(|o| o.minflt).sum::<i64>(),
        outs.iter().map(|o| o.spin_us).sum::<f64>(),
        thp_enabled().replace('"', ""),
    );
}

fn insitu(args: &[String]) {
    let threads: usize = args[0].parse().unwrap();
    let data = std::fs::read(&args[1]).expect("read input");
    let mut ctl = Ctl::open();
    // `drop` as a third argument moves the counted bracket from the call to the free of its result
    let bracket_drop = args.get(2).map(String::as_str) == Some("drop");
    let rb = ru(0);
    if !bracket_drop {
        ctl.send(b"enable\n");
    }
    let t = Instant::now();
    let out = mibz2::decode_parallel(&data, threads).expect("decode_parallel");
    let call_us = t.elapsed().as_secs_f64() * 1e6;
    if !bracket_drop {
        ctl.send(b"disable\n");
    }
    let ra = ru(0);
    let (ut, st, mf, maj, sw) = delta(&rb, &ra);
    let huge_kb = smaps_kb("AnonHugePages");
    let rss_kb = smaps_kb("Rss");
    let len = out.len();
    let t = Instant::now();
    let rf0 = ru(0);
    if bracket_drop {
        ctl.send(b"enable\n");
    }
    drop(out);
    if bracket_drop {
        ctl.send(b"disable\n");
    }
    let free_us = t.elapsed().as_secs_f64() * 1e6;
    let rf1 = ru(0);
    let (_, free_st, free_mf, _, _) = delta(&rf0, &rf1);
    println!(
        "{{\"mode\":\"insitu\",\"threads\":{threads},\"len\":{len},\"call_us\":{call_us:.0},\"ut_us\":{ut:.0},\"st_us\":{st:.0},\"minflt\":{mf},\"majflt\":{maj},\
\"switches\":{sw},\"free_us\":{free_us:.0},\"free_st_us\":{free_st:.0},\"free_minflt\":{free_mf},\"anon_huge_kb\":{huge_kb},\"rss_kb\":{rss_kb},\"thp\":\"{}\"}}",
        thp_enabled().replace('"', "")
    );
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("micro") => micro(&a[2..]),
        Some("insitu") => insitu(&a[2..]),
        _ => {
            eprintln!("usage: ft_probe micro W shared|separate fresh|populated PACE_NS DUMP | insitu THREADS INPUT [drop]");
            std::process::exit(2);
        }
    }
}
