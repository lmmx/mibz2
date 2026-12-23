//! Verification and uninstrumented paired benchmark driver for `zero-outq-band-direct-osf`.
use mibz2::BzReader;
use std::io::Read;
use std::time::Instant;

fn read_stat_faults() -> (u64, u64) {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let Some(r) = s.rfind(')') else { return (0, 0); };
    let fields: Vec<&str> = s[r + 2..].split_whitespace().collect();
    let minflt = fields.get(7).and_then(|x| x.parse().ok()).unwrap_or(0);
    let majflt = fields.get(9).and_then(|x| x.parse().ok()).unwrap_or(0);
    (minflt, majflt)
}

fn read_vmhwm_kib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0);
        }
    }
    0
}

#[inline(always)]
fn fold_bytes(acc: &mut u64, buf: &[u8]) {
    let mut chunks = buf.chunks_exact(8);
    for c in &mut chunks {
        *acc = acc.wrapping_add(u64::from_le_bytes(c.try_into().unwrap()));
    }
    for &b in chunks.remainder() {
        *acc = acc.wrapping_add(u64::from(b));
    }
}

fn run_pool(data: &'static [u8], workers: usize) -> (f64, usize, u64) {
    let t0 = Instant::now();
    let mut r = BzReader::parallel_in_memory_as(data, workers + 1, Some(workers));
    let mut total = 0usize;
    let mut fold = 0u64;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = r.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        fold_bytes(&mut fold, &buf[..n]);
        total += n;
    }
    drop(r);
    (t0.elapsed().as_secs_f64() * 1e3, total, fold)
}

/// Fresh-Vec per-block whole-output contract using Open's owned Runs route (`OpenCells`),
/// allocating a fresh `Vec::new()` per block and assembling into one contiguous `Vec<u8>`.
fn run_fresh_open(data: &[u8]) -> (f64, usize, u64, u64) {
    let (mf0, _) = read_stat_faults();
    let t0 = Instant::now();
    let whole = mibz2::decode_fresh_whole_open(data).unwrap();
    let mut fold = 0u64;
    fold_bytes(&mut fold, &whole);
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let (mf1, _) = read_stat_faults();
    let total = whole.len();
    std::hint::black_box(&whole);
    (ms, total, fold, mf1.saturating_sub(mf0))
}

fn check_malformed(data: &[u8]) {
    // 1. Truncated stream
    let trunc = &data[..data.len() / 3];
    let mut r = BzReader::new(trunc);
    let mut buf = Vec::new();
    let e = r.read_to_end(&mut buf).unwrap_err();
    assert!(
        e.kind() == std::io::ErrorKind::UnexpectedEof || e.kind() == std::io::ErrorKind::InvalidData,
        "unexpected error on truncation: {e:?}"
    );
    // 2. Corrupted block CRC (flip bit inside block 0 header CRC at byte 10)
    let mut bad_crc = data[..50_000.min(data.len())].to_vec();
    bad_crc[10] ^= 0xFF;
    let mut r2 = BzReader::new(&bad_crc[..]);
    let mut buf2 = Vec::new();
    let e2 = r2.read_to_end(&mut buf2).unwrap_err();
    assert_eq!(e2.kind(), std::io::ErrorKind::InvalidData);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: bench_probe <mode: pool1|pool2|fresh1|verify|w00> <arm> <path> [rounds]");
        std::process::exit(2);
    }
    let mode = &args[1];
    let arm = &args[2];
    let path = &args[3];
    let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);

    // Configure arm (no-op on unmodified stock build)
    // PROBE_SET_ARM

    let raw = std::fs::read(path).unwrap();
    let data: &'static [u8] = Box::leak(raw.into_boxed_slice());

    match mode.as_str() {
        "verify" => {
            let (ms1, n1, f1) = run_pool(data, 1);
            let (ms2, n2, f2) = run_pool(data, 2);
            assert_eq!((n1, f1), (n2, f2), "pool1 vs pool2 mismatch");
            let (msf, nf, ff, mf) = run_fresh_open(data);
            assert_eq!(n1, nf, "pool vs fresh len mismatch");
            check_malformed(data);
            println!(
                "VERIFY_OK arm={arm} bytes={n1} pool_fold={f1} fresh_fold={ff} pool1_ms={ms1:.2} pool2_ms={ms2:.2} fresh_ms={msf:.2} minflt={mf} rss_kib={}",
                read_vmhwm_kib()
            );
        }
        "w00" => {
            let (ms, n, f) = run_pool(data, 1);
            println!("W00 arm={arm} bytes={n} fold={f} ms={ms:.3} rss_kib={}", read_vmhwm_kib());
        }
        "pool1" => {
            for r in 0..rounds {
                let (ms, n, f) = run_pool(data, 1);
                println!("ROW pool1 {arm} {r} {ms:.4} {n} {f} 0 {}", read_vmhwm_kib());
            }
        }
        "pool2" => {
            for r in 0..rounds {
                let (ms, n, f) = run_pool(data, 2);
                println!("ROW pool2 {arm} {r} {ms:.4} {n} {f} 0 {}", read_vmhwm_kib());
            }
        }
        "fresh1" => {
            for r in 0..rounds {
                let (ms, n, f, mf) = run_fresh_open(data);
                println!("ROW fresh1 {arm} {r} {ms:.4} {n} {f} {mf} {}", read_vmhwm_kib());
            }
        }
        other => panic!("unknown mode {other}"),
    }
}
