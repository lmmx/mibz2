//! Executable challenger harness for `decoder-composition-capability`.
//!
//! Subcommands:
//!   check  <CORPORA_DIR>                  — exact byte + error parity across all corpora & adversarial suite
//!   census <CORPORA_DIR>                  — block routing, bailout rate, chunks, tracked peak scratch bytes
//!   bench  <CORPORA_DIR> [--rounds N] [--cold] [--pin CPU] [--threads 1|2] [--arms a,b,...] [--corpora ...]
//!   rss    <FILE.bz2> <ARM>               — single-process fresh decode printing VmHWM KiB and wall/CPU ms

mod adaptive_mtf;
mod bits;
mod block_parse;
mod chunk_mtf;
mod decoder;
mod finder;
mod huff;
mod open;
mod rle_crc;
mod seg_runs;
mod stream_pool;

use decoder::{
    decode_stream_fused, decode_stream_unfused_local, decode_stream_v7, CensusStats, FusedConfig,
};
use finder::{decode_parallel_fused, decode_parallel_unfused, decode_parallel_v7b};
use stream_pool::{decode_stream_pool_unfused, decode_stream_pool_v7b};
use mibz2::{bwt, Kernels};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn thread_cpu_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: valid mutable timespec pointer.
    unsafe {
        libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn proc_cpu_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: valid mutable timespec pointer.
    unsafe {
        libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn pin_current_thread(cpu: usize) {
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_ZERO(&mut set);
        libc::CPU_SET(cpu, &mut set);
        let rc = libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
        if rc != 0 {
            eprintln!("warning: sched_setaffinity(cpu={cpu}) failed: rc={rc}");
        }
    }
}

fn read_vm_hwm_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let num = rest.split_whitespace().next()?;
            return num.parse::<u64>().ok();
        }
    }
    None
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for b in buf.iter_mut().step_by(64) {
        *b = b.wrapping_add(1);
        acc ^= *b;
    }
    std::hint::black_box(acc);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    ProdOpen1T,
    ProdDefault1T,
    UnfusedLocal1T,
    V1Fused1K,
    V1Fused1KScalar,
    V2Fused1KEarly,
    V2Fused2K,
    V2Fused4K,
    V2Fused2KEarly,
    V2Fused4KEarly,
    ProdPar2T,
    UnfusedPar2T,
    V4Par2T1K,
    V4Par2T2KEarly,
    V4Par2T4KEarly,
    /// V5 control: production `StreamDecoder` with exactly `w` OpenCells workers (+ its scanner thread)
    ProdOpenW(usize),
    /// V5: finder pool of `t` threads, unfused copied kernels
    UnfusedPoolT(usize),
    /// V5: finder pool of `t` threads, V2 2K early fused kernels
    FusedPoolT(usize),
    /// production `mibz2::decode_parallel(data, t)` (its own plan: t workers + scanner)
    ProdParT(usize),
    /// V7a: zero-replay adaptive chunked MTF + compact u16 Runs + unified LocalSegScratch
    V7aRescueU16,
    V7aRescueU16Scalar,
    /// V7b: V7a + fused zero-permute/zero-shift Open and zero-buf Segmented streaming RLE1+CRC
    V7bFusedPostwalk,
    V7bFusedPostwalkScalar,
    /// V7b equal-core pool with recycled output buffers and tighter reorder window
    V7bPoolT(usize),
    /// V8: chunked-input (4 MiB) streaming seam-aware equal-core pool (unfused kernels)
    StreamUnfusedPoolT(usize),
    /// V8: chunked-input (4 MiB) streaming seam-aware equal-core pool (V7b fused kernels)
    StreamV7bPoolT(usize),
    /// V8 seam stress: 64 KiB chunks (every 900 KiB block crosses 2..15 seams)
    StreamV7b64kT(usize),
}

/// Production's own pipeline (scanner thread + feeder + in-order reader), as
/// `mibz2::decode_parallel`, but with exactly `w` `OpenCells` workers whatever the count.
fn prod_open_workers(data: &[u8], w: usize, k: Kernels) -> Result<Vec<u8>, mibz2::Error> {
    let dec = mibz2::StreamDecoder::workers_with::<bwt::OpenCells>(
        w,
        mibz2::parallel::SLOTS_PER_THREAD * w.max(1),
        k,
    );
    let mut out = Vec::with_capacity(data.len().saturating_mul(4));
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        let res = loop {
            match dec.read_block(spent) {
                Ok(None) => break Ok(()),
                Ok(Some(b)) => {
                    out.extend_from_slice(&b);
                    spent = b;
                }
                Err(e) => break Err(e),
            }
        };
        dec.cancel();
        res
    })?;
    Ok(out)
}

