mod bits;
mod block;
mod huff;

use crate::block::{scan_all_blocks, GatePolicy, ScanScratch, StageTimers};
use crate::huff::{CensusStats, DecodeVariant, SymBuf};
use std::path::Path;

#[derive(Clone, Copy, Debug)]
struct ArmSpec {
    name: &'static str,
    variant: DecodeVariant,
    gate: GatePolicy,
}

const ARMS: &[ArmSpec] = &[
    ArmSpec {
        name: "S0_stock",
        variant: DecodeVariant::Stock,
        gate: GatePolicy::STOCK,
    },
    ArmSpec {
        name: "G1_per_group_gate",
        variant: DecodeVariant::Stock,
        gate: GatePolicy::PER_GROUP_DEFAULT,
    },
    ArmSpec {
        name: "P1_spec4_7_10",
        variant: DecodeVariant::Spec4_7_10,
        gate: GatePolicy::STOCK,
    },
    ArmSpec {
        name: "P2_spec3_8_10",
        variant: DecodeVariant::Spec3_8_10,
        gate: GatePolicy::STOCK,
    },
    ArmSpec {
        name: "P3_spec_adaptive",
        variant: DecodeVariant::SpecAdaptive,
        gate: GatePolicy::STOCK,
    },
    ArmSpec {
        name: "P4_spec_3step",
        variant: DecodeVariant::Spec3Step,
        gate: GatePolicy::STOCK,
    },
    ArmSpec {
        name: "P5_combined",
        variant: DecodeVariant::SpecAdaptive,
        gate: GatePolicy::PER_GROUP_DEFAULT,
    },
];

