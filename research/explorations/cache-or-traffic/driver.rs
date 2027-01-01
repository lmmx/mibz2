//! The cache-or-traffic run's driver (README.md). It uses public items of mibz2 only, so it builds in the unmodified release.
//!
//! - `decode FILE THREADS CALLS OUT_BYTES [WORKERS]`: the in-memory reader, one hashed and untimed pass and then CALLS timed ones, a JSON line
//!   each: wall, the process's processor time, the decoder the dispatch chose, its demand loads that hit and missed the shared cache, and the
//!   bytes the whole machine read from and wrote to memory, and the lines that the processors named in `BESIDE_CPUS` (the neighbour's) asked for
//!   and the shared cache did not have. A count the machine does not give is null.
//! - `hold THREADS KIB`: threads that read one shared buffer over and over, to keep it in the shared cache. The lines of a page are taken out of
//!   order, so that what has to be fetched again is asked for by the loads and counted, and not by a prefetcher.
//! - `move THREADS MB_A_SECOND`: threads that read from memory with non-temporal prefetches and write with non-temporal stores, two bytes
//!   to one, at a set rate over buffers far larger than the cache. Neither should leave much in the shared cache, which the run checks.
//! - `inherits`: whether this process's counters count the threads it starts later.
//! - `probe MS`: the machine's memory traffic over MS, with nothing of this process's.
use mibz2::parallel::{pool_workers, Machine};
use mibz2::Kernels;
use std::arch::x86_64::{_mm_prefetch, _mm_sfence, _mm_stream_si64, _MM_HINT_NTA};
use std::io::BufRead;
use std::sync::atomic::{AtomicU64, Ordering};

#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}
extern "C" {
    fn clock_gettime(clock: i32, at: *mut Timespec) -> i32;
    fn syscall(number: i64, ...) -> i64;
    fn read(fd: i32, buf: *mut std::ffi::c_void, n: usize) -> isize;
    fn madvise(at: *mut u8, n: usize, advice: i32) -> i32;
}

/// Nanoseconds: clock 1 is `CLOCK_MONOTONIC`, 2 `CLOCK_PROCESS_CPUTIME_ID`, every thread's
fn clock(which: i32) -> i64 {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: `t` is a valid `struct timespec` of 64-bit Linux, and lives across the call
    assert_eq!(unsafe { clock_gettime(which, &mut t) }, 0, "clock_gettime");
    t.sec * 1_000_000_000 + t.nsec
}

/// One counter: this process and the threads it starts later (`cpu` -1), or a whole machine's unit (`cpu` 0)
struct Counter(Option<i32>);

impl Counter {
    fn open(kind: u32, config: u64, cpu: i32) -> Counter {
        // `struct perf_event_attr` of 128 bytes (PERF_ATTR_SIZE_VER7): type, size, config, and the flag word at byte 40
        let mut attr = [0u64; 16];
        attr[0] = u64::from(kind) | 128 << 32;
        attr[1] = config;
        // (inherit 1<<1, and for the process's own counts user code only: exclude_kernel 1<<5, exclude_hv 1<<6)
        attr[5] = if cpu < 0 { 1 << 1 | 1 << 5 | 1 << 6 } else { 0 };
        attr[4] = 1 | 2; // (read_format: total time enabled, total time running)
        let pid: i32 = if cpu < 0 { 0 } else { -1 };
        // SAFETY: perf_event_open (298 on x86-64) reads 128 bytes of `attr`, which lives across the call
        let fd = unsafe { syscall(298, attr.as_ptr(), pid, cpu, -1i32, 8u64) };
        Counter((fd >= 0).then_some(fd as i32))
    }

    fn imc(event: &str) -> Counter {
        let base = "/sys/bus/event_source/devices/uncore_imc";
        let text = |p: &str| std::fs::read_to_string(format!("{base}/{p}")).ok();
        let config = text(&format!("events/{event}")).and_then(|s| u64::from_str_radix(s.trim().strip_prefix("event=0x")?, 16).ok());
        match (text("type").and_then(|s| s.trim().parse().ok()), config) {
            (Some(kind), Some(config)) => Counter::open(kind, config, 0),
            _ => Counter(None),
        }
    }

