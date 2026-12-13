//! One cell of the combined-dose contention-competitor test per process
//! (research/composition-probes/pool-contention-combined, investigation
//! decoder-composition--pool-contention-combined): the single-class injection child
//! (../pool-contention-competitor/src/main.rs, on the decoder library at 5ba9b1e5) extended to
//! multi-component aggressor doses on five arms, all on the whole-block pool at nine workers in
//! its faithful lending cell:
//! - `PW9Ca0nL`: window 9 alone (base, about 3.7 active decoders);
//! - `PW9Ca0nL+cap6`: resident capacity alone (2 threads x 3 MiB = 6 MiB total at 6.0 GB/s a
//!   thread = 12.0 GB/s total random 64-byte line reads);
//! - `PW9Ca0nL+read+write`: the frozen UNREPRODUCED combined stream dose (2 cold-read threads x
//!   256 MiB at 4.65 GB/s = 9.3 GB/s total + 2 write-allocate threads x 256 MiB at 4.35 GB/s =
//!   8.7 GB/s total);
//! - `PW9Ca0nL+cap6+write`: combined eviction and output-stream dose (2 cap threads x 3 MiB at
//!   6.0 GB/s + 2 write-allocate threads x 256 MiB at 4.35 GB/s);
//! - `PCa0nL`: default window 36 (reference).
//!
//! Each aggressor component spawns dedicated threads named `aggr-{class}-{k}` so H2 measures
//! `cap`'s own LLC miss share separately from `write`'s stream. All aggressors run only while the
//! timed decode runs, are counted in part `other`, and are stopped and joined before counts are
//! read. The earlier child's description follows.
//!
//! One cell of the per-thread core-counter attribution per process
//! (research/composition-probes/pool-thread-counters, investigation
//! decoder-composition--pool-thread-counters, lead 0 P1): the admission-window child
//! (../pool-admission-window/src/main.rs at e2791500) reduced to three arms, all untraced: the
//! whole-block pool at nine workers (PCa0nL, window 36), the same with the window at 9
//! (PW9Ca0nL, the admission-window receipt's about 3.7 active decoders, the stream decoder's
//! concurrency), and the stream decoder with real scanning (Ca0nL). Each runs with no counters or
//! with one part pass (`MIBZ2_PART_PASS`: H1, H2, H3; SW in the smoke), which partitions every
//! decoding thread's counts over the timed decode into its parts (src/phase.rs `parts`):
//! other, read, front, invert, finish.
#![forbid(unsafe_code)]

use mibz2::ideal::{construction, crossing, delivery, mtf, rle1, Mode};
use mibz2::trace::{self, Kind};
use mibz2::{scan_oracle as scan, BzReader};
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

/// (arm, ideal factors, four-lane replay walk)
const ARMS: [(&str, &str, &str); 5] = [
    ("PW9Ca0nL", "C", "codes"),
    ("PW9Ca0nL+cap6", "C", "codes"),
    ("PW9Ca0nL+read+write", "C", "codes"),
    ("PW9Ca0nL+cap6+write", "C", "codes"),
    ("PCa0nL", "C", "codes"),
];

/// Threads per aggressor component (at most 4 aggressor threads in a combined arm, keeping
/// active threads within the i9-10900K's 10 physical cores at window 9)
const COMPONENT_THREADS: usize = 2;
/// `+cap6`: each cap thread's private set (3 MiB; 6 MiB over two threads = 30% of 20 MiB L3,
/// matching the ~6.6 MiB extra reused working set of 3.4 extra decoders)
const CAP_BYTES: usize = 3 << 20;
/// `+read`, `+write`: each stream thread's private ring, far beyond the 20 MiB L3
const STREAM_BYTES: usize = 256 << 20;
/// Paced rates per thread, in bytes of 64-byte lines a second (matching #2888's total rates:
/// cap 12.0 GB/s, read 9.3 GB/s, write 8.7 GB/s across 2 threads per component)
const CAP_RATE: f64 = 6.0e9;
const READ_RATE: f64 = 4.65e9;
const WRITE_RATE: f64 = 4.35e9;
/// Lines between pacing checks (64 KiB)
const CHUNK_LINES: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Cap,
    Read,
    Write,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spec {
    class: Class,
    threads: usize,
    bytes_per_thread: usize,
    rate_bps: f64,
}

impl Class {
    fn name(self) -> &'static str {
        match self {
            Class::Cap => "cap",
            Class::Read => "read",
            Class::Write => "write",
        }
    }

    fn spec(self) -> Spec {
        match self {
            Class::Cap => Spec {
                class: Class::Cap,
                threads: COMPONENT_THREADS,
                bytes_per_thread: CAP_BYTES,
                rate_bps: CAP_RATE,
            },
            Class::Read => Spec {
                class: Class::Read,
                threads: COMPONENT_THREADS,
                bytes_per_thread: STREAM_BYTES,
                rate_bps: READ_RATE,
            },
            Class::Write => Spec {
                class: Class::Write,
                threads: COMPONENT_THREADS,
                bytes_per_thread: STREAM_BYTES,
                rate_bps: WRITE_RATE,
            },
        }
    }
}

fn specs_of(arm: &str) -> Vec<Spec> {
    match arm {
        "PW9Ca0nL+cap6" => vec![Class::Cap.spec()],
        "PW9Ca0nL+read+write" => vec![Class::Read.spec(), Class::Write.spec()],
        "PW9Ca0nL+cap6+write" => vec![Class::Cap.spec(), Class::Write.spec()],
        _ => Vec::new(),
    }
}

