//! Standalone VM measurement and block-counting probe for `service-overlap-model`.
//! Calls unmodified mibz2 0.5.43 public APIs only. Never edits `src/`.
//!
//! Subcommands:
//!   count FILE.bz2
//!       Parses bzip2 blocks (matching `research/cost-map/recalibration/counts.rs`),
//!       checks every block's CRC and prints TSV rows (`block, bits, syms, records, n, m, strips, quads, out, refused`).
//!   bench FILE.bz2 MODE THREADS CALLS SINK [HELD_US]
//!       MODE: one | stream | whole | inmem_lent | inmem_read
//!       SINK: ends | hash | slow_hash (slow_hash spins HELD_US per >=64 KiB block while hashing every byte)
//!       Outputs one JSON line per call with wall ms, process CPU ms, RSS KiB, output bytes, FNV-1a hash.
//!       Optional env `PIN_CPUS=0,1` pins process threads to those CPUs via `sched_setaffinity`.
//!   hold THREADS KIB
//!       Background cache-occupancy neighbour: reads a shared KIB-KiB buffer in scrambled line order.
//!   move THREADS
//!       Background streaming bandwidth neighbour: reads 128 MiB + writes 64 MiB with non-temporal ops.
//!   spin THREADS
//!       Background register-only busy loop (zero memory touches).
//!   decode_loop FILE.bz2 THREADS
//!       Background neighbour continuously decoding FILE.bz2 on its pinned cores.

