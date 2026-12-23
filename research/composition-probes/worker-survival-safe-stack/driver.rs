#![forbid(unsafe_code)]
//! Fresh-process exactness, malformed-parity, and delivery-contract survival driver.
//! Measures four delivery contracts on identical resident compressed bytes:
//! - `seq`: `mibz2::decode` (1-thread baseline)
//! - `bz_pool`: `mibz2::BzReader::parallel_in_memory_as` (public borrowed-pool reader through EOF)
//! - `decode_parallel`: `mibz2::decode_parallel` (shipped post-#3468 OpenCells contiguous `Vec<u8>`)
//! - `placed_budget`: `#3486` guarded bounded direct placement (when built with `--cfg with_placed`)

use std::hint::black_box;
use std::io::BufRead;
use std::sync::Arc;
use std::time::Instant;

fn le64_fold_chunk(mut sum: u64, bytes: &[u8]) -> u64 {
    let mut it = black_box(bytes).chunks_exact(8);
    for word in &mut it {
        sum = sum.wrapping_add(u64::from_le_bytes(word.try_into().unwrap()));
    }
    for &b in it.remainder() {
        sum = sum.wrapping_add(u64::from(b));
    }
    black_box(sum)
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn proc_stat() -> (u64, u64, u64, u64) {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let rp = s.rfind(')').unwrap_or(0);
    let cols: Vec<&str> = s[rp + 1..].split_ascii_whitespace().collect();
    // After ')': index 0=state, 7=minflt, 9=majflt, 11=utime, 12=stime
    let get = |i: usize| cols.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    (get(7), get(9), get(11), get(12))
}

fn vm_hwm_kib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(tok) = rest.split_ascii_whitespace().next() {
                return tok.parse().unwrap_or(0);
            }
        }
    }
    0
}

fn run_bz_pool(data: Arc<[u8]>, threads: usize, workers: usize) -> std::io::Result<(usize, u64)> {
    let mut r = mibz2::BzReader::parallel_in_memory_as(data, threads, Some(workers));
    let mut total = 0usize;
    let mut fold = 0u64;
    loop {
        let buf = r.fill_buf()?;
        if buf.is_empty() {
            break;
        }
        let n = buf.len();
        total += n;
        fold = le64_fold_chunk(fold, buf);
        r.consume(n);
    }
    Ok((total, fold))
}