/// Uniform line index in `0..lines` using Lemire's exact multiply-high range reduction
/// (safe for any `lines > 0` with `lines < 2^32`, including non-power-of-two `3 MiB = 49,152` lines).
#[inline]
fn cap_line_index(x: u64, lines: usize) -> usize {
    debug_assert!(lines > 0 && lines < (1usize << 32));
    (((x >> 32) * (lines as u64)) >> 32) as usize
}

/// One aggressor thread's realised dose: line bytes touched and the time it ran
struct Dose {
    bytes: u64,
    ns: u64,
}

/// One aggressor thread: writes its whole buffer (first touch, outside the clock), waits at
/// `ready`, then from `go` until `stop` touches 64-byte lines at its spec's paced rate, counted
/// in part `other` while counting is active; flushes its counts before it returns
fn aggressor(
    spec: Spec,
    k: usize,
    ready: &std::sync::Barrier,
    go: &std::sync::atomic::AtomicBool,
    stop: &std::sync::atomic::AtomicBool,
) -> Dose {
    use std::sync::atomic::Ordering;
    let words = spec.bytes_per_thread / 8;
    let lines = words / 8;
    let salt = ((spec.class as u64) << 48) ^ ((k as u64) << 40);
    let mut buf: Vec<u64> = (0..words as u64).map(|i| i ^ salt).collect();
    ready.wait();
    while !go.load(Ordering::Acquire) {
        std::hint::spin_loop();
    }
    mibz2::phase::parts::part(mibz2::phase::parts::Part::Other);
    let rate = spec.rate_bps;
    let t0 = Instant::now();
    let (mut done, mut acc, mut pos) = (0u64, 0u64, 0usize);
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15 ^ salt ^ k as u64;
    while !stop.load(Ordering::Relaxed) {
        if done as f64 >= t0.elapsed().as_secs_f64() * rate {
            std::hint::spin_loop();
            continue;
        }
        match spec.class {
            Class::Cap => {
                for _ in 0..CHUNK_LINES {
                    x = x
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    let l = cap_line_index(x, lines);
                    acc = acc.wrapping_add(buf[l * 8]);
                }
            }
            Class::Read => {
                for _ in 0..CHUNK_LINES {
                    acc = acc.wrapping_add(buf[pos * 8]);
                    pos += 1;
                    if pos == lines {
                        pos = 0;
                    }
                }
            }
            Class::Write => {
                for _ in 0..CHUNK_LINES {
                    for w in &mut buf[pos * 8..pos * 8 + 8] {
                        *w = acc;
                    }
                    acc = acc.wrapping_add(1);
                    pos += 1;
                    if pos == lines {
                        pos = 0;
                    }
                }
            }
        }
        done += (CHUNK_LINES * 64) as u64;
    }
    let ns = t0.elapsed().as_nanos() as u64;
    mibz2::phase::parts::flush();
    std::hint::black_box(acc);
    std::hint::black_box(&buf);
    Dose { bytes: done, ns }
}

/// The pool's window for an arm: `PW9` arms set it to `9`; `PCa0nL` keeps the default,
/// four a worker
fn window_of(arm: &str, workers: usize) -> usize {
    if arm.starts_with("PW9Ca0nL") {
        9
    } else {
        4 * workers
    }
}

/// Arms whose timed decode runs on the whole-block pool (src/pooled.rs): `threads - 1`
/// workers each find, read and decode whole blocks from the stride-4 magic candidates, and the
/// calling thread follows the exact bit chain and hands each block's bytes to the consumer in
/// order; candidate discovery, chain verification and the last block are inside the clock
const POOLED: [&str; 5] = [
    "PW9Ca0nL",
    "PW9Ca0nL+cap6",
    "PW9Ca0nL+read+write",
    "PW9Ca0nL+cap6+write",
    "PCa0nL",
];

/// Arms whose timed decode runs with the decoder's own timeline at level 2 (src/trace.rs):
/// every mark timestamped, and each worker's CPU time and scheduler wait at its blocks' start
/// and end; the untraced twins price the timeline's cost
const TRACED: [&str; 0] = [];

/// The marks the scorer reads; the others (stage marks inside a block) are dropped
const KEPT: [Kind; 16] = [
    Kind::ThreadStart,
    Kind::ThreadEnd,
    Kind::InputWait,
    Kind::InputGot,
    Kind::InputEnd,
    Kind::SlotWait,
    Kind::SlotGot,
    Kind::Issued,
    Kind::Enqueued,
    Kind::JobLock,
    Kind::JobGot,
    Kind::DecodeStart,
    Kind::DecodeEnd,
    Kind::Ready,
    Kind::ReadWait,
    Kind::Taken,
];

/// The timeline as compact JSON: per thread its name and marks `[ns, kind, place, cpu_ns,
/// wait_ns]` (`-1` for a field not read)
fn timeline_json(traces: &[trace::ThreadTrace]) -> String {
    let f = |v: u64| {
        if v == trace::UNREAD || v == trace::NONE {
            -1i128
        } else {
            v as i128
        }
    };
    let mut out = String::from("[");
    for (i, t) in traces.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("{{\"name\":{:?},\"marks\":[", t.name));
        let mut first = true;
        for m in t.marks.iter().filter(|m| KEPT.contains(&m.kind)) {
            if !first {
                out.push(',');
            }
            first = false;
            out.push_str(&format!(
                "[{},\"{:?}\",{},{},{}]",
                m.ns,
                m.kind,
                f(m.place),
                f(m.cpu_ns),
                f(m.wait_ns)
            ));
        }
        out.push_str("]}");
    }
    out.push(']');
    out
}

