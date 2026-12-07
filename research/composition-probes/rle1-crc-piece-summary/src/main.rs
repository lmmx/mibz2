//! One arm of the RLE1/CRC piece-summary screen (INVESTIGATION.md): Record every block's final
//! bytes and its summary on the shipped parallel plan, time one decode under the arm, then
//! decode again under the arm and check the output's SHA-256 and the replay coverage.
//!
//! Usage: rle1-crc-piece-summary FILE THREADS ARM EXPECTED_SHA256
//! ARM: real | bytes | sumC | sumR
#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

use mibz2::ideal::{rle1, Mode};
use mibz2::BzReader;

fn decode(data: &'static [u8], threads: usize, sink: &mut impl Write) -> io::Result<(usize, u64)> {
    let mut reader = BzReader::parallel(data, threads);
    let workers = reader
        .parallel_decoder()
        .expect("parallel decoder")
        .threads();
    let mut bytes = 0u64;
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
    Ok((workers, bytes))
}

fn hashed(data: &'static [u8], threads: usize) -> io::Result<(u64, String)> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let res = decode(data, threads, &mut child.stdin.take().unwrap());
    let out = child.wait_with_output()?;
    let (_, bytes) = res?;
    let s = String::from_utf8(out.stdout).expect("utf8");
    Ok((
        bytes,
        s.split_whitespace().next().expect("digest").to_owned(),
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    assert_eq!(a.len(), 5, "usage: FILE THREADS ARM EXPECTED_SHA256");
    let data: &'static [u8] = std::fs::read(&a[1])?.leak();
    let threads: usize = a[2].parse()?;
    let arm = a[3].as_str();
    let expected = a[4].as_str();
    let delivery = match arm {
        "real" | "bytes" => rle1::Delivery::Bytes,
        "sumC" => rle1::Delivery::SummarySuppliedCrc,
        "sumR" => rle1::Delivery::SummaryComputedCrc,
        _ => panic!("unknown arm {arm}"),
    };

    // Record: every arm builds both stores identically
    rle1::clear_store();
    rle1::clear_summaries();
    rle1::set_delivery(rle1::Delivery::Bytes);
    rle1::set_mode(Mode::Record);
    let (bytes, h) = hashed(data, threads)?;
    assert_eq!(h, expected, "record output differs from reference");
    let (b_idx, b_distinct, b_bytes, b_conf, b_miss) = rle1::store_size();
    let (s_idx, s_runs, s_bytes, s_conf, s_miss) = rle1::summary_size();
    assert_eq!(
        (b_conf, b_miss, s_conf, s_miss),
        (0, 0, 0, 0),
        "store incomplete"
    );
    assert_eq!(b_idx, s_idx, "stores index different blocks");
    let blocks = b_idx;
    let rec_exec = rle1::take_executed();
    let _ = rle1::take_replayed();
    assert_eq!(rec_exec, blocks, "record coverage");

    // Timed pass
    rle1::set_mode(if arm == "real" {
        Mode::Real
    } else {
        Mode::Replay
    });
    rle1::set_delivery(delivery);
    let t = Instant::now();
    let (workers, tbytes) = decode(data, threads, &mut io::sink())?;
    let wall = t.elapsed().as_secs_f64();
    let (exec, repl) = (rle1::take_executed(), rle1::take_replayed());
    assert_eq!(tbytes, bytes);
    let want = if arm == "real" {
        (blocks, 0)
    } else {
        (0, blocks)
    };
    assert_eq!((exec, repl), want, "timed coverage");

    // Check pass under the same arm
    let (cbytes, ch) = hashed(data, threads)?;
    assert_eq!(
        (cbytes, ch.as_str()),
        (bytes, expected),
        "arm output differs"
    );
    let (exec2, repl2) = (rle1::take_executed(), rle1::take_replayed());
    assert_eq!((exec2, repl2), want, "check coverage");

    println!(
        "{{\"arm\":\"{arm}\",\"threads\":{threads},\"workers\":{workers},\"wall_s\":{wall:.6},\
\"bytes\":{bytes},\"blocks\":{blocks},\"bytes_store_distinct\":{b_distinct},\
\"bytes_store_bytes\":{b_bytes},\"summary_runs\":{s_runs},\"summary_bytes\":{s_bytes},\
\"executed\":{exec},\"replayed\":{repl},\"sha256\":\"{ch}\"}}"
    );
    Ok(())
}