    /// The count, or None where there is none or it was not counting all the time
    fn now(&self) -> Option<u64> {
        let mut v = [0u64; 3];
        // SAFETY: `v` holds the 24 bytes this read format gives
        let n = unsafe { read(self.0?, v.as_mut_ptr().cast(), 24) };
        (n == 24 && v[1] == v[2]).then_some(v[0])
    }
}

const NAMES: [&str; 5] = ["reads", "writes", "l3_hit", "l3_miss", "beside_miss"];

/// By `NAMES`: memory reads and writes of the machine (64-byte lines), this process's demand loads that hit and missed the shared cache, and
/// LONGEST_LAT_CACHE.MISS on each of the neighbour's processors, whoever runs there
struct Counters([Vec<Counter>; 5]);

impl Counters {
    fn open() -> Counters {
        // (a neighbour's own decode is given no processors to count, and counts nothing)
        let Ok(beside) = std::env::var("BESIDE_CPUS") else { return Counters(std::array::from_fn(|_| vec![Counter(None)])) };
        // (the two raw events below are this family's, so they are opened only where its memory controller is)
        let skylake = |event, cpu| if Counter::imc("data_reads").0.is_some() { Counter::open(4, event, cpu) } else { Counter(None) };
        Counters([
            vec![Counter::imc("data_reads")],
            vec![Counter::imc("data_writes")],
            vec![skylake(0x04d1, -1)],
            vec![skylake(0x20d1, -1)],
            beside.split(',').map(|c| skylake(0x412e, c.parse().unwrap())).collect(),
        ])
    }

    fn now(&self) -> [Option<u64>; 5] {
        self.0.each_ref().map(|all| all.iter().map(Counter::now).sum())
    }
}

fn json(before: &[Option<u64>], after: &[Option<u64>]) -> String {
    NAMES
        .iter()
        .zip(before.iter().zip(after))
        .map(|(name, (a, b))| {
            let scale = if matches!(*name, "reads" | "writes") { 64 } else { 1 };
            let v = a.zip(*b).map_or("null".into(), |(a, b)| (b.wrapping_sub(a) * scale).to_string());
            format!(",\"{name}\":{v}")
        })
        .collect()
}

/// Every byte hashed, or one a cache line
fn consume<R: BufRead>(mut r: R, whole: bool) -> (u64, u64) {
    let (mut bytes, mut h) = (0u64, 0xcbf2_9ce4_8422_2325u64);
    loop {
        let b = r.fill_buf().expect("decode");
        let n = b.len();
        if n == 0 {
            return (bytes, h);
        }
        h = b.iter().step_by(if whole { 1 } else { 64 }).fold(h, |h, &x| (h ^ u64::from(x)).wrapping_mul(0x100_0000_01b3));
        bytes += n as u64;
        r.consume(n);
    }
}

fn decode(a: &[String]) {
    let data: &'static [u8] = std::fs::read(&a[0]).expect("the file").leak();
    let (threads, calls, want): (usize, usize, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap());
    let forced: Option<Option<usize>> = a.get(4).map(|w| Some(w.parse().unwrap()).filter(|&w| w > 0));
    let route = forced.unwrap_or_else(|| pool_workers(threads, Kernels::detect(), &Machine::here())).map_or("stream".into(), |w| format!("pool {w}"));
    let open = || match forced {
        None => mibz2::BzReader::parallel_in_memory(data, threads),
        Some(workers) => mibz2::BzReader::parallel_in_memory_as(data, threads, workers),
    };
    let (bytes, hash) = consume(open(), true);
    assert_eq!(bytes, want, "output length");
    let count = Counters::open();
    for _ in 0..calls {
        let before = count.now();
        let (c0, t0) = (clock(2), clock(1));
        let (bytes, sum) = consume(open(), false);
        let (t1, c1) = (clock(1), clock(2));
        let after = count.now();
        std::hint::black_box(sum);
        assert_eq!(bytes, want, "output length");
        println!("{{\"ms\":{:.6},\"cpu\":{:.6},\"route\":\"{route}\",\"hash\":\"{hash:016x}\"{}}}", (t1 - t0) as f64 / 1e6, (c1 - c0) as f64 / 1e6, json(&before, &after));
    }
}

