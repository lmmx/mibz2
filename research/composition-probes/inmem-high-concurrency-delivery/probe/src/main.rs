//! Diagnostic and pricing harness for high-concurrency in-memory Read/lent delivery.
//!
//! Subcommands:
//! 1. `decode MODE FILE REQ_THREADS WORKERS_OR_PUB REPS`
//!    MODE: lent-hash | lent-ends | lent-json | read4m-hash | read64k-hash | read4m-json
//!    WORKERS_OR_PUB: <usize> (calls parallel_in_memory_as(..., Some(w)))
//!                    | pub   (calls parallel_in_memory)
//!                    | stream (calls parallel(Cursor::new))
//!    Env:
//!      VALIDATE=1        run untimed full-byte hash check before timed reps (and verify lent-ends)
//!      VALIDATE_ORACLE=1 compare full output hash against sequential BzReader::new
//!      CALLER_DELAY_US=N inject N microseconds of busy-spin per block on caller (controlled delay test)
//!
//! 2. `consumer-bench SIZE_KIB TOTAL_MIB NOISE_WORKERS NOISE_FILE`
//!    Measures standalone Hash, JsonScan, and memcpy+Hash throughput across working-set sizes
//!    (L1 / L2 / L3 / DRAM), solo or beside NOISE_WORKERS active bzip2 decoders.

