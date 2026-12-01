//! Independent default-feature real-decoder control for the paired ideal-parts screen.
//! Compiled with default mibz2 features (no oracle features, no oracle stores) to bound
//! feature-flag and resident-store perturbation against the oracle binary's `none` arm.
#![forbid(unsafe_code)]

use mibz2::BzReader;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        return Err(
            "usage: ideal-screen-real-control FILE.bz2 THREADS EXPECTED_OUTPUT_SHA256 [--prespin-ms MS] [--perf-ctl-fifo PATH --perf-ack-fifo PATH]"
                .into(),
        );
    }
    let file = &args[0];
    let threads: usize = args[1].parse()?;
    let expected_hash = &args[2];
    if threads == 0 {
        return Err("expected positive requested threads".into());
    }
    let mut prespin_ms = 0u64;
    let mut perf_ctl = None;
    let mut perf_ack = None;
    let mut i = 3;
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
    let mut perf_ctrl = match (perf_ctl, perf_ack) {
        (Some(c), Some(a)) => Some(PerfControl::open(&c, &a)?),
        (None, None) => None,
        _ => return Err("--perf-ctl-fifo and --perf-ack-fifo must be provided together".into()),
    };
    let data: &'static [u8] = std::fs::read(file)?.leak();

    // Match ideal-screen's pre-timed warm pass without allocating any oracle stores.
    let (plan, bytes, hash) = hashed(data, threads)?;
    assert_eq!(hash, *expected_hash, "reference output differs");
    assert!(bytes > 0, "empty diagnostic corpus");

    prespin(prespin_ms);
    if let Some(ctrl) = perf_ctrl.as_mut() {
        ctrl.command("enable")?;
    }
    let start = Instant::now();
    let timed_res = decode(data, threads, &mut io::sink());
    let wall = start.elapsed().as_secs_f64();
    if let Some(ctrl) = perf_ctrl.as_mut() {
        ctrl.command("disable")?;
    }
    let (timed_plan, copied) = timed_res?;
    assert_eq!(timed_plan, plan, "plan changed between passes");
    assert_eq!(copied, bytes, "timed byte count mismatch");

    let (check_plan, check_bytes, checked) = hashed(data, threads)?;
    assert_eq!(
        (check_plan, check_bytes, checked.as_str()),
        (timed_plan, bytes, hash.as_str())
    );
    println!(
        "{{\"arm\":\"real-default\",\"requested_threads\":{threads},\"threads\":{},\"window\":{},\"lazy\":{},\"service\":{},\"pipelined\":{},\"wall\":{wall},\"out\":{bytes},\"hash\":\"{hash}\",\"copied_bytes\":{copied},\"termination\":\"success\"}}",
        plan.threads, plan.window, plan.lazy, plan.service, plan.pipelined
    );
    Ok(())
}