fn thread_cpu_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        // Use std::time::Instant fallback? No, exact CLOCK_THREAD_CPUTIME_ID via syscall/FFI!
        // Keep main.rs zero-libc-dep? Actually libc is already in the dep graph or we can use
        // extern "C" clock_gettime(CLOCK_THREAD_CPUTIME_ID = 3) safely.
        #[repr(C)]
        struct Timespec {
            tv_sec: i64,
            tv_nsec: i64,
        }
        extern "C" {
            fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
        }
        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
        unsafe {
            clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
        }
        (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

fn vm_hwm_kib() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(num) = rest.split_whitespace().next() {
                    if let Ok(v) = num.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

fn fnv1a_block(h: &mut u64, bytes: &[u8], pos256: &[u32], end_bit: u64) {
    let mut x = *h;
    x ^= end_bit;
    x = x.wrapping_mul(0x100000001b3);
    x ^= bytes.len() as u64;
    x = x.wrapping_mul(0x100000001b3);
    // Hash sampled + full chunks quickly
    for chunk in bytes.chunks(8) {
        let mut buf = [0u8; 8];
        buf[..chunk.len()].copy_from_slice(chunk);
        x ^= u64::from_le_bytes(buf);
        x = x.wrapping_mul(0x100000001b3);
    }
    for &p in pos256 {
        x ^= (p as u64) | (1u64 << 40);
        x = x.wrapping_mul(0x100000001b3);
    }
    *h = x;
}

/// Split a multi-stream `.bz2` file at exact stream boundaries into two valid `.bz2` slices.
fn split_streams_half(data: &[u8]) -> (&[u8], &[u8], usize, usize) {
    let mut scratch = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut stream_ends: Vec<(usize, usize)> = Vec::new();
    let mut pos = 0usize;
    let mut total_blocks = 0usize;
    while pos < data.len() {
        let level = (data[pos + 3] - b'0') as u32;
        let mut br = bits::Bits::at(&data[pos + 4..], 0);
        let mut syms_local = std::mem::take(&mut syms);
        loop {
            match block::read_item(
                &mut br,
                level,
                syms_local,
                &mut scratch,
                DecodeVariant::Stock,
                GatePolicy::STOCK,
                None,
                None,
                None,
            ) {
                Ok(block::ScanItem::Block(b)) => {
                    total_blocks += 1;
                    syms_local = b.syms;
                }
                Ok(block::ScanItem::End(_, s)) => {
                    let used = (br.bit_pos() as usize).div_ceil(8);
                    pos += 4 + used;
                    stream_ends.push((pos, total_blocks));
                    syms = s;
                    break;
                }
                Err((k, _)) => panic!("split_streams_half failed: {k:?}"),
            }
        }
    }
    let half_idx = stream_ends.len() / 2;
    let (cut_byte, dev_blocks) = stream_ends[half_idx - 1];
    (
        &data[..cut_byte],
        &data[cut_byte..],
        dev_blocks,
        total_blocks - dev_blocks,
    )
}

fn run_census(dir: &Path) {
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "records.bz2",
        "random.bz2",
        "runs.bz2",
        "pattern.bz2",
        "onebyte.bz2",
    ];
    println!("=== CENSUS: len0 distribution, speculative hit rates, group_sel histogram, sub-stage timing ===");
    for name in corpora {
        let path = dir.join(name);
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("skipping missing {}", path.display());
            continue;
        };
        let mut scratch = ScanScratch::default();
        let mut syms = SymBuf::default();
        let mut cs = CensusStats::default();
        let mut ghist = Vec::new();
        let mut total_syms = 0u64;
        let blks = scan_all_blocks(
            &data,
            DecodeVariant::Stock,
            GatePolicy::STOCK,
            &mut scratch,
            &mut syms,
            None,
            Some(&mut cs),
            Some(&mut ghist),
            |_, b| {
                total_syms += b.syms.bytes.len() as u64;
            },
        )
        .unwrap();

        // Warm sub-stage breakdown for S0_stock and G1_per_group_gate
        let mut tm_s0 = StageTimers::default();
        let mut tm_g1 = StageTimers::default();
        let _ = scan_all_blocks(
            &data,
            DecodeVariant::Stock,
            GatePolicy::STOCK,
            &mut scratch,
            &mut syms,
            Some(&mut tm_s0),
            None,
            None,
            |_, _| {},
        )
        .unwrap();
        let _ = scan_all_blocks(
            &data,
            DecodeVariant::Stock,
            GatePolicy::PER_GROUP_DEFAULT,
            &mut scratch,
            &mut syms,
            Some(&mut tm_g1),
            None,
            None,
            |_, _| {},
        )
        .unwrap();

        println!("\n--- {name} ({blks} blocks, {total_syms} syms, {} B) ---", data.len());
        if cs.multi_lookups > 0 {
            let m = cs.multi_lookups as f64;
            print!("  multi_lookups={} | len0 hist(0=slow,1..10):", cs.multi_lookups);
            for l in 0..=10 {
                if cs.multi_len_hist[l] > 0 {
                    print!(" {l}:{:.1}%", 100.0 * cs.multi_len_hist[l] as f64 / m);
                }
            }
            println!();
            println!(
                "  multi spec-pair hit: {{8..10}}={:.2}%  {{7..10}}={:.2}%  {{6..9}}={:.2}%  | cnt(1/2/3): {:.1}%/{:.1}%/{:.1}%",
                100.0 * cs.spec_pair_hits_8_10 as f64 / m,
                100.0 * cs.spec_pair_hits_7_10 as f64 / m,
                100.0 * cs.spec_pair_hits_6_9 as f64 / m,
                100.0 * cs.multi_cnt_hist[1] as f64 / m,
                100.0 * cs.multi_cnt_hist[2] as f64 / m,
                100.0 * cs.multi_cnt_hist[3] as f64 / m,
            );
        }
        if cs.single_lookups > 0 {
            let s = cs.single_lookups as f64;
            print!("  single_lookups={} | len0 hist(0=slow,1..10):", cs.single_lookups);
            for l in 0..=10 {
                if cs.single_len_hist[l] > 0 {
                    print!(" {l}:{:.1}%", 100.0 * cs.single_len_hist[l] as f64 / s);
                }
            }
            println!();
            let q = cs.single_fixed8_quad_tries.max(1) as f64;
            println!(
                "  single fixed-8 quad hit: {:.2}% ({}/{})",
                100.0 * cs.single_fixed8_quad_hits as f64 / q,
                cs.single_fixed8_quad_hits,
                cs.single_fixed8_quad_tries,
            );
        }
        // Per-group selector usage buckets
        let mut b_lt8 = 0u64;
        let mut b_lt16 = 0u64;
        let mut b_lt64 = 0u64;
        let mut b_lt128 = 0u64;
        let mut b_ge128 = 0u64;
        for &gs in &ghist {
            if gs < 8 {
                b_lt8 += 1;
            } else if gs < 16 {
                b_lt16 += 1;
            } else if gs < 64 {
                b_lt64 += 1;
            } else if gs < 128 {
                b_lt128 += 1;
            } else {
                b_ge128 += 1;
            }
        }
        println!(
            "  group_sel buckets (n={}): <8:{b_lt8}  8..15:{b_lt16}  16..63:{b_lt64}  64..127:{b_lt128}  >=128:{b_ge128}",
            ghist.len()
        );
        let ms = |ns: u64| ns as f64 / 1e6;
        println!(
            "  S0 stages (ms): hdr={:.2} lens={:.2} build={:.2} (t={} p={} tr={} sub={}) dec={:.2}",
            ms(tm_s0.header_sel_ns),
            ms(tm_s0.code_lens_ns),
            ms(tm_s0.build_lut_ns),
            tm_s0.tables_built,
            tm_s0.tables_pairs,
            tm_s0.tables_triples,
            tm_s0.tables_sublut,
            ms(tm_s0.decode_run_ns),
        );
        println!(
            "  G1 stages (ms): hdr={:.2} lens={:.2} build={:.2} (t={} p={} tr={} sub={}) dec={:.2}",
            ms(tm_g1.header_sel_ns),
            ms(tm_g1.code_lens_ns),
            ms(tm_g1.build_lut_ns),
            tm_g1.tables_built,
            tm_g1.tables_pairs,
            tm_g1.tables_triples,
            tm_g1.tables_sublut,
            ms(tm_g1.decode_run_ns),
        );
    }
}

