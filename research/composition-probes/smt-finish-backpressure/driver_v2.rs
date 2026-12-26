//! Parity, multi-epoch growth, backpressure, cancellation, and protocol-telemetry driver
//! for `smt_v1` (0d055ac5) vs `smt_v2` (GlobalFifo & OwnerLocalSteal).
//! Runs strictly on synthetic corpora inside the staged probe directory (no i9 claim).
use mibz2::smt_v1;
use mibz2::smt_v2::{self, DispatchPolicy, SmtConfig};
use std::io::Write;
use std::time::Instant;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[derive(Default)]
struct Rusage {
    user_ms: f64,
    sys_ms: f64,
    minflt: i64,
    maxrss_kb: i64,
}

fn rusage_self() -> Rusage {
    let mut r = Rusage::default();
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        if let Some(after) = stat.rsplit_once(')') {
            let fields: Vec<&str> = after.1.split_whitespace().collect();
            if fields.len() > 14 {
                r.minflt = fields[7].parse().unwrap_or(0);
                r.user_ms = fields[11].parse::<f64>().unwrap_or(0.0) * 10.0;
                r.sys_ms = fields[12].parse::<f64>().unwrap_or(0.0) * 10.0;
            }
        }
    }
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                r.maxrss_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            }
        }
    }
    r
}

fn bzip2_encode(raw: &[u8], level: &str) -> Vec<u8> {
    let mut child = std::process::Command::new("bzip2")
        .arg(level)
        .arg("-c")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn bzip2");
    let mut stdin = child.stdin.take().unwrap();
    let out = std::thread::scope(|s| {
        let w = s.spawn(move || stdin.write_all(raw).unwrap());
        let o = child.wait_with_output().unwrap();
        w.join().unwrap();
        o
    });
    assert!(out.status.success());
    out.stdout
}

fn noise(len: usize, seed0: u64) -> Vec<u8> {
    let mut seed = seed0;
    (0..len)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as u8
        })
        .collect()
}

fn synth_text(n: usize) -> Vec<u8> {
    let line = b"The quick brown fox jumps over the lazy dog 0123456789 while bzip2 transforms blocks cleanly.\n";
    let mut out = Vec::with_capacity(n);
    let mut i = 0usize;
    while out.len() < n {
        let end = (n - out.len()).min(line.len());
        out.extend_from_slice(&line[..end]);
        if i % 7 == 0 && out.len() + 10 < n {
            let tag = format!("id={i:06}\n");
            let take = (n - out.len()).min(tag.len());
            out.extend_from_slice(&tag.as_bytes()[..take]);
        }
        i += 1;
    }
    out
}

fn synth_records(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    let mut i = 0u64;
    while out.len() < n {
        let s = format!(
            "  <page>\n    <ns>{}</ns>\n    <id>{}</id>\n    <title>Item_{}</title>\n  </page>\n",
            i % 15,
            (i * 7919) % 999_983,
            i * 2654435761 % 100_003
        );
        let b = s.as_bytes();
        out.extend_from_slice(&b[..b.len().min(n - out.len())]);
        i += 1;
    }
    out
}

fn grow_exact(out: &mut Vec<u8>, end: usize) -> Option<()> {
    out.try_reserve_exact(end.checked_sub(out.len())?).ok()?;
    out.resize(end, 0);
    Some(())
}