use std::arch::x86_64::{_mm_prefetch, _mm_sfence, _mm_stream_si64, _MM_HINT_NTA};
use std::io::{BufRead, Cursor, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const THIN: u32 = 16;
const PIECE: u32 = 127;
const FULL: u32 = 65_536;
const LIMIT: u64 = 27;
const MOST: u64 = 256_000;

#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}

#[repr(C)]
struct Rusage {
    ru_utime: Timespec,
    ru_stime: Timespec,
    rest: [i64; 14],
}

extern "C" {
    fn clock_gettime(clock: i32, at: *mut Timespec) -> i32;
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    fn sched_setaffinity(pid: i32, cpusetsize: usize, mask: *const u64) -> i32;
}

fn now_ns() -> u64 {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: `t` is valid for write on 64-bit Linux.
    assert_eq!(unsafe { clock_gettime(1, &mut t) }, 0, "clock_gettime monotonic");
    Duration::new(t.sec as u64, t.nsec as u32).as_nanos() as u64
}

fn cpu_ns() -> u64 {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: `t` is valid for write on 64-bit Linux.
    assert_eq!(unsafe { clock_gettime(2, &mut t) }, 0, "clock_gettime process cputime");
    Duration::new(t.sec as u64, t.nsec as u32).as_nanos() as u64
}

fn maxrss_kb() -> i64 {
    let mut ru = Rusage {
        ru_utime: Timespec { sec: 0, nsec: 0 },
        ru_stime: Timespec { sec: 0, nsec: 0 },
        rest: [0; 14],
    };
    // SAFETY: `ru` matches Linux x86-64 `struct rusage` (144 bytes).
    if unsafe { getrusage(0, &mut ru) } == 0 {
        ru.rest[2] // ru_maxrss
    } else {
        -1
    }
}

fn pin_current_process(cpus_spec: &str) {
    let mut mask = 0u64;
    for tok in cpus_spec.split(',') {
        let tok = tok.trim();
        if tok.is_empty() {
            continue;
        }
        let cpu: u32 = tok.parse().expect("cpu index");
        assert!(cpu < 64, "cpu index >= 64 unsupported");
        mask |= 1u64 << cpu;
    }
    if mask != 0 {
        // SAFETY: `mask` is an 8-byte cpu_set_t subset for Linux sched_setaffinity.
        let rc = unsafe { sched_setaffinity(0, std::mem::size_of::<u64>(), &mask) };
        assert_eq!(rc, 0, "sched_setaffinity failed for {cpus_spec}");
    }
}

struct Hash {
    h: u64,
    word: [u8; 8],
    held: usize,
    len: u64,
}
impl Hash {
    fn new() -> Self {
        Hash { h: 0xcbf2_9ce4_8422_2325, word: [0; 8], held: 0, len: 0 }
    }
    fn fold(&mut self, word: [u8; 8]) {
        self.h = (self.h ^ u64::from_le_bytes(word)).wrapping_mul(0x100_0000_01b3);
    }
    fn add(&mut self, mut b: &[u8]) {
        self.len += b.len() as u64;
        while self.held != 0 && !b.is_empty() {
            self.word[self.held] = b[0];
            self.held = (self.held + 1) % 8;
            b = &b[1..];
            if self.held == 0 {
                self.fold(self.word);
            }
        }
        let mut words = b.chunks_exact(8);
        for w in &mut words {
            self.fold(w.try_into().unwrap());
        }
        for &x in words.remainder() {
            self.word[self.held] = x;
            self.held += 1;
        }
    }
    fn end(mut self) -> u64 {
        if self.held != 0 {
            self.word[self.held..].fill(0);
            self.fold(self.word);
        }
        self.h ^ self.len
    }
}

fn drain_lent<R: BufRead>(mut r: R, sink: &str, held_us: u64) -> (u64, u64) {
    let held = Duration::from_micros(held_us);
    let mut bytes = 0u64;
    let mut h = Hash::new();
    let mut sum = 0u64;
    loop {
        let b = r.fill_buf().expect("decode");
        let n = b.len();
        if n == 0 {
            return (bytes, if sink == "ends" { sum } else { h.end() });
        }
        match sink {
            "ends" => {
                sum = b.iter().step_by(64).fold(sum, |s, &x| s.wrapping_add(u64::from(x)));
            }
            "hash" => {
                h.add(b);
            }
            "slow_hash" => {
                h.add(b);
                if n >= 65_536 && !held.is_zero() {
                    let t = std::time::Instant::now();
                    while t.elapsed() < held {
                        std::hint::spin_loop();
                    }
                }
            }
            other => panic!("unknown sink {other}"),
        }
        bytes += n as u64;
        r.consume(n);
    }
}

fn drain_read<R: Read>(mut r: R, sink: &str, held_us: u64) -> (u64, u64) {
    let held = Duration::from_micros(held_us);
    let mut buf = vec![0u8; 256 << 10];
    let mut bytes = 0u64;
    let mut h = Hash::new();
    let mut sum = 0u64;
    let mut block_acc = 0usize;
    loop {
        let n = r.read(&mut buf).expect("read decode");
        if n == 0 {
            return (bytes, if sink == "ends" { sum } else { h.end() });
        }
        let b = &buf[..n];
        match sink {
            "ends" => {
                sum = b.iter().step_by(64).fold(sum, |s, &x| s.wrapping_add(u64::from(x)));
            }
            "hash" => {
                h.add(b);
            }
            "slow_hash" => {
                h.add(b);
                block_acc += n;
                if block_acc >= 512 << 10 && !held.is_zero() {
                    block_acc -= 512 << 10;
                    let t = std::time::Instant::now();
                    while t.elapsed() < held {
                        std::hint::spin_loop();
                    }
                }
            }
            other => panic!("unknown sink {other}"),
        }
        bytes += n as u64;
    }
}

fn hash_bytes(b: &[u8]) -> u64 {
    let mut h = Hash::new();
    h.add(b);
    h.end()
}

fn cmd_bench(args: &[String]) {
    if let Ok(pin) = std::env::var("PIN_CPUS") {
        pin_current_process(&pin);
    }
    let path = &args[0];
    let mode = args[1].as_str();
    let threads: usize = args[2].parse().expect("threads");
    let calls: usize = args[3].parse().expect("calls");
    let sink = args.get(4).map(|s| s.as_str()).unwrap_or("ends");
    let held_us: u64 = args.get(5).map(|s| s.parse().unwrap()).unwrap_or(0);
    let data: &'static [u8] = std::fs::read(path).expect("read file").leak();

    // Reference hash via single-thread decode outside timing
    let ref_out = mibz2::decode(data).expect("ref decode");
    let ref_bytes = ref_out.len() as u64;
    let ref_hash = hash_bytes(&ref_out);
    drop(ref_out);

    // One untimed warmup call (also verifies exact hash)
    let (wb, wh) = match mode {
        "one" => {
            let out = mibz2::decode(data).expect("warmup");
            (out.len() as u64, hash_bytes(&out))
        }
        "whole" => {
            let out = mibz2::decode_parallel(data, threads).expect("warmup");
            (out.len() as u64, hash_bytes(&out))
        }
        "stream" => drain_lent(mibz2::BzReader::parallel(Cursor::new(data), threads), "hash", 0),
        "inmem_lent" => drain_lent(mibz2::BzReader::parallel_in_memory(data, threads), "hash", 0),
        "inmem_read" => drain_read(mibz2::BzReader::parallel_in_memory(data, threads), "hash", 0),
        other => panic!("unknown mode {other}"),
    };
    assert_eq!(wb, ref_bytes, "warmup byte count mismatch");
    assert_eq!(wh, ref_hash, "warmup hash mismatch");

    let mut per_call_out = Vec::new();
    for call in 0..calls {
        let c0 = cpu_ns();
        let t0 = now_ns();
        let (got_bytes, got_sig) = match mode {
            "one" => {
                let out = mibz2::decode(data).expect("decode");
                let len = out.len() as u64;
                std::hint::black_box(out.as_ptr());
                per_call_out = out;
                (len, 0)
            }
            "whole" => {
                let out = mibz2::decode_parallel(data, threads).expect("decode_parallel");
                let len = out.len() as u64;
                std::hint::black_box(out.as_ptr());
                per_call_out = out;
                (len, 0)
            }
            "stream" => drain_lent(mibz2::BzReader::parallel(Cursor::new(data), threads), sink, held_us),
            "inmem_lent" => drain_lent(mibz2::BzReader::parallel_in_memory(data, threads), sink, held_us),
            "inmem_read" => drain_read(mibz2::BzReader::parallel_in_memory(data, threads), sink, held_us),
            other => panic!("unknown mode {other}"),
        };
        let t1 = now_ns();
        let c1 = cpu_ns();
        assert_eq!(got_bytes, ref_bytes, "output length mismatch");
        if mode == "one" || mode == "whole" {
            let h = hash_bytes(&per_call_out);
            assert_eq!(h, ref_hash, "output hash mismatch");
            per_call_out.clear();
            per_call_out.shrink_to_fit();
        } else if sink != "ends" {
            assert_eq!(got_sig, ref_hash, "stream hash mismatch");
        } else {
            std::hint::black_box(got_sig);
        }
        println!(
            "{{\"call\":{call},\"mode\":\"{mode}\",\"threads\":{threads},\"sink\":\"{sink}\",\"held_us\":{held_us},\"wall_ms\":{:.6},\"cpu_ms\":{:.6},\"rss_kb\":{},\"bytes\":{got_bytes},\"hash\":\"{ref_hash:016x}\"}}",
            (t1 - t0) as f64 / 1e6,
            (c1 - c0) as f64 / 1e6,
            maxrss_kb(),
        );
    }
}

fn cmd_spin(threads: usize) {
    if let Ok(pin) = std::env::var("PIN_CPUS") {
        pin_current_process(&pin);
    }
    let ready = AtomicU64::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads {
            let ready = &ready;
            s.spawn(move || {
                let mut x = 0x9e37_79b9_7f4a_7c15u64;
                if ready.fetch_add(1, Ordering::Relaxed) + 1 == threads as u64 {
                    println!("ready");
                    let _ = std::io::stdout().flush();
                }
                loop {
                    for _ in 0..1000 {
                        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    }
                    std::hint::black_box(x);
                }
            });
        }
    });
}

