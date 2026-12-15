//! Verification, profiling, and paired alternating benchmark driver for `huff-mtf-port-coexec`.

use mibz2::coexec::{
    decode_pool_a1, decode_pool_a2, decode_seq_arm, run_stage_stream, CoexecScratch, StageArm,
};
use mibz2::Kernels;
use std::fs;
use std::path::Path;
use std::time::Instant;

fn process_cpu_ns() -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let rc = unsafe { clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
    assert_eq!(rc, 0, "clock_gettime failed");
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

fn read_vm_hwm_kib() -> u64 {
    if let Ok(s) = fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

fn flush_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for i in (0..buf.len()).step_by(64) {
        buf[i] = buf[i].wrapping_add(1);
        acc ^= buf[i];
    }
    std::hint::black_box(acc);
}

fn parse_arm(s: &str) -> StageArm {
    match s {
        "c0" => StageArm::C0ProdU8,
        "f1" => StageArm::F1SeqChunk,
        "a1" => StageArm::A1RingCoexec,
        "a2" => StageArm::A2InterblockCoexec,
        "a3" => StageArm::A3Raw2lHuff,
        _ => panic!("unknown arm: {s}"),
    }
}

fn arm_name(a: StageArm) -> &'static str {
    match a {
        StageArm::C0ProdU8 => "c0",
        StageArm::F1SeqChunk => "f1",
        StageArm::A1RingCoexec => "a1",
        StageArm::A2InterblockCoexec => "a2",
        StageArm::A3Raw2lHuff => "a3",
    }
}