impl Arm {
    fn from_name(s: &str) -> Option<Self> {
        Some(match s {
            "prod_open_1t" => Self::ProdOpen1T,
            "prod_default_1t" => Self::ProdDefault1T,
            "unfused_local_1t" => Self::UnfusedLocal1T,
            "v1_fused_1k" => Self::V1Fused1K,
            "v1_fused_1k_scalar" => Self::V1Fused1KScalar,
            "v2_fused_1k_early" => Self::V2Fused1KEarly,
            "v2_fused_2k" => Self::V2Fused2K,
            "v2_fused_4k" => Self::V2Fused4K,
            "v2_fused_2k_early" => Self::V2Fused2KEarly,
            "v2_fused_4k_early" => Self::V2Fused4KEarly,
            "prod_par_2t" => Self::ProdPar2T,
            "unfused_par_2t" => Self::UnfusedPar2T,
            "v4_par_2t_1k" => Self::V4Par2T1K,
            "v4_par_2t_2k_early" => Self::V4Par2T2KEarly,
            "v4_par_2t_4k_early" => Self::V4Par2T4KEarly,
            "v7a_rescue_u16" => Self::V7aRescueU16,
            "v7a_rescue_u16_scalar" => Self::V7aRescueU16Scalar,
            "v7b_fused_postwalk" => Self::V7bFusedPostwalk,
            "v7b_fused_postwalk_scalar" => Self::V7bFusedPostwalkScalar,
            other => {
                let num = |pre: &str| {
                    other
                        .strip_prefix(pre)
                        .and_then(|n| n.parse::<usize>().ok())
                };
                if let Some(n) = num("prod_open_w") {
                    Self::ProdOpenW(n)
                } else if let Some(n) = num("unfused_pool_t") {
                    Self::UnfusedPoolT(n)
                } else if let Some(n) = num("prod_par_t") {
                    Self::ProdParT(n)
                } else if let Some(n) = num("fused_pool_t") {
                    Self::FusedPoolT(n)
                } else if let Some(n) = num("v7b_pool_t") {
                    Self::V7bPoolT(n)
                } else if let Some(n) = num("stream_unfused_pool_t") {
                    Self::StreamUnfusedPoolT(n)
                } else if let Some(n) = num("stream_v7b_pool_t") {
                    Self::StreamV7bPoolT(n)
                } else if let Some(n) = num("stream_v7b_64k_t") {
                    Self::StreamV7b64kT(n)
                } else {
                    return None;
                }
            }
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::ProdOpen1T => "prod_open_1t",
            Self::ProdDefault1T => "prod_default_1t",
            Self::UnfusedLocal1T => "unfused_local_1t",
            Self::V1Fused1K => "v1_fused_1k",
            Self::V1Fused1KScalar => "v1_fused_1k_scalar",
            Self::V2Fused1KEarly => "v2_fused_1k_early",
            Self::V2Fused2K => "v2_fused_2k",
            Self::V2Fused4K => "v2_fused_4k",
            Self::V2Fused2KEarly => "v2_fused_2k_early",
            Self::V2Fused4KEarly => "v2_fused_4k_early",
            Self::ProdPar2T => "prod_par_2t",
            Self::UnfusedPar2T => "unfused_par_2t",
            Self::V4Par2T1K => "v4_par_2t_1k",
            Self::V4Par2T2KEarly => "v4_par_2t_2k_early",
            Self::V4Par2T4KEarly => "v4_par_2t_4k_early",
            Self::V7aRescueU16 => "v7a_rescue_u16",
            Self::V7aRescueU16Scalar => "v7a_rescue_u16_scalar",
            Self::V7bFusedPostwalk => "v7b_fused_postwalk",
            Self::V7bFusedPostwalkScalar => "v7b_fused_postwalk_scalar",
            Self::ProdOpenW(n) => Box::leak(format!("prod_open_w{n}").into_boxed_str()),
            Self::UnfusedPoolT(n) => Box::leak(format!("unfused_pool_t{n}").into_boxed_str()),
            Self::FusedPoolT(n) => Box::leak(format!("fused_pool_t{n}").into_boxed_str()),
            Self::ProdParT(n) => Box::leak(format!("prod_par_t{n}").into_boxed_str()),
            Self::V7bPoolT(n) => Box::leak(format!("v7b_pool_t{n}").into_boxed_str()),
            Self::StreamUnfusedPoolT(n) => {
                Box::leak(format!("stream_unfused_pool_t{n}").into_boxed_str())
            }
            Self::StreamV7bPoolT(n) => Box::leak(format!("stream_v7b_pool_t{n}").into_boxed_str()),
            Self::StreamV7b64kT(n) => Box::leak(format!("stream_v7b_64k_t{n}").into_boxed_str()),
        }
    }

    fn run(self, data: &[u8], k: Kernels) -> Result<Vec<u8>, mibz2::Error> {
        let cfg_v1 = FusedConfig::default();
        let cfg_v1_scalar = FusedConfig {
            force_scalar_mtf: true,
            ..FusedConfig::default()
        };
        let cfg_v2_early = FusedConfig {
            early_bail: false,
            direct_seg_nsel: 5500,
            force_scalar_mtf: false,
        };
        match self {
            Self::ProdOpen1T => mibz2::decode_with::<bwt::OpenCells>(data, k),
            Self::ProdDefault1T => mibz2::decode(data),
            Self::UnfusedLocal1T => decode_stream_unfused_local(data, k, None),
            Self::V1Fused1K => decode_stream_fused::<1024>(data, k, cfg_v1, None),
            Self::V1Fused1KScalar => decode_stream_fused::<1024>(data, k, cfg_v1_scalar, None),
            Self::V2Fused1KEarly => decode_stream_fused::<1024>(data, k, cfg_v2_early, None),
            Self::V2Fused2K => decode_stream_fused::<2048>(data, k, cfg_v1, None),
            Self::V2Fused4K => decode_stream_fused::<4096>(data, k, cfg_v1, None),
            Self::V2Fused2KEarly => decode_stream_fused::<2048>(data, k, cfg_v2_early, None),
            Self::V2Fused4KEarly => decode_stream_fused::<4096>(data, k, cfg_v2_early, None),
            Self::ProdPar2T => mibz2::decode_parallel(data, 2),
            Self::UnfusedPar2T => decode_parallel_unfused(data, 2, k),
            Self::V4Par2T1K => decode_parallel_fused::<1024>(data, 2, k, cfg_v1),
            Self::V4Par2T2KEarly => decode_parallel_fused::<2048>(data, 2, k, cfg_v2_early),
            Self::V4Par2T4KEarly => decode_parallel_fused::<4096>(data, 2, k, cfg_v2_early),
            Self::ProdOpenW(w) => prod_open_workers(data, w, k),
            Self::UnfusedPoolT(t) => decode_parallel_unfused(data, t, k),
            Self::FusedPoolT(t) => decode_parallel_fused::<2048>(data, t, k, cfg_v2_early),
            Self::ProdParT(t) => mibz2::decode_parallel(data, t),
            Self::V7aRescueU16 => decode_stream_v7::<2048, false>(data, k, false, None),
            Self::V7aRescueU16Scalar => decode_stream_v7::<2048, false>(data, k, true, None),
            Self::V7bFusedPostwalk => decode_stream_v7::<2048, true>(data, k, false, None),
            Self::V7bFusedPostwalkScalar => decode_stream_v7::<2048, true>(data, k, true, None),
            Self::V7bPoolT(t) => decode_parallel_v7b::<2048>(data, t, k),
            Self::StreamUnfusedPoolT(t) => decode_stream_pool_unfused(data, t, 4 << 20, k),
            Self::StreamV7bPoolT(t) => decode_stream_pool_v7b::<2048>(data, t, 4 << 20, k),
            Self::StreamV7b64kT(t) => decode_stream_pool_v7b::<2048>(data, t, 64 << 10, k),
        }
    }
}

fn corpus_paths(dir: &Path, filter: Option<&[String]>) -> Vec<(String, PathBuf)> {
    let default_names = [
        "wikidata", "text", "random", "records", "runs", "pattern", "onebyte",
    ];
    let mut out = Vec::new();
    for name in default_names {
        if let Some(f) = filter {
            if !f.iter().any(|x| x == name) {
                continue;
            }
        }
        let p = dir.join(format!("{name}.bz2"));
        if p.exists() {
            out.push((name.to_string(), p));
        }
    }
    out
}

/// Build deterministic synthetic & adversarial `.bz2` streams using system `bzip2` for exactness
/// testing: all-256-byte alphabet (`alpha == 258`, dense symbol-`256` patches), embedded false
/// 48-bit `BLOCK_MAGIC` / `END_MAGIC`, concatenated multi-stream, and mutated corruptions.
fn build_adversarial_streams() -> Vec<(String, Vec<u8>)> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let bz2_compress = |raw: &[u8], level: &str| -> Vec<u8> {
        let mut child = Command::new("bzip2")
            .args(["-c", level])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("bzip2 CLI required for adversarial fixtures");
        let mut stdin = child.stdin.take().unwrap();
        let out = std::thread::scope(|s| {
            s.spawn(move || {
                stdin.write_all(raw).unwrap();
            });
            child.wait_with_output().unwrap()
        });
        assert!(out.status.success(), "bzip2 compress failed");
        out.stdout
    };

