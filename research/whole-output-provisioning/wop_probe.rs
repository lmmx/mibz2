//! Fresh-subprocess benchmark and verification CLI for `whole-output-provisioning`.
//! Staged into `examples/wop_probe.rs` by `stage.py`.

use mibz2::provisioning_probe::{
    probe_map_hugetlb, run_a2_madv_hp, run_b0_direct, run_b0_fallback, run_b1_worker_mpw,
    run_b1_worker_mpw_gated, run_b4_sync_par_mpw, run_b_async_prefault, run_c2_reuse_vec_clear,
    AsyncMode, ReusableBuf,
};
use std::time::Instant;

const MAX_OUTPUT: usize = 1 << 30;
const RUSAGE_SELF: i32 = 0;

#[repr(C)]
#[derive(Default)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14],
}

unsafe extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

#[derive(Clone, Copy)]
struct Usage {
    user_s: f64,
    sys_s: f64,
    ru_maxrss_kib: i64,
    minflt: i64,
    majflt: i64,
}

fn rusage_now() -> Usage {
    let mut r = Rusage::default();
    // SAFETY: plain out-parameter matching Linux LP64 struct rusage.
    unsafe { getrusage(RUSAGE_SELF, &mut r) };
    let t = |tv: [i64; 2]| tv[0] as f64 + tv[1] as f64 * 1e-6;
    Usage {
        user_s: t(r.utime),
        sys_s: t(r.stime),
        ru_maxrss_kib: r.rest[0],
        minflt: r.rest[4],
        majflt: r.rest[5],
    }
}

fn read_proc_kib(path: &str, key: &str) -> u64 {
    let Ok(s) = std::fs::read_to_string(path) else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            if let Some(tok) = rest.split_whitespace().next() {
                if let Ok(v) = tok.parse::<u64>() {
                    return v;
                }
            }
        }
    }
    0
}

fn read_thp_bracket(path: &str) -> String {
    let Ok(s) = std::fs::read_to_string(path) else {
        return "unknown".into();
    };
    for tok in s.split_whitespace() {
        if let Some(inner) = tok.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
            return inner.to_string();
        }
    }
    s.trim().to_string()
}

