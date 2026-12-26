//! Verification, deadlock reproducer, multi-epoch growth, malformed parity,
//! and protocol-telemetry driver for `candidate_bp.rs` vs `candidate_smt.rs`.
//!
//! NOTE: VM protocol telemetry is NON-SMT (4 vCPUs); never report VM wall
//! times as i9-10900K SMT timings.

use mibz2::candidate_bp::{attempt_bp_with, decode_bp_or_fallback, BpConfig, Topology};
use mibz2::candidate_smt::attempt_smt_finish_split;
use mibz2::decode_parallel;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn fnv64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn bzip2_compress(data: &[u8], level: u8) -> Vec<u8> {
    let mut child = Command::new("bzip2")
        .arg(format!("-{level}"))
        .arg("-c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("bzip2 binary required for synthetic corpus generation");
    let mut stdin = child.stdin.take().unwrap();
    let out = std::thread::scope(|s| {
        let writer = s.spawn(move || {
            let _ = stdin.write_all(data);
        });
        let out = child.wait_with_output().unwrap();
        let _ = writer.join();
        out
    });
    assert!(out.status.success(), "bzip2 -{level} failed");
    out.stdout
}

fn make_text_corpus(bytes: usize) -> Vec<u8> {
    let pattern = b"The quick brown fox jumps over the lazy dog while scanning Wikidata JSON entities {\"id\":\"Q12345\",\"labels\":{\"en\":{\"value\":\"example item\"}}}.\n";
    let mut out = Vec::with_capacity(bytes);
    let mut n = 0usize;
    while out.len() < bytes {
        let take = (bytes - out.len()).min(pattern.len());
        out.extend_from_slice(&pattern[..take]);
        if take == pattern.len() && out.len() + 16 < bytes {
            let tag = format!("rec={n:08x};\n");
            out.extend_from_slice(tag.as_bytes());
        }
        n += 1;
    }
    out.truncate(bytes);
    out
}

fn make_random_corpus(bytes: usize) -> Vec<u8> {
    let mut s: u64 = 0x9e3779b97f4a7c15;
    let mut out = Vec::with_capacity(bytes);
    while out.len() < bytes {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        out.extend_from_slice(&s.to_le_bytes());
    }
    out.truncate(bytes);
    out
}

fn make_runs_corpus(bytes: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes);
    let mut b = 0u8;
    while out.len() < bytes {
        let len = ((b as usize % 13) + 1) * 97;
        let take = (bytes - out.len()).min(len);
        out.resize(out.len() + take, b.wrapping_mul(37).wrapping_add(11));
        b = b.wrapping_add(1);
    }
    out
}

fn make_mixed_tiny_and_large() -> Vec<u8> {
    // Concatenate alternating tiny bzip2 streams and 900KB+ streams (mimics Wikidata's 45.9% tiny blocks).
    let mut bz = Vec::new();
    for i in 0..8usize {
        let tiny = format!("tiny-stream-{i}\n");
        bz.extend_from_slice(&bzip2_compress(tiny.as_bytes(), 1));
        let large = make_text_corpus(950_000 + i * 17_000);
        bz.extend_from_slice(&bzip2_compress(&large, 9));
        bz.extend_from_slice(&bzip2_compress(b"x", 9));
    }
    bz
}

fn make_large_repetitive_multiepoch() -> Vec<u8> {
    // Highly repetitive input compresses tiny (triggering small initial estimate),
    // expanding across multiple output-growth epochs under a tight reserve.
    let mut raw = vec![b'A'; 4_000_000];
    for (i, byte) in raw.iter_mut().enumerate() {
        if i % 10_000 < 32 {
            *byte = b'B'.wrapping_add((i / 10_000) as u8 % 20);
        }
    }
    bzip2_compress(&raw, 9)
}