fn run_verify(dir: &Path) {
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "records.bz2",
        "random.bz2",
        "runs.bz2",
        "pattern.bz2",
        "onebyte.bz2",
    ];
    println!("=== RULE 0 VERIFICATION ===");
    let mut total_checks = 0usize;
    let mut total_syms = 0u64;

    for name in corpora {
        let path = dir.join(name);
        let data = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));

        // Ground truth from production `mibz2::block::read_item_with_scratch`
        let mut ref_hashes: Vec<(u64, usize)> = Vec::new();
        let mut pos = 0usize;
        let mut prod_sc = mibz2::block::ScanScratch::default();
        let mut prod_syms = Vec::new();
        while pos < data.len() {
            let level = (data[pos + 3] - b'0') as u32;
            let mut br = mibz2::bits::Bits::at(&data[pos + 4..], 0);
            loop {
                match mibz2::block::read_item_with_scratch(&mut br, level, prod_syms, &mut prod_sc)
                {
                    Ok(mibz2::block::Item::Block(b)) => {
                        let mut bytes = Vec::with_capacity(b.syms.len());
                        let mut pos256 = Vec::new();
                        for &s in &b.syms {
                            if s > 1 && s == b.eob {
                                break;
                            }
                            if s >= 256 {
                                pos256.push(bytes.len() as u32);
                                bytes.push(255);
                            } else {
                                bytes.push(s as u8);
                            }
                        }
                        let mut h = 0xcbf29ce484222325u64;
                        fnv1a_block(&mut h, &bytes, &pos256, br.bit_pos());
                        ref_hashes.push((h, bytes.len()));
                        prod_syms = b.syms;
                    }
                    Ok(mibz2::block::Item::End(_)) => {
                        let used = (br.bit_pos() as usize).div_ceil(8);
                        pos += 4 + used;
                        prod_syms = Vec::new();
                        break;
                    }
                    Err((k, _)) => panic!("production scan failed on {name}: {k:?}"),
                }
            }
        }

        // Check every arm matches production bit-for-bit on every block!
        let mut sc = ScanScratch::default();
        let mut syms = SymBuf::default();
        for arm in ARMS {
            let mut idx = 0usize;
            let blks = scan_all_blocks(
                &data,
                arm.variant,
                arm.gate,
                &mut sc,
                &mut syms,
                None,
                None,
                None,
                |bi, blk| {
                    let mut h = 0xcbf29ce484222325u64;
                    fnv1a_block(&mut h, &blk.syms.bytes, &blk.syms.pos256, blk.end_bit);
                    assert_eq!(
                        (h, blk.syms.bytes.len()),
                        ref_hashes[bi],
                        "MISMATCH corpus={name} arm={} block={bi}",
                        arm.name
                    );
                    total_syms += blk.syms.bytes.len() as u64;
                    idx += 1;
                },
            )
            .unwrap_or_else(|e| panic!("arm {} failed on {name}: {e:?}", arm.name));
            assert_eq!(blks, ref_hashes.len());
            assert_eq!(idx, ref_hashes.len());
            total_checks += blks;
        }
        println!(
            "  PASS {name}: {} blocks x {} arms = exact symbol+pos256+bit_pos parity with production mibz2",
            ref_hashes.len(),
            ARMS.len()
        );
    }

    // End-to-end decoded byte parity on wikidata.bz2 through `mibz2::decode_owned` for P5_combined!
    {
        let data = std::fs::read(dir.join("wikidata.bz2")).unwrap();
        let prod_out = mibz2::decode(&data).unwrap();
        let mut sc = ScanScratch::default();
        let mut syms = SymBuf::default();
        let mut dec_scratch = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
        let kernels = mibz2::Kernels::detect();
        let mut cand_out = Vec::with_capacity(prod_out.len());
        let mut block_buf = Vec::new();
        scan_all_blocks(
            &data,
            DecodeVariant::SpecAdaptive,
            GatePolicy::PER_GROUP_DEFAULT,
            &mut sc,
            &mut syms,
            None,
            None,
            None,
            |_, blk| {
                let s = mibz2::block::Symbols {
                    crc: blk.crc,
                    orig_ptr: blk.orig_ptr,
                    seq_to_unseq: blk.seq_to_unseq,
                    syms: blk.syms.to_u16_with_eob(blk.eob),
                    eob: blk.eob,
                    max_len: blk.max_len,
                };
                block_buf.clear();
                let crc = mibz2::decode_block(&s, kernels, &mut dec_scratch, &mut block_buf).unwrap();
                assert_eq!(crc, blk.crc);
                cand_out.extend_from_slice(&block_buf);
            },
        )
        .unwrap();
        assert_eq!(cand_out.len(), prod_out.len());
        assert_eq!(cand_out, prod_out);
        println!(
            "  PASS wikidata.bz2 end-to-end byte-exact + CRC parity ({} decoded bytes)",
            cand_out.len()
        );
    }

    // Malformed-input ErrorKind parity suite
    let valid_small = std::fs::read(dir.join("onebyte.bz2")).unwrap();
    let valid_text = std::fs::read(dir.join("text.bz2")).unwrap();
    let mut malformed: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("short_magic", b"BZ".to_vec()),
        ("bad_magic", b"BZh0hello".to_vec()),
        ("trunc_hdr", valid_small[..7].to_vec()),
        ("trunc_mid", valid_text[..valid_text.len() / 2].to_vec()),
        ("trunc_tail1", valid_small[..valid_small.len() - 1].to_vec()),
    ];
    // Bad block magic
    let mut bad_blk = valid_small.clone();
    bad_blk[4] ^= 0xff;
    malformed.push(("bad_block_magic", bad_blk));
    // Randomised bit set (bit 80 of block = byte 14 bit 7)
    let mut rand_bit = valid_small.clone();
    rand_bit[14] |= 0x80;
    malformed.push(("randomised", rand_bit));
    // Bad orig_ptr (set high bits to huge value)
    let mut bad_orig = valid_small.clone();
    bad_orig[14] = (bad_orig[14] & 0x80) | 0x7f;
    bad_orig[15] = 0xff;
    malformed.push(("bad_orig_ptr", bad_orig));
    // Trailing garbage
    let mut trailing = valid_small.clone();
    trailing.extend_from_slice(b"XXXX");
    malformed.push(("trailing_garbage", trailing));

    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    for (label, buf) in &malformed {
        let want = mibz2::decode(buf).unwrap_err().kind;
        for arm in ARMS {
            let got = scan_all_blocks(
                buf,
                arm.variant,
                arm.gate,
                &mut sc,
                &mut syms,
                None,
                None,
                None,
                |_, _| {},
            );
            // Note: scan_all_blocks doesn't check block/stream CRCs, only scan-stage errors
            match got {
                Err(k) => assert_eq!(
                    k, want,
                    "malformed parity mismatch on {label} arm={}",
                    arm.name
                ),
                Ok(_) => panic!("expected error {want:?} on {label} arm={}", arm.name),
            }
        }
    }
    println!(
        "  PASS malformed-input parity: {} fixtures x {} arms = 100% exact ErrorKind match",
        malformed.len(),
        ARMS.len()
    );
    println!("RULE 0 PASS: {total_checks} block-arm checks, {total_syms} symbols, 0 mismatches.");
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn order_ci95(sorted: &[f64]) -> (f64, f64) {
    let n = sorted.len();
    // Exact binomial order statistics for ~95% CI
    let (lo, hi) = match n {
        11 => (2, 8),
        9 => (1, 7),
        7 => (0, 6),
        _ => (0, n.saturating_sub(1)),
    };
    (sorted[lo.min(n - 1)], sorted[hi.min(n - 1)])
}