use std::io::{BufRead, Cursor, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rusage {
    ru_utime: [i64; 2],
    ru_stime: [i64; 2],
    ru_maxrss: i64,
    ru_ixrss: i64,
    ru_idrss: i64,
    ru_isrss: i64,
    ru_minflt: i64,
    ru_majflt: i64,
    ru_nswap: i64,
    ru_inblock: i64,
    ru_oublock: i64,
    ru_msgsnd: i64,
    ru_msgrcv: i64,
    ru_nsignals: i64,
    ru_nvcsw: i64,
    ru_nivcsw: i64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

const RUSAGE_SELF: i32 = 0;
const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

#[inline]
fn ru() -> Rusage {
    let mut r = Rusage::default();
    unsafe {
        getrusage(RUSAGE_SELF, &mut r);
    }
    r
}

#[inline]
fn thread_cpu_ns() -> u64 {
    let mut ts = Timespec::default();
    unsafe {
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[inline]
fn rusage_ms(a: Rusage, b: Rusage) -> (f64, f64) {
    let u = (b.ru_utime[0] - a.ru_utime[0]) as f64 * 1e3
        + (b.ru_utime[1] - a.ru_utime[1]) as f64 / 1e3;
    let s = (b.ru_stime[0] - a.ru_stime[0]) as f64 * 1e3
        + (b.ru_stime[1] - a.ru_stime[1]) as f64 / 1e3;
    (u, s)
}

/// Exact copy of examples/ab.rs four-lane streaming hash (unmodified).
struct AbHash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
}

impl AbHash {
    fn new() -> Self {
        AbHash {
            h: [1, 2, 3, 4],
            tail: [0; 32],
            nt: 0,
            n: 0,
        }
    }

    #[inline]
    fn block(&mut self, b: &[u8]) {
        for (i, w) in b.chunks_exact(8).enumerate() {
            let w = u64::from_le_bytes(w.try_into().unwrap());
            self.h[i] = (self.h[i] ^ w)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .rotate_left(31);
        }
    }

    #[inline(never)]
    fn update(&mut self, mut b: &[u8]) {
        self.n += b.len() as u64;
        if self.nt > 0 {
            let k = (32 - self.nt).min(b.len());
            self.tail[self.nt..self.nt + k].copy_from_slice(&b[..k]);
            self.nt += k;
            b = &b[k..];
            if self.nt < 32 {
                return;
            }
            let t = self.tail;
            self.block(&t);
            self.nt = 0;
        }
        let mut c = b.chunks_exact(32);
        for x in &mut c {
            self.block(x);
        }
        let r = c.remainder();
        self.tail[..r.len()].copy_from_slice(r);
        self.nt = r.len();
    }

    fn finish(&self) -> String {
        let mut x = self.n;
        for (i, h) in self.h.iter().enumerate() {
            x = (x ^ h.rotate_left(i as u32 * 16)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        }
        for &b in &self.tail[..self.nt] {
            x = (x ^ b as u64).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        }
        format!("{x:016x}")
    }
}

/// Realistic downstream full-byte consumer: streaming JSONL record & Wikidata entity-id scanner.
/// Reads every byte sequentially, counts newlines and quotes, extracts decimal digits after
/// `"id":"Q` across arbitrary chunk boundaries, and folds a deterministic digest.
struct JsonScan {
    bytes: u64,
    lines: u64,
    quotes: u64,
    ids: u64,
    id_sum: u64,
    state: u8,
    cur_id: u64,
}

impl JsonScan {
    fn new() -> Self {
        JsonScan {
            bytes: 0,
            lines: 0,
            quotes: 0,
            ids: 0,
            id_sum: 0,
            state: 0,
            cur_id: 0,
        }
    }

    #[inline(never)]
    fn update(&mut self, b: &[u8]) {
        const PAT: &[u8; 7] = b"\"id\":\"Q";
        self.bytes += b.len() as u64;
        let mut st = self.state;
        let mut cur = self.cur_id;
        let mut lines = self.lines;
        let mut quotes = self.quotes;
        let mut ids = self.ids;
        let mut id_sum = self.id_sum;

        for &ch in b {
            if ch == b'\n' {
                lines += 1;
            }
            if ch == b'"' {
                quotes += 1;
            }
            if st < 7 {
                if ch == PAT[st as usize] {
                    st += 1;
                    if st == 7 {
                        cur = 0;
                    }
                } else {
                    st = u8::from(ch == b'"');
                }
            } else if ch.is_ascii_digit() {
                cur = cur.wrapping_mul(10).wrapping_add((ch - b'0') as u64);
            } else {
                ids += 1;
                id_sum = id_sum.wrapping_add(cur);
                st = u8::from(ch == b'"');
            }
        }
        self.state = st;
        self.cur_id = cur;
        self.lines = lines;
        self.quotes = quotes;
        self.ids = ids;
        self.id_sum = id_sum;
    }

    fn finish(&self) -> String {
        let mut x = self.bytes ^ self.lines.rotate_left(17) ^ self.quotes.rotate_left(33);
        x = (x ^ self.ids).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        x ^= self.id_sum;
        format!("{x:016x}:L{}:I{}", self.lines, self.ids)
    }
}

/// Endpoint-touch consumer (reads only first and last byte of each delivered slice).
struct EndsTouch {
    bytes: u64,
    acc: u64,
}

impl EndsTouch {
    fn new() -> Self {
        EndsTouch { bytes: 0, acc: 0 }
    }

    #[inline(never)]
    fn update(&mut self, b: &[u8]) {
        self.bytes += b.len() as u64;
        if let (Some(&first), Some(&last)) = (b.first(), b.last()) {
            self.acc = self
                .acc
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .wrapping_add(((first as u64) << 8) | (last as u64));
        }
    }

    fn finish(&self) -> String {
        format!("{:016x}", self.acc ^ self.bytes)
    }
}

/// Fast realistic downstream full-byte consumer: 64-bit SWAR newline + quote indexer
/// (analogous to simdjson stage-1 / line-splitting / ripgrep structural byte scan).
/// Runs at L3/DRAM memory bandwidth so cache residency directly affects throughput.
struct SwarNlScan {
    bytes: u64,
    newlines: u64,
    quotes: u64,
    acc: u64,
}

impl SwarNlScan {
    fn new() -> Self {
        SwarNlScan {
            bytes: 0,
            newlines: 0,
            quotes: 0,
            acc: 0,
        }
    }

    #[inline(never)]
    fn update(&mut self, b: &[u8]) {
        const NL: u64 = 0x0A0A_0A0A_0A0A_0A0A;
        const QT: u64 = 0x2222_2222_2222_2222;
        const LO: u64 = 0x0101_0101_0101_0101;
        const HI: u64 = 0x8080_8080_8080_8080;
        self.bytes += b.len() as u64;
        let mut nl = self.newlines;
        let mut qt = self.quotes;
        let mut acc = self.acc;
        let mut chunks = b.chunks_exact(8);
        for c in &mut chunks {
            let w = u64::from_le_bytes(c.try_into().unwrap());
            let x_nl = w ^ NL;
            let m_nl = x_nl.wrapping_sub(LO) & !x_nl & HI;
            let x_qt = w ^ QT;
            let m_qt = x_qt.wrapping_sub(LO) & !x_qt & HI;
            nl += m_nl.count_ones() as u64;
            qt += m_qt.count_ones() as u64;
            acc = acc.wrapping_add(m_nl ^ m_qt.rotate_left(7));
        }
        for &ch in chunks.remainder() {
            if ch == b'\n' {
                nl += 1;
            }
            if ch == b'"' {
                qt += 1;
            }
            acc = acc.wrapping_add(ch as u64);
        }
        self.newlines = nl;
        self.quotes = qt;
        self.acc = acc;
    }

    fn finish(&self) -> String {
        format!(
            "{:016x}:NL{}:Q{}",
            self.bytes ^ self.acc,
            self.newlines,
            self.quotes
        )
    }
}

enum Mode {
    LentHash,
    LentEnds,
    LentJson,
    LentSwarNl,
    Read4mHash,
    Read64kHash,
    Read4mJson,
    Read4mSwarNl,
}

impl Mode {
    fn parse(s: &str) -> Self {
        match s {
            "lent-hash" => Mode::LentHash,
            "lent-ends" => Mode::LentEnds,
            "lent-json" => Mode::LentJson,
            "lent-swar-nl" => Mode::LentSwarNl,
            "read4m-hash" => Mode::Read4mHash,
            "read64k-hash" => Mode::Read64kHash,
            "read4m-json" => Mode::Read4mJson,
            "read4m-swar-nl" => Mode::Read4mSwarNl,
            _ => panic!("unknown mode: {s}"),
        }
    }
}

enum Dispatch {
    Explicit(usize),
    Public,
    Stream,
}

impl Dispatch {
    fn parse(s: &str) -> Self {
        match s {
            "pub" => Dispatch::Public,
            "stream" => Dispatch::Stream,
            other => Dispatch::Explicit(other.parse().expect("workers usize")),
        }
    }
}

#[inline]
fn spin_us(us: u64) {
    if us == 0 {
        return;
    }
    let t0 = Instant::now();
    let ns = us * 1_000;
    while (t0.elapsed().as_nanos() as u64) < ns {
        std::hint::spin_loop();
    }
}

fn make_reader(
    data: Arc<[u8]>,
    req_threads: usize,
    dispatch: &Dispatch,
) -> mibz2::BzReader<Cursor<Arc<[u8]>>> {
    match dispatch {
        Dispatch::Explicit(w) => mibz2::BzReader::parallel_in_memory_as(data, req_threads, Some(*w)),
        Dispatch::Public => mibz2::BzReader::parallel_in_memory(data, req_threads),
        Dispatch::Stream => mibz2::BzReader::parallel(Cursor::new(data), req_threads),
    }
}

fn full_hash_check(data: &Arc<[u8]>, req_threads: usize, dispatch: &Dispatch) -> (u64, String) {
    let mut r = make_reader(data.clone(), req_threads, dispatch);
    let mut h = AbHash::new();
    let mut total = 0u64;
    loop {
        let b = r.fill_buf().expect("validate fill_buf");
        let n = b.len();
        if n == 0 {
            break;
        }
        h.update(b);
        total += n as u64;
        r.consume(n);
    }
    (total, h.finish())
}

fn seq_oracle_hash(data: &[u8]) -> (u64, String) {
    let mut r = mibz2::BzReader::new(Cursor::new(data));
    let mut h = AbHash::new();
    let mut total = 0u64;
    loop {
        let b = r.fill_buf().expect("seq oracle");
        let n = b.len();
        if n == 0 {
            break;
        }
        h.update(b);
        total += n as u64;
        r.consume(n);
    }
    (total, h.finish())
}

fn run_decode(args: &[String]) {
    let mode = Mode::parse(&args[0]);
    let path = &args[1];
    let req_threads: usize = args[2].parse().expect("req_threads");
    let dispatch = Dispatch::parse(&args[3]);
    let reps: usize = args[4].parse().expect("reps");
    let delay_us: u64 = std::env::var("CALLER_DELAY_US")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let do_validate = std::env::var("VALIDATE").map_or(true, |v| v != "0");
    let do_oracle = std::env::var("VALIDATE_ORACLE").is_ok_and(|v| v == "1");

    let data: Arc<[u8]> = Arc::from(std::fs::read(path).expect("read input"));

    let want = if do_validate {
        let got = full_hash_check(&data, req_threads, &dispatch);
        if do_oracle {
            let oracle = seq_oracle_hash(&data);
            assert_eq!(got, oracle, "output mismatch vs sequential BzReader::new");
        }
        Some(got)
    } else {
        None
    };

    for rep in 0..reps {
        let r0 = ru();
        let c0 = thread_cpu_ns();
        let t0 = Instant::now();

        let mut reader = make_reader(data.clone(), req_threads, &dispatch);
        let init_wall_ns = t0.elapsed().as_nanos() as u64;
        let init_cpu_ns = thread_cpu_ns() - c0;

        let mut fill_wall_ns = 0u64;
        let mut fill_cpu_ns = 0u64;
        let mut cons_wall_ns = 0u64;
        let mut cons_cpu_ns = 0u64;
        let mut chunks = 0u64;
        let mut bytes = 0u64;

        let sig = match mode {
            Mode::LentHash => {
                let mut h = AbHash::new();
                loop {
                    let fw0 = Instant::now();
                    let fc0 = thread_cpu_ns();
                    let b = reader.fill_buf().expect("fill_buf");
                    let n = b.len();
                    fill_wall_ns += fw0.elapsed().as_nanos() as u64;
                    fill_cpu_ns += thread_cpu_ns() - fc0;
                    if n == 0 {
                        break;
                    }
                    let cw0 = Instant::now();
                    let cc0 = thread_cpu_ns();
                    h.update(b);
                    spin_us(delay_us);
                    cons_wall_ns += cw0.elapsed().as_nanos() as u64;
                    cons_cpu_ns += thread_cpu_ns() - cc0;
                    bytes += n as u64;
                    chunks += 1;
                    reader.consume(n);
                }
                h.finish()
            }
            Mode::LentEnds => {
                let mut e = EndsTouch::new();
                loop {
                    let fw0 = Instant::now();
                    let fc0 = thread_cpu_ns();
                    let b = reader.fill_buf().expect("fill_buf");
                    let n = b.len();
                    fill_wall_ns += fw0.elapsed().as_nanos() as u64;
                    fill_cpu_ns += thread_cpu_ns() - fc0;
                    if n == 0 {
                        break;
                    }
                    let cw0 = Instant::now();
                    let cc0 = thread_cpu_ns();
                    e.update(b);
                    spin_us(delay_us);
                    cons_wall_ns += cw0.elapsed().as_nanos() as u64;
                    cons_cpu_ns += thread_cpu_ns() - cc0;
                    bytes += n as u64;
                    chunks += 1;
                    reader.consume(n);
                }
                e.finish()
            }
            Mode::LentJson => {
                let mut j = JsonScan::new();
                loop {
                    let fw0 = Instant::now();
                    let fc0 = thread_cpu_ns();
                    let b = reader.fill_buf().expect("fill_buf");
                    let n = b.len();
                    fill_wall_ns += fw0.elapsed().as_nanos() as u64;
                    fill_cpu_ns += thread_cpu_ns() - fc0;
                    if n == 0 {
                        break;
                    }
                    let cw0 = Instant::now();
                    let cc0 = thread_cpu_ns();
                    j.update(b);
                    spin_us(delay_us);
                    cons_wall_ns += cw0.elapsed().as_nanos() as u64;
                    cons_cpu_ns += thread_cpu_ns() - cc0;
                    bytes += n as u64;
                    chunks += 1;
                    reader.consume(n);
                }
                j.finish()
            }
            Mode::Read4mHash | Mode::Read64kHash => {
                let buf_len = if matches!(mode, Mode::Read4mHash) {
                    4 << 20
                } else {
                    64 << 10
                };
                let mut buf = vec![0u8; buf_len];
                let mut h = AbHash::new();
                loop {
                    let fw0 = Instant::now();
                    let fc0 = thread_cpu_ns();
                    let n = reader.read(&mut buf).expect("read");
                    fill_wall_ns += fw0.elapsed().as_nanos() as u64;
                    fill_cpu_ns += thread_cpu_ns() - fc0;
                    if n == 0 {
                        break;
                    }
                    let cw0 = Instant::now();
                    let cc0 = thread_cpu_ns();
                    h.update(&buf[..n]);
                    spin_us(delay_us);
                    cons_wall_ns += cw0.elapsed().as_nanos() as u64;
                    cons_cpu_ns += thread_cpu_ns() - cc0;
                    bytes += n as u64;
                    chunks += 1;
                }
                h.finish()
            }
            Mode::LentSwarNl => {
                let mut s = SwarNlScan::new();
                loop {
                    let fw0 = Instant::now();
                    let fc0 = thread_cpu_ns();
                    let b = reader.fill_buf().expect("fill_buf");
                    let n = b.len();
                    fill_wall_ns += fw0.elapsed().as_nanos() as u64;
                    fill_cpu_ns += thread_cpu_ns() - fc0;
                    if n == 0 {
                        break;
                    }
                    let cw0 = Instant::now();
                    let cc0 = thread_cpu_ns();
                    s.update(b);
                    spin_us(delay_us);
                    cons_wall_ns += cw0.elapsed().as_nanos() as u64;
                    cons_cpu_ns += thread_cpu_ns() - cc0;
                    bytes += n as u64;
                    chunks += 1;
                    reader.consume(n);
                }
                s.finish()
            }
            Mode::Read4mSwarNl => {
                let mut buf = vec![0u8; 4 << 20];
                let mut s = SwarNlScan::new();
                loop {
                    let fw0 = Instant::now();
                    let fc0 = thread_cpu_ns();
                    let n = reader.read(&mut buf).expect("read");
                    fill_wall_ns += fw0.elapsed().as_nanos() as u64;
                    fill_cpu_ns += thread_cpu_ns() - fc0;
                    if n == 0 {
                        break;
                    }
                    let cw0 = Instant::now();
                    let cc0 = thread_cpu_ns();
                    s.update(&buf[..n]);
                    spin_us(delay_us);
                    cons_wall_ns += cw0.elapsed().as_nanos() as u64;
                    cons_cpu_ns += thread_cpu_ns() - cc0;
                    bytes += n as u64;
                    chunks += 1;
                }
                s.finish()
            }
            Mode::Read4mJson => {
                let mut buf = vec![0u8; 4 << 20];
                let mut j = JsonScan::new();
                loop {
                    let fw0 = Instant::now();
                    let fc0 = thread_cpu_ns();
                    let n = reader.read(&mut buf).expect("read");
                    fill_wall_ns += fw0.elapsed().as_nanos() as u64;
                    fill_cpu_ns += thread_cpu_ns() - fc0;
                    if n == 0 {
                        break;
                    }
                    let cw0 = Instant::now();
                    let cc0 = thread_cpu_ns();
                    j.update(&buf[..n]);
                    spin_us(delay_us);
                    cons_wall_ns += cw0.elapsed().as_nanos() as u64;
                    cons_cpu_ns += thread_cpu_ns() - cc0;
                    bytes += n as u64;
                    chunks += 1;
                }
                j.finish()
            }
        };

        let last_ms = t0.elapsed().as_secs_f64() * 1e3;
        drop(reader);
        let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
        let caller_cpu_ms = (thread_cpu_ns() - c0) as f64 / 1e6;
        let r1 = ru();
        let (user_ms, sys_ms) = rusage_ms(r0, r1);
        let flt = r1.ru_minflt - r0.ru_minflt;
        let rss_kib = r1.ru_maxrss;

        if let Some((wb, ref wh)) = want {
            assert_eq!(bytes, wb, "decoded byte count changed");
            if matches!(mode, Mode::LentHash | Mode::Read4mHash | Mode::Read64kHash) {
                assert_eq!(&sig, wh, "full-byte output hash mismatch");
            }
        }

        let gbps = (bytes as f64 / 1e9) / (wall_ms / 1e3);
        let proc_cpu_ms = user_ms + sys_ms;
        let busy_cores = proc_cpu_ms / wall_ms.max(1e-6);

        println!(
            "{{\"rep\":{rep},\"mode\":\"{}\",\"req\":{req_threads},\"workers\":\"{}\",\"wall_ms\":{wall_ms:.3},\"last_ms\":{last_ms:.3},\"gbps\":{gbps:.3},\"user_ms\":{user_ms:.3},\"sys_ms\":{sys_ms:.3},\"cpu_ms\":{proc_cpu_ms:.3},\"busy\":{busy_cores:.2},\"caller_cpu_ms\":{caller_cpu_ms:.3},\"init_wall_ms\":{:.3},\"init_cpu_ms\":{:.3},\"fill_wall_ms\":{:.3},\"fill_cpu_ms\":{:.3},\"cons_wall_ms\":{:.3},\"cons_cpu_ms\":{:.3},\"chunks\":{chunks},\"bytes\":{bytes},\"flt\":{flt},\"rss_kib\":{rss_kib},\"sig\":\"{sig}\"}}",
            args[0],
            args[3],
            init_wall_ns as f64 / 1e6,
            init_cpu_ns as f64 / 1e6,
            fill_wall_ns as f64 / 1e6,
            fill_cpu_ns as f64 / 1e6,
            cons_wall_ns as f64 / 1e6,
            cons_cpu_ns as f64 / 1e6,
        );
    }
}

fn run_consumer_bench(args: &[String]) {
    let size_kib: usize = args[0].parse().expect("size_kib");
    let total_mib: usize = args[1].parse().expect("total_mib");
    let noise_workers: usize = args[2].parse().expect("noise_workers");
    let noise_file = args.get(3).map(String::as_str);

    let ring_bytes = (size_kib * 1024).max(32 * 1024);
    let total_bytes = total_mib * 1024 * 1024;
    let block_len = 512 * 1024; // ~512 KiB average Wikidata block
    let mut ring = vec![0u8; ring_bytes];
    // Fill with realistic JSON-like bytes so JsonScan branches realistically.
    let pat = b"{\"id\":\"Q1234567\",\"type\":\"item\",\"labels\":{\"en\":{\"value\":\"entity\"}}}\n";
    for (i, b) in ring.iter_mut().enumerate() {
        *b = pat[i % pat.len()];
    }

    let stop = Arc::new(AtomicBool::new(false));
    let mut handles = Vec::new();
    if noise_workers > 0 {
        let data: Arc<[u8]> = Arc::from(
            std::fs::read(noise_file.expect("noise_file required when noise_workers > 0"))
                .expect("read noise_file"),
        );
        for _ in 0..noise_workers {
            let d = data.clone();
            let s = stop.clone();
            handles.push(std::thread::spawn(move || {
                while !s.load(Ordering::Relaxed) {
                    let mut r = mibz2::BzReader::new(Cursor::new(d.as_ref()));
                    loop {
                        if s.load(Ordering::Relaxed) {
                            break;
                        }
                        let b = r.fill_buf().expect("noise decode");
                        let n = b.len();
                        if n == 0 {
                            break;
                        }
                        std::hint::black_box(b[0]);
                        r.consume(n);
                    }
                }
            }));
        }
        // Let noise threads warm up into steady-state decode.
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    // 1. AbHash
    let t0 = Instant::now();
    let c0 = thread_cpu_ns();
    let mut h = AbHash::new();
    let mut done = 0usize;
    let mut pos = 0usize;
    while done < total_bytes {
        let chunk = block_len.min(ring_bytes - pos).min(total_bytes - done);
        h.update(&ring[pos..pos + chunk]);
        done += chunk;
        pos = (pos + chunk) % ring_bytes;
    }
    let h_wall = t0.elapsed().as_secs_f64() * 1e3;
    let h_cpu = (thread_cpu_ns() - c0) as f64 / 1e6;
    let h_sig = h.finish();

    // 2. JsonScan
    let t0 = Instant::now();
    let c0 = thread_cpu_ns();
    let mut j = JsonScan::new();
    let mut done = 0usize;
    let mut pos = 0usize;
    while done < total_bytes {
        let chunk = block_len.min(ring_bytes - pos).min(total_bytes - done);
        j.update(&ring[pos..pos + chunk]);
        done += chunk;
        pos = (pos + chunk) % ring_bytes;
    }
    let j_wall = t0.elapsed().as_secs_f64() * 1e3;
    let j_cpu = (thread_cpu_ns() - c0) as f64 / 1e6;
    let j_sig = j.finish();

    // 3. memcpy into 4 MiB buffer + AbHash (simulating Read::read + Hash)
    let mut copy_buf = vec![0u8; 4 << 20];
    let t0 = Instant::now();
    let c0 = thread_cpu_ns();
    let mut h2 = AbHash::new();
    let mut done = 0usize;
    let mut pos = 0usize;
    while done < total_bytes {
        let chunk = block_len.min(ring_bytes - pos).min(total_bytes - done);
        copy_buf[..chunk].copy_from_slice(&ring[pos..pos + chunk]);
        h2.update(&copy_buf[..chunk]);
        done += chunk;
        pos = (pos + chunk) % ring_bytes;
    }
    let c_wall = t0.elapsed().as_secs_f64() * 1e3;
    let c_cpu = (thread_cpu_ns() - c0) as f64 / 1e6;
    let c_sig = h2.finish();

    stop.store(true, Ordering::Relaxed);
    for th in handles {
        let _ = th.join();
    }

    let gb = total_bytes as f64 / 1e9;
    println!(
        "{{\"size_kib\":{size_kib},\"total_mib\":{total_mib},\"noise\":{noise_workers},\"hash_ms\":{h_wall:.3},\"hash_cpu_ms\":{h_cpu:.3},\"hash_gbps\":{:.2},\"json_ms\":{j_wall:.3},\"json_cpu_ms\":{j_cpu:.3},\"json_gbps\":{:.2},\"copy_hash_ms\":{c_wall:.3},\"copy_hash_cpu_ms\":{c_cpu:.3},\"copy_hash_gbps\":{:.2},\"h\":\"{h_sig}\",\"c\":\"{c_sig}\",\"j\":\"{j_sig}\"}}",
        gb / (h_wall / 1e3),
        gb / (j_wall / 1e3),
        gb / (c_wall / 1e3),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: inmem-hc-probe <decode|consumer-bench> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "decode" => run_decode(&args[2..]),
        "consumer-bench" => run_consumer_bench(&args[2..]),
        other => panic!("unknown subcommand: {other}"),
    }
}