fn check_exact(name: &str, bz: &[u8], cfg: &BpConfig, reserve: usize, limit: usize) -> Option<mibz2::candidate_bp::BpStats> {
    let ref_res = decode_parallel(bz, 4);
    let cand_res = decode_bp_or_fallback(bz, cfg, reserve, limit);
    match (ref_res, cand_res) {
        (Ok(expected), Ok((actual, stats))) => {
            assert_eq!(
                expected.len(),
                actual.len(),
                "{name}: length mismatch {} vs {}",
                expected.len(),
                actual.len()
            );
            assert_eq!(
                fnv64(&expected),
                fnv64(&actual),
                "{name}: FNV-64 hash mismatch"
            );
            assert_eq!(expected, actual, "{name}: byte mismatch");
            stats
        }
        (Err(e1), Err(e2)) => {
            assert_eq!(
                format!("{e1:?}"),
                format!("{e2:?}"),
                "{name}: error mismatch {e1:?} vs {e2:?}"
            );
            None
        }
        (r1, r2) => panic!("{name}: ok/err mismatch ref={:?} cand={:?}", r1.is_ok(), r2.is_ok()),
    }
}

fn run_orig_deadlock_probe(bz: &[u8], f_workers: usize) {
    // Invoke unmodified candidate_smt.rs with P=4, F=f_workers.
    // On terminal front==len, sleeping helpers beyond the 1 waking helper hang forever.
    eprintln!("calling unmodified attempt_smt_finish_split(P=4, F={f_workers}, window=12, elastic=true)...");
    let res = attempt_smt_finish_split(bz, 4, f_workers, 12, true);
    eprintln!("returned: {:?}", res.map(|(v, p)| (v.len(), p)));
}