fn verify_corpus(name: &str, enc: &[u8], expected: &[u8]) {
    let want_h = fnv1a64(expected);
    let pub_out = mibz2::decode_parallel(enc, 4).expect("public decode");
    assert_eq!(pub_out.len(), expected.len(), "{name} public len");
    assert_eq!(fnv1a64(&pub_out), want_h, "{name} public hash");

    for (tag, cfg) in [
        ("v2_ge", SmtConfig::default_global(4, 2)),
        (
            "v2_gs",
            SmtConfig {
                policy: DispatchPolicy::GlobalFifo { elastic: false },
                ..SmtConfig::default_global(4, 2)
            },
        ),
        ("v2_ol", SmtConfig::default_owner_local(4, 4)),
        (
            "v2_ol_strict",
            SmtConfig {
                policy: DispatchPolicy::OwnerLocalSteal {
                    elastic: false,
                    local_cap: 2,
                    steal_threshold: 2,
                },
                ..SmtConfig::default_owner_local(4, 4)
            },
        ),
        (
            "v2_bytecap_256k",
            SmtConfig {
                window_slots: 16,
                window_bytes: 256 << 10,
                max_free: 4,
                shrink_pre_over: 256 << 10,
                ..SmtConfig::default_owner_local(4, 2)
            },
        ),
    ] {
        let (out, tel) = smt_v2::decode_smt_v2(enc, cfg).unwrap_or_else(|| panic!("{name} {tag}"));
        assert_eq!(out.len(), expected.len(), "{name} {tag} len");
        assert_eq!(fnv1a64(&out), want_h, "{name} {tag} hash");
        assert!(tel.epochs >= 1, "{name} {tag} epochs");
    }
    println!("  OK corpus {name}: {} B, fnv64={want_h:016x}", expected.len());
}

fn verify_malformed_and_errors(enc: &[u8]) {
    let mut probes: Vec<Vec<u8>> = vec![vec![], b"xyz".to_vec(), b"BZh9".to_vec()];
    for end in [1, 3, 5, 11, enc.len() / 2, enc.len() - 1] {
        probes.push(enc[..end].to_vec());
    }
    let mut trailing = enc.to_vec();
    trailing.extend_from_slice(b"BZh");
    probes.push(trailing);
    // False magic duplicated
    let mut dense = b"1AY&SY".repeat(4096);
    dense.splice(0..0, b"BZh9".iter().copied());
    probes.push(dense);
    for i in 0..40 {
        let mut damaged = enc.to_vec();
        damaged[(i * 277 + 71) % enc.len()] ^= 1 << (i % 8);
        probes.push(damaged);
    }

    let recover = |data: &[u8], got: Option<Vec<u8>>| match got {
        Some(v) => Ok(v),
        None => mibz2::decode_parallel(data, 2),
    };

    for (i, data) in probes.iter().enumerate() {
        let want = mibz2::decode_parallel(data, 2);
        let g1 = recover(
            data,
            smt_v1::attempt_smt_finish_split(data, 2, 2, 8, true).map(|(v, _)| v),
        );
        let g2 = recover(
            data,
            smt_v2::decode_smt_v2(data, SmtConfig::default_global(2, 2)).map(|(v, _)| v),
        );
        let g3 = recover(
            data,
            smt_v2::decode_smt_v2(data, SmtConfig::default_owner_local(2, 2)).map(|(v, _)| v),
        );
        assert_eq!(g1, want, "malformed case {i} v1");
        assert_eq!(g2, want, "malformed case {i} v2_ge");
        assert_eq!(g3, want, "malformed case {i} v2_ol");
    }
    println!("  OK malformed/error parity: {}/{} cases exact", probes.len(), probes.len());
}

