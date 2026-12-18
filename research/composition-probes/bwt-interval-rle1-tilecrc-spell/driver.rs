//! Matched zero-dispatch verification, census, and timing driver for
//! `decoder-composition--bwt-interval-rle1-tilecrc-spell`.
//!
//! 100% safe Rust (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]

use mibz2::bwt::OpenCells;
use mibz2::BzReader;
use std::io::{BufRead, Read};
use std::path::Path;
use std::time::Instant;

fn read_proc_ticks() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let Some(pos) = s.rfind(')') else {
        return 0;
    };
    let fields: Vec<&str> = s[pos + 2..].split_whitespace().collect();
    // field 11 = utime, 12 = stime (0-indexed after comm)
    let utime: u64 = fields.get(11).and_then(|v| v.parse().ok()).unwrap_or(0);
    let stime: u64 = fields.get(12).and_then(|v| v.parse().ok()).unwrap_or(0);
    utime + stime
}

fn read_proc_vmhwm_kib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn read_proc_minflt() -> u64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let Some(pos) = s.rfind(')') else {
        return 0;
    };
    let fields: Vec<&str> = s[pos + 2..].split_whitespace().collect();
    // field 7 = minflt (0-indexed after comm)
    fields.get(7).and_then(|v| v.parse().ok()).unwrap_or(0)
}

#[inline]
fn fold_chunk(acc: &mut u64, buf: &[u8]) {
    let mut chunks = buf.chunks_exact(8);
    for c in &mut chunks {
        let v = u64::from_le_bytes(c.try_into().unwrap());
        *acc = acc.wrapping_add(v);
    }
    for &b in chunks.remainder() {
        *acc = acc.wrapping_add(u64::from(b));
    }
}

use std::sync::Arc;

fn run_route_consume(data: &Arc<[u8]>, route: &str) -> Result<(usize, u64), String> {
    let mut total = 0usize;
    let mut acc = 0u64;
    match route {
        "seq" => {
            let mut r = BzReader::new(&data[..]);
            loop {
                let buf = r.fill_buf().map_err(|e| e.to_string())?;
                if buf.is_empty() {
                    break;
                }
                let n = buf.len();
                fold_chunk(&mut acc, buf);
                total += n;
                r.consume(n);
            }
        }
        "pool_w1" => {
            let mut r = BzReader::parallel_in_memory_as(Arc::clone(data), 2, Some(1));
            loop {
                let buf = r.fill_buf().map_err(|e| e.to_string())?;
                if buf.is_empty() {
                    break;
                }
                let n = buf.len();
                fold_chunk(&mut acc, buf);
                total += n;
                r.consume(n);
            }
        }
        "pool_w2" => {
            let mut r = BzReader::parallel_in_memory_as(Arc::clone(data), 3, Some(2));
            loop {
                let buf = r.fill_buf().map_err(|e| e.to_string())?;
                if buf.is_empty() {
                    break;
                }
                let n = buf.len();
                fold_chunk(&mut acc, buf);
                total += n;
                r.consume(n);
            }
        }
        "bz_w2" => {
            let mut r = BzReader::parallel_lazy_as::<OpenCells>(
                std::io::Cursor::new(Arc::clone(data)),
                2,
            );
            loop {
                let buf = r.fill_buf().map_err(|e| e.to_string())?;
                if buf.is_empty() {
                    break;
                }
                let n = buf.len();
                fold_chunk(&mut acc, buf);
                total += n;
                r.consume(n);
            }
        }
        "decode_vec" => {
            let out = mibz2::decode(&data[..]).map_err(|e| e.to_string())?;
            fold_chunk(&mut acc, &out);
            total = out.len();
        }
        _ => return Err(format!("unknown route: {route}")),
    }
    Ok((total, acc))
}

fn run_route_vec(data: &Arc<[u8]>, route: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    match route {
        "seq" => {
            let mut r = BzReader::new(&data[..]);
            r.read_to_end(&mut out).map_err(|e| e.to_string())?;
        }
        "pool_w1" => {
            let mut r = BzReader::parallel_in_memory_as(Arc::clone(data), 2, Some(1));
            r.read_to_end(&mut out).map_err(|e| e.to_string())?;
        }
        "pool_w2" => {
            let mut r = BzReader::parallel_in_memory_as(Arc::clone(data), 3, Some(2));
            r.read_to_end(&mut out).map_err(|e| e.to_string())?;
        }
        "bz_w2" => {
            let mut r = BzReader::parallel_lazy_as::<OpenCells>(
                std::io::Cursor::new(Arc::clone(data)),
                2,
            );
            r.read_to_end(&mut out).map_err(|e| e.to_string())?;
        }
        "decode_vec" => {
            out = mibz2::decode(&data[..]).map_err(|e| e.to_string())?;
        }
        _ => return Err(format!("unknown route: {route}")),
    }
    Ok(out)
}

#[cfg(arm_g_crc)]
fn maybe_train_oracle(x1: &Arc<[u8]>) {
    mibz2::open_rle_begin_oracle_train();
    let _ = run_route_consume(x1, "pool_w1").expect("oracle train decode failed");
    let _ = mibz2::open_rle_freeze_oracle();
}