fn verify_corpus(path: &str, workers: usize) {
    let raw = std::fs::read(path).expect("read corpus");
    let data: Arc<[u8]> = Arc::from(raw.as_slice());

    let seq = mibz2::decode(&data).expect("seq decode");
    let seq_hash = fnv1a64(&seq);
    let seq_fold = le64_fold_chunk(0, &seq);

    let mut r = mibz2::BzReader::parallel_in_memory_as(Arc::clone(&data), workers + 1, Some(workers));
    let mut pool_out = Vec::with_capacity(seq.len());
    std::io::Read::read_to_end(&mut r, &mut pool_out).expect("bz_pool decode");
    assert_eq!(pool_out.len(), seq.len(), "bz_pool len mismatch on {path}");
    assert!(pool_out == seq, "bz_pool byte mismatch on {path}");

    drop(pool_out);
    let par_out = mibz2::decode_parallel(&data, workers).expect("decode_parallel");
    assert_eq!(par_out.len(), seq.len(), "decode_parallel len mismatch on {path}");
    assert!(par_out == seq, "decode_parallel byte mismatch on {path}");

    drop(par_out);
    #[cfg(feature = "with-placed")]
    {
        let (placed_out, width) =
            mibz2::placed::contiguous::budget::probe(&data, workers, workers, usize::MAX)
                .expect("placed_budget probe");
        assert_eq!(placed_out.len(), seq.len(), "placed_budget len mismatch on {path}");
        assert!(placed_out == seq, "placed_budget byte mismatch on {path}");
        drop(placed_out);
        let (guarded_out, _gw) =
            mibz2::placed::contiguous::budget::guarded(&data, workers).expect("placed_budget guarded");
        assert!(guarded_out == seq, "placed_budget guarded mismatch on {path}");
        let _ = width;
    }

    // Length and route are enough for a diagnostic. Never format the
    // complete successful output as part of an error message.
    fn rejected<T>(r: Result<T, mibz2::Error>, name: &str, route: &str) -> mibz2::Error {
        match r {
            Err(e) => e,
            Ok(_) => panic!("{name}: {route} accepted malformed input"),
        }
    }

    // Malformed-input ErrorKind parity checks across routes
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    if raw.len() > 20 {
        // A half cut of an even concatenation may still be a full stream.
        cases.push(("trunc_final", raw[..raw.len() - 1].to_vec()));
        cases.push(("trunc_12", raw[..12].to_vec()));
        let mut bad_crc = raw.clone();
        let last = bad_crc.len() - 1;
        bad_crc[last] ^= 0xff;
        cases.push(("bad_end_crc", bad_crc));
        let mut bad_magic = raw.clone();
        bad_magic[4] ^= 0xff;
        cases.push(("bad_block_magic", bad_magic));
        let mut bad_hdr = raw.clone();
        bad_hdr[0] = b'X';
        cases.push(("bad_stream_hdr", bad_hdr));
        // A changed primary index can spell the same periodic block.
        // Target the first CRC after the 4-byte header and 6-byte magic.
        let mut bad_first_crc = raw.clone();
        bad_first_crc[10] ^= 1;
        cases.push(("bad_first_crc", bad_first_crc));
    }

    let mut malformed_ok = 0usize;
    for (name, bad) in &cases {
        let e_seq = rejected(mibz2::decode(bad), name, "seq");
        let e_par = rejected(mibz2::decode_parallel(bad, workers), name, "decode_parallel");
        assert_eq!(
            e_seq.kind,
            e_par.kind,
            "{name}: ErrorKind mismatch seq={:?} par={:?}",
            e_seq.kind,
            e_par.kind
        );
        let mut br = mibz2::BzReader::parallel_in_memory_as(
            Arc::from(bad.as_slice()),
            workers + 1,
            Some(workers),
        );
        let mut sink = Vec::new();
        assert!(
            std::io::Read::read_to_end(&mut br, &mut sink).is_err(),
            "{name}: bz_pool accepted"
        );
        #[cfg(feature = "with-placed")]
        {
            let e_pl = rejected(
                mibz2::placed::contiguous::budget::guarded(bad, workers),
                name,
                "placed",
            );
            assert_eq!(
                e_seq.kind,
                e_pl.kind,
                "{name}: placed ErrorKind mismatch"
            );
        }
        malformed_ok += 1;
    }

    println!(
        "VERIFY_OK\t{}\t{}\t{:#018x}\t{:#018x}\tmalformed={}/{}",
        path,
        seq.len(),
        seq_hash,
        seq_fold,
        malformed_ok,
        cases.len()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: driver verify <path> [workers] | driver run <route> <path> <workers>");
        std::process::exit(2);
    }
    if args[1] == "verify" {
        let workers: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2);
        verify_corpus(&args[2], workers);
        return;
    }
    assert_eq!(args[1], "run");
    let route = args[2].as_str();
    let path = args[3].as_str();
    let workers: usize = args[4].parse().expect("workers");

    let raw = std::fs::read(path).expect("read input");
    let data: Arc<[u8]> = Arc::from(raw);

    let (min0, maj0, ut0, st0) = proc_stat();
    let t0 = Instant::now();

    let (api_ms, full_ms, out_len, fold, width) = match route {
        "seq" => {
            let out = mibz2::decode(&data).expect("seq");
            let t_api = t0.elapsed().as_secs_f64() * 1e3;
            let fold = le64_fold_chunk(0, &out);
            let t_full = t0.elapsed().as_secs_f64() * 1e3;
            (t_api, t_full, out.len(), fold, 1usize)
        }
        "bz_pool" => {
            let (len, fold) =
                run_bz_pool(Arc::clone(&data), workers + 1, workers).expect("bz_pool");
            let t_full = t0.elapsed().as_secs_f64() * 1e3;
            (t_full, t_full, len, fold, workers)
        }
        "decode_parallel" => {
            let out = mibz2::decode_parallel(&data, workers).expect("decode_parallel");
            let t_api = t0.elapsed().as_secs_f64() * 1e3;
            let fold = le64_fold_chunk(0, &out);
            let t_full = t0.elapsed().as_secs_f64() * 1e3;
            (t_api, t_full, out.len(), fold, workers)
        }
        #[cfg(feature = "with-placed")]
        "placed_budget" => {
            let (out, w) =
                mibz2::placed::contiguous::budget::probe(&data, workers, workers, usize::MAX)
                    .expect("placed_budget");
            let t_api = t0.elapsed().as_secs_f64() * 1e3;
            let fold = le64_fold_chunk(0, &out);
            let t_full = t0.elapsed().as_secs_f64() * 1e3;
            (t_api, t_full, out.len(), fold, w)
        }
        other => panic!("unsupported route {other}"),
    };

    let (min1, maj1, ut1, st1) = proc_stat();
    let hwm = vm_hwm_kib();
    println!(
        "RUN\t{}\t{}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{}\t{:#018x}",
        route,
        width,
        api_ms,
        full_ms,
        min1.saturating_sub(min0),
        maj1.saturating_sub(maj0),
        ut1.saturating_sub(ut0),
        st1.saturating_sub(st0),
        hwm,
        out_len,
        fold
    );
}