fn cmd_hold(threads: usize, kib: usize) {
    if let Ok(pin) = std::env::var("PIN_CPUS") {
        pin_current_process(&pin);
    }
    let words = (kib << 10) / 8;
    let buf: Vec<u64> = vec![1u64; words.max(512)];
    let warm = AtomicU64::new(0);
    std::thread::scope(|s| {
        for t in 0..threads {
            let buf = &buf;
            let warm = &warm;
            s.spawn(move || {
                let pages = buf.len() / 512;
                let mut iter = 0u64;
                loop {
                    let mut sum = 0u64;
                    for p in 0..pages {
                        let idx = (p + pages * t / threads) % pages;
                        let page = &buf[idx * 512..][..512];
                        for i in 0..64 {
                            sum = sum.wrapping_add(page[(i * 29 % 64) * 8]);
                        }
                    }
                    std::hint::black_box(sum);
                    iter += 1;
                    if iter == 4 && warm.fetch_add(1, Ordering::Relaxed) + 1 == threads as u64 {
                        println!("ready");
                        let _ = std::io::stdout().flush();
                    }
                }
            });
        }
    });
}

fn cmd_move(threads: usize) {
    if let Ok(pin) = std::env::var("PIN_CPUS") {
        pin_current_process(&pin);
    }
    let ready = AtomicU64::new(0);
    std::thread::scope(|s| {
        for t in 0..threads {
            let ready = &ready;
            s.spawn(move || {
                let from = vec![1u64; (128 << 20) / 8];
                let mut to = vec![0u64; (64 << 20) / 8];
                let (mut r, mut w, mut steps) = (t * 4096 % from.len(), t * 2048 % to.len(), 0u64);
                const PAGE: usize = 512;
                loop {
                    let mut sum = 0u64;
                    for page in from[r..r + 8 * PAGE].chunks_exact(PAGE) {
                        for i in 0..64 {
                            let line = (i * 29 % 64) * 8;
                            let ahead = ((i + 8) * 29 % 64) * 8;
                            // SAFETY: prefetch faults on nothing and stays in `page`.
                            unsafe { _mm_prefetch::<_MM_HINT_NTA>(page.as_ptr().add(ahead).cast()) };
                            sum = sum.wrapping_add(page[line]);
                        }
                    }
                    for x in &mut to[w..w + 4 * PAGE] {
                        // SAFETY: `x` is an aligned, exclusively borrowed 8-byte word.
                        unsafe { _mm_stream_si64((x as *mut u64).cast(), sum as i64) };
                    }
                    // SAFETY: SSE2 is guaranteed on x86-64.
                    unsafe { _mm_sfence() };
                    r = (r + 8 * PAGE) % from.len();
                    w = (w + 4 * PAGE) % to.len();
                    steps += 1;
                    if steps == 100 && ready.fetch_add(1, Ordering::Relaxed) + 1 == threads as u64 {
                        println!("ready");
                        let _ = std::io::stdout().flush();
                    }
                }
            });
        }
    });
}