#[cfg(not(arm_g_crc))]
fn maybe_train_oracle(_x1: &Arc<[u8]>) {}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: driver <verify|census|bench|diag|edge> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => {
            // verify <bz2> <raw> <copies> <route>
            let bz2: Arc<[u8]> = std::fs::read(&args[2]).unwrap().into();
            let raw = std::fs::read(&args[3]).unwrap();
            let copies: usize = args[4].parse().unwrap();
            let route = &args[5];
            maybe_train_oracle(&bz2);
            let input: Arc<[u8]> = if copies == 1 {
                Arc::clone(&bz2)
            } else {
                let mut v = Vec::with_capacity(bz2.len() * copies);
                for _ in 0..copies {
                    v.extend_from_slice(&bz2);
                }
                v.into()
            };
            let got = run_route_vec(&input, route).expect("verify decode failed");
            assert_eq!(got.len(), raw.len() * copies, "length mismatch");
            for c in 0..copies {
                let slice = &got[c * raw.len()..(c + 1) * raw.len()];
                assert_eq!(slice, &raw[..], "byte mismatch on copy {c}");
            }
            let (nb, fold) = run_route_consume(&input, route).expect("verify consume failed");
            assert_eq!(nb, raw.len() * copies);
            println!("VERIFY_OK route={route} copies={copies} bytes={nb} fold={fold}");
        }
        "census" => {
            // census <bz2> <raw> <route>
            let bz2: Arc<[u8]> = std::fs::read(&args[2]).unwrap().into();
            let raw = std::fs::read(&args[3]).unwrap();
            let route = &args[4];
            maybe_train_oracle(&bz2);
            #[cfg(any(census, diag))]
            mibz2::open_rle_reset_census();
            let got = run_route_vec(&bz2, route).expect("census decode failed");
            assert_eq!(got, raw, "census byte mismatch");
            #[cfg(any(census, diag))]
            {
                let st = mibz2::open_rle_take_census();
                println!("{st:#?}");
            }
        }
        "bench" => {
            // bench <bz2> <copies> <route> <expected_bytes>
            let bz2: Arc<[u8]> = std::fs::read(&args[2]).unwrap().into();
            let copies: usize = args[3].parse().unwrap();
            let route = &args[4];
            let exp_bytes: usize = args[5].parse().unwrap();
            maybe_train_oracle(&bz2);
            let input: Arc<[u8]> = if copies == 1 {
                Arc::clone(&bz2)
            } else {
                let mut v = Vec::with_capacity(bz2.len() * copies);
                for _ in 0..copies {
                    v.extend_from_slice(&bz2);
                }
                v.into()
            };
            // 1 untimed warmup pass
            let (w_bytes, w_fold) = run_route_consume(&input, route).expect("warmup failed");
            assert_eq!(w_bytes, exp_bytes, "warmup byte count mismatch");

            #[cfg(any(census, diag))]
            mibz2::open_rle_reset_census();

            let ticks0 = read_proc_ticks();
            let flt0 = read_proc_minflt();
            let t0 = Instant::now();
            let (t_bytes, t_fold) = run_route_consume(&input, route).expect("timed failed");
            let wall_ns = t0.elapsed().as_nanos() as u64;
            let ticks = read_proc_ticks().saturating_sub(ticks0);
            let minflt = read_proc_minflt().saturating_sub(flt0);
            let rss_kib = read_proc_vmhwm_kib();
            assert_eq!(t_bytes, exp_bytes, "timed byte count mismatch");
            assert_eq!(t_fold, w_fold, "timed fold mismatch vs warmup");
            println!(
                "BENCH route={route} copies={copies} wall_ns={wall_ns} ticks={ticks} rss_kib={rss_kib} minflt={minflt} bytes={t_bytes} fold={t_fold}"
            );
            #[cfg(any(census, diag))]
            {
                let st = mibz2::open_rle_take_census();
                println!(
                    "DIAG blocks_ok={} discover_ms={:.3} edit_ms={:.3} phase1_ms={:.3} spell_crc_ms={:.3} post_rle_crc_ms={:.3}",
                    st.blocks_ok,
                    st.ns_discover as f64 / 1e6,
                    st.ns_edit as f64 / 1e6,
                    st.ns_tour_phase1 as f64 / 1e6,
                    st.ns_tour_spell_crc as f64 / 1e6,
                    st.ns_post_rle_crc as f64 / 1e6,
                );
            }
        }
        "edge" => {
            // edge <dir_with_streams>
            // Tests every .bz2 file in <dir>/valid and <dir>/malformed across seq, bz_w2, pool_w2.
            let dir = Path::new(&args[2]);
            let mut valid_files: Vec<_> = std::fs::read_dir(dir.join("valid"))
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
                .collect();
            valid_files.sort();
            for p in &valid_files {
                let bz2: Arc<[u8]> = std::fs::read(p).unwrap().into();
                let raw = std::fs::read(p.with_extension("raw")).unwrap();
                for route in ["seq", "bz_w2", "pool_w2"] {
                    let got = run_route_vec(&bz2, route)
                        .unwrap_or_else(|e| panic!("valid {} route {route} failed: {e}", p.display()));
                    assert_eq!(got, raw, "valid {} route {route} mismatch", p.display());
                }
            }
            let mut bad_files: Vec<_> = std::fs::read_dir(dir.join("malformed"))
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
                .collect();
            bad_files.sort();
            let mut sigs = Vec::new();
            for p in &bad_files {
                let bz2: Arc<[u8]> = std::fs::read(p).unwrap().into();
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                for route in ["seq", "bz_w2", "pool_w2"] {
                    let res = run_route_vec(&bz2, route);
                    let sig = match res {
                        Ok(v) => format!("OK:{}", v.len()),
                        Err(e) => format!("ERR:{e}"),
                    };
                    sigs.push(format!("{name}\t{route}\t{sig}"));
                }
            }
            println!("EDGE_OK valid={} malformed={}", valid_files.len(), bad_files.len());
            for s in sigs {
                println!("BAD\t{s}");
            }
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