/// Arms that skip the edge scratch copy their walk never reads
const SKIP_COPY: [&str; 5] = POOLED;

/// Arms whose timed decode borrows each block through `fill_buf` instead of copying it out
const LEND: [&str; 5] = POOLED;

/// Arms whose timed and check decodes run without the `ideal-mtf` build's per-byte record count
/// (`Runs::per`), which production never makes (mtf-rle2-handoff-split/perpass); the record pass
/// keeps it, because recording MTF/RLE2 reads it
const NO_PER_PASS: [&str; 5] = POOLED;

/// The consumer both delivery paths run over every decoded byte: a wrapping sum of 8-byte words
/// and the tail, so each byte is read once in either path
fn fold(acc: u64, bytes: &[u8]) -> u64 {
    let mut a = acc;
    let (chunks, rem) = bytes.as_chunks::<8>();
    for &c in chunks {
        a = a.wrapping_add(u64::from_le_bytes(c));
    }
    for &b in rem {
        a = a.wrapping_add(b as u64);
    }
    a
}

/// The timed decode: the same reader and plan as `decode`, consumed by copying out (`Read`) or
/// by borrowing each lent block (`BufRead`), with every byte folded either way
fn decode_timed(data: &'static [u8], threads: usize, lend: bool) -> io::Result<(Plan, u64, u64)> {
    let mut reader = BzReader::parallel(data, threads);
    let decoder = reader
        .parallel_decoder()
        .expect("public parallel constructor");
    let plan = Plan {
        threads: decoder.threads(),
        window: decoder.window(),
        lazy: decoder.is_lazy(),
        service: decoder.is_service(),
        pipelined: decoder.is_pipelined(),
    };
    let (mut bytes, mut acc) = (0u64, 0u64);
    if lend {
        loop {
            let n = match reader.fill_buf() {
                Ok([]) => break,
                Ok(slice) => {
                    acc = fold(acc, slice);
                    slice.len()
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            reader.consume(n);
            bytes += n as u64;
        }
    } else {
        let mut buf = vec![0; 256 * 1024];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    acc = fold(acc, &buf[..n]);
                    bytes += n as u64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
    }
    Ok((plan, bytes, acc))
}

/// The timed decode on the whole-block pool, every delivered byte folded as in the lending
/// arms (the pool hands each block's bytes over by reference: nothing is copied out)
/// with the pool's window given; when `sizes` is set, each delivered block's byte count is
/// pushed to it in delivery order (the traced arms only, into capacity reserved before the clock)
fn decode_pooled_timed(
    data: &'static [u8],
    threads: usize,
    workers: usize,
    window: usize,
    mut sizes: Option<&mut Vec<u64>>,
) -> io::Result<(u64, u64)> {
    let (mut bytes, mut acc) = (0u64, 0u64);
    mibz2::pooled::decode_pooled_window(data, threads, workers, window, |b| {
        acc = fold(acc, b);
        bytes += b.len() as u64;
        if let Some(v) = sizes.as_mut() {
            v.push(b.len() as u64);
        }
    })
    .map_err(|e| io::Error::other(e.to_string()))?;
    Ok((bytes, acc))
}

#[derive(Debug, PartialEq)]
struct Plan {
    threads: usize,
    window: u64,
    lazy: bool,
    service: bool,
    pipelined: bool,
}

fn decode(data: &'static [u8], threads: usize, sink: &mut impl Write) -> io::Result<(Plan, u64)> {
    let mut reader = BzReader::parallel(data, threads);
    let decoder = reader
        .parallel_decoder()
        .expect("public parallel constructor");
    let plan = Plan {
        threads: decoder.threads(),
        window: decoder.window(),
        lazy: decoder.is_lazy(),
        service: decoder.is_service(),
        pipelined: decoder.is_pipelined(),
    };
    let mut bytes = 0;
    let mut buf = vec![0; 256 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                sink.write_all(&buf[..n])?;
                bytes += n as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok((plan, bytes))
}

// Only untimed passes pipe bytes to sha256sum. Closing stdin before waiting is necessary
// even on a decoder error, so the hash process always terminates.
fn hashed(data: &'static [u8], threads: usize) -> io::Result<(Plan, u64, String)> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = decode(data, threads, &mut child.stdin.take().unwrap());
    let digest = child.wait_with_output()?;
    let (plan, bytes) = result?;
    assert!(digest.status.success(), "sha256sum failed");
    let output = String::from_utf8(digest.stdout).expect("sha256sum output");
    let hash = output.split_whitespace().next().expect("sha256sum digest");
    Ok((plan, bytes, hash.to_owned()))
}

fn take_counts() -> [(u64, u64); 3] {
    [
        (scan::take_scanned(), scan::take_replayed()),
        (mtf::take_executed(), mtf::take_replayed()),
        (rle1::take_executed(), rle1::take_replayed()),
    ]
}

fn take_c_counts() -> (u64, u64, u64) {
    (
        construction::take_constructed(),
        construction::take_replayed(),
        construction::take_refused_replayed(),
    )
}

fn prespin(ms: u64) {
    if ms == 0 {
        return;
    }
    let deadline = Instant::now() + std::time::Duration::from_millis(ms);
    let mut acc: u64 = 1;
    while Instant::now() < deadline {
        acc = acc.wrapping_mul(6364136223846793005).wrapping_add(1);
        std::hint::black_box(acc);
    }
}

struct PerfControl {
    ctl: File,
    ack: BufReader<File>,
}

impl PerfControl {
    fn open(ctl_path: &str, ack_path: &str) -> io::Result<Self> {
        let ctl = OpenOptions::new().read(true).write(true).open(ctl_path)?;
        let ack_file = OpenOptions::new().read(true).write(true).open(ack_path)?;
        Ok(Self {
            ctl,
            ack: BufReader::new(ack_file),
        })
    }

    fn command(&mut self, cmd: &str) -> io::Result<()> {
        self.ctl.write_all(cmd.as_bytes())?;
        self.ctl.write_all(b"\n")?;
        self.ctl.flush()?;
        let mut buf = Vec::new();
        let n = self.ack.read_until(b'\n', &mut buf)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!("perf ack FIFO closed after '{cmd}'"),
            ));
        }
        let text = String::from_utf8_lossy(&buf);
        let reply = text.trim_matches(|c: char| c == '\0' || c.is_ascii_whitespace());
        if reply != "ack" {
            return Err(io::Error::other(format!(
                "unexpected perf ack for '{cmd}': {reply:?}"
            )));
        }
        Ok(())
    }
}

