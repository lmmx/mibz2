//! Paid physical adapter. The requested budget includes scanner and consumer threads.
#![forbid(unsafe_code)]
use rle_certified_packed_direct_out as candidate;
use std::hint::black_box;
use std::io::{self, Read, Write};
use std::sync::Arc;
use std::time::Instant;

fn decode(
    data: &Arc<[u8]>,
    arm: &str,
    budget: usize,
    verify: bool,
) -> Result<(usize, usize), Box<dyn std::error::Error>> {
    let mut bytes = 0;
    let mut stdout = io::stdout().lock();
    let mut failure = None;
    let mut consume = |chunk: &[u8]| {
        bytes += chunk.len();
        if verify {
            if let Err(e) = stdout.write_all(chunk) {
                failure = Some(e);
            }
        } else {
            black_box(chunk);
        }
    };
    let workers;
    match arm {
        "ship" => {
            let input = io::Cursor::new(Arc::clone(data));
            let mut reader = if budget == 1 {
                mibz2::BzReader::new(input)
            } else {
                mibz2::BzReader::parallel(input, budget - 3)
            };
            workers = reader.parallel_decoder().map_or(0, |d| d.threads());
            let mut buf = vec![0; 1 << 20];
            loop {
                let n = reader.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                consume(&buf[..n]);
            }
        }
        "dense" | "packed-a" | "packed-b" | "long16" | "packed32" => {
            let name = match arm {
                "dense" => "C3_v2_dual2inl",
                "packed-a" | "packed-b" => "C4_p3_packed_slab",
                "long16" => "V3A_p16_chunklong_s16",
                "packed32" => "V3B_p32_chunklong_s16",
                _ => unreachable!(),
            };
            let cfg = candidate::find_arm(name).ok_or("missing registered candidate")?;
            let engine = candidate::pipeline::BlockEngine::FusedStream(cfg);
            workers = if budget == 1 { 0 } else { budget - 2 };
            if budget == 1 {
                candidate::pipeline::decode_seq_sink(data, engine, &mut consume)
                    .map_err(|e| format!("candidate decode: {e:?}"))?;
            } else {
                candidate::pool::decode_overlapping_sink(data, workers, engine, &mut consume)
                    .map_err(|e| format!("candidate decode: {e:?}"))?;
            }
        }
        _ => return Err("unknown arm".into()),
    }
    if let Some(error) = failure {
        return Err(error.into());
    }
    let total = if budget == 1 {
        1
    } else {
        workers + if arm == "ship" { 3 } else { 2 }
    };
    if total > budget {
        return Err("constructed decoder exceeds total thread budget".into());
    }
    Ok((bytes, workers))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 6 {
        return Err("usage: physical ARM INPUT BUDGET REPEATS verify|time".into());
    }
    let budget: usize = args[3].parse()?;
    let repeats: usize = args[4].parse()?;
    if ![1, 4, 8, 10, 12].contains(&budget) || repeats == 0 || repeats > 64 {
        return Err("budget must be 1/4/8/10/12; repeats must be 1..64".into());
    }
    let verify = match args[5].as_str() {
        "verify" => true,
        "time" => false,
        _ => return Err("bad mode".into()),
    };
    if verify && repeats != 1 {
        return Err("verification requires one repeat".into());
    }
    let data: Arc<[u8]> = std::fs::read(&args[2])?.into();
    let start = Instant::now();
    let mut result = (0, 0);
    for _ in 0..repeats {
        result = decode(&data, &args[1], budget, verify)?;
    }
    let wall = start.elapsed().as_secs_f64() / repeats as f64;
    if !verify {
        let status = std::fs::read_to_string("/proc/self/status")?;
        let rss: usize = status
            .lines()
            .find(|l| l.starts_with("VmHWM:"))
            .ok_or("no VmHWM")?
            .split_whitespace()
            .nth(1)
            .ok_or("bad VmHWM")?
            .parse()?;
        let (bytes, workers) = result;
        let ancillary = if args[1] == "ship" { 3 } else { 2 };
        let requested_workers = if budget == 1 { 0 } else { budget - ancillary };
        let total_threads = if budget == 1 { 1 } else { workers + ancillary };
        println!(
            "{{\"wall\":{wall:.9},\"bytes\":{bytes},\"workers\":{workers},\"requested_workers\":{requested_workers},\"total_threads\":{total_threads},\"rss_kib\":{rss}}}"
        );
    }
    Ok(())
}
