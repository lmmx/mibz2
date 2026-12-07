//! One arm of lead 9, the lowest composed cell with MTF/RLE2 real plus the output origin, per
//! process (research/composition-probes/lent-late-origin). Copied from lead 6b's child
//! (../rle1-output-origin/src/main.rs at 46dc6fdd) with the arm table replaced by two lent arms
//! and the timed decode replaced by the lending consumer of the oracle-crossing lend child
//! (../oracle-crossing-composition/lend/src/main.rs at cf8801d3): `BufRead::fill_buf`/`consume`,
//! folding every lent byte. `AL` is lend's `SCa0L` (existing zero-origin finish); `CL` is the
//! same with lead 6b's late origin (spelled at +256, start `256 - H` from the real finish), and
//! its blocks are lent from that start, not normalised. The check pass is unchanged (`Read`).
#![forbid(unsafe_code)]

use mibz2::ideal::{construction, crossing, delivery, mtf, origin, rle1, Mode};
use mibz2::{scan_oracle as scan, BzReader};
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

/// (arm, ideal factors, four-lane replay walk, RLE1 output origin)
const ARMS: [(&str, &str, &str, &str); 2] =
    [("AL", "SC", "codes", "zero"), ("CL", "SC", "codes", "late")];

/// Arms that skip the edge scratch copy their walk never reads
const SKIP_COPY: [&str; 2] = ["AL", "CL"];

/// Arms whose timed decode borrows each block through `fill_buf` instead of copying it out
const LEND: [&str; 2] = ["AL", "CL"];

/// The consumer over every decoded byte (lend's): a wrapping sum of 8-byte words and the tail
fn fold(acc: u64, bytes: &[u8]) -> u64 {
    let mut a = acc;
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        a = a.wrapping_add(u64::from_le_bytes(c.try_into().expect("8-byte chunk")));
    }
    for &b in chunks.remainder() {
        a = a.wrapping_add(b as u64);
    }
    a
}

/// The timed decode (lend's): the same reader and plan as `decode`, consumed by copying out
/// (`Read`) or by borrowing each lent block (`BufRead`), with every byte folded either way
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