    let mut cases: Vec<(String, Vec<u8>)> = Vec::new();

    // 1. All-256-byte alphabet (`alpha == 258`) hitting symbol 256 repeatedly across chunk boundaries
    let mut all256 = Vec::with_capacity(300_000);
    let mut x: u64 = 0x1234_5678_9abc_def0;
    for i in 0..300_000usize {
        if i % 512 < 256 {
            all256.push((i % 256) as u8);
        } else {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            all256.push((x & 0xFF) as u8);
        }
    }
    let all256_bz2 = bz2_compress(&all256, "-1");
    cases.push(("valid_all256_alpha258_l1".into(), all256_bz2.clone()));

    // 2. Embedded raw 48-bit BLOCK_MAGIC and END_MAGIC bytes inside valid payload + multi-block
    let mut magic_payload = Vec::new();
    let bmagic = 0x3141_5926_5359u64.to_be_bytes();
    let emagic = 0x1772_4538_5090u64.to_be_bytes();
    for i in 0..40_000usize {
        magic_payload.extend_from_slice(&bmagic[2..]);
        magic_payload.push((i & 255) as u8);
        magic_payload.extend_from_slice(&emagic[2..]);
        magic_payload.extend_from_slice(b"BZh9");
    }
    let magic_bz2 = bz2_compress(&magic_payload, "-1");
    cases.push(("valid_embedded_magics_l1".into(), magic_bz2.clone()));

