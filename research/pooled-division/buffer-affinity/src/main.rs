//! Frozen i9 child for writer-affine output recycling (pooled-buffer-affinity-i9).
//!
//! One decode of FILE through the whole-block pool with WORKERS workers and the given reuse
//! policy (0 = the shared LIFO, the current pool; 1 = writer-affine). An untimed pass pipes every
//! byte to `sha256sum` and must match EXPECTED_SHA256; the timed pass folds every byte and must
//! reproduce the untimed pass's fold. Memory-controller counting, if any, is enabled by perf's
//! control FIFO around the timed pass only. One JSON line on stdout.

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

use mibz2::pooled::{decode_pooled_with_reuse, ReuseStats};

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

struct Pass {
    bytes: u64,
    fold: u64,
    stats: ReuseStats,
}

fn pass(
    data: &[u8],
    threads: usize,
    workers: usize,
    affinity: bool,
    mut tee: Option<&mut dyn Write>,
) -> io::Result<Pass> {
    let (mut bytes, mut acc, mut err) = (0u64, 0u64, None);
    let stats = decode_pooled_with_reuse(data, threads, workers, affinity, |b| {
        acc = fold(acc, b);
        bytes += b.len() as u64;
        if let (Some(w), None) = (tee.as_mut(), err.as_ref()) {
            if let Err(e) = w.write_all(b) {
                err = Some(e);
            }
        }
    })
    .map_err(|e| io::Error::other(e.to_string()))?;
    if let Some(e) = err {
        return Err(e);
    }
    Ok(Pass {
        bytes,
        fold: acc,
        stats,
    })
}

// Closing stdin before waiting is necessary even on a decoder error, so the hash process ends.
fn hashed(
    data: &[u8],
    threads: usize,
    workers: usize,
    affinity: bool,
) -> io::Result<(Pass, String)> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = {
        let mut stdin = child.stdin.take().expect("sha256sum stdin");
        pass(data, threads, workers, affinity, Some(&mut stdin))
    };
    let digest = child.wait_with_output()?;
    let p = result?;
    assert!(digest.status.success(), "sha256sum failed");
    let text = String::from_utf8(digest.stdout).expect("sha256sum output");
    let hash = text.split_whitespace().next().expect("sha256sum digest");
    Ok((p, hash.to_owned()))
}

fn prespin(ms: u64) {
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
        let ack = OpenOptions::new().read(true).write(true).open(ack_path)?;
        Ok(Self {
            ctl,
            ack: BufReader::new(ack),
        })
    }

    fn command(&mut self, cmd: &str) -> io::Result<()> {
        self.ctl.write_all(cmd.as_bytes())?;
        self.ctl.write_all(b"\n")?;
        self.ctl.flush()?;
        let mut buf = Vec::new();
        if self.ack.read_until(b'\n', &mut buf)? == 0 {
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

fn stats_json(s: &ReuseStats) -> String {
    format!(
        "{{\"same_worker\":{},\"other_worker\":{},\"no_buffer\":{},\"fallback\":{}}}",
        s.same_worker, s.other_worker, s.no_buffer, s.fallback
    )
}

const USAGE: &str = "usage: pooled-buffer-affinity FILE.bz2 THREADS WORKERS AFFINITY(0|1) EXPECTED_OUTPUT_SHA256 [--prespin-ms MS] [--perf-ctl-fifo PATH --perf-ack-fifo PATH]";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 5 {
        return Err(USAGE.into());
    }
    let threads: usize = args[1].parse()?;
    let workers: usize = args[2].parse()?;
    let affinity = match args[3].as_str() {
        "0" => false,
        "1" => true,
        _ => return Err(USAGE.into()),
    };
    let expected = args[4].clone();
    let (mut prespin_ms, mut ctl, mut ack) = (100u64, None, None);
    let mut i = 5;
    while i < args.len() {
        let v = args.get(i + 1).ok_or(USAGE)?;
        match args[i].as_str() {
            "--prespin-ms" => prespin_ms = v.parse()?,
            "--perf-ctl-fifo" => ctl = Some(v.clone()),
            "--perf-ack-fifo" => ack = Some(v.clone()),
            _ => return Err(USAGE.into()),
        }
        i += 2;
    }
    let mut perf = match (ctl, ack) {
        (Some(c), Some(a)) => Some(PerfControl::open(&c, &a)?),
        (None, None) => None,
        _ => return Err("--perf-ctl-fifo and --perf-ack-fifo go together".into()),
    };
    let data = std::fs::read(&args[0])?;

    // Untimed: every byte to sha256sum, under the arm's own policy and worker count.
    let (check, hash) = hashed(&data, threads, workers, affinity)?;
    if hash != expected {
        return Err(format!("output sha256 {hash} differs from the reference {expected}").into());
    }

    prespin(prespin_ms);
    if let Some(p) = perf.as_mut() {
        p.command("enable")?;
    }
    let start = Instant::now();
    let timed = pass(&data, threads, workers, affinity, None)?;
    let wall = start.elapsed().as_secs_f64();
    if let Some(p) = perf.as_mut() {
        p.command("disable")?;
    }
    let fold_ok = timed.bytes == check.bytes && timed.fold == check.fold;
    println!(
        "{{\"workers\":{workers},\"affinity\":{affinity},\"threads\":{threads},\"wall\":{wall},\"out\":{},\"hash\":\"{hash}\",\"fold_ok\":{fold_ok},\"timed\":{},\"check\":{},\"termination\":\"success\"}}",
        timed.bytes,
        stats_json(&timed.stats),
        stats_json(&check.stats),
    );
    Ok(())
}
