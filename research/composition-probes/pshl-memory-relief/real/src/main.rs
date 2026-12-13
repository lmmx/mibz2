//! The fully paid cells of the PSHL memory-relief comparison (research/composition-probes/
//! pshl-memory-relief): one arm per process, built without any research oracle at the measured
//! pin, so scanning, construction, codes and order, MTF/RLE2, RLE1 and CRC are all the decoder's
//! own work inside the clock.
//!
//! Arms (`W` workers beside the calling thread, which verifies the chain and delivers):
//! - `L`: the stream decoder (`BzReader::parallel`), each block lent through `fill_buf`;
//! - `PL`: the stock whole-block pool (`pooled::decode_pooled_with_reuse`, affinity off:
//!   exactly `decode_pooled_with`), finder over the whole input first, window `4W` (PSHL);
//! - `PL4`, `PW2`, `PI4`, `PI2`: the pool through `pooled_inc::decode_pooled_levers`,
//!   discovery up front (`PL`, `PW`) or incremental (`PI`), window `4W` or `2W`.
//!
//! Every arm folds every delivered byte the same way. The timed decode runs first in its fresh
//! process (its peak RSS, VmHWM reset just before it, is then its own); untimed after it, a hashed
//! record pass on the stream decoder and a hashed check pass on the timed arm's own path whose
//! fold must equal the timed fold. A pool arm reports whether its chain fell back to the stream
//! decoder (a fallback is refused by the scorer); outside the clock every block start found by
//! walking the streams' items must be one of the finder's candidates.
#![forbid(unsafe_code)]

use mibz2::bits::Bits;
use mibz2::block::{self, Item, BLOCK_MAGIC, END_MAGIC};
use mibz2::BzReader;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

const ARMS: [&str; 7] = ["L", "PL", "R", "PL4", "PW2", "PI4", "PI2"];

/// What a pool arm's run reported: (fell back, candidates, stripes, lookahead scans, window)
type PoolFacts = Option<(bool, u64, u64, u64, usize)>;

/// The consumer every arm runs over every decoded byte: a wrapping sum of 8-byte words and the
/// tail, so each byte is read once (as the oracle children's `fold`)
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

#[derive(Debug, PartialEq, Clone)]
struct Plan {
    threads: usize,
    window: u64,
    lazy: bool,
    service: bool,
    pipelined: bool,
}

fn plan_of<R: Read>(reader: &BzReader<R>) -> Plan {
    let d = reader
        .parallel_decoder()
        .expect("public parallel constructor");
    Plan {
        threads: d.threads(),
        window: d.window(),
        lazy: d.is_lazy(),
        service: d.is_service(),
        pipelined: d.is_pipelined(),
    }
}

/// One decode on the arm's path, every byte folded and also given to `sink`: (plan of a stream
/// arm, bytes, fold)
fn decode_arm(
    data: &'static [u8],
    threads: usize,
    workers: usize,
    arm: &str,
    sink: &mut dyn FnMut(&[u8]),
) -> io::Result<(Option<Plan>, u64, u64, PoolFacts)> {
    let (mut bytes, mut acc) = (0u64, 0u64);
    match arm {
        "PL" => {
            let r = mibz2::pooled::decode_pooled_with_reuse(data, threads, workers, false, |b| {
                acc = fold(acc, b);
                bytes += b.len() as u64;
                sink(b);
            })
            .map_err(|e| io::Error::other(e.to_string()))?;
            Ok((None, bytes, acc, Some((r.fallback, 0, 0, 0, 4 * workers))))
        }
        "PL4" | "PW2" | "PI4" | "PI2" => {
            let levers = mibz2::pooled_inc::Levers {
                window: if arm.ends_with('4') { 4 } else { 2 } * workers,
                incremental: arm.starts_with("PI"),
            };
            let r = mibz2::pooled_inc::decode_pooled_levers(data, threads, workers, levers, |b| {
                acc = fold(acc, b);
                bytes += b.len() as u64;
                sink(b);
            })
            .map_err(|e| io::Error::other(e.to_string()))?;
            let facts = (
                r.fallback,
                r.candidates,
                r.stripes,
                r.ahead_scans,
                levers.window,
            );
            Ok((None, bytes, acc, Some(facts)))
        }
        "L" => {
            let mut reader = BzReader::parallel(data, threads);
            let plan = plan_of(&reader);
            loop {
                let n = match reader.fill_buf() {
                    Ok([]) => break,
                    Ok(slice) => {
                        acc = fold(acc, slice);
                        sink(slice);
                        slice.len()
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                };
                reader.consume(n);
                bytes += n as u64;
            }
            Ok((Some(plan), bytes, acc, None))
        }
        "R" => {
            let mut reader = BzReader::parallel(data, threads);
            let plan = plan_of(&reader);
            let mut buf = vec![0; 256 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        acc = fold(acc, &buf[..n]);
                        sink(&buf[..n]);
                        bytes += n as u64;
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                }
            }
            Ok((Some(plan), bytes, acc, None))
        }
        _ => unreachable!("parsed arm"),
    }
}