    // 3. Long RLE2 runs spanning 1 KiB chunk boundaries (alternating runs of 300..5000 identical bytes)
    let mut rle_span = Vec::new();
    for i in 0..400u32 {
        let len = ((i * 73 + 17) % 4096 + 1) as usize;
        rle_span.resize(rle_span.len() + len, (i % 251) as u8);
    }
    cases.push((
        "valid_rle2_chunk_spans".into(),
        bz2_compress(&rle_span, "-9"),
    ));

    // 4. Concatenated multi-stream with mixed block levels (-1, -5, -9) and empty stream
    let mut multi = Vec::new();
    multi.extend_from_slice(&bz2_compress(b"", "-1"));
    multi.extend_from_slice(&bz2_compress(b"hello world\n", "-5"));
    multi.extend_from_slice(&all256_bz2);
    multi.extend_from_slice(&bz2_compress(b"tail stream!", "-9"));
    cases.push(("valid_multistream_mixed_levels".into(), multi.clone()));

    // 5. Malformed / corrupt cases (must match exact ErrorKind!)
    cases.push(("err_empty".into(), vec![]));
    cases.push(("err_not_bz2".into(), b"not a bzip2 file".to_vec()));
    cases.push(("err_bad_level_0".into(), b"BZh0".to_vec()));
    cases.push(("err_trunc_header".into(), b"BZh9\x31\x41".to_vec()));
    cases.push((
        "err_bad_block_magic".into(),
        b"BZh9\x00\x00\x00\x00\x00\x00\x00\x00".to_vec(),
    ));

    let mut bad_rand = all256_bz2.clone();
    // Byte 14 bit 7 (bit 4+6+4 = 14 bytes = bit 112 -> randomised flag!)
    bad_rand[14] ^= 0x80;
    cases.push(("err_randomised_flag".into(), bad_rand));

    let mut bad_block_crc = all256_bz2.clone();
    bad_block_crc[10] ^= 0x01;
    cases.push(("err_block_crc".into(), bad_block_crc));