/// The resident set's high-water mark (kB), from /proc/self/status
fn peak_rss_kb() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = s.lines().find(|l| l.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// Reset the resident set's high-water mark to the current resident set (Linux 4.0+)
fn reset_peak_rss() -> bool {
    std::fs::write("/proc/self/clear_refs", "5").is_ok()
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

/// (lead 9) An untimed lent pass: every block borrowed through `fill_buf`, as the timed lending
/// consumer takes it, piped to sha256sum, so the lent slices (and their late starts) are checked
/// against libbzip2, not only counted
fn hashed_lent(data: &'static [u8], threads: usize) -> io::Result<(u64, String)> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = (|| {
        let mut sink = child.stdin.take().unwrap();
        let mut reader = BzReader::parallel(data, threads);
        let mut bytes = 0u64;
        loop {
            let n = match reader.fill_buf() {
                Ok([]) => break,
                Ok(slice) => {
                    sink.write_all(slice)?;
                    slice.len()
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            reader.consume(n);
            bytes += n as u64;
        }
        Ok(bytes)
    })();
    let digest = child.wait_with_output()?;
    let bytes = result?;
    assert!(digest.status.success(), "sha256sum failed");
    let output = String::from_utf8(digest.stdout).expect("sha256sum output");
    let hash = output.split_whitespace().next().expect("sha256sum digest");
    Ok((bytes, hash.to_owned()))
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
            "usage: lent-late-origin FILE.bz2 THREADS ARM EXPECTED_OUTPUT_SHA256 [--scanner-cpu N] [--prespin-ms MS] [--perf-ctl-fifo PATH --perf-ack-fifo PATH]"
                .into(),
        );
    }
    let file = args[0].clone();
    let threads: usize = args[1].parse()?;
    let arm = args[2].clone();
    let expected_hash = args[3].clone();
    if threads == 0 || !ARMS.iter().any(|a| a.0 == arm) {
        return Err("expected positive requested threads and one of AL CL".into());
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
    let (_, factors, walk, place) = *ARMS.iter().find(|a| a.0 == cli.arm).expect("parsed arm");
    let place = origin::Origin::parse(place).expect("registered origin");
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
    origin::set_origin(origin::Origin::Zero);
    origin::clear_gaps();
    let _ = take_c_counts();
    let _ = crossing::take_stats();
    let _ = origin::take_stats();
    let (plan, bytes, hash) = hashed(data, threads)?;
    let x_rec = crossing::take_stats();
    let o_rec = origin::take_stats();
    assert_eq!(o_rec, origin::Stats::default(), "origin work during record");
    let gap_bytes = origin::recorded_gap_bytes();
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
    origin::set_origin(place);
    mtf::set_mode(replay('M'));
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

    prespin(cli.prespin_ms);
    let rss_reset = reset_peak_rss();
    let rss_before = peak_rss_kb();
    if let Some(ctrl) = perf_ctrl.as_mut() {
        ctrl.command("enable")?;
    }
    let start = Instant::now();
    let lend = LEND.contains(&cli.arm.as_str());
    let timed_res = decode_timed(data, threads, lend);
    let wall = start.elapsed().as_secs_f64();
    if let Some(ctrl) = perf_ctrl.as_mut() {
        ctrl.command("disable")?;
    }
    let rss_peak = peak_rss_kb();
    let (timed_plan, timed_bytes, acc) = timed_res?;
    std::hint::black_box(acc);
    assert_eq!(
        timed_bytes, bytes,
        "timed decode delivered a different byte count"
    );
    // the decoder's own count of the bytes its reader copied out (`delivery`): none when lent
    let copied = if lend { 0 } else { timed_bytes };
    let o_timed = origin::take_stats();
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
    assert_eq!(timed_plan, plan, "plan changed between passes");
    let counts = take_counts();
    for (part, actual) in ['S', 'M', 'R'].into_iter().zip(counts) {
        let expected = if arm.contains(part) {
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
            (check_plan, check_bytes, checked.as_str()),
            (timed_plan, bytes, hash.as_str())
        );
    }
    assert_eq!(take_counts(), counts, "check followed a different path");
    assert_eq!(
        take_c_counts(),
        (c_constructed, c_replayed, c_refused_replayed),
        "check followed a different C path"
    );
    let c_check_phase = construction::take_phase_stats();
    let x_check = crossing::take_stats();
    let o_check = origin::take_stats();
    // the check pass reads through `Read`, so it lends nothing: every other count must agree
    assert_eq!(o_check.offset_lent, 0, "the check pass lent a block");
    assert_eq!(
        origin::Stats {
            offset_lent: 0,
            ..o_timed
        },
        o_check,
        "check followed a different origin path"
    );
    if lend {
        assert_eq!(
            o_timed.offset_lent, o_timed.offset_delivered,
            "a lent arm normalised or copied an offset block instead of lending it"
        );
    } else {
        assert_eq!(o_timed.offset_lent, 0, "a Read arm lent a block");
    }
    match place {
        origin::Origin::Zero => assert_eq!(
            o_timed,
            origin::Stats::default(),
            "a zero-origin arm placed a block late"
        ),
        _ => {
            assert_eq!(
                o_timed.padded, x_timed.supplied,
                "every supplied slab walk spelled past the reserve and finished late"
            );
            assert_eq!(
                o_timed.normalized, 0,
                "a late block normalized for read_block"
            );
            if place == origin::Origin::Supplied {
                assert_eq!(
                    (
                        o_timed.gap_supplied,
                        o_timed.gap_missing,
                        o_timed.guard_trips
                    ),
                    (o_timed.padded, 0, 0),
                    "every late block given its recorded start, none short"
                );
            } else {
                assert_eq!(
                    (o_timed.gap_supplied, o_timed.gap_missing),
                    (0, 0),
                    "a late-start arm used a recorded start"
                );
            }
        }
    }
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
    // (lead 9) the same decode lent and hashed, after every check above: the slices a lending
    // arm folded are libbzip2's bytes, through the same origin path
    if lend {
        let (lent_bytes, lent_hash) = hashed_lent(data, threads)?;
        assert_eq!(
            (lent_bytes, lent_hash.as_str()),
            (bytes, hash.as_str()),
            "lent output differs from libbzip2"
        );
        assert_eq!(
            origin::take_stats(),
            origin::Stats {
                offset_lent: o_timed.offset_lent,
                ..o_check
            },
            "the hashed lent pass followed a different origin path"
        );
        let _ = delivery::take_stats();
    }
    let o_json = format!(
        "{{\"origin\":\"{}\",\"pad\":{},\"gap_bytes\":{gap_bytes},\"padded\":{},\"fallback\":{},\"guard_trips\":{},\"gap_supplied\":{},\"gap_missing\":{},\"zero_peak\":{},\"prefix_moved\":{},\"literal_moved\":{},\"offset_delivered\":{},\"offset_lent\":{},\"normalized\":{}}}",
        place.name(),
        origin::PAD,
        o_timed.padded,
        o_timed.fallback,
        o_timed.guard_trips,
        o_timed.gap_supplied,
        o_timed.gap_missing,
        o_timed.zero_peak,
        o_timed.prefix_moved,
        o_timed.literal_moved,
        o_timed.offset_delivered,
        o_timed.offset_lent,
        o_timed.normalized,
    );
    let opt = |v: Option<u64>| v.map_or_else(|| "null".to_owned(), |v| v.to_string());
    let rss_json = format!(
        "{{\"reset\":{rss_reset},\"before_kb\":{},\"peak_kb\":{}}}",
        opt(rss_before),
        opt(rss_peak)
    );
    let arm = &cli.arm;
    println!(
        "{{\"arm\":\"{arm}\",\"factors\":\"{factors}\",\"lend\":{lend},\"origin\":{o_json},\"timed_rss\":{rss_json},\"crossing\":{x_json},\"requested_threads\":{threads},\"threads\":{},\"window\":{},\"lazy\":{},\"service\":{},\"pipelined\":{},\"blocks\":{blocks},\"wall\":{wall},\"out\":{bytes},\"hash\":\"{hash}\",\"real_replay_smr\":{:?},\"c_record\":{c_record_json},\"c_timed\":{c_timed_json},\"copied_bytes\":{copied},\"discarded_bytes\":{},\"store_distinct_scmr\":{store_distinct_scmr:?},\"store_bytes_scmr\":{store_bytes_scmr:?},\"lock_acquires_scm\":{lock_acquires_scm:?},\"frozen_lock_free_scm\":{frozen_lock_free_scm:?},\"scanner_cpu\":{scanner_cpu_json},\"scanner_pin_ok\":{scanner_pin_json},\"termination\":\"success\"}}",
        plan.threads, plan.window, plan.lazy, plan.service, plan.pipelined,
        counts.map(|(real, replay)| [real, replay]), stats.discarded_bytes
    );
    Ok(())
}