/// An untimed decode on `arm`'s path piped to sha256sum: (plan, bytes, fold, digest). Closing
/// stdin before waiting is necessary even on a decoder error, so the hash process terminates.
fn hashed(
    data: &'static [u8],
    threads: usize,
    workers: usize,
    arm: &str,
) -> io::Result<(Option<Plan>, u64, u64, String)> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = {
        let mut stdin = child.stdin.take().unwrap();
        let mut failed: Option<io::Error> = None;
        let r = decode_arm(data, threads, workers, arm, &mut |b| {
            if failed.is_none() {
                if let Err(e) = stdin.write_all(b) {
                    failed = Some(e);
                }
            }
        });
        drop(stdin);
        match failed {
            Some(e) => Err(e),
            None => r,
        }
    };
    let digest = child.wait_with_output()?;
    let (plan, bytes, acc, _) = result?;
    assert!(digest.status.success(), "sha256sum failed");
    let output = String::from_utf8(digest.stdout).expect("sha256sum output");
    let hash = output.split_whitespace().next().expect("sha256sum digest");
    Ok((plan, bytes, acc, hash.to_owned()))
}

/// The first 48 bits at `bit`, or None past the input (as src/pooled.rs's `read48`)
fn read48(data: &[u8], bit: u64) -> Option<u64> {
    if bit.checked_add(48)? > (data.len() as u64).checked_mul(8)? {
        return None;
    }
    let p = (bit / 8) as usize;
    let mut buf = [0u8; 8];
    let n = (data.len() - p).min(8);
    buf[..n].copy_from_slice(&data[p..p + n]);
    Some((u64::from_be_bytes(buf) << (bit % 8)) >> 16)
}

/// Every block's first bit, by walking each stream's items in order (outside the clock); None
/// where the walk meets anything the pool's chain would not accept
fn block_starts(data: &[u8]) -> Option<Vec<u64>> {
    let len_bits = data.len() as u64 * 8;
    let mut starts = Vec::new();
    let mut bit = 0u64;
    let mut first = true;
    let mut syms = Vec::new();
    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && !first {
            return Some(starts);
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return None,
        };
        first = false;
        bit += 32;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    let item = block::read_item(&mut br, level, Vec::new());
                    if br.overran() || br.bit_pos() > len_bits || !matches!(item, Ok(Item::End(_)))
                    {
                        return None;
                    }
                    bit = br.bit_pos().div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    let item = block::read_item(&mut br, level, syms);
                    if br.overran() || br.bit_pos() > len_bits {
                        return None;
                    }
                    match item {
                        Ok(Item::Block(b)) => syms = b.syms,
                        _ => return None,
                    }
                    starts.push(bit);
                    bit = br.bit_pos();
                }
                _ => return None,
            }
        }
    }
}

/// Reset this process's peak resident set (`VmHWM`) to its current size: `5` written to
/// `/proc/self/clear_refs` (Linux 4.0+), so the peak read after the timed decode is that decode's
/// own, not the untimed record pass's
fn reset_peak_rss() -> bool {
    std::fs::write("/proc/self/clear_refs", b"5").is_ok()
}

/// This process's peak resident set in KiB (`VmHWM` in `/proc/self/status`)
fn peak_rss_kib() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = s.lines().find(|l| l.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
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
    build: String,
    prespin_ms: u64,
    perf_fifos: Option<(String, String)>,
}