fn cmd_decode_loop(path: &str, threads: usize) {
    if let Ok(pin) = std::env::var("PIN_CPUS") {
        pin_current_process(&pin);
    }
    let data: &'static [u8] = std::fs::read(path).expect("read neighbour file").leak();
    let (_, _) = drain_lent(mibz2::BzReader::parallel_in_memory(data, threads), "ends", 0);
    println!("ready");
    let _ = std::io::stdout().flush();
    loop {
        let (_, sum) = drain_lent(mibz2::BzReader::parallel_in_memory(data, threads), "ends", 0);
        std::hint::black_box(sum);
    }
}

// Block counter matching `research/cost-map/recalibration/counts.rs`
struct Bits<'a> {
    d: &'a [u8],
    at: usize,
}
impl Bits<'_> {
    fn take(&mut self, n: u32) -> u64 {
        (0..n).fold(0, |v, _| {
            let b = self.d[self.at / 8] >> (7 - self.at % 8) & 1;
            self.at += 1;
            v << 1 | u64::from(b)
        })
    }
    fn peek(&self) -> u32 {
        let i = self.at / 8;
        let v = (0..5).fold(0u64, |v, k| v << 8 | u64::from(self.d.get(i + k).copied().unwrap_or(0)));
        (v >> (8 - self.at % 8)) as u32
    }
}