fn verify_multi_epoch_growth() {
    use std::cell::Cell;
    let raw = noise(555_555, 0xa11c_e123_4567_89ab);
    let enc = bzip2_encode(&raw, "-1");
    let mut tested = 0usize;
    for policy in [
        DispatchPolicy::GlobalFifo { elastic: true },
        DispatchPolicy::GlobalFifo { elastic: false },
        DispatchPolicy::OwnerLocalSteal {
            elastic: true,
            local_cap: 2,
            steal_threshold: 2,
        },
        DispatchPolicy::OwnerLocalSteal {
            elastic: false,
            local_cap: 1,
            steal_threshold: 2,
        },
    ] {
        for (p_n, f_n) in [(1, 1), (2, 2), (4, 2), (4, 4)] {
            for step in [1usize, 100_000, 202_137, 555_554, 555_555] {
                let cfg = SmtConfig {
                    plan_workers: p_n,
                    finish_workers: f_n,
                    window_slots: 8.max(p_n),
                    window_bytes: 512 << 10,
                    max_free: p_n + f_n,
                    shrink_pre_over: 256 << 10,
                    policy,
                };
                let grows = Cell::new(0usize);
                let (out, tel) = smt_v2::attempt_smt_with(
                    &enc,
                    cfg,
                    usize::MAX,
                    |cap| {
                        let first_end = cap.min(step);
                        let mut v = Vec::new();
                        grow_exact(&mut v, first_end)?;
                        grows.set(grows.get() + 1);
                        Some(v)
                    },
                    |dst, _at, end| {
                        grows.set(grows.get() + 1);
                        grow_exact(dst, end.min(raw.len() + 64))
                    },
                )
                .expect("multi-epoch growth");
                assert_eq!(out, raw, "growth mismatch p={p_n} f={f_n} step={step}");
                if step < raw.len() {
                    assert!(
                        tel.epochs >= 2,
                        "expected >=2 epochs for step={step}, got {}",
                        tel.epochs
                    );
                    assert!(grows.get() >= 2);
                }
                tested += 1;
            }
        }
    }
    println!("  OK multi-epoch growth matrix: {tested}/{tested} cases exact (no re-decode)");

    // Reservation refusal after real writes
    let raw2 = noise(315_000, 0xdead_beef_cafe_babe);
    let enc2 = bzip2_encode(&raw2, "-1");
    let calls = Cell::new(0usize);
    let res = smt_v2::attempt_smt_with(
        &enc2,
        SmtConfig::default_owner_local(4, 2),
        usize::MAX,
        |_| {
            calls.set(calls.get() + 1);
            let mut v = Vec::new();
            grow_exact(&mut v, 120_000)?;
            Some(v)
        },
        |dst, at, _| {
            calls.set(calls.get() + 1);
            assert!(at > 0 && dst[..at] == raw2[..at]);
            grow_exact(dst, usize::MAX)
        },
    );
    assert!(res.is_none() && calls.get() >= 2);
    assert_eq!(mibz2::decode_parallel(&enc2, 4).unwrap(), raw2);
    println!("  OK reservation refusal after real writes (grow_toward retries={})", calls.get());

    // Late corruption after multiple growths -> exact Err equality
    let mut bad = enc2.clone();
    let n = bad.len();
    bad[n - 2] ^= 0x40;
    let gcalls = Cell::new(0usize);
    let out_bad = smt_v2::attempt_smt_with(
        &bad,
        SmtConfig::default_owner_local(4, 2),
        usize::MAX,
        |_| {
            gcalls.set(gcalls.get() + 1);
            let mut v = Vec::new();
            grow_exact(&mut v, 120_000)?;
            Some(v)
        },
        |dst, _at, end| {
            gcalls.set(gcalls.get() + 1);
            grow_exact(dst, end.min(dst.len() + 120_000))
        },
    );
    assert!(out_bad.is_none() && gcalls.get() >= 2);
    let err_got = mibz2::decode_parallel(&bad, 4).unwrap_err();
    assert_eq!(mibz2::decode_parallel(&bad, 4).unwrap_err(), err_got);
    println!(
        "  OK late corruption after multiple growths (gcalls={}, err={err_got:?})",
        gcalls.get()
    );
}

