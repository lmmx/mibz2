//! Full-output physical adapter. Research budgets include their calling thread.
#![forbid(unsafe_code)]
use openlf_obstruction_dmtf_v2_compose::{decode_arm, parse_arm};
use std::hint::black_box;
use std::io::{self, Read, Write};
use std::sync::Arc;
use std::time::Instant;

fn decode(
    data: &Arc<[u8]>,
    arm: &str,
    budget: usize,
    out: &mut Vec<u8>,
) -> Result<(usize, usize, usize), Box<dyn std::error::Error>> {
    out.clear();
    if arm == "ship" {
        let input = io::Cursor::new(Arc::clone(data));
        let mut reader = if budget == 1 {
            mibz2::BzReader::new(input)
        } else {
            mibz2::BzReader::parallel(input, budget - 3)
        };
        let workers = reader.parallel_decoder().map_or(0, |d| d.threads());
        reader.read_to_end(out)?;
        let total = if budget == 1 { 1 } else { workers + 3 };
        if total > budget {
            return Err("shipped decoder exceeds thread budget".into());
        }
        return Ok((workers, if budget == 1 { 0 } else { budget - 3 }, total));
    }
    let name = match arm {
        "v4-a" | "v4-b" => "V4_orig_openlf",
        "dense" => "C2_v2_dual2inl",
        "rescue" => "M2_lf_w8inl_dual2inl",
        _ => return Err("unknown arm".into()),
    };
    let workers = if budget == 1 { 0 } else { budget - 1 };
    decode_arm(
        parse_arm(name).ok_or("missing arm")?,
        workers.max(1),
        data,
        out,
    )
    .map_err(|e| format!("decode: {e:?}"))?;
    Ok((workers, workers, if budget == 1 { 1 } else { workers + 1 }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 6 {
        return Err("usage: openlf-rescue-physical ARM INPUT BUDGET REPEATS verify|time".into());
    }
    let budget: usize = args[3].parse()?;
    let repeats: usize = args[4].parse()?;
    if ![1, 4, 8, 10, 12].contains(&budget) || repeats == 0 || repeats > 64 {
        return Err("invalid budget or repeat count".into());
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
    let mut out = Vec::new();
    let start = Instant::now();
    let mut plan = (0, 0, 1);
    for _ in 0..repeats {
        plan = decode(&data, &args[1], budget, &mut out)?;
        black_box(out.as_slice());
    }
    let wall = start.elapsed().as_secs_f64() / repeats as f64;
    if verify {
        io::stdout().lock().write_all(&out)?;
    } else {
        let status = std::fs::read_to_string("/proc/self/status")?;
        let rss: usize = status
            .lines()
            .find(|l| l.starts_with("VmHWM:"))
            .ok_or("no VmHWM")?
            .split_whitespace()
            .nth(1)
            .ok_or("bad VmHWM")?
            .parse()?;
        let bytes = out.len();
        let (workers, requested_workers, total_threads) = plan;
        println!(
            "{{\"wall\":{wall:.9},\"bytes\":{bytes},\"workers\":{workers},\"rss_kib\":{rss},\"requested_workers\":{requested_workers},\"total_threads\":{total_threads}}}"
        );
    }
    Ok(())
}