struct Table {
    first: [u32; 22],
    index: [u32; 22],
    symbols: Vec<u16>,
}
impl Table {
    fn new(lens: &[u32]) -> Self {
        let mut t = Table { first: [0; 22], index: [0; 22], symbols: Vec::new() };
        let mut code = 0u32;
        for l in 1..=20u32 {
            t.index[l as usize] = t.symbols.len() as u32;
            t.symbols.extend((0..lens.len()).filter(|&s| lens[s] == l).map(|s| s as u16));
            code += t.symbols.len() as u32 - t.index[l as usize];
            t.first[l as usize] = ((u64::from(code) << (32 - l)).min(u64::from(u32::MAX))) as u32;
            code <<= 1;
        }
        t
    }
    fn read(&self, b: &mut Bits) -> u16 {
        let v = b.peek();
        let mut start = 0u64;
        for l in 1..=20usize {
            let end = u64::from(self.first[l]);
            let count = self.index.get(l + 1).copied().filter(|_| l < 20).unwrap_or(self.symbols.len() as u32) - self.index[l];
            if count != 0 && (u64::from(v) < end || end == u64::from(u32::MAX)) {
                b.at += l;
                return self.symbols[(u64::from(self.index[l]) + ((u64::from(v) - start) >> (32 - l))) as usize];
            }
            start = end;
        }
        panic!("no such code at bit {}", b.at);
    }
}

