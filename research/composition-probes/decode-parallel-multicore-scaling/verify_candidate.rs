use std::env;
use std::fs;
use std::time::Instant;

extern "C" {
    fn getrusage(who: i32, r: *mut [i64; 18]) -> i32;
}

fn ru() -> [i64; 18] {
    let mut r = [0i64; 18];
    // SAFETY: Linux LP64 struct rusage is 144 bytes (18 i64s).
    unsafe { getrusage(0, &mut r) };
    r
}

fn fnv_hash(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for chunk in bytes.chunks(8) {
        let mut w = [0u8; 8];
        w[..chunk.len()].copy_from_slice(chunk);
        h ^= u64::from_le_bytes(w);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^ (bytes.len() as u64)
}

fn check_exact(label: &str, data: &[u8], workers: usize, reserve: usize, limit: usize) -> Vec<u8> {
    let want = mibz2::decode(data).expect("seq decode");
    let (got, fb) =
        mibz2::placed::contiguous::decode_direct_within(data, workers, reserve, limit)
            .expect("direct decode");
    assert_eq!(got.len(), want.len(), "{label}: len mismatch");
    assert_eq!(got, want, "{label}: byte mismatch");
    assert!(!fb || reserve < want.len(), "{label}: unexpected fallback");
    eprintln!(
        "EXACT {label} w={workers} len={} fb={fb} hash={:016x}",
        got.len(),
        fnv_hash(&got)
    );
    got
}

fn check_malformed(label: &str, data: &[u8], workers: usize) {
    let seq = mibz2::decode(data);
    let par = mibz2::placed::contiguous::decode_direct_within(
        data,
        workers,
        mibz2::placed::contiguous::MAX_OUTPUT_BYTES,
        mibz2::placed::contiguous::MAX_OUTPUT_BYTES,
    );
    match (seq, par) {
        (Ok(a), Ok((b, _))) => assert_eq!(a, b, "malformed {label}: byte mismatch"),
        (Err(e1), Err(e2)) => {
            assert_eq!(
                format!("{e1:?}"),
                format!("{e2:?}"),
                "malformed {label}: error mismatch {e1:?} vs {e2:?}"
            );
        }
        (a, b) => panic!(
            "malformed {label}: Ok/Err mismatch: seq={:?} par={:?}",
            a.as_ref().map(|v| v.len()),
            b.as_ref().map(|(v, f)| (v.len(), f))
        ),
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("verify");
    let max_out = mibz2::placed::contiguous::MAX_OUTPUT_BYTES;

    if mode == "verify" {
        let wd = fs::read(&args[2]).expect("read wikidata.bz2");
        let wd4 = fs::read(&args[3]).expect("read wikidata-x4.bz2");
        let txt8 = fs::read(&args[4]).expect("read text-x8.bz2");
        let runt = fs::read(&args[5]).expect("read runt.bz2");

        // Exactness across worker counts
        for w in [1, 4, 10] {
            check_exact("wikidata", &wd, w, max_out, max_out);
        }
        check_exact("text-x8", &txt8, 10, max_out, max_out);
        check_exact("text-x8", &txt8, 4, max_out, max_out);
        check_exact("wikidata-x4", &wd4, 10, max_out, max_out);

        // Forced multi-epoch growth (reserve=1 MiB, limit=usize::MAX)
        check_exact("wikidata-multiepoch", &wd, 10, 1 << 20, usize::MAX);
        check_exact("text-x8-multiepoch", &txt8, 10, 1 << 20, usize::MAX);
        check_exact("wikidata-multiepoch-4w", &wd, 4, 512 << 10, usize::MAX);

        // Stress: alternating runts and full stream, plus 100% runts
        let mut alt = Vec::new();
        for _ in 0..8 {
            for _ in 0..10 {
                alt.extend_from_slice(&runt);
            }
            alt.extend_from_slice(&txt8[..txt8.len() / 8]);
        }
        check_exact("alt-runt-text", &alt, 10, max_out, max_out);
        let runts_only = runt.repeat(200);
        check_exact("runts-200", &runts_only, 10, max_out, max_out);

        // Empty + malformed-input parity
        check_malformed("empty", &[], 10);
        check_malformed("dense-magic", &b"1AY&SY".repeat(2000), 10);
        for cut in [1, 4, 10, 50, wd.len() / 2, wd.len() - 1] {
            check_malformed(&format!("trunc-{cut}"), &wd[..cut], 10);
        }
        for pos in [0, 3, 12, 100, 10_000, wd.len() / 3, wd.len() - 5] {
            let mut flipped = wd.clone();
            flipped[pos] ^= 0x01;
            check_malformed(&format!("flip-{pos}"), &flipped, 10);
        }
        let mut trailing = wd.clone();
        trailing.extend_from_slice(b"garbage");
        check_malformed("trailing", &trailing, 10);
        eprintln!("ALL_VERIFY_PASS");
    } else if mode == "bench" {
        let path = &args[2];
        let workers: usize = args[3].parse().unwrap();
        let reps: usize = args[4].parse().unwrap();
        let data = fs::read(path).expect("read input");
        for r in 0..reps {
            #[cfg(feature = "c1_stats_hook")]
            mibz2::placed::contiguous::reset_c1_stats();
            #[cfg(feature = "c2_stats_hook")]
            mibz2::placed::contiguous::reset_c2_stats();

            let r0 = ru();
            let t0 = Instant::now();
            let (out, fb) =
                mibz2::placed::contiguous::decode_direct_within(&data, workers, max_out, max_out)
                    .expect("decode");
            let call_ms = t0.elapsed().as_secs_f64() * 1e3;
            let r1 = ru();
            let len = out.len();
            let h = fnv_hash(&out);
            let td = Instant::now();
            drop(out);
            let free_ms = td.elapsed().as_secs_f64() * 1e3;
            let user_ms = (r1[0] - r0[0]) as f64 * 1e3 + (r1[1] - r0[1]) as f64 * 1e-3;
            let sys_ms = (r1[2] - r0[2]) as f64 * 1e3 + (r1[3] - r0[3]) as f64 * 1e-3;
            let minflt = r1[8] - r0[8];
            let nvcsw = r1[16] - r0[16];
            let nivcsw = r1[17] - r0[17];
            println!(
                "rep={r} w={workers} len={len} fb={fb} hash={h:016x} call_ms={call_ms:.3} free_ms={free_ms:.3} user_ms={user_ms:.2} sys_ms={sys_ms:.2} minflt={minflt} nvcsw={nvcsw} nivcsw={nivcsw}"
            );
            #[cfg(feature = "c1_stats_hook")]
            mibz2::placed::contiguous::print_c1_stats();
            #[cfg(feature = "c2_stats_hook")]
            mibz2::placed::contiguous::print_c2_stats();
        }
    }
}