fn flush_cache(buf: &mut [u8]) {
    let mut acc = 0u64;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0] as u64);
    }
    std::hint::black_box(acc);
}

fn bench_slice(label: &str, data: &[u8], rounds: usize, cold: bool) {
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut flush_buf = if cold {
        vec![0u8; 32 * 1024 * 1024]
    } else {
        Vec::new()
    };

    // Warmup + verify identical symbol count
    let mut expected_syms = 0usize;
    for arm in ARMS {
        let mut s = 0usize;
        scan_all_blocks(
            data,
            arm.variant,
            arm.gate,
            &mut sc,
            &mut syms,
            None,
            None,
            None,
            |_, b| s += b.syms.bytes.len(),
        )
        .unwrap();
        if expected_syms == 0 {
            expected_syms = s;
        } else {
            assert_eq!(s, expected_syms);
        }
    }

    // Paired alternating rounds (forward on even rounds, reverse on odd rounds)
    let mut times_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); ARMS.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..ARMS.len()).collect()
        } else {
            (0..ARMS.len()).rev().collect()
        };
        for i in order {
            if cold {
                flush_cache(&mut flush_buf);
            }
            let arm = ARMS[i];
            let mut sum_syms = 0usize;
            let t0 = thread_cpu_ns();
            scan_all_blocks(
                data,
                arm.variant,
                arm.gate,
                &mut sc,
                &mut syms,
                None,
                None,
                None,
                |_, b| sum_syms += b.syms.bytes.len(),
            )
            .unwrap();
            let dt = (thread_cpu_ns() - t0) as f64 / 1e6;
            std::hint::black_box(sum_syms);
            times_ms[i].push(dt);
        }
    }

    println!(
        "\n=== {label} ({} B, {expected_syms} syms, n={rounds}, {}) ===",
        data.len(),
        if cold { "cold32m" } else { "warm" }
    );
    println!(
        "{:<20} {:>9} {:>9} {:>19} {:>7}",
        "Arm", "Med ms", "Ratio", "95% CI", "Wins"
    );
    let base_raw = &times_ms[0];
    let mut base_sorted = base_raw.clone();
    let base_med = median(&mut base_sorted);
    for (i, arm) in ARMS.iter().enumerate() {
        let mut s = times_ms[i].clone();
        let med = median(&mut s);
        if i == 0 {
            println!(
                "{:<20} {:>9.3} {:>9.4} {:>19} {:>7}",
                arm.name, med, 1.0, "[ref]", "-"
            );
            continue;
        }
        let mut ratios: Vec<f64> = times_ms[i]
            .iter()
            .zip(base_raw.iter())
            .map(|(a, b)| a / b)
            .collect();
        let wins = ratios.iter().filter(|&&x| x < 1.0).count();
        let r_med = median(&mut ratios);
        let (lo, hi) = order_ci95(&ratios);
        println!(
            "{:<20} {:>9.3} {:>9.4} [{:.4}, {:.4}] {:>4}/{:<2} (delta {:+.2} ms)",
            arm.name,
            med,
            r_med,
            lo,
            hi,
            wins,
            rounds,
            med - base_med,
        );
    }
    println!("  VmHWM: {} KiB", vm_hwm_kib());
}