fn cmd_count(path: &str) {
    let d = std::fs::read(path).expect("the file");
    let crc_table: Vec<u32> = (0..256u32)
        .map(|i| (0..8).fold(i << 24, |c, _| if c >> 31 == 1 { c << 1 ^ 0x04c1_1db7 } else { c << 1 }))
        .collect();
    let mut b = Bits { d: &d, at: 0 };
    let mut o = std::io::BufWriter::new(std::io::stdout());
    writeln!(o, "block\tbits\tsyms\trecords\tn\tm\tstrips\tquads\tout\trefused").unwrap();
    let mut block = 0usize;
    while b.at / 8 + 4 <= d.len() {
        assert_eq!(b.take(24), 0x42_5a68, "a stream's magic");
        b.take(8);
        loop {
            let from = b.at;
            let magic = b.take(48);
            let crc = b.take(32) as u32;
            if magic == 0x1772_4538_5090 {
                b.at = b.at.div_ceil(8) * 8;
                break;
            }
            assert_eq!(magic, 0x3141_5926_5359, "a block's magic");
            assert_eq!(b.take(1), 0, "a randomised block");
            let origin = b.take(24) as usize;
            let used = b.take(16);
            let mut list: Vec<u8> = Vec::new();
            for i in 0..16u32 {
                if used >> (15 - i) & 1 == 1 {
                    let row = b.take(16);
                    list.extend((0..16u32).filter(|j| row >> (15 - j) & 1 == 1).map(|j| (16 * i + j) as u8));
                }
            }
            let alpha = list.len() + 2;
            let groups = b.take(3) as usize;
            let selectors = b.take(15) as usize;
            let mut order: Vec<u8> = (0..groups as u8).collect();
            let chosen: Vec<u8> = (0..selectors)
                .map(|_| {
                    let mut j = 0;
                    while b.take(1) == 1 {
                        j += 1;
                    }
                    let s = order.remove(j);
                    order.insert(0, s);
                    s
                })
                .collect();
            let tables: Vec<Table> = (0..groups)
                .map(|_| {
                    let mut len = b.take(5) as u32;
                    let lens: Vec<u32> = (0..alpha)
                        .map(|_| {
                            while b.take(1) == 1 {
                                if b.take(1) == 0 { len += 1 } else { len -= 1 }
                            }
                            len
                        })
                        .collect();
                    Table::new(&lens)
                })
                .collect();
            let mut runs: Vec<(u8, u32)> = Vec::new();
            let (mut syms, mut unit) = (0u64, 0u32);
            let zeros = |list: &[u8], runs: &mut Vec<(u8, u32)>, s: u16, unit: &mut u32| {
                *unit = if *unit == 0 { 1 } else { *unit * 2 };
                let more = *unit << s;
                match runs.last_mut() {
                    Some(r) if r.0 == list[0] => r.1 += more,
                    _ => runs.push((list[0], more)),
                }
            };
            'symbols: for s in &chosen {
                for _ in 0..50 {
                    let v = tables[usize::from(*s)].read(&mut b);
                    if usize::from(v) == alpha - 1 {
                        break 'symbols;
                    }
                    syms += 1;
                    if v < 2 {
                        zeros(&list, &mut runs, v, &mut unit);
                    } else {
                        unit = 0;
                        let c = list.remove(usize::from(v) - 1);
                        list.insert(0, c);
                        runs.push((c, 1));
                    }
                }
            }
            let bits = b.at - from;
            let n: u32 = runs.iter().map(|r| r.1).sum();
            let m: u32 = runs.iter().filter(|r| r.1 <= THIN).map(|r| r.1).sum();
            let strips = runs.iter().filter(|r| r.1 > THIN).count();
            let records: u32 = runs.iter().map(|r| r.1.div_ceil(PIECE)).sum();
            let mut start = [0u32; 256];
            for r in &runs {
                start[usize::from(r.0)] += r.1;
            }
            let mut sum = 0;
            for s in &mut start {
                sum += std::mem::replace(s, sum);
            }
            let mut next = vec![0u32; n as usize];
            let mut row = 0u32;
            for &(c, w) in &runs {
                let at = &mut start[usize::from(c)];
                for _ in 0..w {
                    next[*at as usize] = row << 8 | u32::from(c);
                    *at += 1;
                    row += 1;
                }
            }
            let (mut got, mut out, mut quads) = (!0u32, 0u64, 0u64);
            let (mut same, mut last) = (0, 256u32);
            let mut p = if n == 0 { 0 } else { origin };
            for _ in 0..n {
                let e = next[p];
                p = (e >> 8) as usize;
                let c = e & 255;
                let (times, byte) = if same == 4 {
                    quads += 1;
                    same = 0;
                    let r = (c, last);
                    last = 256;
                    r
                } else {
                    same = if c == last { same + 1 } else { 1 };
                    last = c;
                    (1, c)
                };
                for _ in 0..times {
                    got = got << 8 ^ crc_table[((got >> 24) ^ byte) as usize];
                }
                out += u64::from(times);
            }
            assert_eq!(!got, crc, "block {block}'s CRC");
            let refused = u8::from(n >= FULL && (m as u64) > MOST.min((n as u64) * LIMIT / 100));
            writeln!(o, "{block}\t{bits}\t{syms}\t{records}\t{n}\t{m}\t{strips}\t{quads}\t{out}\t{refused}").unwrap();
            block += 1;
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("count") => cmd_count(&args[1]),
        Some("bench") => cmd_bench(&args[1..]),
        Some("spin") => cmd_spin(args[1].parse().unwrap()),
        Some("hold") => cmd_hold(args[1].parse().unwrap(), args[2].parse().unwrap()),
        Some("move") => cmd_move(args[1].parse().unwrap()),
        Some("decode_loop") => cmd_decode_loop(&args[1], args[2].parse().unwrap()),
        _ => panic!("usage: vm_probe <count|bench|spin|hold|move|decode_loop> ..."),
    }
}