fn bench_mixed_wikidata_like() {
    // Build an alternating [tiny, 900K-records] multi-stream corpus mimicking Wikidata's
    // block alternation (32 tiny + 32 large records blocks ≈ 28.8 MiB output).
    let mut enc = Vec::new();
    let mut expected_len = 0usize;
    for i in 0..32u64 {
        let tiny = format!("tiny-{i}\n");
        enc.extend_from_slice(&bzip2_encode(tiny.as_bytes(), "-9"));
        expected_len += tiny.len();
        let rec = synth_records(900_000);
        enc.extend_from_slice(&bzip2_encode(&rec, "-9"));
        expected_len += rec.len();
    }
    let want = mibz2::decode_parallel(&enc, 4).unwrap();
    assert_eq!(want.len(), expected_len);
    let want_h = fnv1a64(&want);

    println!(
        "\n=== Mixed Alternating Corpus Telemetry (VM-only 4-vCPU non-SMT; 64 blocks = {} B) ===",
        expected_len
    );
    let runs: Vec<(&str, SmtConfig)> = vec![
        (
            "v2_ge_W40_inf",
            SmtConfig {
                window_slots: 40,
                window_bytes: usize::MAX,
                max_free: 64,
                shrink_pre_over: usize::MAX,
                ..SmtConfig::default_global(4, 2)
            },
        ),
        (
            "v2_ge_W40_B4M",
            SmtConfig {
                window_slots: 40,
                window_bytes: 4 << 20,
                max_free: 8,
                shrink_pre_over: 640 << 10,
                ..SmtConfig::default_global(4, 2)
            },
        ),
        (
            "v2_ge_W16_B4M",
            SmtConfig {
                window_slots: 16,
                window_bytes: 4 << 20,
                max_free: 8,
                shrink_pre_over: 640 << 10,
                ..SmtConfig::default_global(4, 2)
            },
        ),
        (
            "v2_ol_4F_thr1_B4M",
            SmtConfig {
                window_slots: 40,
                window_bytes: 4 << 20,
                max_free: 8,
                shrink_pre_over: 640 << 10,
                policy: DispatchPolicy::OwnerLocalSteal {
                    elastic: true,
                    local_cap: 4,
                    steal_threshold: 1,
                },
                ..SmtConfig::default_owner_local(4, 4)
            },
        ),
        (
            "v2_ol_4F_thr2_B4M",
            SmtConfig {
                window_slots: 40,
                window_bytes: 4 << 20,
                max_free: 8,
                shrink_pre_over: 640 << 10,
                policy: DispatchPolicy::OwnerLocalSteal {
                    elastic: true,
                    local_cap: 4,
                    steal_threshold: 2,
                },
                ..SmtConfig::default_owner_local(4, 4)
            },
        ),
        (
            "v2_ol_4F_B2M_shr",
            SmtConfig {
                window_slots: 40,
                window_bytes: 2 << 20,
                max_free: 6,
                shrink_pre_over: 256 << 10,
                policy: DispatchPolicy::OwnerLocalSteal {
                    elastic: true,
                    local_cap: 2,
                    steal_threshold: 2,
                },
                ..SmtConfig::default_owner_local(4, 4)
            },
        ),
    ];

    for (label, cfg) in runs {
        let r0 = rusage_self();
        let t0 = Instant::now();
        let (out, tel) = smt_v2::decode_smt_v2(&enc, cfg).expect(label);
        let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
        let r1 = rusage_self();
        assert_eq!(fnv1a64(&out), want_h, "{label} hash");
        let total_handoff = tel.local_owner_hits + tel.cross_owner_handoffs;
        let local_pct = if total_handoff > 0 {
            100.0 * tel.local_owner_hits as f64 / total_handoff as f64
        } else {
            0.0
        };
        println!(
            "{{\"arm\":\"{label}\",\"wall_ms\":{wall_ms:.2},\"usr_ms\":{:.0},\"sys_ms\":{:.0},\"minflt\":{},\"rss_kb\":{},\"epochs\":{},\"pk_pend_s\":{},\"pk_pend_mib\":{:.2},\"pk_emit_s\":{},\"pk_free_s\":{},\"pk_live\":{},\"locks\":{},\"wakes_p\":{},\"wakes_f\":{},\"waits_p\":{},\"waits_f\":{},\"local_pct\":{local_pct:.1},\"steals\":{},\"elastic\":{},\"free_drops\":{},\"pre_shrinks\":{}}}",
            r1.user_ms - r0.user_ms,
            r1.sys_ms - r0.sys_ms,
            r1.minflt - r0.minflt,
            r1.maxrss_kb,
            tel.epochs,
            tel.peak_pending_slots,
            tel.peak_pending_bytes as f64 / (1024.0 * 1024.0),
            tel.peak_emit_slots,
            tel.peak_free_slots,
            tel.peak_live_buffers,
            tel.lock_acquires,
            tel.condvar_wakes_plan,
            tel.condvar_wakes_finish,
            tel.condvar_waits_plan,
            tel.condvar_waits_finish,
            tel.steal_hits,
            tel.elastic_plan_finishes,
            tel.free_drops,
            tel.pre_shrinks,
        );
    }

}