fn run_bench(dir: &Path, rounds: usize, cold: bool, filter: Option<&str>) {
    let wiki = std::fs::read(dir.join("wikidata.bz2")).unwrap();
    let (wiki_dev, wiki_heldout, n_dev, n_held) = split_streams_half(&wiki);
    let targets: Vec<(String, Vec<u8>)> = vec![
        (format!("wikidata_dev ({n_dev} blks)"), wiki_dev.to_vec()),
        (
            format!("wikidata_heldout ({n_held} blks)"),
            wiki_heldout.to_vec(),
        ),
        ("wikidata_all (431 blks)".to_string(), wiki),
        (
            "text".to_string(),
            std::fs::read(dir.join("text.bz2")).unwrap(),
        ),
        (
            "records".to_string(),
            std::fs::read(dir.join("records.bz2")).unwrap(),
        ),
        (
            "random".to_string(),
            std::fs::read(dir.join("random.bz2")).unwrap(),
        ),
        (
            "runs".to_string(),
            std::fs::read(dir.join("runs.bz2")).unwrap(),
        ),
        (
            "pattern".to_string(),
            std::fs::read(dir.join("pattern.bz2")).unwrap(),
        ),
    ];
    for (name, bytes) in &targets {
        if let Some(f) = filter {
            if !name.contains(f) {
                continue;
            }
        }
        bench_slice(name, bytes, rounds, cold);
    }
}