fn cmd_verify(corpus_dir: &Path) {
    let k = Kernels::detect();
    let mut sc = CoexecScratch::default();
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "runs.bz2",
        "records.bz2",
        "random.bz2",
        "multistream.bz2",
    ];
    let arms = [
        StageArm::C0ProdU8,
        StageArm::F1SeqChunk,
        StageArm::A1RingCoexec,
        StageArm::A2InterblockCoexec,
        StageArm::A3Raw2lHuff,
    ];

    println!("=== Rule 0: Stage & Whole-Decode Parity Across 6 Corpora ===");
    for name in corpora {
        let p = corpus_dir.join(name);
        if !p.exists() {
            panic!("missing corpus: {}", p.display());
        }
        let data = fs::read(&p).unwrap();

        // 1. Stage parity across all 5 arms
        let ref_sum = run_stage_stream(&data, StageArm::C0ProdU8, &mut sc, k, true)
            .expect("C0 stage failed");
        println!(
            "  {:<16} C0: blks={} (runs={}, col={}) rows={} digest={:016x}",
            name, ref_sum.blocks, ref_sum.runs_blocks, ref_sum.col_blocks, ref_sum.total_rows, ref_sum.digest
        );
        for &arm in &arms[1..] {
            let s = run_stage_stream(&data, arm, &mut sc, k, true)
                .unwrap_or_else(|e| panic!("{} {:?} stage err: {:?}", name, arm, e));
            assert_eq!(s.blocks, ref_sum.blocks, "{name} {:?} block count", arm);
            assert_eq!(s.total_rows, ref_sum.total_rows, "{name} {:?} total_rows", arm);
            assert_eq!(
                s.digest, ref_sum.digest,
                "{name} {:?} stage digest mismatch (runs={} col={} fast={} fb={})",
                arm, s.runs_blocks, s.col_blocks, s.fast_blocks, s.fallback_blocks
            );
            println!(
                "    {:<4} EXACT  fast={}/{} fb={}",
                arm_name(arm),
                s.fast_blocks,
                s.blocks,
                s.fallback_blocks
            );
        }

        // 2. Whole-decode byte-for-byte parity (`mibz2::decode` vs `seq C0/F1/A1/A2`, `pool A1/A2 W=1,2`)
        let ref_out = mibz2::decode(&data).expect("mibz2::decode failed");

        for &arm in &[
            StageArm::C0ProdU8,
            StageArm::F1SeqChunk,
            StageArm::A1RingCoexec,
            StageArm::A2InterblockCoexec,
        ] {
            let mut got = Vec::with_capacity(ref_out.len());
            decode_seq_arm(&data, arm, k, |blk| got.extend_from_slice(blk))
                .unwrap_or_else(|e| panic!("{name} seq {:?} err: {:?}", arm, e));
            assert_eq!(got.len(), ref_out.len(), "{name} seq {:?} len", arm);
            assert!(got == ref_out, "{name} seq {:?} byte mismatch!", arm);
        }

        for w in [1usize, 2] {
            let mut got = Vec::with_capacity(ref_out.len());
            decode_pool_a1(&data, w, k, |blk| got.extend_from_slice(blk))
                .unwrap_or_else(|e| panic!("{name} pool_a1 w={w} err: {:?}", e));
            assert_eq!(got.len(), ref_out.len(), "{name} pool_a1 w={w} len");
            assert!(got == ref_out, "{name} pool_a1 w={w} byte mismatch!");

            let mut got2 = Vec::with_capacity(ref_out.len());
            decode_pool_a2(&data, w, k, |blk| got2.extend_from_slice(blk))
                .unwrap_or_else(|e| panic!("{name} pool_a2 w={w} err: {:?}", e));
            assert_eq!(got2.len(), ref_out.len(), "{name} pool_a2 w={w} len");
            assert!(got2 == ref_out, "{name} pool_a2 w={w} byte mismatch!");
        }
        println!(
            "    whole-decode (seq C0/F1/A1/A2 + pool_a1/a2 W=1,2): BYTE-EXACT ({} B)",
            ref_out.len()
        );
    }

    // 3. Malformed-input ErrorKind parity suite
    println!("=== Rule 0: Malformed-Input ErrorKind Parity ===");
    let wiki = fs::read(corpus_dir.join("wikidata.bz2")).unwrap();
    let mut bad_cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("short_magic", b"BZ".to_vec()),
        ("bad_magic", b"BZh0hello".to_vec()),
        ("truncated_hdr", wiki[..8].to_vec()),
        ("truncated_mid_blk0", wiki[..200].to_vec()),
        ("truncated_mid_stream", wiki[..wiki.len() / 3].to_vec()),
        ("truncated_trailer", wiki[..wiki.len() - 2].to_vec()),
    ];
    // Flip randomised bit in block 0 (byte 14 bit 7 after BZh9 + 6B magic + 4B CRC)
    let mut rand_blk = wiki[..4096].to_vec();
    rand_blk[14] ^= 0x80;
    bad_cases.push(("randomised_bit", rand_blk));
    // Corrupt block 0 magic
    let mut bad_bmagic = wiki[..4096].to_vec();
    bad_bmagic[5] ^= 0xFF;
    bad_cases.push(("bad_block_magic", bad_bmagic));
    // Corrupt block 0 CRC
    let mut bad_bcrc = wiki.clone();
    bad_bcrc[11] ^= 0x01;
    bad_cases.push(("bad_block_crc", bad_bcrc));
    // Corrupt final stream CRC
    let mut bad_scrc = wiki.clone();
    let n = bad_scrc.len();
    bad_scrc[n - 2] ^= 0x01;
    bad_cases.push(("bad_stream_crc", bad_scrc));
    // Trailing garbage
    let mut trailing = wiki.clone();
    trailing.extend_from_slice(b"GARBAGE");
    bad_cases.push(("trailing_garbage", trailing));

    for (cname, bytes) in &bad_cases {
        let want = mibz2::decode(bytes).map(|_| ()).map_err(|e| e.kind);
        for &arm in &[
            StageArm::C0ProdU8,
            StageArm::F1SeqChunk,
            StageArm::A1RingCoexec,
            StageArm::A2InterblockCoexec,
        ] {
            let got = decode_seq_arm(bytes, arm, k, |_| {}).map_err(|e| e.kind);
            assert_eq!(got, want, "malformed case {cname} seq {:?}: got {:?} want {:?}", arm, got, want);
        }
        let got_p = decode_pool_a1(bytes, 2, k, |_| {}).map_err(|e| e.kind);
        assert_eq!(got_p, want, "malformed case {cname} pool_a1: got {:?} want {:?}", got_p, want);
        let got_p2 = decode_pool_a2(bytes, 2, k, |_| {}).map_err(|e| e.kind);
        assert_eq!(got_p2, want, "malformed case {cname} pool_a2: got {:?} want {:?}", got_p2, want);
        println!("  {:<24} parity OK ({:?})", cname, want);
    }
    println!("ALL VERIFY CHECKS PASSED!");
}

fn cmd_bench_stage(path: &Path, rounds: usize, cold: bool, arms_arg: &str) {
    let data = fs::read(path).unwrap();
    let k = Kernels::detect();
    let arms: Vec<StageArm> = arms_arg.split(',').map(parse_arm).collect();
    let mut sc = CoexecScratch::default();
    let mut flush_buf = if cold { vec![0u8; 64 << 20] } else { Vec::new() };

    // Warmup each arm once
    for &arm in &arms {
        let s = run_stage_stream(&data, arm, &mut sc, k, false).unwrap();
        std::hint::black_box(s.total_rows);
    }

    println!("round\tarm\tcpu_ms\twall_ms\tfast_blks\tfb_blks\trows");
    for r in 0..rounds {
        // Rotate order per round for strict paired balance
        for j in 0..arms.len() {
            let arm = arms[(r + j) % arms.len()];
            if cold {
                flush_l3(&mut flush_buf);
            }
            let c0 = process_cpu_ns();
            let t0 = Instant::now();
            let s = run_stage_stream(&data, arm, &mut sc, k, false).unwrap();
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let cpu_ms = (process_cpu_ns() - c0) as f64 / 1e6;
            std::hint::black_box(s.total_rows);
            println!(
                "{}\t{}\t{:.4}\t{:.4}\t{}\t{}\t{}",
                r,
                arm_name(arm),
                cpu_ms,
                wall_ms,
                s.fast_blocks,
                s.fallback_blocks,
                s.total_rows
            );
        }
    }
    eprintln!("VmHWM_KiB={}", read_vm_hwm_kib());
}