    let mut bad_stream_crc = all256_bz2.clone();
    let n = bad_stream_crc.len();
    bad_stream_crc[n - 1] ^= 0xFF;
    cases.push(("err_stream_crc".into(), bad_stream_crc));

    let mut trailing = all256_bz2.clone();
    trailing.extend_from_slice(b"GARBAGE");
    cases.push(("err_trailing_garbage".into(), trailing));

    for cut in [
        10usize,
        18,
        25,
        40,
        120,
        500,
        all256_bz2.len() / 2,
        all256_bz2.len() - 1,
    ] {
        if cut < all256_bz2.len() {
            cases.push((format!("err_trunc_at_{cut}"), all256_bz2[..cut].to_vec()));
        }
    }

    // Bit-flips inside compressed payload (triggers BadHuffmanCode / SelectorOverrun / BlockTooLong / BlockCrc / Truncated)
    for pos in [16usize, 22, 30, 50, 90, 200, 1000, 5000] {
        if pos < all256_bz2.len() {
            let mut m = all256_bz2.clone();
            m[pos] ^= 0x55;
            cases.push((format!("err_flip_at_{pos}"), m));
        }
    }

    // Splice a valid block magic inside trailing corrupt bytes
    let mut spliced = all256_bz2.clone();
    let mid = spliced.len() / 2;
    spliced[mid..mid + 6].copy_from_slice(&bmagic[2..]);
    cases.push(("err_spliced_magic_mid".into(), spliced));

    cases
}

fn cmd_check(dir: &Path) {
    let k = Kernels::detect();
    let arms = [
        Arm::UnfusedLocal1T,
        Arm::V1Fused1K,
        Arm::V1Fused1KScalar,
        Arm::V2Fused1KEarly,
        Arm::V2Fused2K,
        Arm::V2Fused4K,
        Arm::V2Fused2KEarly,
        Arm::V2Fused4KEarly,
        Arm::UnfusedPar2T,
        Arm::V4Par2T1K,
        Arm::V4Par2T2KEarly,
        Arm::V4Par2T4KEarly,
        Arm::V7aRescueU16,
        Arm::V7aRescueU16Scalar,
        Arm::V7bFusedPostwalk,
        Arm::V7bFusedPostwalkScalar,
        Arm::V7bPoolT(2),
        Arm::StreamUnfusedPoolT(2),
        Arm::StreamV7bPoolT(2),
        Arm::StreamV7b64kT(2),
    ];

    let mut total_checks = 0usize;
    for (name, path) in corpus_paths(dir, None) {
        let data = std::fs::read(&path).unwrap();
        let expected = mibz2::decode(&data).expect("prod decode failed");
        let exp_hash = fnv1a_64(&expected);
        for &arm in &arms {
            let got = arm
                .run(&data, k)
                .unwrap_or_else(|e| panic!("corpus {name} arm {} failed: {e:?}", arm.name()));
            assert_eq!(
                got.len(),
                expected.len(),
                "corpus {name} arm {} len mismatch",
                arm.name()
            );
            assert_eq!(
                got,
                expected,
                "corpus {name} arm {} byte mismatch!",
                arm.name()
            );
            total_checks += 1;
        }
        println!(
            "EXACT corpus={name:10} in={:9} out={:10} fnv64={exp_hash:016x} ({} arms)",
            data.len(),
            expected.len(),
            arms.len()
        );
    }

    let adv = build_adversarial_streams();
    for (name, data) in &adv {
        let expected = mibz2::decode(data);
        for &arm in &arms {
            let got = arm.run(data, k);
            match (&expected, &got) {
                (Ok(eb), Ok(gb)) => {
                    assert_eq!(
                        gb,
                        eb,
                        "adversarial {name} arm {} byte mismatch",
                        arm.name()
                    );
                }
                (Err(ee), Err(ge)) => {
                    assert_eq!(
                        ge.kind,
                        ee.kind,
                        "adversarial {name} arm {} ErrorKind mismatch: got {:?}, expected {:?}",
                        arm.name(),
                        ge.kind,
                        ee.kind
                    );
                }
                (exp, got) => {
                    panic!(
                        "adversarial {name} arm {} Ok/Err mismatch: expected {:?}, got {:?}",
                        arm.name(),
                        exp.as_ref().map(|v| v.len()),
                        got.as_ref().map(|v| v.len())
                    );
                }
            }
            total_checks += 1;
        }
    }
    println!(
        "ALL EXACT: {total_checks} checks passed (7 corpora + {} adversarial/corrupt cases x {} arms).",
        adv.len(),
        arms.len()
    );
}

