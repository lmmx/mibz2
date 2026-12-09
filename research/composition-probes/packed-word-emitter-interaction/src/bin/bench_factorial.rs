#![forbid(unsafe_code)]

use packed_word_emitter_interaction::ship_open::{read_stats, reset_stats};
use packed_word_emitter_interaction::{decode_arm, ALL_ARMS};
use std::hint::black_box;
use std::io::{self, Write};
use std::sync::Arc;
use std::time::Instant;

fn read_vm_hwm_kib() -> usize {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    status
        .lines()
        .find(|s| s.starts_with("VmHWM:"))
        .and_then(|s| s.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

fn cold_flush(mb: usize) {
    if mb == 0 {
        return;
    }
    let len = mb * 1024 * 1024;
    let mut buf = vec![0u8; len];
    let mut i = 0usize;
    while i < len {
        buf[i] = (i as u8).wrapping_add(1);
        i += 64;
    }
    black_box(&mut buf);
    let mut acc = 0u64;
    let mut j = 0usize;
    while j < len {
        acc = acc.wrapping_add(u64::from(buf[j]));
        j += 64;
    }
    black_box(acc);
    drop(buf);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage:");
        eprintln!("  bench_factorial list");
        eprintln!("  bench_factorial flush COLD_MB");
        eprintln!("  bench_factorial verify ARM INPUT THREADS");
        eprintln!("  bench_factorial time ARM INPUT THREADS COLD_MB REPEATS");
        eprintln!("  bench_factorial callgrind ARM INPUT");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "list" => {
            for arm in ALL_ARMS {
                println!("{arm}");
            }
        }
        "flush" => {
            if args.len() != 3 {
                return Err("flush requires: COLD_MB".into());
            }
            let mb: usize = args[2].parse()?;
            cold_flush(mb);
        }
        "verify" => {
            if args.len() != 5 {
                return Err("verify requires: ARM INPUT THREADS".into());
            }
            let arm = &args[2];
            let data: Arc<[u8]> = std::fs::read(&args[3])?.into();
            let threads: usize = args[4].parse()?;
            reset_stats();
            let mut stdout = io::stdout().lock();
            let mut write_err: Option<io::Error> = None;
            let (bytes, workers) = decode_arm(arm, &data, threads, &mut |chunk| {
                if write_err.is_none() {
                    if let Err(e) = stdout.write_all(chunk) {
                        write_err = Some(e);
                    }
                }
            })?;
            if let Some(e) = write_err {
                return Err(e.into());
            }
            stdout.flush()?;
            let (open, fb, sb) = read_stats();
            eprintln!(
                "{{\"arm\":\"{arm}\",\"threads\":{threads},\"workers\":{workers},\"bytes\":{bytes},\"open_blocks\":{open},\"fallback_blocks\":{fb},\"peak_scratch_bytes\":{sb}}}"
            );
        }
        "time" => {
            if args.len() != 7 {
                return Err("time requires: ARM INPUT THREADS COLD_MB REPEATS".into());
            }
            let arm = &args[2];
            let data: Arc<[u8]> = std::fs::read(&args[3])?.into();
            let threads: usize = args[4].parse()?;
            let cold_mb: usize = args[5].parse()?;
            let repeats: usize = args[6].parse()?;
            if repeats == 0 {
                return Err("repeats must be >= 1".into());
            }
            // Flush L3 cold before timing if requested (outside timed decode window).
            cold_flush(cold_mb);
            reset_stats();
            let t0 = Instant::now();
            let mut total_bytes = 0usize;
            let mut workers = 0usize;
            for _ in 0..repeats {
                let (b, w) = decode_arm(arm, &data, threads, &mut |chunk| {
                    black_box(chunk);
                })?;
                total_bytes = b;
                workers = w;
            }
            let wall_s = t0.elapsed().as_secs_f64() / repeats as f64;
            let (open, fb, sb) = read_stats();
            let rss_kib = read_vm_hwm_kib();
            println!(
                "{{\"arm\":\"{arm}\",\"threads\":{threads},\"workers\":{workers},\"bytes\":{total_bytes},\"wall_s\":{wall_s:.9},\"open_blocks\":{open},\"fallback_blocks\":{fb},\"peak_scratch_bytes\":{sb},\"rss_kib\":{rss_kib}}}"
            );
        }
        "callgrind" => {
            if args.len() != 4 {
                return Err("callgrind requires: ARM INPUT".into());
            }
            let arm = &args[2];
            let data: Arc<[u8]> = std::fs::read(&args[3])?.into();
            reset_stats();
            let (bytes, workers) = decode_arm(arm, &data, 1, &mut |chunk| {
                black_box(chunk);
            })?;
            let (open, fb, sb) = read_stats();
            eprintln!(
                "{{\"arm\":\"{arm}\",\"workers\":{workers},\"bytes\":{bytes},\"open_blocks\":{open},\"fallback_blocks\":{fb},\"peak_scratch_bytes\":{sb}}}"
            );
        }
        other => return Err(format!("unknown subcommand: {other}").into()),
    }
    Ok(())
}