fn run_all_tests() {
    println!("=== Building synthetic bzip2 corpora ===");
    let text_9 = bzip2_compress(&make_text_corpus(5_000_000), 9);
    let text_1 = bzip2_compress(&make_text_corpus(2_000_000), 1);
    let text_5 = bzip2_compress(&make_text_corpus(2_000_000), 5);
    let rand_9 = bzip2_compress(&make_random_corpus(1_200_000), 9);
    let runs_9 = bzip2_compress(&make_runs_corpus(4_000_000), 9);
    let mixed = make_mixed_tiny_and_large();
    let multi_ep = make_large_repetitive_multiepoch();

    let corpora: Vec<(&str, &[u8])> = vec![
        ("text_5m_9", &text_9),
        ("text_2m_1", &text_1),
        ("text_2m_5", &text_5),
        ("random_1.2m_9", &rand_9),
        ("runs_4m_9", &runs_9),
        ("mixed_tiny_large", &mixed),
        ("repetitive_4m_9", &multi_ep),
    ];

    println!("=== 1. Exact byte/CRC/offset parity across topologies, F, policies ===");
    let mut cfg_count = 0usize;
    for &(cname, bz) in &corpora {
        for &f_w in &[1usize, 2, 4, 6, 8, 10] {
            for &topo in &[Topology::GlobalFifo, Topology::GlobalLifo, Topology::SiblingLocal] {
                for &elastic in &[false, true] {
                    let cfg = BpConfig {
                        plan_workers: 4,
                        finish_workers: f_w,
                        slot_cap: 16,
                        byte_budget: 2 << 20,
                        est_inflight_bytes: 350_000,
                        elastic,
                        tail_stop: false,
                        piggyback_return: true,
                        waiter_guard: true,
                        topology: topo,
                        inline_tiny_bytes: if elastic { 4096 } else { 0 },
                        detach_tiny_bytes: if elastic { 4096 } else { 0 },
                        fail_spawn_after: None,
                        panic_plan_at: None,
                        panic_finish_at: None,
                    };
                    let st = check_exact(&format!("{cname}_F{f_w}_{topo:?}_e{elastic}"), bz, &cfg, usize::MAX, usize::MAX);
                    assert!(st.is_some(), "{cname}: expected direct bp hit");
                    cfg_count += 1;
                }
            }
        }
    }
    println!("PASS: {cfg_count} corpus x F x topology x elastic runs byte-exact (no fallback)");

    println!("=== 2. Multi-epoch forced output growth (zero restart, exact bytes) ===");
    let mut ep_cfg = BpConfig::recommended(4, 6);
    ep_cfg.byte_budget = 1 << 20;
    let st_ep = check_exact("multiepoch_rep_256k", &multi_ep, &ep_cfg, 256 * 1024, usize::MAX)
        .expect("multiepoch should succeed directly without falling back");
    println!("  repetitive_4m_9 reserve=256KiB -> epochs={} plan_blocks={} finish_blocks={} allocs={} peak_live_bufs={}",
             st_ep.epochs, st_ep.plan_blocks, st_ep.finish_blocks, st_ep.buf_allocs, st_ep.peak_live_buffers);
    assert!(st_ep.epochs >= 2, "expected multi-epoch continuation (epochs={})", st_ep.epochs);

    let st_ep_text = check_exact("multiepoch_text_512k", &text_9, &ep_cfg, 512 * 1024, usize::MAX)
        .expect("multiepoch text should succeed directly");
    println!("  text_5m_9 reserve=512KiB       -> epochs={} plan_blocks={} finish_blocks={} allocs={} peak_live_bufs={}",
             st_ep_text.epochs, st_ep_text.plan_blocks, st_ep_text.finish_blocks, st_ep_text.buf_allocs, st_ep_text.peak_live_buffers);
    assert!(st_ep_text.epochs >= 2, "expected multi-epoch continuation on text_9 (epochs={})", st_ep_text.epochs);
    assert_eq!(st_ep_text.plan_blocks, st_ep_text.finish_blocks + st_ep_text.inline_tiny_finishes);

    // Hard limit refusal test (no early bypass, matches decode_parallel).
    assert!(attempt_bp_with(&text_9, &ep_cfg, 256 * 1024, 1_000_000).is_none(), "hard limit < output must return None");
    check_exact("hard_limit_fallback", &text_9, &ep_cfg, 256 * 1024, 1_000_000);
    println!("PASS: multi-epoch growth preserves completed work & hard limit falls back cleanly");

    println!("=== 3. Single block > byte_budget (progress guarantee) ===");
    let mut tiny_budget = BpConfig::recommended(4, 6);
    tiny_budget.byte_budget = 1024; // far smaller than a single 300KB+ Open block!
    tiny_budget.slot_cap = 2;
    let st_tb = check_exact("single_block_gt_budget", &mixed, &tiny_budget, usize::MAX, usize::MAX).unwrap();
    println!("  byte_budget=1KiB slot_cap=2 -> epochs={} peak_live_bufs={} peak_pending={}B allocs={}",
             st_tb.epochs, st_tb.peak_live_buffers, st_tb.peak_pending_bytes, st_tb.buf_allocs);
    println!("PASS: head-always-admitted guarantees progress under arbitrarily tiny byte budget");

    println!("=== 4. Malformed / corrupt CRC / combined CRC / false magic error parity ===");
    let mut bad_crc = text_9.clone();
    let mid = bad_crc.len() / 2;
    bad_crc[mid] ^= 0xff;
    let mut bad_tail = text_9.clone();
    let last = bad_tail.len() - 2;
    bad_tail[last] ^= 0x55;
    let mut extra_garbage = text_9.clone();
    extra_garbage.extend_from_slice(b"BZh91AY&SYtrailing-false-magic");
    let mut bad_level = text_9.clone();
    bad_level[3] = b'0';
    let mut trunc_1 = text_9.clone();
    trunc_1.truncate(trunc_1.len() - 1);
    let mut trunc_half = text_9.clone();
    trunc_half.truncate(trunc_half.len() / 2);

    let malformed: Vec<(&str, &[u8])> = vec![
        ("empty", b""),
        ("header_only", b"BZh9"),
        ("trunc_1", &trunc_1),
        ("trunc_half", &trunc_half),
        ("bad_block_crc_flip", &bad_crc),
        ("bad_combined_crc_flip", &bad_tail),
        ("extra_false_magic", &extra_garbage),
        ("bad_level", &bad_level),
    ];
    let mal_cfg = BpConfig::recommended(4, 6);
    for (mname, bz) in malformed {
        assert!(attempt_bp_with(bz, &mal_cfg, usize::MAX, usize::MAX).is_none(), "{mname}: attempt_bp_with must refuse");
        check_exact(mname, bz, &mal_cfg, usize::MAX, usize::MAX);
    }
    println!("PASS: all 8 malformed/CRC/false-magic cases refuse directly and match decode_parallel error exactly");

    println!("=== 5. Cancellation: spawn failure & worker panic injection ===");
    for fail_at in 0..8usize {
        let mut s_cfg = BpConfig::recommended(4, 6);
        s_cfg.fail_spawn_after = Some(fail_at);
        assert!(attempt_bp_with(&text_9, &s_cfg, usize::MAX, usize::MAX).is_none(), "spawn fail at {fail_at} must return None cleanly");
    }
    for p_at in [0usize, 1, 3] {
        let mut p_cfg = BpConfig::recommended(4, 6);
        p_cfg.panic_plan_at = Some(p_at);
        assert!(attempt_bp_with(&text_9, &p_cfg, usize::MAX, usize::MAX).is_none(), "plan panic at {p_at} must return None cleanly");
        let mut f_cfg = BpConfig::recommended(4, 6);
        f_cfg.panic_finish_at = Some(p_at);
        assert!(attempt_bp_with(&text_9, &f_cfg, usize::MAX, usize::MAX).is_none(), "finish panic at {p_at} must return None cleanly");
    }
    println!("PASS: spawn failures (0..8) and Plan/Finish panics unwind cleanly with zero hangs");

    println!("=== 6. Randomized repeated stress (200 runs across mixed_tiny_large, F=2..10) ===");
    let mut seed: u64 = 0x1234_5678_9abc_def0;
    let mut next_u = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let expected_mixed = decode_parallel(&mixed, 4).unwrap();
    let exp_hash = fnv64(&expected_mixed);
    for r in 0..200usize {
        let f_w = 2 + (next_u() as usize % 9); // 2..=10
        let topo = match next_u() % 3 {
            0 => Topology::GlobalFifo,
            1 => Topology::GlobalLifo,
            _ => Topology::SiblingLocal,
        };
        let cfg = BpConfig {
            plan_workers: 4,
            finish_workers: f_w,
            slot_cap: 1 + (next_u() as usize % 24),
            byte_budget: [1024, 256 << 10, 1 << 20, 4 << 20][next_u() as usize % 4],
            est_inflight_bytes: 350_000,
            elastic: (next_u() & 1) != 0,
            tail_stop: (next_u() & 1) != 0,
            piggyback_return: (next_u() & 1) != 0,
            waiter_guard: (next_u() & 1) != 0,
            topology: topo,
            inline_tiny_bytes: if (next_u() & 1) != 0 { 4096 } else { 0 },
            detach_tiny_bytes: if (next_u() & 1) != 0 { 4096 } else { 0 },
            fail_spawn_after: None,
            panic_plan_at: None,
            panic_finish_at: None,
        };
        let (out, _) = attempt_bp_with(&mixed, &cfg, usize::MAX, usize::MAX).unwrap_or_else(|| panic!("stress round {r} failed"));
        assert_eq!(out.len(), expected_mixed.len());
        assert_eq!(fnv64(&out), exp_hash, "stress round {r} hash mismatch");
    }
    println!("PASS: 200/200 randomized stress runs completed deadlock-free & exact");

    println!("=== 7. Protocol Telemetry (VM 4-vCPU non-SMT; protocol counters only, NOT i9 SMT timing) ===");
    let big_mixed = {
        let mut v = Vec::new();
        for _ in 0..4 {
            v.extend_from_slice(&mixed);
        }
        v
    };
    let variants: Vec<(&str, BpConfig)> = vec![
        ("fifo_2lock_no_wg_w40", BpConfig {
            plan_workers: 4, finish_workers: 6, slot_cap: 40, byte_budget: usize::MAX,
            est_inflight_bytes: 350_000, elastic: true, tail_stop: false,
            piggyback_return: false, waiter_guard: false, topology: Topology::GlobalFifo,
            inline_tiny_bytes: 0, detach_tiny_bytes: 0, fail_spawn_after: None, panic_plan_at: None, panic_finish_at: None,
        }),
        ("lifo_pb_wg_w40", BpConfig {
            plan_workers: 4, finish_workers: 6, slot_cap: 40, byte_budget: usize::MAX,
            est_inflight_bytes: 350_000, elastic: true, tail_stop: false,
            piggyback_return: true, waiter_guard: true, topology: Topology::GlobalLifo,
            inline_tiny_bytes: 0, detach_tiny_bytes: 0, fail_spawn_after: None, panic_plan_at: None, panic_finish_at: None,
        }),
        ("sib_pb_wg_4M_noDet", BpConfig {
            plan_workers: 4, finish_workers: 6, slot_cap: 64, byte_budget: 4 << 20,
            est_inflight_bytes: 350_000, elastic: true, tail_stop: false,
            piggyback_return: true, waiter_guard: true, topology: Topology::SiblingLocal,
            inline_tiny_bytes: 4096, detach_tiny_bytes: 0, fail_spawn_after: None, panic_plan_at: None, panic_finish_at: None,
        }),
        ("sib_pb_wg_4M_det4K", BpConfig {
            plan_workers: 4, finish_workers: 6, slot_cap: 64, byte_budget: 4 << 20,
            est_inflight_bytes: 350_000, elastic: true, tail_stop: false,
            piggyback_return: true, waiter_guard: true, topology: Topology::SiblingLocal,
            inline_tiny_bytes: 4096, detach_tiny_bytes: 4096, fail_spawn_after: None, panic_plan_at: None, panic_finish_at: None,
        }),
        ("sib_pb_wg_2M_det4K", BpConfig {
            plan_workers: 4, finish_workers: 6, slot_cap: 64, byte_budget: 2 << 20,
            est_inflight_bytes: 350_000, elastic: true, tail_stop: false,
            piggyback_return: true, waiter_guard: true, topology: Topology::SiblingLocal,
            inline_tiny_bytes: 4096, detach_tiny_bytes: 4096, fail_spawn_after: None, panic_plan_at: None, panic_finish_at: None,
        }),
    ];
    println!("{:<22} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>7} {:>6} {:>6}",
             "variant", "locks", "wakes", "skipW", "alloc", "sameC", "xCore", "pkBuf", "pkLen", "pkPreM", "detT", "sibH");
    for (vname, vcfg) in variants {
        let t0 = Instant::now();
        let (_, st) = attempt_bp_with(&big_mixed, &vcfg, usize::MAX, usize::MAX).unwrap();
        let _dt = t0.elapsed();
        println!("{:<22} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>7.2} {:>6} {:>6}",
                 vname,
                 st.lock_ops,
                 st.wake_ops,
                 st.skipped_wakes,
                 st.buf_allocs,
                 st.buf_reuses_same_core,
                 st.buf_reuses_cross_core,
                 st.peak_live_buffers,
                 st.max_pending_len,
                 st.peak_pre_cap_bytes as f64 / (1024.0 * 1024.0),
                 st.detached_tiny_blocks,
                 st.sibling_handoffs);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("deadlock-probe") {
        let f_w: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(6);
        let bz = make_mixed_tiny_and_large();
        // Also run a few repeats until terminal deadlock manifests.
        for iter in 0..50usize {
            eprintln!("deadlock-probe iter {iter} (F={f_w})");
            run_orig_deadlock_probe(&bz, f_w);
            std::thread::sleep(Duration::from_millis(5));
        }
        return;
    }
    run_all_tests();
}