fn cmd_census(dir: &Path) {
    let k = Kernels::detect();
    let cfg_v1 = FusedConfig::default();
    let cfg_v2 = FusedConfig {
        early_bail: false,
        direct_seg_nsel: 5500,
        force_scalar_mtf: false,
    };
    println!(
        "{:10} {:>6} {:>5} {:>5} {:>5} {:>5} {:>4} {:>5} {:>5} {:>7} {:>8} {:>8} {:>9} {:>9}",
        "corpus",
        "mode",
        "blks",
        "open",
        "runt",
        "nsel",
        "col",
        "bail",
        "fcap",
        "wstd_ck",
        "opMaxNS",
        "noMinNS",
        "unfus_KiB",
        "fused_KiB"
    );
    for (name, path) in corpus_paths(dir, None) {
        let data = std::fs::read(&path).unwrap();
        let mut unfus_pk = 0usize;
        let _ = decode_stream_unfused_local(&data, k, Some(&mut unfus_pk)).unwrap();

        for (label, cfg) in [("v1_1k", cfg_v1), ("v2_1k", cfg_v2)] {
            let mut st = CensusStats::default();
            let _ = decode_stream_fused::<1024>(&data, k, cfg, Some(&mut st)).unwrap();
            println!(
                "{:10} {:>6} {:>5} {:>5} {:>5} {:>5} {:>4} {:>5} {:>5} {:>7} {:>8} {:>8} {:>9.1} {:>9.1}",
                name,
                label,
                st.blocks,
                st.open_folded,
                st.direct_seg_runt,
                st.direct_seg_nsel,
                st.direct_seg_col,
                st.bail_replay_seg,
                st.final_cap_replay_seg,
                st.bail_chunks_wasted,
                st.open_max_nsel,
                st.nonopen_full_min_nsel,
                unfus_pk as f64 / 1024.0,
                st.peak_scratch_bytes as f64 / 1024.0
            );
        }
        for (label, fused_pw) in [("v7a_2k", false), ("v7b_2k", true)] {
            let mut st = CensusStats::default();
            if fused_pw {
                let _ = decode_stream_v7::<2048, true>(&data, k, false, Some(&mut st)).unwrap();
            } else {
                let _ = decode_stream_v7::<2048, false>(&data, k, false, Some(&mut st)).unwrap();
            }
            println!(
                "{:10} {:>6} {:>5} {:>5} {:>5} {:>5} {:>4} {:>5} {:>5} {:>7} {:>8} {:>8} {:>9.1} {:>9.1}",
                name,
                label,
                st.blocks,
                st.open_folded,
                st.direct_seg_runt,
                st.direct_seg_nsel,
                st.direct_seg_col,
                st.bail_replay_seg,
                st.final_cap_replay_seg,
                st.bail_chunks_wasted,
                st.open_max_nsel,
                st.nonopen_full_min_nsel,
                unfus_pk as f64 / 1024.0,
                st.peak_scratch_bytes as f64 / 1024.0
            );
        }
    }
}

fn stats_summary(vals: &[f64]) -> (f64, f64, f64) {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let mid = s.len() / 2;
    let med = if s.len() % 2 == 1 {
        s[mid]
    } else {
        0.5 * (s[mid - 1] + s[mid])
    };
    (med, s[0], *s.last().unwrap())
}

fn paired_gm_ci95(cand: &[f64], base: &[f64]) -> (f64, f64, f64) {
    let n = cand.len();
    let logs: Vec<f64> = cand
        .iter()
        .zip(base.iter())
        .map(|(&c, &b)| (c / b).ln())
        .collect();
    let mean = logs.iter().sum::<f64>() / (n as f64);
    let var = if n > 1 {
        logs.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / ((n - 1) as f64)
    } else {
        0.0
    };
    let se = (var / (n as f64)).sqrt();
    // t_{0.975, df} exact lookup for common small n
    let t = match n.saturating_sub(1) {
        1 => 12.706,
        2 => 4.303,
        3 => 3.182,
        4 => 2.776,
        5 => 2.571,
        6 => 2.447,
        7 => 2.365,
        8 => 2.306,
        9 => 2.262,
        10 => 2.228,
        11 => 2.201,
        12 => 2.179,
        13 => 2.160,
        14 => 2.145,
        _ => 1.96 + 2.3 / (n as f64),
    };
    (mean.exp(), (mean - t * se).exp(), (mean + t * se).exp())
}