/// Fast, deterministic 64-bit hash across all decoded bytes (same FNV-1a mix used for parity).
fn hash_bytes(buf: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut chunks = buf.chunks_exact(8);
    for c in &mut chunks {
        let w = u64::from_le_bytes(c.try_into().unwrap());
        h ^= w;
        h = h.wrapping_mul(0x100000001b3);
    }
    for &b in chunks.remainder() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn print_row(
    arm: &str,
    call_idx: usize,
    workers: usize,
    helpers: usize,
    corpus: &str,
    api_s: f64,
    verify_s: f64,
    drop_s: f64,
    u0: Usage,
    u1: Usage,
    vm_hwm_kib: u64,
    vm_peak_kib: u64,
    anon_huge_kib: u64,
    out_len: usize,
    out_hash: u64,
) {
    let user_s = u1.user_s - u0.user_s;
    let sys_s = u1.sys_s - u0.sys_s;
    let cpu_s = user_s + sys_s;
    let minflt = u1.minflt - u0.minflt;
    let majflt = u1.majflt - u0.majflt;
    let thp_en = read_thp_bracket("/sys/kernel/mm/transparent_hugepage/enabled");
    let thp_df = read_thp_bracket("/sys/kernel/mm/transparent_hugepage/defrag");
    let tun = std::env::var("GLIBC_TUNABLES").unwrap_or_default();
    println!(
        "{{\"arm\":\"{}\",\"call\":{},\"workers\":{},\"helpers\":{},\"corpus\":\"{}\",\
\"api_s\":{:.6},\"verify_s\":{:.6},\"wall_s\":{:.6},\"drop_s\":{:.6},\
\"user_s\":{:.6},\"sys_s\":{:.6},\"cpu_s\":{:.6},\"minflt\":{},\"majflt\":{},\
\"ru_maxrss_kib\":{},\"vm_hwm_kib\":{},\"vm_peak_kib\":{},\"anon_huge_kib\":{},\
\"thp_enabled\":\"{}\",\"thp_defrag\":\"{}\",\"glibc_tunables\":\"{}\",\
\"out_len\":{},\"out_hash\":\"{:016x}\"}}",
        arm,
        call_idx,
        workers,
        helpers,
        corpus,
        api_s,
        verify_s,
        api_s + verify_s,
        drop_s,
        user_s,
        sys_s,
        cpu_s,
        minflt,
        majflt,
        u1.ru_maxrss_kib,
        vm_hwm_kib,
        vm_peak_kib,
        anon_huge_kib,
        thp_en,
        thp_df,
        tun,
        out_len,
        out_hash
    );
}

fn verify_suite(paths: &[String]) {
    let (hugetlb_ok, hugetlb_errno) = probe_map_hugetlb(2 << 20);
    println!(
        "MAP_HUGETLB_PROBE ok={} errno={} (ENOMEM=12)",
        hugetlb_ok, hugetlb_errno
    );

    for path in paths {
        let data = std::fs::read(path).expect("read corpus");
        let seq = mibz2::decode(&data).expect("sequential reference decode");
        let want_hash = hash_bytes(&seq);
        let want_len = seq.len();

        let arms: Vec<(&str, Vec<u8>)> = vec![
            ("B0_direct", run_b0_direct(&data, 4, MAX_OUTPUT).expect("B0_direct")),
            ("B0_fallback", run_b0_fallback(&data, 4).expect("B0_fallback")),
            ("A2_madv_hp", run_a2_madv_hp(&data, 4, MAX_OUTPUT).expect("A2_madv_hp")),
            (
                "B1_worker_mpw",
                run_b1_worker_mpw(&data, 4, MAX_OUTPUT).expect("B1_worker_mpw"),
            ),
            (
                "B2_async_mpw",
                run_b_async_prefault(&data, 4, 2, AsyncMode::MadvPopulateWrite, MAX_OUTPUT)
                    .expect("B2_async_mpw"),
            ),
            (
                "B3_async_touch",
                run_b_async_prefault(&data, 4, 2, AsyncMode::Touch4k, MAX_OUTPUT)
                    .expect("B3_async_touch"),
            ),
            (
                "B4_sync_par_mpw",
                run_b4_sync_par_mpw(&data, 4, MAX_OUTPUT).expect("B4_sync_par_mpw"),
            ),
        ];

        for (name, got) in arms {
            assert_eq!(got.len(), want_len, "{path} {name} len mismatch");
            assert_eq!(hash_bytes(&got), want_hash, "{path} {name} hash mismatch");
            assert!(got == seq, "{path} {name} byte mismatch");
        }

        // Verify C1_reuse_buf across 3 calls (cold + 2 repeats)
        let mut rbuf = ReusableBuf::new();
        for c in 0..3 {
            let n = rbuf.decode_direct(&data, 4, MAX_OUTPUT).expect("C1_reuse_buf");
            assert_eq!(n, want_len, "{path} C1 call {c} len");
            assert!(rbuf.as_slice() == seq.as_slice(), "{path} C1 call {c} bytes");
        }

        // Verify C2_reuse_vec_clear across 3 calls
        let mut rvec = Vec::new();
        for c in 0..3 {
            let n = run_c2_reuse_vec_clear(&data, &mut rvec, 4, MAX_OUTPUT).expect("C2_reuse");
            assert_eq!(n, want_len, "{path} C2 call {c} len");
            assert!(rvec == seq, "{path} C2 call {c} bytes");
        }

        // Malformed parity checks (truncated mid-block + bit-flip mid-stream)
        let trunc = &data[..data.len() / 2 - 17];
        assert!(mibz2::decode(trunc).is_err());
        assert!(run_b0_direct(trunc, 4, MAX_OUTPUT).is_none());
        assert!(run_a2_madv_hp(trunc, 4, MAX_OUTPUT).is_none());
        assert!(run_b1_worker_mpw(trunc, 4, MAX_OUTPUT).is_none());
        assert!(run_b_async_prefault(trunc, 4, 2, AsyncMode::MadvPopulateWrite, MAX_OUTPUT).is_none());
        assert!(run_b_async_prefault(trunc, 4, 2, AsyncMode::Touch4k, MAX_OUTPUT).is_none());
        assert!(run_b4_sync_par_mpw(trunc, 4, MAX_OUTPUT).is_none());
        assert!(rbuf.decode_direct(trunc, 4, MAX_OUTPUT).is_none());
        assert!(rbuf.as_slice().is_empty(), "C1 must expose empty slice on error");
        assert!(run_c2_reuse_vec_clear(trunc, &mut rvec, 4, MAX_OUTPUT).is_none());
        assert!(rvec.is_empty(), "C2 must clear Vec on error");

        let mut flipped = data.clone();
        let mid = flipped.len() / 2;
        flipped[mid] ^= 0x10;
        assert!(mibz2::decode(&flipped).is_err());
        assert!(run_b1_worker_mpw(&flipped, 4, MAX_OUTPUT).is_none());
        assert!(run_b_async_prefault(&flipped, 4, 2, AsyncMode::MadvPopulateWrite, MAX_OUTPUT).is_none());
        assert!(run_b_async_prefault(&flipped, 4, 2, AsyncMode::Touch4k, MAX_OUTPUT).is_none());
        assert!(run_a2_madv_hp(&flipped, 4, MAX_OUTPUT).is_none());
        assert!(run_b4_sync_par_mpw(&flipped, 4, MAX_OUTPUT).is_none());
        assert!(rbuf.decode_direct(&flipped, 4, MAX_OUTPUT).is_none());
        assert!(rbuf.as_slice().is_empty());

        println!(
            "VERIFY_PASS corpus={} decoded_bytes={} hash={:016x} malformed_parity=OK",
            path, want_len, want_hash
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage:\n  wop_probe --verify <file>...\n  wop_probe <arm> <corpus_name> <path> <workers> <helpers> [calls]"
        );
        std::process::exit(2);
    }
    if args[1] == "--verify" {
        verify_suite(&args[2..]);
        return;
    }

    let arm = &args[1];
    let corpus = &args[2];
    let path = &args[3];
    let workers: usize = args[4].parse().expect("workers");
    let helpers: usize = args[5].parse().expect("helpers");
    let calls: usize = args.get(6).map(|s| s.parse().expect("calls")).unwrap_or(1);

    let data = std::fs::read(path).expect("read corpus");

    match arm.as_str() {
        "C1_reuse_buf" => {
            let mut rbuf = ReusableBuf::new();
            for c in 0..calls {
                let u0 = rusage_now();
                let t0 = Instant::now();
                let n = rbuf
                    .decode_direct(&data, workers, MAX_OUTPUT)
                    .expect("C1_reuse_buf decode");
                let t_api = Instant::now();
                let h = hash_bytes(rbuf.as_slice());
                let t_ver = Instant::now();
                let hwm = read_proc_kib("/proc/self/status", "VmHWM:");
                let peak = read_proc_kib("/proc/self/status", "VmPeak:");
                let ahp = read_proc_kib("/proc/self/smaps_rollup", "AnonHugePages:");
                let u1 = rusage_now();
                print_row(
                    arm,
                    c,
                    workers,
                    helpers,
                    corpus,
                    (t_api - t0).as_secs_f64(),
                    (t_ver - t_api).as_secs_f64(),
                    0.0,
                    u0,
                    u1,
                    hwm,
                    peak,
                    ahp,
                    n,
                    h,
                );
            }
            drop(rbuf);
        }
        "C2_reuse_vec_clear" => {
            let mut rvec = Vec::new();
            for c in 0..calls {
                let u0 = rusage_now();
                let t0 = Instant::now();
                let n = run_c2_reuse_vec_clear(&data, &mut rvec, workers, MAX_OUTPUT)
                    .expect("C2_reuse_vec_clear decode");
                let t_api = Instant::now();
                let h = hash_bytes(&rvec);
                let t_ver = Instant::now();
                let hwm = read_proc_kib("/proc/self/status", "VmHWM:");
                let peak = read_proc_kib("/proc/self/status", "VmPeak:");
                let ahp = read_proc_kib("/proc/self/smaps_rollup", "AnonHugePages:");
                let u1 = rusage_now();
                print_row(
                    arm,
                    c,
                    workers,
                    helpers,
                    corpus,
                    (t_api - t0).as_secs_f64(),
                    (t_ver - t_api).as_secs_f64(),
                    0.0,
                    u0,
                    u1,
                    hwm,
                    peak,
                    ahp,
                    n,
                    h,
                );
            }
            drop(rvec);
        }
        _ => {
            let u0 = rusage_now();
            let t0 = Instant::now();
            let out: Vec<u8> = match arm.as_str() {
                "B0_direct" | "A1_hugetlb" => {
                    run_b0_direct(&data, workers, MAX_OUTPUT).expect("B0_direct")
                }
                "B0_fallback" => run_b0_fallback(&data, workers).expect("B0_fallback"),
                "A2_madv_hp" => run_a2_madv_hp(&data, workers, MAX_OUTPUT).expect("A2_madv_hp"),
                "B1_worker_mpw" => {
                    run_b1_worker_mpw(&data, workers, MAX_OUTPUT).expect("B1_worker_mpw")
                }
                "B1_worker_mpw_16m" => {
                    run_b1_worker_mpw_gated(&data, workers, MAX_OUTPUT, 16 << 20)
                        .expect("B1_worker_mpw_16m")
                }
                "B2_async_mpw" => run_b_async_prefault(
                    &data,
                    workers,
                    helpers,
                    AsyncMode::MadvPopulateWrite,
                    MAX_OUTPUT,
                )
                .expect("B2_async_mpw"),
                "B3_async_touch" => {
                    run_b_async_prefault(&data, workers, helpers, AsyncMode::Touch4k, MAX_OUTPUT)
                        .expect("B3_async_touch")
                }
                "B4_sync_par_mpw" => {
                    run_b4_sync_par_mpw(&data, workers, MAX_OUTPUT).expect("B4_sync_par_mpw")
                }
                other => panic!("unknown arm: {other}"),
            };
            let t_api = Instant::now();
            let out_len = out.len();
            let h = hash_bytes(&out);
            let t_ver = Instant::now();
            let hwm = read_proc_kib("/proc/self/status", "VmHWM:");
            let peak = read_proc_kib("/proc/self/status", "VmPeak:");
            let ahp = read_proc_kib("/proc/self/smaps_rollup", "AnonHugePages:");
            let u_live = rusage_now();
            let t_drop0 = Instant::now();
            drop(out);
            let t_drop1 = Instant::now();
            print_row(
                arm,
                0,
                workers,
                helpers,
                corpus,
                (t_api - t0).as_secs_f64(),
                (t_ver - t_api).as_secs_f64(),
                (t_drop1 - t_drop0).as_secs_f64(),
                u0,
                u_live,
                hwm,
                peak,
                ahp,
                out_len,
                h,
            );
        }
    }
}
