//! One diagnostic arm per process. See the adjacent README for the measurement boundary.
use mibz2::ideal::{delivery, mtf, rle1, Mode};
use mibz2::{scan_oracle as scan, BzReader};
use std::io::{self, Read, Write};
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, requested, arm, expected_hash] = args.as_slice() else {
        return Err("usage: ideal-screen FILE.bz2 THREADS ARM EXPECTED_OUTPUT_SHA256".into());
    };
    let threads: usize = requested.parse()?;
    if threads == 0 || !ARMS.contains(&arm.as_str()) {
        return Err(
            "expected positive requested threads and one of none S M R D SM SR SD MR MD RD".into(),
        );
    }
    let data: &'static [u8] = std::fs::read(file)?.leak();

    // Every arm, including all-real, constructs exactly the same stores on its own plan.
    scan::set_mode(scan::Mode::Record);
    mtf::set_mode(Mode::Record);
    rle1::set_mode(Mode::Record);
    let (plan, bytes, hash) = hashed(data, threads)?;
    assert_eq!(hash, *expected_hash, "record output differs from reference");
    let blocks = scan::store_size().0;
    assert!(blocks > 0 && bytes > 0, "empty diagnostic corpus");
    for (indexed, _, _, conflicts, missing) in
        [scan::store_size(), mtf::store_size(), rle1::store_size()]
    {
        assert_eq!(
            (indexed, conflicts, missing),
            (blocks, 0, 0),
            "incomplete store"
        );
    }
    assert_eq!(take_counts(), [(blocks, 0); 3], "record coverage");
    assert_eq!(delivery::take_stats().copied_bytes, bytes);

    let replay = |part| {
        if arm.contains(part) {
            Mode::Replay
        } else {
            Mode::Real
        }
    };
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

    let start = Instant::now();
    let (timed_plan, copied) = decode(data, threads, &mut io::sink())?;
    let wall = start.elapsed().as_secs_f64();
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
    println!(
        "{{\"arm\":\"{arm}\",\"requested_threads\":{threads},\"threads\":{},\"window\":{},\"lazy\":{},\"service\":{},\"pipelined\":{},\"blocks\":{blocks},\"wall\":{wall},\"out\":{bytes},\"hash\":\"{hash}\",\"real_replay_smr\":{:?},\"copied_bytes\":{copied},\"discarded_bytes\":{},\"termination\":\"success\"}}",
        plan.threads, plan.window, plan.lazy, plan.service, plan.pipelined,
        counts.map(|(real, replay)| [real, replay]), stats.discarded_bytes
    );
    Ok(())
}