fn run_callgrind(corpus_path: &Path, arm_name: &str) {
    let data = std::fs::read(corpus_path).unwrap();
    let arm = ARMS
        .iter()
        .find(|a| a.name == arm_name)
        .unwrap_or_else(|| panic!("unknown arm {arm_name}"));
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut total = 0usize;
    scan_all_blocks(
        &data,
        arm.variant,
        arm.gate,
        &mut sc,
        &mut syms,
        None,
        None,
        None,
        |_, b| total += b.syms.bytes.len(),
    )
    .unwrap();
    println!("callgrind {} {}: {} syms", corpus_path.display(), arm.name, total);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage:\n  {} census <corpora_dir>\n  {} verify <corpora_dir>\n  {} bench <corpora_dir> [--rounds N] [--cold] [--corpus NAME]\n  {} callgrind <corpus.bz2> <arm>",
            args[0], args[0], args[0], args[0]
        );
        std::process::exit(1);
    }
    match args[1].as_str() {
        "census" => run_census(Path::new(&args[2])),
        "verify" => run_verify(Path::new(&args[2])),
        "bench" => {
            let dir = Path::new(&args[2]);
            let mut rounds = 11usize;
            let mut cold = false;
            let mut filter: Option<String> = None;
            let mut i = 3;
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
                    "--corpus" => {
                        filter = Some(args[i + 1].clone());
                        i += 2;
                    }
                    other => panic!("unknown arg {other}"),
                }
            }
            run_bench(dir, rounds, cold, filter.as_deref());
        }
        "callgrind" => {
            run_callgrind(Path::new(&args[2]), &args[3]);
        }
        other => panic!("unknown subcommand {other}"),
    }
}