fn cmd_bench(args: &[String]) {
    let dir = PathBuf::from(&args[0]);
    let mut rounds = 7usize;
    let mut cold = false;
    let mut pin: Option<usize> = Some(0);
    let mut arms_arg: Option<String> = None;
    let mut corpora_arg: Option<Vec<String>> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--rounds" => {
                rounds = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--cold" => {
                cold = true;
                i += 1;
            }
            "--unpinned" => {
                pin = None;
                i += 1;
            }
            "--pin" => {
                pin = Some(args[i + 1].parse().unwrap());
                i += 2;
            }
            "--arms" => {
                arms_arg = Some(args[i + 1].clone());
                i += 2;
            }
            "--corpora" => {
                corpora_arg = Some(args[i + 1].split(',').map(|s| s.to_string()).collect());
                i += 2;
            }
            other => panic!("unknown arg: {other}"),
        }
    }

    if let Some(cpu) = pin {
        pin_current_thread(cpu);
    }

    let arms: Vec<Arm> = if let Some(spec) = arms_arg {
        spec.split(',')
            .map(|s| Arm::from_name(s).unwrap_or_else(|| panic!("unknown arm: {s}")))
            .collect()
    } else {
        vec![
            Arm::ProdOpen1T,
            Arm::UnfusedLocal1T,
            Arm::V1Fused1K,
            Arm::V2Fused1KEarly,
        ]
    };

    let k = Kernels::detect();
    let mut evict_buf = if cold {
        vec![0u8; 64 << 20]
    } else {
        Vec::new()
    };

    println!(
        "BENCH dir={} rounds={} cache={} pin={:?} arms={:?}",
        dir.display(),
        rounds,
        if cold { "L3-cold-64MiB" } else { "warm" },
        pin,
        arms.iter().map(|a| a.name()).collect::<Vec<_>>()
    );

    for (cname, path) in corpus_paths(&dir, corpora_arg.as_deref()) {
        let data = std::fs::read(&path).unwrap();
        // Warmup + reference hash check
        let ref_out = mibz2::decode(&data).unwrap();
        let ref_hash = fnv1a_64(&ref_out);
        let ref_len = ref_out.len();
        drop(ref_out);

        // One untimed warmup round per arm
        for &arm in &arms {
            let out = arm.run(&data, k).unwrap();
            assert_eq!(out.len(), ref_len);
            assert_eq!(fnv1a_64(&out), ref_hash);
        }

        let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        let mut pcpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];

        for r in 0..rounds {
            // Balanced order rotation + alternating reversal across rounds
            let mut order: Vec<usize> = (0..arms.len()).collect();
            order.rotate_left(r % arms.len());
            if (r / arms.len()) % 2 == 1 {
                order.reverse();
            }
            for ai in order {
                if cold {
                    evict_l3(&mut evict_buf);
                }
                let p0 = proc_cpu_ns();
                let t0 = Instant::now();
                let c0 = thread_cpu_ns();
                let out = arms[ai].run(&data, k).unwrap();
                let c1 = thread_cpu_ns();
                let w_ns = t0.elapsed().as_nanos() as u64;
                let p1 = proc_cpu_ns();
                pcpu_ms[ai].push((p1 - p0) as f64 / 1e6);
                let h = fnv1a_64(&out);
                assert_eq!(out.len(), ref_len);
                assert_eq!(h, ref_hash);
                std::hint::black_box(h);
                cpu_ms[ai].push((c1 - c0) as f64 / 1e6);
                wall_ms[ai].push(w_ns as f64 / 1e6);
            }
        }

        println!(
            "\n--- corpus={cname} (in={} B, out={} B, rounds={rounds}, {}) ---",
            data.len(),
            ref_len,
            if cold { "L3-cold" } else { "warm" }
        );
        println!(
            "{:20} {:>10} {:>21} {:>10} {:>21} {:>26}",
            "arm",
            "cpu_med_ms",
            "cpu_[min..max]",
            "wall_med",
            "wall_[min..max]",
            "ratio_vs_arm0 [95%CI]"
        );
        let use_wall = arms.iter().any(|a| {
            matches!(
                a,
                Arm::ProdPar2T
                    | Arm::UnfusedPar2T
                    | Arm::V4Par2T1K
                    | Arm::V4Par2T2KEarly
                    | Arm::V4Par2T4KEarly
                    | Arm::ProdOpenW(_)
                    | Arm::UnfusedPoolT(_)
                    | Arm::FusedPoolT(_)
                    | Arm::ProdParT(_)
            )
        });
        for (ai, &arm) in arms.iter().enumerate() {
            let (cm, cmin, cmax) = stats_summary(&cpu_ms[ai]);
            let (wm, wmin, wmax) = stats_summary(&wall_ms[ai]);
            let ratio_str = if ai == 0 {
                "1.0000 (control)".to_string()
            } else {
                let (gm, lo, hi) = if use_wall {
                    paired_gm_ci95(&wall_ms[ai], &wall_ms[0])
                } else {
                    paired_gm_ci95(&cpu_ms[ai], &cpu_ms[0])
                };
                format!("{gm:.4} [{lo:.4}, {hi:.4}]")
            };
            println!(
                "{:20} {:>10.2} [{:>8.2}..{:>8.2}] {:>10.2} [{:>8.2}..{:>8.2}] {:>26}",
                arm.name(),
                cm,
                cmin,
                cmax,
                wm,
                wmin,
                wmax,
                ratio_str
            );
        }
        // Whole-process CPU (all threads) per decode: total paid work of the division.
        println!(
            "{:20} {:>10} {:>21} {:>18} {:>26}",
            "arm",
            "proc_cpu_ms",
            "proc_cpu_[min..max]",
            "busy=cpu/wall",
            "proc_cpu_vs_arm0 [95%CI]"
        );
        for (ai, &arm) in arms.iter().enumerate() {
            let (pm, pmin, pmax) = stats_summary(&pcpu_ms[ai]);
            let (wm, _, _) = stats_summary(&wall_ms[ai]);
            let r = if ai == 0 {
                "1.0000 (control)".to_string()
            } else {
                let (gm, lo, hi) = paired_gm_ci95(&pcpu_ms[ai], &pcpu_ms[0]);
                format!("{gm:.4} [{lo:.4}, {hi:.4}]")
            };
            println!(
                "{:20} {:>10.2} [{:>8.2}..{:>8.2}] {:>18.2} {:>26}",
                arm.name(),
                pm,
                pmin,
                pmax,
                pm / wm,
                r
            );
        }
    }
}

