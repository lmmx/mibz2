#![forbid(unsafe_code)]

use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::{BzReader, Kernels};
use openlf_decoupled_overlaid::open_fwd::OpenFwdSotaCells;
use std::hint::black_box;
use std::io::{self, Read, Write};
use std::time::Instant;

fn decode<I: InverseBwt + 'static>(
    data: &std::sync::Arc<[u8]>,
    threads: usize,
    buf: &mut [u8],
    verify: bool,
) -> io::Result<(usize, usize)> {
    // The 1W diagnostic forces the same lazy-worker pipeline for both kernels.
    // All other cells keep production's plan, trim, slots and scanner unchanged.
    let input = io::Cursor::new(std::sync::Arc::clone(data));
    let mut reader = if threads == 1 {
        BzReader::parallel_workers_with::<I>(input, 1, 4, Kernels::detect())
    } else {
        BzReader::parallel_lazy_as::<I>(input, threads)
    };
    let workers = reader.parallel_decoder().unwrap().threads();
    let mut bytes = 0;
    let mut stdout = io::stdout().lock();
    loop {
        let n = reader.read(buf)?;
        if n == 0 {
            break;
        }
        if verify {
            stdout.write_all(&buf[..n])?;
        } else {
            black_box(&buf[..n]);
        }
        bytes += n;
    }
    Ok((bytes, workers))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 6 {
        return Err("usage: driver base|cand INPUT THREADS REPEATS verify|time".into());
    }
    let threads: usize = args[3].parse()?;
    let repeats: usize = args[4].parse()?;
    if threads == 0 || repeats == 0 || repeats > 64 {
        return Err("threads and repeats must be positive; repeats <= 64".into());
    }
    let verify = match args[5].as_str() {
        "verify" => true,
        "time" => false,
        _ => return Err("mode must be verify or time".into()),
    };
    if verify && repeats != 1 {
        return Err("verification requires one decode".into());
    }
    let data: std::sync::Arc<[u8]> = std::fs::read(&args[2])?.into();
    let mut buf = vec![0u8; 1 << 20];
    let start = Instant::now();
    let mut bytes = 0;
    let mut workers = 0;
    for _ in 0..repeats {
        let result = match args[1].as_str() {
            "base" => decode::<OpenCells>(&data, threads, &mut buf, verify)?,
            "cand" => decode::<OpenFwdSotaCells>(&data, threads, &mut buf, verify)?,
            _ => return Err("arm must be base or cand".into()),
        };
        bytes = result.0;
        workers = result.1;
    }
    let seconds = start.elapsed().as_secs_f64() / repeats as f64;
    if !verify {
        let status = std::fs::read_to_string("/proc/self/status")?;
        let rss: usize = status
            .lines()
            .find(|s| s.starts_with("VmHWM:"))
            .ok_or("no VmHWM")?
            .split_whitespace()
            .nth(1)
            .ok_or("bad VmHWM")?
            .parse()?;
        println!(
            "{{\"wall\":{seconds:.9},\"bytes\":{bytes},\"workers\":{workers},\"rss_kib\":{rss}}}"
        );
    }
    Ok(())
}
