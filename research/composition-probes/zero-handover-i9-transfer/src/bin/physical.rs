//! Paid physical adapter. The requested budget includes scanner and consumer threads.
#![forbid(unsafe_code)]
use denser_anchor_quadspell_cycle_pool as orig;
use std::hint::black_box;
use std::io::{self, Read, Write};
use std::sync::Arc;
use std::time::Instant;
use zero_handover_high_concurrency_pipeline as candidate;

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
                mibz2::BzReader::parallel(input, budget)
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
        "orig-a" | "orig-b" => {
            let cfg = orig::find_arm("V2_a32_k12_inllong").ok_or("missing original arm")?;
            let engine = orig::pipeline::BlockEngine::FusedStream(cfg);
            workers = if budget == 1 { 0 } else { budget - 2 };
            if budget == 1 {
                orig::pipeline::decode_seq_sink(data, engine, &mut consume)
                    .map_err(|e| format!("original decode: {e:?}"))?;
            } else {
                orig::pool::decode_overlapping_sink(data, workers, engine, &mut consume)
                    .map_err(|e| format!("original decode: {e:?}"))?;
            }
        }
        "bounded" => {
            let cfg = candidate::worker::WorkerConfig::m1_inllong();
            let stats = if budget == 1 {
                candidate::stream_pool::decode_seq_sink(data, cfg, false, &mut consume)
            } else {
                candidate::stream_pool::decode_l3_pool_sink(
                    data,
                    budget - 1,
                    cfg,
                    candidate::stream_pool::PoolConfig {
                        max_workers: 8,
                        ..Default::default()
                    },
                    &mut consume,
                )
            }
            .map_err(|e| format!("bounded decode: {e:?}"))?;
            workers = stats.workers_spawned;
        }
        _ => return Err("unknown arm".into()),
    }
    if let Some(error) = failure {
        return Err(error.into());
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
        println!(
            "{{\"wall\":{wall:.9},\"bytes\":{bytes},\"workers\":{workers},\"rss_kib\":{rss}}}"
        );
    }
    Ok(())
}