fn cmd_rss(file: &Path, arm_name: &str) {
    let arm = Arm::from_name(arm_name).unwrap_or_else(|| panic!("unknown arm: {arm_name}"));
    let data = std::fs::read(file).unwrap();
    let k = Kernels::detect();
    let t0 = Instant::now();
    let c0 = thread_cpu_ns();
    let out = arm.run(&data, k).unwrap();
    let c1 = thread_cpu_ns();
    let w_ms = t0.elapsed().as_nanos() as f64 / 1e6;
    let c_ms = (c1 - c0) as f64 / 1e6;
    let h = fnv1a_64(&out);
    let hwm = read_vm_hwm_kib().unwrap_or(0);
    println!(
        "RSS file={} arm={} out={} fnv64={h:016x} wall_ms={w_ms:.2} cpu_ms={c_ms:.2} vm_hwm_kib={hwm}",
        file.display(),
        arm.name(),
        out.len()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage:\n  decoder-composition check <CORPORA_DIR>\n  decoder-composition census <CORPORA_DIR>\n  decoder-composition bench <CORPORA_DIR> [opts]\n  decoder-composition rss <FILE.bz2> <ARM>");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "check" => cmd_check(Path::new(&args[2])),
        "census" => cmd_census(Path::new(&args[2])),
        "bench" => cmd_bench(&args[2..]),
        "rss" => cmd_rss(Path::new(&args[2]), &args[3]),
        "finder" => {
            let data = std::fs::read(&args[2]).unwrap();
            let mut ts: Vec<u64> = (0..21).map(|_| finder::time_finder(&data).1).collect();
            ts.sort_unstable();
            let n = finder::time_finder(&data).0;
            println!(
                "FINDER file={} in={} candidates={n} median_ms={:.3} min_ms={:.3} GB/s={:.2}",
                args[2],
                data.len(),
                ts[10] as f64 / 1e6,
                ts[0] as f64 / 1e6,
                data.len() as f64 / ts[10] as f64
            );
        }
        other => panic!("unknown subcommand: {other}"),
    }
}