fn cmd_bench_seq(path: &Path, rounds: usize, arms_arg: &str) {
    let data = fs::read(path).unwrap();
    let k = Kernels::detect();
    let arms: Vec<StageArm> = arms_arg.split(',').map(parse_arm).collect();

    for &arm in &arms {
        let mut tot = 0usize;
        decode_seq_arm(&data, arm, k, |b| tot += b.len()).unwrap();
        std::hint::black_box(tot);
    }

    println!("round\tarm\tcpu_ms\twall_ms\tbytes");
    for r in 0..rounds {
        for j in 0..arms.len() {
            let arm = arms[(r + j) % arms.len()];
            let c0 = process_cpu_ns();
            let t0 = Instant::now();
            let mut tot = 0usize;
            decode_seq_arm(&data, arm, k, |b| tot += b.len()).unwrap();
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let cpu_ms = (process_cpu_ns() - c0) as f64 / 1e6;
            std::hint::black_box(tot);
            println!("{}\t{}\t{:.4}\t{:.4}\t{}", r, arm_name(arm), cpu_ms, wall_ms, tot);
        }
    }
    eprintln!("VmHWM_KiB={}", read_vm_hwm_kib());
}

fn cmd_bench_pool(path: &Path, workers: usize, rounds: usize) {
    let data: std::sync::Arc<[u8]> = fs::read(path).unwrap().into();
    let k = Kernels::detect();
    let arms = ["p0", "pool_a2", "pool_a1"];

    // Warmup
    let mut tot = 0usize;
    let out = mibz2::pooled::decode_pooled(&data, workers).unwrap();
    tot += out.len();
    drop(out);
    decode_pool_a2(&data, workers, k, |b| tot += b.len()).unwrap();
    decode_pool_a1(&data, workers, k, |b| tot += b.len()).unwrap();
    std::hint::black_box(tot);

    println!("round\tarm\tcpu_ms\twall_ms\tbytes");
    for r in 0..rounds {
        for j in 0..arms.len() {
            let arm = arms[(r + j) % arms.len()];
            let c0 = process_cpu_ns();
            let t0 = Instant::now();
            let mut bytes = 0usize;
            if arm == "p0" {
                let mut rdr = mibz2::BzReader::parallel_in_memory(std::sync::Arc::clone(&data), workers);
                let mut buf = [0u8; 65536];
                use std::io::Read;
                loop {
                    let n = rdr.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    bytes += n;
                }
            } else if arm == "pool_a2" {
                decode_pool_a2(&data, workers, k, |b| bytes += b.len()).unwrap();
            } else {
                decode_pool_a1(&data, workers, k, |b| bytes += b.len()).unwrap();
            }
            let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
            let cpu_ms = (process_cpu_ns() - c0) as f64 / 1e6;
            std::hint::black_box(bytes);
            println!("{}\t{}\t{:.4}\t{:.4}\t{}", r, arm, cpu_ms, wall_ms, bytes);
        }
    }
    eprintln!("VmHWM_KiB={}", read_vm_hwm_kib());
}

fn cmd_callgrind(path: &Path, arm_s: &str) {
    let data = fs::read(path).unwrap();
    let k = Kernels::detect();
    let arm = parse_arm(arm_s);
    let mut sc = CoexecScratch::default();
    let s = run_stage_stream(&data, arm, &mut sc, k, false).unwrap();
    println!(
        "callgrind arm={} blks={} fast={} fb={} rows={}",
        arm_s, s.blocks, s.fast_blocks, s.fallback_blocks, s.total_rows
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: driver verify <corpus_dir> | stage <file> <rounds> <warm|cold> <arms> | seq <file> <rounds> <arms> | pool <file> <workers> <rounds> | callgrind <file> <arm>");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => cmd_verify(Path::new(&args[2])),
        "stage" => cmd_bench_stage(
            Path::new(&args[2]),
            args[3].parse().unwrap(),
            args[4] == "cold",
            &args[5],
        ),
        "seq" => cmd_bench_seq(Path::new(&args[2]), args[3].parse().unwrap(), &args[4]),
        "pool" => cmd_bench_pool(
            Path::new(&args[2]),
            args[3].parse().unwrap(),
            args[4].parse().unwrap(),
        ),
        "callgrind" => cmd_callgrind(Path::new(&args[2]), &args[3]),
        other => panic!("unknown command: {other}"),
    }
}