fn parse_cli() -> Result<Cli, Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 5 {
        return Err(
            "usage: pshl-memory-relief-real FILE.bz2 THREADS ARM EXPECTED_OUTPUT_SHA256 BUILD [--prespin-ms MS] [--perf-ctl-fifo PATH --perf-ack-fifo PATH]"
                .into(),
        );
    }
    let file = args[0].clone();
    let threads: usize = args[1].parse()?;
    let arm = args[2].clone();
    let expected_hash = args[3].clone();
    let build = args[4].clone();
    if threads == 0 || !ARMS.contains(&arm.as_str()) {
        return Err("expected positive requested threads and one of L PL R PL4 PW2 PI4 PI2".into());
    }
    let mut prespin_ms = 0u64;
    let mut perf_ctl = None;
    let mut perf_ack = None;
    let mut i = 5;
    while i < args.len() {
        match args[i].as_str() {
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
        build,
        prespin_ms,
        perf_fifos,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = parse_cli()?;
    let threads = cli.threads;
    let arm = cli.arm.as_str();
    let workers = threads.saturating_sub(1).max(1);
    let data: &'static [u8] = std::fs::read(&cli.file)?.leak();

    // (the untimed record pass runs after the timed decode: run first, the resident memory its
    // allocator kept varied by ~10 MiB between processes and hid the timed decode's own peak)
    let mut perf_ctrl = match cli.perf_fifos.as_ref() {
        Some((c, a)) => Some(PerfControl::open(c, a)?),
        None => None,
    };
    let hwm_reset = reset_peak_rss();
    let hwm_before = peak_rss_kib().unwrap_or(0);
    prespin(cli.prespin_ms);
    if let Some(ctrl) = perf_ctrl.as_mut() {
        ctrl.command("enable")?;
    }
    let start = Instant::now();
    let timed = decode_arm(data, threads, workers, arm, &mut |_| {});
    let wall = start.elapsed().as_secs_f64();
    let timed_hwm = peak_rss_kib().unwrap_or(0);
    if let Some(ctrl) = perf_ctrl.as_mut() {
        ctrl.command("disable")?;
    }
    let (timed_plan, timed_bytes, acc, facts) = timed?;
    std::hint::black_box(acc);

    // record pass: the stream decoder, untimed, hashed
    let (plan, bytes, _, hash) = hashed(data, threads, workers, "R")?;
    let plan = plan.expect("stream plan");
    assert_eq!(
        hash, cli.expected_hash,
        "record output differs from reference"
    );
    assert!(bytes > 0, "empty diagnostic corpus");
    assert_eq!(
        timed_bytes, bytes,
        "timed decode delivered a different byte count"
    );
    if let Some(tp) = &timed_plan {
        assert_eq!(*tp, plan, "plan changed between passes");
    }

    // check pass: the timed arm's own path, untimed, hashed, with the same fold
    let (check_plan, check_bytes, check_acc, checked) = hashed(data, threads, workers, arm)?;
    assert_eq!(
        (check_plan, check_bytes, checked.as_str()),
        (timed_plan, bytes, hash.as_str()),
        "check pass differs"
    );
    assert_eq!(
        check_acc, acc,
        "timed fold differs from the hashed check pass's"
    );

    // every block start the item walk finds must be one of the finder's candidates (the chain
    // then meets only candidates); whether the timed chain fell back is the arm's own report
    let starts = block_starts(data).expect("the item walk accepts the input");
    let blocks = starts.len() as u64;
    let pooled = facts.is_some();
    let (fallback, candidates, stripes, ahead, window) = facts.unwrap_or((false, 0, 0, 0, 0));
    if pooled {
        let cands = mibz2::pooled::block_magics(data, workers);
        assert!(
            starts.iter().all(|s| cands.binary_search(s).is_ok()),
            "a block start is not a pool candidate"
        );
    }
    let copied = if arm == "R" { bytes } else { 0 };
    let (timed_path, layout) = if pooled {
        (
            format!("pool({workers} workers + delivering thread)"),
            format!("pool: {workers} workers each finding, reading and decoding whole blocks, window {window}; the calling thread verifying the chain, delivering and consuming"),
        )
    } else {
        (
            "stream".to_owned(),
            format!(
                "stream: {} workers, one scanner thread, the calling thread consuming ({})",
                plan.threads,
                if arm == "L" {
                    "lent"
                } else {
                    "read into a 256 KiB buffer"
                }
            ),
        )
    };
    println!(
        "{{\"arm\":\"{arm}\",\"build\":\"{}\",\"requested_threads\":{threads},\"threads\":{},\"window\":{},\"lazy\":{},\"service\":{},\"pipelined\":{},\"blocks\":{blocks},\"pool_window\":{window},\"fallback\":{fallback},\"candidates\":{candidates},\"stripes\":{stripes},\"ahead_scans\":{ahead},\"wall\":{wall},\"hwm_reset\":{hwm_reset},\"hwm_before_kib\":{hwm_before},\"timed_hwm_kib\":{timed_hwm},\"out\":{bytes},\"hash\":\"{hash}\",\"copied_bytes\":{copied},\"timed_path\":\"{timed_path}\",\"layout\":\"{layout}\",\"termination\":\"success\"}}",
        cli.build, plan.threads, plan.window, plan.lazy, plan.service, plan.pipelined,
    );
    Ok(())
}