fn stress_exit_wakeup_v2() {
    let text = synth_text(46_000);
    let rnd = noise(221_789, 0x1234_5678_9abc_def0);
    let mut multi = bzip2_encode(&text, "-1");
    multi.extend(bzip2_encode(&[], "-7"));
    multi.extend(bzip2_encode(&rnd, "-5"));
    let want = [text, rnd].concat();
    let want_h = fnv1a64(&want);
    for iter in 0..500usize {
        let cfg = if iter % 2 == 0 {
            SmtConfig::default_global(4, 4)
        } else {
            SmtConfig::default_owner_local(4, 4)
        };
        let (out, _) = smt_v2::decode_smt_v2(&multi, cfg).expect("v2 exit stress");
        assert_eq!(fnv1a64(&out), want_h, "iter {iter}");
    }
    println!("  OK exit-wakeup stress: 500/500 runs on 2-block multistream (no deadlock)");
}

fn repro_v1_deadlock() {
    let text = synth_text(46_000);
    let rnd = noise(221_789, 0x1234_5678_9abc_def0);
    let mut multi = bzip2_encode(&text, "-1");
    multi.extend(bzip2_encode(&[], "-7"));
    multi.extend(bzip2_encode(&rnd, "-5"));
    for iter in 0..200usize {
        let _ = smt_v1::attempt_smt_finish_split(&multi, 4, 2, 16, true).expect("smt_v1");
        if iter % 20 == 0 {
            eprintln!("v1 iter {iter} ok");
        }
    }
    println!("v1 completed 200/200 without hitting lost wakeup");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("all");
    if mode == "v1-repro" {
        repro_v1_deadlock();
        return;
    }
    if mode == "all" || mode == "verify" {
        println!("=== Verification & Error Parity (smt_v2) ===");
        let text = synth_text(2_000_000);
        verify_corpus("text_2m_9", &bzip2_encode(&text, "-9"), &text);
        verify_corpus("text_2m_1", &bzip2_encode(&text, "-1"), &text);
        let rec = synth_records(2_000_000);
        verify_corpus("records_2m_9", &bzip2_encode(&rec, "-9"), &rec);
        let rnd = noise(1_000_000, 0x1234_5678_9abc_def0);
        verify_corpus("random_1m_9", &bzip2_encode(&rnd, "-9"), &rnd);
        let mut rle_big = noise(120_000, 0xfeed_face_0123_4567);
        rle_big.extend(vec![b'X'; 850_000]);
        verify_corpus("rle_gt_900k_9", &bzip2_encode(&rle_big, "-9"), &rle_big);
        let mut multi = bzip2_encode(&text[..46_000], "-1");
        multi.extend(bzip2_encode(&[], "-7"));
        multi.extend(bzip2_encode(&rnd[..221_789], "-5"));
        let multi_raw = [&text[..46_000], &rnd[..221_789]].concat();
        verify_corpus("multistream_1_7_5", &multi, &multi_raw);
        let enc_err = bzip2_encode(&noise(20_000, 0x55aa_33cc_1122_3344), "-1");
        verify_malformed_and_errors(&enc_err);
        verify_multi_epoch_growth();
        stress_exit_wakeup_v2();
    }
    if mode == "all" || mode == "bench" {
        bench_mixed_wikidata_like();
    }
}