/// `words` zeroed and written once, on huge pages where the machine gives them
fn buffer(bytes: usize) -> Vec<u64> {
    let mut v: Vec<u64> = Vec::with_capacity(bytes / 8 + (4 << 20) / 8);
    // SAFETY: the range is this allocation's own, whole 2 MiB pages of it; MADV_HUGEPAGE (14) is advice and changes no contents
    unsafe {
        let at = v.as_mut_ptr().cast::<u8>();
        let skip = at.align_offset(2 << 20);
        madvise(at.add(skip), (v.capacity() * 8 - skip) & !((2 << 20) - 1), 14);
    }
    v.resize(bytes / 8, 1);
    v
}

fn hold(threads: usize, kib: usize) {
    let (buf, warm) = (buffer(kib << 10), AtomicU64::new(0));
    std::thread::scope(|s| {
        for t in 0..threads {
            let (buf, warm) = (&buf, &warm);
            s.spawn(move || {
                let pages = buf.len() / 512;
                loop {
                    let mut sum = 0u64;
                    for p in 0..pages {
                        let page = &buf[(p + pages * t / threads) % pages * 512..][..512];
                        for i in 0..64 {
                            sum = sum.wrapping_add(page[i * 29 % 64 * 8]);
                        }
                    }
                    std::hint::black_box(sum);
                    if warm.fetch_add(1, Ordering::Relaxed) == 8 * threads as u64 {
                        println!("ready");
                    }
                }
            });
        }
    });
}

fn shift(threads: usize, mb: u64) {
    const PAGE: usize = 512; // (words)
    std::thread::scope(|s| {
        for t in 0..threads {
            s.spawn(move || {
                let from = buffer(192 << 20);
                let mut to = buffer(96 << 20);
                // 8 pages read and 4 written a step, 48 KiB
                let step_ns = (49_152 * 1000 * threads as u64) as f64 / mb as f64;
                let (start, mut steps, mut r, mut w) = (clock(1), 0u64, 0usize, 0usize);
                loop {
                    let mut sum = 0u64;
                    for page in from[r..r + 8 * PAGE].chunks_exact(PAGE) {
                        // (lines out of order, so the prefetchers that fill the shared cache see no stream)
                        for i in 0..64 {
                            let (line, ahead) = (i * 29 % 64 * 8, (i + 8) * 29 % 64 * 8);
                            // SAFETY: a prefetch faults on nothing, and `ahead` is inside `page`
                            unsafe { _mm_prefetch::<_MM_HINT_NTA>(page.as_ptr().add(ahead).cast()) };
                            sum = sum.wrapping_add(page[line]);
                        }
                    }
                    for x in &mut to[w..w + 4 * PAGE] {
                        // SAFETY: `x` is an aligned, exclusively borrowed 8-byte word
                        unsafe { _mm_stream_si64((x as *mut u64).cast(), sum as i64) };
                    }
                    // SAFETY: SSE is part of x86-64
                    unsafe { _mm_sfence() };
                    r = (r + 8 * PAGE) % from.len();
                    w = (w + 4 * PAGE) % to.len();
                    steps += 1;
                    if t == 0 && steps == 200 {
                        println!("ready");
                    }
                    let due = start + (steps as f64 * step_ns) as i64;
                    while clock(1) < due {
                        std::hint::spin_loop();
                    }
                }
            });
        }
    });
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "decode" => decode(&a[1..]),
        "hold" => hold(a[1].parse().unwrap(), a[2].parse().unwrap()),
        "move" => shift(a[1].parse().unwrap(), a[2].parse().unwrap()),
        "probe" => {
            let count = Counters::open();
            let (before, t0) = (count.now(), clock(1));
            std::thread::sleep(std::time::Duration::from_millis(a[1].parse().unwrap()));
            let (after, t1) = (count.now(), clock(1));
            println!("{{\"ms\":{:.6}{}}}", (t1 - t0) as f64 / 1e6, json(&before, &after));
        }
        // a count of task time that threads started later are in, beside the clock's: the two have to agree (validate.py)
        "inherits" => {
            let (count, c0) = (Counter::open(1, 1, -1), clock(2));
            let before = count.now();
            std::thread::scope(|s| {
                for _ in 0..3 {
                    s.spawn(|| {
                        let until = clock(1) + 100_000_000;
                        while clock(1) < until {}
                    });
                }
            });
            let counted = count.now().zip(before).map(|(b, a)| (b - a) as f64 / (clock(2) - c0) as f64);
            println!("{}", counted.map_or("null".into(), |x| x.to_string()));
        }
        other => panic!("{other}?"),
    }
}