struct Cli {
    file: String,
    threads: usize,
    arm: String,
    expected_hash: String,
    scanner_cpu: Option<usize>,
    prespin_ms: u64,
    perf_fifos: Option<(String, String)>,
}

fn parse_cli() -> Result<Cli, Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        return Err(
            "usage: pool-contention-combined FILE.bz2 THREADS ARM EXPECTED_OUTPUT_SHA256 [--scanner-cpu N] [--prespin-ms MS] [--perf-ctl-fifo PATH --perf-ack-fifo PATH]"
                .into(),
        );
    }
    let file = args[0].clone();
    let threads: usize = args[1].parse()?;
    let arm = args[2].clone();
    let expected_hash = args[3].clone();
    if threads == 0 || !ARMS.iter().any(|a| a.0 == arm) {
        return Err("expected positive requested threads and one of PW9Ca0nL PW9Ca0nL+cap6 PW9Ca0nL+read+write PW9Ca0nL+cap6+write PCa0nL".into());
    }
    let mut scanner_cpu = None;
    let mut prespin_ms = 0u64;
    let mut perf_ctl = None;
    let mut perf_ack = None;
    let mut i = 4;
    while i < args.len() {
        match args[i].as_str() {
            "--scanner-cpu" => {
                i += 1;
                let v = args.get(i).ok_or("missing value for --scanner-cpu")?;
                scanner_cpu = Some(v.parse()?);
            }
            "--prespin-ms" => {
                i += 1;
                let v = args.get(i).ok_or("missing value for --prespin-ms")?;
                prespin_ms = v.parse()?;
            }
            "--perf-ctl-fifo" => {
                i += 1;
                let v = args.get(i).ok_or("missing value for --perf-ctl-fifo")?;
                perf_ctl = Some(v.clone());
            }
            "--perf-ack-fifo" => {
                i += 1;
                let v = args.get(i).ok_or("missing value for --perf-ack-fifo")?;
                perf_ack = Some(v.clone());
            }
            other => return Err(format!("unknown flag: {other}").into()),
        }
        i += 1;
    }
    let perf_fifos = match (perf_ctl, perf_ack) {
        (Some(c), Some(a)) => Some((c, a)),
        (None, None) => None,
        _ => return Err("--perf-ctl-fifo and --perf-ack-fifo must be provided together".into()),
    };
    Ok(Cli {
        file,
        threads,
        arm,
        expected_hash,
        scanner_cpu,
        prespin_ms,
        perf_fifos,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = parse_cli()?;
    let threads = cli.threads;
    let (_, factors, walk) = *ARMS.iter().find(|a| a.0 == cli.arm).expect("parsed arm");
    let arm = &factors.to_owned();
    let walk = crossing::Arm::parse(walk).expect("registered walk");
    let data: &'static [u8] = std::fs::read(&cli.file)?.leak();

    // Every arm, including all-real, constructs exactly the same four stores on its own plan.
    scan::set_scanner_cpu(None);
    scan::set_mode(scan::Mode::Record);
    construction::set_mode(Mode::Record);
    mtf::set_mode(Mode::Record);
    rle1::set_mode(Mode::Record);
    construction::reset_phase_stats();
    crossing::set_arm(crossing::Arm::Shipped);
    let _ = take_c_counts();
    let _ = crossing::take_stats();
    let (plan, bytes, hash) = hashed(data, threads)?;
    let x_rec = crossing::take_stats();
    assert_eq!(
        hash, cli.expected_hash,
        "record output differs from reference"
    );
    let smr_stores = [scan::store_size(), mtf::store_size(), rle1::store_size()];
    let c_store = construction::store_size();
    let blocks = smr_stores[0].0;
    assert!(blocks > 0 && bytes > 0, "empty diagnostic corpus");
    for (indexed, _, _, conflicts, missing) in smr_stores {
        assert_eq!(
            (indexed, conflicts, missing),
            (blocks, 0, 0),
            "incomplete store"
        );
    }
    let (c_indexed, c_distinct, c_bytes, c_conflicts, c_missing) = c_store;
    assert_eq!(c_conflicts, 0, "construction store conflicts");
    assert!(
        c_indexed <= blocks,
        "construction store indexed exceeds total blocks"
    );
    let (c_rec_constructed, c_rec_replayed, c_rec_refused_replayed) = take_c_counts();
    let c_rec_phase = construction::take_phase_stats();
    assert_eq!(
        (c_rec_replayed, c_rec_refused_replayed),
        (0, 0),
        "unexpected construction replay during record"
    );
    assert!(
        c_rec_phase.construct_admitted > 0,
        "zero Open-admitted blocks constructed during record (lazy={}); C arm would be vacuous",
        plan.lazy
    );
    assert!(c_bytes > 0, "empty construction store");
    assert_eq!(
        c_rec_constructed,
        c_rec_phase.construct_admitted + c_rec_phase.construct_refused,
        "construction record counts disagree with phase stats"
    );
    assert_eq!(
        c_rec_constructed,
        c_indexed - c_missing,
        "construction store entry count disagrees with constructed count"
    );
    assert_eq!(
        c_rec_phase.construct_admitted,
        c_rec_phase.walk_lanes + c_rec_phase.walk_fallback,
        "construction record admitted count disagrees with walk total"
    );
    let store_distinct_scmr = [
        smr_stores[0].1,
        c_distinct,
        smr_stores[1].1,
        smr_stores[2].1,
    ];
    let store_bytes_scmr = [smr_stores[0].2, c_bytes, smr_stores[1].2, smr_stores[2].2];
    assert_eq!(take_counts(), [(blocks, 0); 3], "record coverage");
    assert_eq!(delivery::take_stats().copied_bytes, bytes);

    let replay = |part| {
        if arm.contains(part) {
            Mode::Replay
        } else {
            Mode::Real
        }
    };
    scan::set_scanner_cpu(cli.scanner_cpu);
    scan::set_mode(if arm.contains('S') {
        scan::Mode::Replay
    } else {
        scan::Mode::Scan
    });
    construction::set_mode(replay('C'));
    crossing::set_arm(walk);
    crossing::set_skip_unread_copy(SKIP_COPY.contains(&cli.arm.as_str()));
    mtf::set_mode(replay('M'));
    mtf::set_per_pass(!NO_PER_PASS.contains(&cli.arm.as_str()));
    rle1::set_mode(replay('R'));
    let discard = arm.contains('D');
    delivery::set_mode(if discard {
        delivery::Mode::Discard
    } else {
        delivery::Mode::Real
    });
    let _ = scan::take_lock_acquires();
    let _ = construction::take_lock_acquires();
    let _ = mtf::take_lock_acquires();
    construction::reset_phase_stats();
    let _ = take_c_counts();

    let mut perf_ctrl = match cli.perf_fifos.as_ref() {
        Some((c, a)) => Some(PerfControl::open(c, a)?),
        None => None,
    };

    // the cost of one mark, on this thread, outside the clock (nothing without a part pass)
    let mark_overhead = mibz2::phase::parts::empty_marks(1000);
    let _ = mibz2::phase::parts::take();
    let specs = specs_of(&cli.arm);
    let total_aggressors: usize = specs.iter().map(|s| s.threads).sum();
    let ready = std::sync::Barrier::new(total_aggressors + 1);
    let go = std::sync::atomic::AtomicBool::new(false);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let traced = TRACED.contains(&cli.arm.as_str());
    let mut block_sizes: Vec<u64> = Vec::with_capacity(if traced { 1 << 16 } else { 0 });
    let lend = LEND.contains(&cli.arm.as_str());
    let per_pass = !NO_PER_PASS.contains(&cli.arm.as_str());
    let pooled = POOLED.contains(&cli.arm.as_str());
    let workers = threads.saturating_sub(1).max(1);
    let window = window_of(&cli.arm, workers);
    let (timed_res, wall, comp_doses) = std::thread::scope(|sc| -> io::Result<_> {
        // the aggressors fill their buffers and wait at `ready`, outside the clock
        let handles: Vec<(Spec, Vec<_>)> = specs
            .iter()
            .copied()
            .map(|spec| {
                let hs = (0..spec.threads)
                    .map(|k| {
                        let (ready, go, stop) = (&ready, &go, &stop);
                        std::thread::Builder::new()
                            .name(format!("aggr-{}-{k}", spec.class.name()))
                            .spawn_scoped(sc, move || aggressor(spec, k, ready, go, stop))
                            .expect("spawn aggressor")
                    })
                    .collect();
                (spec, hs)
            })
            .collect();
        ready.wait();
        prespin(cli.prespin_ms);
        if let Some(ctrl) = perf_ctrl.as_mut() {
            if let Err(e) = ctrl.command("enable") {
                // release the waiting aggressors so the scope can join them
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
                go.store(true, std::sync::atomic::Ordering::Release);
                return Err(e);
            }
        }
        // every thread of the timed decode counts from its first mark; the calling thread from
        // here, the aggressors from `go`
        mibz2::phase::parts::set_active(true);
        mibz2::phase::parts::part(mibz2::phase::parts::Part::Other);
        go.store(true, std::sync::atomic::Ordering::Release);
        let _ = mibz2::pooled::stats::take();
        if traced {
            trace::set_level(2);
        }
        let start = Instant::now();
        let timed_res = if pooled {
            let sizes = if traced { Some(&mut block_sizes) } else { None };
            decode_pooled_timed(data, threads, workers, window, sizes).map(|(b, a)| (None, b, a))
        } else {
            decode_timed(data, threads, lend).map(|(p, b, a)| (Some(p), b, a))
        };
        let wall = start.elapsed().as_secs_f64();
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let comp_doses: Vec<(Spec, Vec<Dose>)> = handles
            .into_iter()
            .map(|(spec, hs)| {
                let ds = hs
                    .into_iter()
                    .map(|h| h.join().expect("aggressor"))
                    .collect();
                (spec, ds)
            })
            .collect();
        mibz2::phase::parts::flush();
        mibz2::phase::parts::set_active(false);
        if let Some(ctrl) = perf_ctrl.as_mut() {
            ctrl.command("disable")?;
        }
        Ok((timed_res, wall, comp_doses))
    })?;
    let aggressor_json = if comp_doses.is_empty() {
        "null".to_owned()
    } else {
        let items: Vec<String> = comp_doses
            .iter()
            .map(|(spec, doses)| {
                format!(
                    "{{\"class\":\"{}\",\"threads\":{},\"bytes_per_thread\":{},\"rate_bps\":{},\"done_bytes\":{:?},\"ns\":{:?}}}",
                    spec.class.name(),
                    doses.len(),
                    spec.bytes_per_thread,
                    spec.rate_bps,
                    doses.iter().map(|d| d.bytes).collect::<Vec<_>>(),
                    doses.iter().map(|d| d.ns).collect::<Vec<_>>()
                )
            })
            .collect();
        format!("[{}]", items.join(","))
    };
    // (a stream decoder's threads end as its reader drops, inside `decode_timed`; the pool's
    // are joined inside its call: every counting thread has flushed by here)
    let (part_threads, part_errors) = mibz2::phase::parts::take();
    let parts_json = mibz2::phase::parts::report(&part_threads, &part_errors);
    let overhead_json = match mark_overhead {
        Some((w, ns)) => format!(
            "{{\"marks\":1000,\"values\":{:?},\"enabled\":{},\"running\":{},\"ns\":{ns}}}",
            w.v, w.enabled, w.running
        ),
        None => "null".to_owned(),
    };
    let mut pool_stats = [0u64; 11];
    let timeline = if traced {
        // the decoder's threads hand their marks over as they end, once it is dropped
        // the pool's workers (named pool-N) hand their marks over as they end, inside the
        // timed decode's scope; the calling thread's are taken with them
        let want = workers;
        // (a worker that never took a candidate marks nothing; completeness is judged per
        // block by the scorer, from every block's take, ready and delivery marks)
        let deadline = Instant::now() + std::time::Duration::from_millis(200);
        while trace::finished() < want && Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let t = trace::take();
        trace::set_level(0);
        pool_stats = mibz2::pooled::stats::take();
        timeline_json(&t)
    } else {
        "null".to_string()
    };
    let (timed_plan, timed_bytes, acc) = timed_res?;
    std::hint::black_box(acc);
    assert_eq!(
        timed_bytes, bytes,
        "timed decode delivered a different byte count"
    );
    // the lending path borrows each block, so the reader copies nothing out
    let copied = if lend { 0 } else { timed_bytes };
    let scanner_pin_ok = scan::scanner_pin_ok();
    let lock_acquires_scm = [
        scan::take_lock_acquires(),
        construction::take_lock_acquires(),
        mtf::take_lock_acquires(),
    ];
    let frozen_lock_free_scm = [
        scan::is_frozen_lock_free(),
        construction::is_frozen_lock_free(),
        mtf::is_frozen_lock_free(),
    ];
    // the pool has no stream decoder plan: the record pass's plan is reported, and the
    // pool's own shape is `timed_path`
    if let Some(tp) = &timed_plan {
        assert_eq!(*tp, plan, "plan changed between passes");
    }
    let counts = take_counts();
    for (part, actual) in ['S', 'M', 'R'].into_iter().zip(counts) {
        let expected = if pooled && part == 'S' {
            (0, 0) // the pool reads every block itself; the scan oracle's scanner is not used
        } else if arm.contains(part) {
            (0, blocks)
        } else {
            (blocks, 0)
        };
        assert_eq!(actual, expected, "timed work for {part}");
    }
    let (c_constructed, c_replayed, c_refused_replayed) = take_c_counts();
    let c_phase = construction::take_phase_stats();
    let x_timed = crossing::take_stats();
    assert_eq!(
        (x_rec.supplied, x_rec.missing, x_rec.bad, x_rec.grown_bytes),
        (0, 0, 0, 0),
        "crossing replay during record"
    );
    assert!(
        x_rec.traced > 0 && x_rec.trace_refused == 0,
        "four-lane blocks without supplied information: {x_rec:?}"
    );
    if walk == crossing::Arm::Shipped {
        assert_eq!(
            (x_timed.supplied, x_timed.missing, x_timed.bad),
            (0, 0, 0),
            "crossing walk in a shipped-walk arm"
        );
    } else {
        assert_eq!(
            (x_timed.supplied, x_timed.missing, x_timed.bad),
            (c_rec_phase.walk_lanes, 0, 0),
            "every four-lane block walked with its supplied information, none fell back"
        );
    }
    if arm.contains('C') {
        assert_eq!(c_constructed, 0, "timed real construction during C replay");
        assert_eq!(
            (
                c_phase.construct_admitted,
                c_phase.construct_refused,
                c_phase.construct_admitted_ns,
                c_phase.construct_refused_ns,
                c_phase.walk_lanes,
                c_phase.walk_fallback,
            ),
            (0, 0, 0, 0, 0, 0),
            "unexpected real construction/walk counters during C replay"
        );
        assert_eq!(
            c_replayed, c_rec_phase.construct_admitted,
            "C replayed admitted blocks mismatch"
        );
        assert_eq!(
            c_refused_replayed, c_rec_phase.construct_refused,
            "C replayed refused blocks mismatch"
        );
        assert_eq!(
            (c_phase.replay_lanes, c_phase.replay_fallback),
            (c_rec_phase.walk_lanes, c_rec_phase.walk_fallback),
            "C replay walk routing differs from production record walk"
        );
    } else {
        assert_eq!(
            c_constructed, c_rec_constructed,
            "C real constructed count mismatch"
        );
        assert_eq!(
            (c_replayed, c_refused_replayed),
            (0, 0),
            "unexpected C replay in real-C arm"
        );
        assert_eq!(
            (
                c_phase.construct_admitted,
                c_phase.construct_refused,
                c_phase.walk_lanes,
                c_phase.walk_fallback,
            ),
            (
                c_rec_phase.construct_admitted,
                c_rec_phase.construct_refused,
                c_rec_phase.walk_lanes,
                c_rec_phase.walk_fallback,
            ),
            "real-C phase counts differ from record pass"
        );
        assert_eq!(
            (
                c_phase.replay_lanes,
                c_phase.replay_fallback,
                c_phase.replay_edge_copy_ns,
                c_phase.replay_edge_copy_bytes,
                c_phase.replay_walk_ns,
            ),
            (0, 0, 0, 0, 0),
            "unexpected replay counters in real-C arm"
        );
    }
    let stats = delivery::take_stats();
    assert_eq!(stats.copied_bytes, copied);
    assert_eq!(
        (copied, stats.discarded_bytes, stats.discarded_blocks),
        if discard {
            (0, bytes, blocks)
        } else if lend {
            (0, 0, 0)
        } else {
            (bytes, 0, 0)
        }
    );

    if discard {
        delivery::clear_check();
        delivery::set_mode(delivery::Mode::Check);
        let (check_plan, copied) = decode(data, threads, &mut io::sink())?;
        assert_eq!(check_plan, plan);
        assert_eq!(copied, 0);
        assert_eq!(delivery::take_stats(), stats);
        let checked: String = delivery::take_check_sha256()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(checked, hash, "discarded content differs");
    } else {
        let (check_plan, check_bytes, checked) = hashed(data, threads)?;
        assert_eq!(
            (&check_plan, check_bytes, checked.as_str()),
            (timed_plan.as_ref().unwrap_or(&plan), bytes, hash.as_str())
        );
    }
    // the pool's ordinals are its own finder's ranks, verified by its chain; they equal the
    // oracle's block numbers only if every candidate is a block, checked here, outside the clock
    let candidates = if pooled {
        let n = mibz2::pooled::block_magics(data, workers).len() as u64;
        assert_eq!(
            n, blocks,
            "pool candidates are not exactly the blocks (a false magic)"
        );
        n
    } else {
        0
    };
    let layout = if pooled {
        format!("pool: {workers} workers each finding, reading and decoding whole blocks, window {window}; the calling thread verifying the chain, delivering and consuming")
    } else {
        format!(
            "stream: {} workers, one scanner thread, the calling thread consuming",
            plan.threads
        )
    };
    let check_counts = take_counts();
    if pooled {
        // the check pass runs on the stream decoder, whose scanner reads every block itself
        assert_eq!(check_counts[0], (blocks, 0), "check pass scanning");
        assert_eq!(
            check_counts[1..],
            counts[1..],
            "check followed a different path"
        );
    } else {
        assert_eq!(check_counts, counts, "check followed a different path");
    }
    assert_eq!(
        take_c_counts(),
        (c_constructed, c_replayed, c_refused_replayed),
        "check followed a different C path"
    );
    let c_check_phase = construction::take_phase_stats();
    let x_check = crossing::take_stats();
    assert_eq!(
        (x_check.supplied, x_check.missing, x_check.bad),
        (x_timed.supplied, x_timed.missing, x_timed.bad),
        "check followed a different crossing path"
    );
    assert_eq!(
        (
            c_check_phase.construct_admitted,
            c_check_phase.construct_refused,
            c_check_phase.walk_lanes,
            c_check_phase.walk_fallback,
            c_check_phase.replay_lanes,
            c_check_phase.replay_fallback,
        ),
        (
            c_phase.construct_admitted,
            c_phase.construct_refused,
            c_phase.walk_lanes,
            c_phase.walk_fallback,
            c_phase.replay_lanes,
            c_phase.replay_fallback,
        ),
        "check C walk routing differed from timed pass"
    );
    let scanner_cpu_json = cli
        .scanner_cpu
        .map_or_else(|| "null".to_owned(), |c| c.to_string());
    let scanner_pin_json = scanner_pin_ok.map_or_else(
        || "null".to_owned(),
        |ok| if ok { "true" } else { "false" }.to_owned(),
    );
    let c_record_json = format!(
        "{{\"admitted\":{},\"refused\":{},\"walk_lanes\":{},\"walk_fallback\":{}}}",
        c_rec_phase.construct_admitted,
        c_rec_phase.construct_refused,
        c_rec_phase.walk_lanes,
        c_rec_phase.walk_fallback,
    );
    let c_timed_json = format!(
        "{{\"constructed\":{c_constructed},\"replayed\":{c_replayed},\"refused_replayed\":{c_refused_replayed},\"construct_admitted\":{},\"construct_refused\":{},\"construct_admitted_ns\":{},\"construct_refused_ns\":{},\"walk_lanes\":{},\"walk_fallback\":{},\"walk_ns\":{},\"walk_lanes_ns\":{},\"walk_fallback_ns\":{},\"replay_lanes\":{},\"replay_fallback\":{},\"replay_edge_copy_ns\":{},\"replay_edge_copy_bytes\":{},\"replay_walk_ns\":{}}}",
        c_phase.construct_admitted,
        c_phase.construct_refused,
        c_phase.construct_admitted_ns,
        c_phase.construct_refused_ns,
        c_phase.walk_lanes,
        c_phase.walk_fallback,
        c_phase.walk_ns,
        c_phase.walk_lanes_ns,
        c_phase.walk_fallback_ns,
        c_phase.replay_lanes,
        c_phase.replay_fallback,
        c_phase.replay_edge_copy_ns,
        c_phase.replay_edge_copy_bytes,
        c_phase.replay_walk_ns,
    );
    let x_json = format!(
        "{{\"walk\":\"{}\",\"record_traced\":{},\"record_refused\":{},\"store_bytes\":{},\"supplied\":{},\"missing\":{},\"bad\":{},\"grown_bytes\":{},\"grow_ns\":{}}}",
        walk.name(),
        x_rec.traced,
        x_rec.trace_refused,
        x_rec.store_bytes,
        x_timed.supplied,
        x_timed.missing,
        x_timed.bad,
        x_timed.grown_bytes,
        x_timed.grow_ns,
    );
    let arm = &cli.arm;
    // (the pool's window in candidates; 0 for the stream decoder)
    let pool_window = if pooled { window } else { 0 };
    println!(
        "{{\"arm\":\"{arm}\",\"factors\":\"{factors}\",\"crossing\":{x_json},\"requested_threads\":{threads},\"threads\":{},\"window\":{},\"lazy\":{},\"service\":{},\"pipelined\":{},\"blocks\":{blocks},\"wall\":{wall},\"out\":{bytes},\"hash\":\"{hash}\",\"real_replay_smr\":{:?},\"c_record\":{c_record_json},\"c_timed\":{c_timed_json},\"copied_bytes\":{copied},\"per_pass\":{per_pass},\"timed_path\":\"{}\",\"layout\":\"{layout}\",\"candidates\":{candidates},\"pool_window\":{pool_window},\"block_sizes\":{block_sizes:?},\"pool_stats\":{pool_stats:?},\"traced\":{traced},\"timeline\":{timeline},\"discarded_bytes\":{},\"store_distinct_scmr\":{store_distinct_scmr:?},\"store_bytes_scmr\":{store_bytes_scmr:?},\"lock_acquires_scm\":{lock_acquires_scm:?},\"frozen_lock_free_scm\":{frozen_lock_free_scm:?},\"scanner_cpu\":{scanner_cpu_json},\"scanner_pin_ok\":{scanner_pin_json},\"parts\":{parts_json},\"mark_overhead\":{overhead_json},\"aggressor\":{aggressor_json},\"termination\":\"success\"}}",
        plan.threads, plan.window, plan.lazy, plan.service, plan.pipelined,
        counts.map(|(real, replay)| [real, replay]),
        if pooled { format!("pool({workers} workers + delivering thread)") } else { "stream".to_string() },
        stats.discarded_bytes
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_line_index_stays_in_bounds_and_covers_extremes() {
        let lines = CAP_BYTES / 64;
        assert_eq!(lines, 49_152);
        assert_eq!(cap_line_index(0, lines), 0);
        assert_eq!(cap_line_index(u64::MAX, lines), lines - 1);
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut seen_low = false;
        let mut seen_high = false;
        for _ in 0..200_000 {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let idx = cap_line_index(x, lines);
            assert!(idx < lines);
            if idx < 100 {
                seen_low = true;
            }
            if idx >= lines - 100 {
                seen_high = true;
            }
        }
        assert!(seen_low && seen_high);
    }

    #[test]
    fn specs_match_frozen_doses_and_thread_name_limits() {
        assert!(specs_of("PW9Ca0nL").is_empty());
        assert!(specs_of("PCa0nL").is_empty());

        let cap6 = specs_of("PW9Ca0nL+cap6");
        assert_eq!(cap6.len(), 1);
        assert_eq!(cap6[0].class, Class::Cap);
        assert_eq!(cap6[0].threads * cap6[0].bytes_per_thread, 6 << 20);
        assert_eq!(cap6[0].threads as f64 * cap6[0].rate_bps, 12.0e9);

        let rw = specs_of("PW9Ca0nL+read+write");
        assert_eq!(rw.len(), 2);
        assert_eq!(rw[0].class, Class::Read);
        assert_eq!(rw[1].class, Class::Write);
        assert_eq!(rw[0].threads as f64 * rw[0].rate_bps, 9.3e9);
        assert_eq!(rw[1].threads as f64 * rw[1].rate_bps, 8.7e9);

        let cw = specs_of("PW9Ca0nL+cap6+write");
        assert_eq!(cw.len(), 2);
        assert_eq!(cw[0].class, Class::Cap);
        assert_eq!(cw[1].class, Class::Write);
        assert_eq!(cw[0].threads * cw[0].bytes_per_thread, 6 << 20);
        assert_eq!(cw[1].threads as f64 * cw[1].rate_bps, 8.7e9);

        for (arm, _, _) in ARMS {
            for spec in specs_of(arm) {
                for k in 0..spec.threads {
                    let name = format!("aggr-{}-{k}", spec.class.name());
                    assert!(
                        name.len() <= 15,
                        "Linux pthread_setname_np limit exceeded: {name}"
                    );
                }
            }
            assert_eq!(window_of(arm, 9), if arm == "PCa0nL" { 36 } else { 9 });
        }
    }
}
