//! One diagnostic arm per process. See the adjacent README for the measurement boundary.
#![forbid(unsafe_code)]

use mibz2::ideal::{delivery, mtf, rle1, Mode};
use mibz2::{scan_oracle as scan, BzReader};
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

const ARMS: [&str; 11] = [
    "none", "S", "M", "R", "D", "SM", "SR", "SD", "MR", "MD", "RD",
];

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
            "usage: ideal-screen FILE.bz2 THREADS ARM EXPECTED_OUTPUT_SHA256 [--scanner-cpu N] [--prespin-ms MS] [--perf-ctl-fifo PATH --perf-ack-fifo PATH]"
                .into(),
        );
    }
    let file = args[0].clone();
    let threads: usize = args[1].parse()?;
    let arm = args[2].clone();
    let expected_hash = args[3].clone();
    if threads == 0 || !ARMS.contains(&arm.as_str()) {
        return Err(
            "expected positive requested threads and one of none S M R D SM SR SD MR MD RD".into(),
        );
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
    let arm = &cli.arm;
    let data: &'static [u8] = std::fs::read(&cli.file)?.leak();

    // Every arm, including all-real, constructs exactly the same stores on its own plan.
    scan::set_scanner_cpu(None);
    scan::set_mode(scan::Mode::Record);
    mtf::set_mode(Mode::Record);
    rle1::set_mode(Mode::Record);
    let (plan, bytes, hash) = hashed(data, threads)?;
    assert_eq!(
        hash, cli.expected_hash,
        "record output differs from reference"
    );
    let stores = [scan::store_size(), mtf::store_size(), rle1::store_size()];
    let blocks = stores[0].0;
    assert!(blocks > 0 && bytes > 0, "empty diagnostic corpus");
    for (indexed, _, _, conflicts, missing) in stores {
        assert_eq!(
            (indexed, conflicts, missing),
            (blocks, 0, 0),
            "incomplete store"
        );
    }
    let store_distinct_smr = stores.map(|s| s.1);
    let store_bytes_smr = stores.map(|s| s.2);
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
    mtf::set_mode(replay('M'));
    rle1::set_mode(replay('R'));
    let discard = arm.contains('D');
    delivery::set_mode(if discard {
        delivery::Mode::Discard
    } else {
        delivery::Mode::Real
    });
    let _ = scan::take_lock_acquires();
    let _ = mtf::take_lock_acquires();

    let mut perf_ctrl = match cli.perf_fifos.as_ref() {
        Some((c, a)) => Some(PerfControl::open(c, a)?),
        None => None,
    };

    prespin(cli.prespin_ms);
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
    let scanner_pin_ok = scan::scanner_pin_ok();
    let lock_acquires_sm = [scan::take_lock_acquires(), mtf::take_lock_acquires()];
    let frozen_lock_free_sm = [scan::is_frozen_lock_free(), mtf::is_frozen_lock_free()];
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
    let stats = delivery::take_stats();
    assert_eq!(stats.copied_bytes, copied);
    assert_eq!(
        (copied, stats.discarded_bytes, stats.discarded_blocks),
        if discard {
            (0, bytes, blocks)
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
    let scanner_cpu_json = cli
        .scanner_cpu
        .map_or_else(|| "null".to_owned(), |c| c.to_string());
    let scanner_pin_json = scanner_pin_ok.map_or_else(
        || "null".to_owned(),
        |ok| if ok { "true" } else { "false" }.to_owned(),
    );
    println!(
        "{{\"arm\":\"{arm}\",\"requested_threads\":{threads},\"threads\":{},\"window\":{},\"lazy\":{},\"service\":{},\"pipelined\":{},\"blocks\":{blocks},\"wall\":{wall},\"out\":{bytes},\"hash\":\"{hash}\",\"real_replay_smr\":{:?},\"copied_bytes\":{copied},\"discarded_bytes\":{},\"store_distinct_smr\":{store_distinct_smr:?},\"store_bytes_smr\":{store_bytes_smr:?},\"lock_acquires_sm\":{lock_acquires_sm:?},\"frozen_lock_free_sm\":{frozen_lock_free_sm:?},\"scanner_cpu\":{scanner_cpu_json},\"scanner_pin_ok\":{scanner_pin_json},\"termination\":\"success\"}}",
        plan.threads, plan.window, plan.lazy, plan.service, plan.pipelined,
        counts.map(|(real, replay)| [real, replay]), stats.discarded_bytes
    );
    Ok(())
}
