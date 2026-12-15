mod bitpos_huff;
mod bits;
mod block;
mod finder;
mod huff;
mod pdep_huff;
mod twolane;

use crate::block::{
    scan_all_blocks, scan_all_blocks_bitpos, scan_all_blocks_pdep, GatePolicy, PdepScratch,
    PdepVariant, ScanScratch, StageTimers,
};
use crate::huff::{CensusStats, DecodeVariant, SymBuf};
use crate::pdep_huff::PdepCensus;
use crate::twolane::{
    assign_cand_levels, reconcile_receipts, run_2lane_cands, scan_all_blocks_2lane_paid,
    scan_all_blocks_2lane_unpaid, TwoLaneScratch,
};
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

#[derive(Clone, Copy, Debug)]
enum R2Arm {
    Stock,
    Pdep(PdepVariant),
}

const R2_ARMS: &[(&str, R2Arm)] = &[
    ("S0_stock", R2Arm::Stock),
    ("R1_pdep_k6_b10", R2Arm::Pdep(PdepVariant::B10K6)),
    ("R2_pdep_k6_b10_quad", R2Arm::Pdep(PdepVariant::B10K6Quad)),
    (
        "R3_pdep_k6_b11_adapt",
        R2Arm::Pdep(PdepVariant::B11AdaptQuad),
    ),
];

fn run_pdep_census(dir: &Path) {
    let corpora = ["wikidata.bz2", "text.bz2", "records.bz2", "random.bz2", "runs.bz2"];
    println!("=== ATTEMPT 2 PDEP-K6 CENSUS (lookup count, K=1..6 histogram, sub-stage ms) ===");
    let mut sc_s0 = ScanScratch::default();
    let mut sc_p = PdepScratch::default();
    let mut syms = SymBuf::default();
    for name in corpora {
        let path = dir.join(name);
        let data = std::fs::read(&path).unwrap();
        let mut cs10 = PdepCensus::default();
        let mut cs11 = PdepCensus::default();
        scan_all_blocks_pdep(
            &data,
            PdepVariant::B10K6,
            &mut sc_p,
            &mut syms,
            None,
            Some(&mut cs10),
            |_, _| {},
        )
        .unwrap();
        scan_all_blocks_pdep(
            &data,
            PdepVariant::B11AdaptQuad,
            &mut sc_p,
            &mut syms,
            None,
            Some(&mut cs11),
            |_, _| {},
        )
        .unwrap();
        let mut tm_s0 = StageTimers::default();
        let mut tm_10 = StageTimers::default();
        let mut tm_11 = StageTimers::default();
        scan_all_blocks(
            &data,
            DecodeVariant::Stock,
            GatePolicy::STOCK,
            &mut sc_s0,
            &mut syms,
            Some(&mut tm_s0),
            None,
            None,
            |_, _| {},
        )
        .unwrap();
        scan_all_blocks_pdep(
            &data,
            PdepVariant::B10K6Quad,
            &mut sc_p,
            &mut syms,
            Some(&mut tm_10),
            None,
            |_, _| {},
        )
        .unwrap();
        scan_all_blocks_pdep(
            &data,
            PdepVariant::B11AdaptQuad,
            &mut sc_p,
            &mut syms,
            Some(&mut tm_11),
            None,
            |_, _| {},
        )
        .unwrap();
        let ms = |ns: u64| ns as f64 / 1e6;
        println!("\n--- {name} ---");
        for (tag, cs) in [("B10-K6", &cs10), ("B11-adapt-K6", &cs11)] {
            let l = cs.lookups.max(1) as f64;
            print!(
                "  {tag:<12}: lookups={:>9} ({:.3} sym/lk) | cnt(0..6):",
                cs.lookups,
                cs.syms as f64 / l
            );
            for k in 0..=6 {
                if cs.cnt_hist[k] > 0 {
                    print!(" {k}:{:.1}%", 100.0 * cs.cnt_hist[k] as f64 / l);
                }
            }
            println!();
        }
        println!(
            "  S0  build={:.2} ms  dec={:.2} ms",
            ms(tm_s0.build_lut_ns),
            ms(tm_s0.decode_run_ns)
        );
        println!(
            "  R2  build={:.2} ms  dec={:.2} ms",
            ms(tm_10.build_lut_ns),
            ms(tm_10.decode_run_ns)
        );
        println!(
            "  R3  build={:.2} ms  dec={:.2} ms",
            ms(tm_11.build_lut_ns),
            ms(tm_11.decode_run_ns)
        );
    }
}

fn run_verify_r2(dir: &Path) {
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "records.bz2",
        "random.bz2",
        "runs.bz2",
        "pattern.bz2",
        "onebyte.bz2",
    ];
    println!("=== RULE 0 VERIFICATION (ATTEMPT 2: PDEP-K6 + QUAD) ===");
    let mut sc_s0 = ScanScratch::default();
    let mut sc_p = PdepScratch::default();
    let mut syms = SymBuf::default();
    let mut total_checks = 0usize;
    let mut total_syms = 0u64;

    for name in corpora {
        let data = std::fs::read(dir.join(name)).unwrap();
        let mut ref_hashes: Vec<(u64, usize)> = Vec::new();
        scan_all_blocks(
            &data,
            DecodeVariant::Stock,
            GatePolicy::STOCK,
            &mut sc_s0,
            &mut syms,
            None,
            None,
            None,
            |_, blk| {
                let mut h = 0xcbf29ce484222325u64;
                fnv1a_block(&mut h, &blk.syms.bytes, &blk.syms.pos256, blk.end_bit);
                ref_hashes.push((h, blk.syms.bytes.len()));
            },
        )
        .unwrap();

        for &(aname, arm) in &R2_ARMS[1..] {
            let R2Arm::Pdep(v) = arm else { continue };
            let mut idx = 0usize;
            let blks = scan_all_blocks_pdep(&data, v, &mut sc_p, &mut syms, None, None, |bi, blk| {
                let mut h = 0xcbf29ce484222325u64;
                fnv1a_block(&mut h, &blk.syms.bytes, &blk.syms.pos256, blk.end_bit);
                assert_eq!(
                    (h, blk.syms.bytes.len()),
                    ref_hashes[bi],
                    "R2 MISMATCH corpus={name} arm={aname} block={bi}"
                );
                total_syms += blk.syms.bytes.len() as u64;
                idx += 1;
            })
            .unwrap_or_else(|e| panic!("arm {aname} failed on {name}: {e:?}"));
            assert_eq!(blks, ref_hashes.len());
            assert_eq!(idx, ref_hashes.len());
            total_checks += blks;
        }
        println!(
            "  PASS {name}: {} blocks x 3 PDEP arms = exact symbol+pos256+bit_pos parity",
            ref_hashes.len()
        );
    }

    // Full end-to-end Wikidata byte-exact + CRC parity for R3_pdep_k6_b11_adapt
    {
        let data = std::fs::read(dir.join("wikidata.bz2")).unwrap();
        let prod_out = mibz2::decode(&data).unwrap();
        let mut dec_scratch = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
        let kernels = mibz2::Kernels::detect();
        let mut cand_out = Vec::with_capacity(prod_out.len());
        let mut block_buf = Vec::new();
        scan_all_blocks_pdep(
            &data,
            PdepVariant::B11AdaptQuad,
            &mut sc_p,
            &mut syms,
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
        assert_eq!(cand_out, prod_out);
        println!(
            "  PASS wikidata.bz2 end-to-end byte-exact + CRC parity ({} decoded bytes)",
            cand_out.len()
        );
    }

    // Malformed-input ErrorKind parity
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
    let mut bad_blk = valid_small.clone();
    bad_blk[4] ^= 0xff;
    malformed.push(("bad_block_magic", bad_blk));
    let mut rand_bit = valid_small.clone();
    rand_bit[14] |= 0x80;
    malformed.push(("randomised", rand_bit));
    let mut bad_orig = valid_small.clone();
    bad_orig[14] = (bad_orig[14] & 0x80) | 0x7f;
    bad_orig[15] = 0xff;
    malformed.push(("bad_orig_ptr", bad_orig));
    let mut trailing = valid_small.clone();
    trailing.extend_from_slice(b"XXXX");
    malformed.push(("trailing_garbage", trailing));

    for (label, buf) in &malformed {
        let want = mibz2::decode(buf).unwrap_err().kind;
        for &(aname, arm) in &R2_ARMS[1..] {
            let R2Arm::Pdep(v) = arm else { continue };
            let got = scan_all_blocks_pdep(buf, v, &mut sc_p, &mut syms, None, None, |_, _| {});
            match got {
                Err(k) => assert_eq!(k, want, "R2 malformed mismatch {label} arm={aname}"),
                Ok(_) => panic!("expected {want:?} on {label} arm={aname}"),
            }
        }
    }
    println!(
        "  PASS malformed-input parity: {} fixtures x 3 PDEP arms",
        malformed.len()
    );
    println!("RULE 0 R2 PASS: {total_checks} block-arm checks, {total_syms} symbols, 0 mismatches.");
}

fn bench_slice_r2(label: &str, data: &[u8], rounds: usize, cold: bool) {
    let mut sc_s0 = ScanScratch::default();
    let mut sc_p = PdepScratch::default();
    let mut syms = SymBuf::default();
    let mut flush_buf = if cold {
        vec![0u8; 32 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let mut expected_syms = 0usize;
    for &(_, arm) in R2_ARMS {
        let mut s = 0usize;
        match arm {
            R2Arm::Stock => {
                scan_all_blocks(
                    data,
                    DecodeVariant::Stock,
                    GatePolicy::STOCK,
                    &mut sc_s0,
                    &mut syms,
                    None,
                    None,
                    None,
                    |_, b| s += b.syms.bytes.len(),
                )
                .unwrap();
            }
            R2Arm::Pdep(v) => {
                scan_all_blocks_pdep(data, v, &mut sc_p, &mut syms, None, None, |_, b| {
                    s += b.syms.bytes.len()
                })
                .unwrap();
            }
        }
        if expected_syms == 0 {
            expected_syms = s;
        } else {
            assert_eq!(s, expected_syms);
        }
    }

    let mut times_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); R2_ARMS.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..R2_ARMS.len()).collect()
        } else {
            (0..R2_ARMS.len()).rev().collect()
        };
        for i in order {
            if cold {
                flush_cache(&mut flush_buf);
            }
            let (_, arm) = R2_ARMS[i];
            let mut sum_syms = 0usize;
            let t0 = thread_cpu_ns();
            match arm {
                R2Arm::Stock => {
                    scan_all_blocks(
                        data,
                        DecodeVariant::Stock,
                        GatePolicy::STOCK,
                        &mut sc_s0,
                        &mut syms,
                        None,
                        None,
                        None,
                        |_, b| sum_syms += b.syms.bytes.len(),
                    )
                    .unwrap();
                }
                R2Arm::Pdep(v) => {
                    scan_all_blocks_pdep(data, v, &mut sc_p, &mut syms, None, None, |_, b| {
                        sum_syms += b.syms.bytes.len()
                    })
                    .unwrap();
                }
            }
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
        "{:<22} {:>9} {:>9} {:>19} {:>7}",
        "Arm", "Med ms", "Ratio", "95% CI", "Wins"
    );
    let base_raw = &times_ms[0];
    let mut base_sorted = base_raw.clone();
    let base_med = median(&mut base_sorted);
    for (i, &(name, _)) in R2_ARMS.iter().enumerate() {
        let mut s = times_ms[i].clone();
        let med = median(&mut s);
        if i == 0 {
            println!(
                "{:<22} {:>9.3} {:>9.4} {:>19} {:>7}",
                name, med, 1.0, "[ref]", "-"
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
            "{:<22} {:>9.3} {:>9.4} [{:.4}, {:.4}] {:>4}/{:<2} (delta {:+.2} ms)",
            name,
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

fn run_bench_r2(dir: &Path, rounds: usize, cold: bool, filter: Option<&str>) {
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
        bench_slice_r2(name, bytes, rounds, cold);
    }
}

fn run_callgrind_r2(corpus_path: &Path, arm_name: &str) {
    let data = std::fs::read(corpus_path).unwrap();
    let &(_, arm) = R2_ARMS
        .iter()
        .find(|&&(n, _)| n == arm_name)
        .unwrap_or_else(|| panic!("unknown R2 arm {arm_name}"));
    let mut syms = SymBuf::default();
    let mut total = 0usize;
    match arm {
        R2Arm::Stock => {
            let mut sc = ScanScratch::default();
            scan_all_blocks(
                &data,
                DecodeVariant::Stock,
                GatePolicy::STOCK,
                &mut sc,
                &mut syms,
                None,
                None,
                None,
                |_, b| total += b.syms.bytes.len(),
            )
            .unwrap();
        }
        R2Arm::Pdep(v) => {
            let mut sc = PdepScratch::default();
            scan_all_blocks_pdep(&data, v, &mut sc, &mut syms, None, None, |_, b| {
                total += b.syms.bytes.len()
            })
            .unwrap();
        }
    }
    println!("callgrind-r2 {} {}: {} syms", corpus_path.display(), arm_name, total);
}

use crate::bitpos_huff::DirectEngineMode;

#[derive(Clone, Copy, Debug)]
enum R3Arm {
    Stock,
    Bitpos {
        mode: DirectEngineMode,
        gate: GatePolicy,
        use_quad: bool,
    },
}

const R3_ARMS: &[(&str, R3Arm)] = &[
    ("S0_stock", R3Arm::Stock),
    (
        "D2_bitpos4_quad",
        R3Arm::Bitpos {
            mode: DirectEngineMode::Bitpos4Step,
            gate: GatePolicy::STOCK,
            use_quad: true,
        },
    ),
    (
        "D4_bitpos3_quad",
        R3Arm::Bitpos {
            mode: DirectEngineMode::Bitpos3Step,
            gate: GatePolicy::STOCK,
            use_quad: true,
        },
    ),
    (
        "D5_reg_direct_quad",
        R3Arm::Bitpos {
            mode: DirectEngineMode::RegDirect,
            gate: GatePolicy::STOCK,
            use_quad: true,
        },
    ),
    (
        "D6_reg_direct_gated",
        R3Arm::Bitpos {
            mode: DirectEngineMode::RegDirect,
            gate: GatePolicy::PER_GROUP_DEFAULT,
            use_quad: true,
        },
    ),
];

fn run_verify_r3(dir: &Path) {
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "records.bz2",
        "random.bz2",
        "runs.bz2",
        "pattern.bz2",
        "onebyte.bz2",
    ];
    println!("=== RULE 0 VERIFICATION (ATTEMPT 3: DIRECT-WRITE BITPOS PIPELINED) ===");
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut total_checks = 0usize;
    let mut total_syms = 0u64;

    for name in corpora {
        let data = std::fs::read(dir.join(name)).unwrap();
        let mut ref_hashes: Vec<(u64, usize)> = Vec::new();
        scan_all_blocks(
            &data,
            DecodeVariant::Stock,
            GatePolicy::STOCK,
            &mut sc,
            &mut syms,
            None,
            None,
            None,
            |_, blk| {
                let mut h = 0xcbf29ce484222325u64;
                fnv1a_block(&mut h, &blk.syms.bytes, &blk.syms.pos256, blk.end_bit);
                ref_hashes.push((h, blk.syms.bytes.len()));
            },
        )
        .unwrap();

        for &(aname, arm) in &R3_ARMS[1..] {
            let R3Arm::Bitpos { mode, gate, use_quad } = arm else {
                continue;
            };
            let mut idx = 0usize;
            let blks = scan_all_blocks_bitpos(
                &data,
                mode,
                gate,
                use_quad,
                &mut sc,
                &mut syms,
                |bi, blk, sym_len| {
                    let mut h = 0xcbf29ce484222325u64;
                    fnv1a_block(&mut h, &blk.syms.bytes[..sym_len], &blk.syms.pos256, blk.end_bit);
                    assert_eq!(
                        (h, sym_len),
                        ref_hashes[bi],
                        "R3 MISMATCH corpus={name} arm={aname} block={bi}"
                    );
                    total_syms += sym_len as u64;
                    idx += 1;
                },
            )
            .unwrap_or_else(|e| panic!("arm {aname} failed on {name}: {e:?}"));
            assert_eq!(blks, ref_hashes.len());
            assert_eq!(idx, ref_hashes.len());
            total_checks += blks;
        }
        println!(
            "  PASS {name}: {} blocks x {} direct arms = exact symbol+pos256+bit_pos parity",
            ref_hashes.len(),
            R3_ARMS.len() - 1
        );
    }

    // End-to-end byte-exact + CRC parity on wikidata.bz2
    {
        let data = std::fs::read(dir.join("wikidata.bz2")).unwrap();
        let prod_out = mibz2::decode(&data).unwrap();
        let mut dec_scratch = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
        let kernels = mibz2::Kernels::detect();
        let mut cand_out = Vec::with_capacity(prod_out.len());
        let mut block_buf = Vec::new();
        scan_all_blocks_bitpos(
            &data,
            DirectEngineMode::RegDirect,
            GatePolicy::PER_GROUP_DEFAULT,
            true,
            &mut sc,
            &mut syms,
            |_, blk, sym_len| {
                let mut u16s: Vec<u16> = blk.syms.bytes[..sym_len].iter().map(|&b| b as u16).collect();
                for &p in &blk.syms.pos256 {
                    u16s[p as usize] = 256;
                }
                u16s.push(blk.eob);
                let s = mibz2::block::Symbols {
                    crc: blk.crc,
                    orig_ptr: blk.orig_ptr,
                    seq_to_unseq: blk.seq_to_unseq,
                    syms: u16s,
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
        assert_eq!(cand_out, prod_out);
        println!(
            "  PASS wikidata.bz2 end-to-end byte-exact + CRC parity ({} decoded bytes)",
            cand_out.len()
        );
    }

    // Malformed-input ErrorKind parity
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
    let mut bad_blk = valid_small.clone();
    bad_blk[4] ^= 0xff;
    malformed.push(("bad_block_magic", bad_blk));
    let mut rand_bit = valid_small.clone();
    rand_bit[14] |= 0x80;
    malformed.push(("randomised", rand_bit));
    let mut bad_orig = valid_small.clone();
    bad_orig[14] = (bad_orig[14] & 0x80) | 0x7f;
    bad_orig[15] = 0xff;
    malformed.push(("bad_orig_ptr", bad_orig));
    let mut trailing = valid_small.clone();
    trailing.extend_from_slice(b"XXXX");
    malformed.push(("trailing_garbage", trailing));

    for (label, buf) in &malformed {
        let want = mibz2::decode(buf).unwrap_err().kind;
        for &(aname, arm) in &R3_ARMS[1..] {
            let R3Arm::Bitpos { mode, gate, use_quad } = arm else {
                continue;
            };
            let got = scan_all_blocks_bitpos(buf, mode, gate, use_quad, &mut sc, &mut syms, |_, _, _| {});
            match got {
                Err(k) => assert_eq!(k, want, "R3 malformed mismatch {label} arm={aname}"),
                Ok(_) => panic!("expected {want:?} on {label} arm={aname}"),
            }
        }
    }
    println!(
        "  PASS malformed-input parity: {} fixtures x {} direct arms",
        malformed.len(),
        R3_ARMS.len() - 1
    );
    println!("RULE 0 R3 PASS: {total_checks} block-arm checks, {total_syms} symbols, 0 mismatches.");
}

fn bench_slice_r3(label: &str, data: &[u8], rounds: usize, cold: bool) {
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut flush_buf = if cold {
        vec![0u8; 32 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let mut expected_syms = 0usize;
    for &(_, arm) in R3_ARMS {
        let mut s = 0usize;
        match arm {
            R3Arm::Stock => {
                scan_all_blocks(
                    data,
                    DecodeVariant::Stock,
                    GatePolicy::STOCK,
                    &mut sc,
                    &mut syms,
                    None,
                    None,
                    None,
                    |_, b| s += b.syms.bytes.len(),
                )
                .unwrap();
            }
            R3Arm::Bitpos { mode, gate, use_quad } => {
                scan_all_blocks_bitpos(data, mode, gate, use_quad, &mut sc, &mut syms, |_, _, len| {
                    s += len
                })
                .unwrap();
            }
        }
        if expected_syms == 0 {
            expected_syms = s;
        } else {
            assert_eq!(s, expected_syms);
        }
    }

    let mut times_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); R3_ARMS.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..R3_ARMS.len()).collect()
        } else {
            (0..R3_ARMS.len()).rev().collect()
        };
        for i in order {
            if cold {
                flush_cache(&mut flush_buf);
            }
            let (_, arm) = R3_ARMS[i];
            let mut sum_syms = 0usize;
            let t0 = thread_cpu_ns();
            match arm {
                R3Arm::Stock => {
                    scan_all_blocks(
                        data,
                        DecodeVariant::Stock,
                        GatePolicy::STOCK,
                        &mut sc,
                        &mut syms,
                        None,
                        None,
                        None,
                        |_, b| sum_syms += b.syms.bytes.len(),
                    )
                    .unwrap();
                }
                R3Arm::Bitpos { mode, gate, use_quad } => {
                    scan_all_blocks_bitpos(data, mode, gate, use_quad, &mut sc, &mut syms, |_, _, len| {
                        sum_syms += len
                    })
                    .unwrap();
                }
            }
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
        "{:<24} {:>9} {:>9} {:>19} {:>7}",
        "Arm", "Med ms", "Ratio", "95% CI", "Wins"
    );
    let base_raw = &times_ms[0];
    let mut base_sorted = base_raw.clone();
    let base_med = median(&mut base_sorted);
    for (i, &(name, _)) in R3_ARMS.iter().enumerate() {
        let mut s = times_ms[i].clone();
        let med = median(&mut s);
        if i == 0 {
            println!(
                "{:<24} {:>9.3} {:>9.4} {:>19} {:>7}",
                name, med, 1.0, "[ref]", "-"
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
            "{:<24} {:>9.3} {:>9.4} [{:.4}, {:.4}] {:>4}/{:<2} (delta {:+.2} ms)",
            name,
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

fn run_bench_r3(dir: &Path, rounds: usize, cold: bool, filter: Option<&str>) {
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
        bench_slice_r3(name, bytes, rounds, cold);
    }
}

fn run_callgrind_r3(corpus_path: &Path, arm_name: &str) {
    let data = std::fs::read(corpus_path).unwrap();
    let &(_, arm) = R3_ARMS
        .iter()
        .find(|&&(n, _)| n == arm_name)
        .unwrap_or_else(|| panic!("unknown R3 arm {arm_name}"));
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut total = 0usize;
    match arm {
        R3Arm::Stock => {
            scan_all_blocks(
                &data,
                DecodeVariant::Stock,
                GatePolicy::STOCK,
                &mut sc,
                &mut syms,
                None,
                None,
                None,
                |_, b| total += b.syms.bytes.len(),
            )
            .unwrap();
        }
        R3Arm::Bitpos { mode, gate, use_quad } => {
            scan_all_blocks_bitpos(&data, mode, gate, use_quad, &mut sc, &mut syms, |_, _, len| {
                total += len
            })
            .unwrap();
        }
    }
    println!("callgrind-r3 {} {}: {} syms", corpus_path.display(), arm_name, total);
}

#[derive(Clone, Copy, Debug)]
enum R4Arm {
    Stock,
    Direct1Lane {
        mode: crate::bitpos_huff::DirectEngineMode,
        gate: GatePolicy,
        use_quad: bool,
    },
    Direct2LaneUnpaid {
        use_quad: bool,
    },
    Direct2LanePaid {
        use_quad: bool,
    },
}

const R4_ARMS: &[(&str, R4Arm)] = &[
    ("S0_stock", R4Arm::Stock),
    (
        "D7_direct_1lane",
        R4Arm::Direct1Lane {
            mode: crate::bitpos_huff::DirectEngineMode::BlockScoped1Lane,
            gate: GatePolicy::STOCK,
            use_quad: true,
        },
    ),
    (
        "D11_adaptive_1lane",
        R4Arm::Direct1Lane {
            mode: crate::bitpos_huff::DirectEngineMode::Adaptive1Lane,
            gate: GatePolicy::STOCK,
            use_quad: true,
        },
    ),
    (
        "D11g_adaptive_1lane_g",
        R4Arm::Direct1Lane {
            mode: crate::bitpos_huff::DirectEngineMode::Adaptive1Lane,
            gate: GatePolicy::PER_GROUP_DEFAULT,
            use_quad: true,
        },
    ),
    (
        "D8_direct_2lane_unp",
        R4Arm::Direct2LaneUnpaid { use_quad: false },
    ),
    (
        "D9_direct_2lane_paid",
        R4Arm::Direct2LanePaid { use_quad: false },
    ),
];

fn collect_exact_cands(data: &[u8]) -> Vec<(u64, u32)> {
    let mut tw = TwoLaneScratch::default();
    crate::finder::find_avx2_5n_64b(data, &mut tw.cand_bits);
    assign_cand_levels(data, &tw.cand_bits, &mut tw.cands);
    run_2lane_cands(
        data,
        &tw.cands,
        false,
        &mut tw.lane_a,
        &mut tw.lane_b,
        &mut tw.receipts,
        |_, _, _, _, _| {},
    );
    reconcile_receipts(data, &tw.cand_bits, &tw.receipts).unwrap();
    let mut out = Vec::new();
    let mut bit = 0u64;
    let mut ci = 0usize;
    loop {
        let at = (bit / 8) as usize;
        if at == data.len() {
            break;
        }
        let level = (data[at + 3] - b'0') as u32;
        bit += 32;
        loop {
            match crate::finder::read48(data, bit) {
                Some(crate::finder::END_MAGIC) => {
                    bit = (bit + 48 + 32).div_ceil(8) * 8;
                    break;
                }
                Some(crate::finder::BLOCK_MAGIC) => {
                    while tw.cand_bits[ci] < bit {
                        ci += 1;
                    }
                    out.push((bit, level));
                    bit = tw.receipts[ci].end_bit;
                    ci += 1;
                }
                _ => panic!("unexpected magic in collect_exact_cands"),
            }
        }
    }
    out
}

fn run_verify_r4(dir: &Path) {
    println!("=== RULE 0 VERIFICATION (ATTEMPT 4: DIRECT 1-LANE & 2-LANE QUAD ENGINE) ===");
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "records.bz2",
        "random.bz2",
        "runs.bz2",
        "pattern.bz2",
        "onebyte.bz2",
    ];
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut tw = TwoLaneScratch::default();
    let mut total_checks = 0usize;
    let mut total_syms = 0usize;

    for name in corpora {
        let data = std::fs::read(dir.join(name)).unwrap();
        let mut ref_blocks: Vec<(Vec<u8>, Vec<u32>, u64)> = Vec::new();
        scan_all_blocks(
            &data,
            DecodeVariant::Stock,
            GatePolicy::STOCK,
            &mut sc,
            &mut syms,
            None,
            None,
            None,
            |_, b| {
                ref_blocks.push((b.syms.bytes.clone(), b.syms.pos256.clone(), b.end_bit));
            },
        )
        .unwrap();

        // 1. D7_direct_1lane & D11g_adaptive_1lane_g
        for (mode, gate) in [
            (
                crate::bitpos_huff::DirectEngineMode::BlockScoped1Lane,
                GatePolicy::STOCK,
            ),
            (
                crate::bitpos_huff::DirectEngineMode::Adaptive1Lane,
                GatePolicy::PER_GROUP_DEFAULT,
            ),
        ] {
            let mut idx = 0usize;
            scan_all_blocks_bitpos(
                &data,
                mode,
                gate,
                true,
                &mut sc,
                &mut syms,
                |_, blk, sym_len| {
                    let (rb, rp, re) = &ref_blocks[idx];
                    assert_eq!(&blk.syms.bytes[..sym_len], rb.as_slice(), "1L({mode:?}) bytes {name} blk {idx}");
                    assert_eq!(&blk.syms.pos256, rp, "1L({mode:?}) pos256 {name} blk {idx}");
                    assert_eq!(blk.end_bit, *re, "1L({mode:?}) end_bit {name} blk {idx}");
                    total_checks += 1;
                    total_syms += sym_len;
                    idx += 1;
                },
            )
            .unwrap();
            assert_eq!(idx, ref_blocks.len());
        }

        // 2. D8/D9/D10 2-lane exact symbol-by-symbol + pos256 + end_bit + bit-chain reconciliation
        for use_quad in [false, true] {
            crate::finder::find_avx2_5n_64b(&data, &mut tw.cand_bits);
            assign_cand_levels(&data, &tw.cand_bits, &mut tw.cands);
            let mut decoded: Vec<Option<(Vec<u8>, Vec<u32>, u64)>> = vec![None; tw.cands.len()];
            run_2lane_cands(
                &data,
                &tw.cands,
                use_quad,
                &mut tw.lane_a,
                &mut tw.lane_b,
                &mut tw.receipts,
                |ci, _meta, bytes, pos256, end_bit| {
                    decoded[ci] = Some((bytes.to_vec(), pos256.to_vec(), end_bit));
                },
            );
            let (n_blk, n_sym, _) = reconcile_receipts(&data, &tw.cand_bits, &tw.receipts)
                .unwrap_or_else(|_| panic!("reconcile failed on {name} use_quad={use_quad}"));
            assert_eq!(n_blk, ref_blocks.len());

            // Walk reconciled chain and check every single block symbol-for-symbol!
            let mut bit = 0u64;
            let mut ci = 0usize;
            let mut bi = 0usize;
            loop {
                let at = (bit / 8) as usize;
                if at == data.len() {
                    break;
                }
                let stream_base = bit + 32;
                bit = stream_base;
                loop {
                    match crate::finder::read48(&data, bit) {
                        Some(crate::finder::END_MAGIC) => {
                            bit = (bit + 48 + 32).div_ceil(8) * 8;
                            break;
                        }
                        Some(crate::finder::BLOCK_MAGIC) => {
                            while tw.cand_bits[ci] < bit {
                                ci += 1;
                            }
                            assert_eq!(tw.cand_bits[ci], bit);
                            let (got_b, got_p, got_e) = decoded[ci].as_ref().unwrap();
                            let (rb, rp, re) = &ref_blocks[bi];
                            assert_eq!(got_b, rb, "2lane(q={use_quad}) bytes {name} blk {bi}");
                            assert_eq!(got_p, rp, "2lane(q={use_quad}) pos256 {name} blk {bi}");
                            assert_eq!(
                                *got_e,
                                stream_base + *re,
                                "2lane(q={use_quad}) end_bit {name} blk {bi}"
                            );
                            bit = *got_e;
                            total_checks += 1;
                            total_syms += got_b.len();
                            ci += 1;
                            bi += 1;
                        }
                        _ => panic!("bad magic during verify walk"),
                    }
                }
            }
            assert_eq!(bi, ref_blocks.len());
            assert_eq!(n_sym, ref_blocks.iter().map(|x| x.0.len()).sum::<usize>());
        }
        println!(
            "  PASS {name}: {} blocks x 3 arms (D7, D9, D10) = exact symbol+pos256+bit_pos+reconcile parity",
            ref_blocks.len()
        );
    }

    // End-to-end wikidata byte-exact + CRC parity for D7 AND D10
    {
        let wiki = std::fs::read(dir.join("wikidata.bz2")).unwrap();
        let prod_out = mibz2::decode(&wiki).unwrap();
        let kernels = mibz2::Kernels::detect();
        let mut dec_scratch = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
        let mut block_buf = Vec::new();

        // D7 end-to-end
        let mut d7_out = Vec::with_capacity(prod_out.len());
        scan_all_blocks_bitpos(
            &wiki,
            crate::bitpos_huff::DirectEngineMode::BlockScoped1Lane,
            GatePolicy::STOCK,
            true,
            &mut sc,
            &mut syms,
            |_, blk, sym_len| {
                let mut u16s: Vec<u16> = blk.syms.bytes[..sym_len].iter().map(|&b| b as u16).collect();
                for &p in &blk.syms.pos256 {
                    u16s[p as usize] = 256;
                }
                u16s.push(blk.eob);
                let s = mibz2::block::Symbols {
                    crc: blk.crc,
                    orig_ptr: blk.orig_ptr,
                    seq_to_unseq: blk.seq_to_unseq,
                    syms: u16s,
                    eob: blk.eob,
                    max_len: blk.max_len,
                };
                block_buf.clear();
                let crc = mibz2::decode_block::<mibz2::bwt::OpenCells>(
                    &s,
                    kernels,
                    &mut dec_scratch,
                    &mut block_buf,
                )
                .unwrap();
                assert_eq!(crc, blk.crc);
                d7_out.extend_from_slice(&block_buf);
            },
        )
        .unwrap();
        assert_eq!(d7_out, prod_out);

        // D10 end-to-end
        crate::finder::find_avx2_5n_64b(&wiki, &mut tw.cand_bits);
        assign_cand_levels(&wiki, &tw.cand_bits, &mut tw.cands);
        let mut dec_blocks: Vec<Option<(crate::twolane::BlockMeta, Vec<u8>, Vec<u32>)>> =
            vec![None; tw.cands.len()];
        run_2lane_cands(
            &wiki,
            &tw.cands,
            true,
            &mut tw.lane_a,
            &mut tw.lane_b,
            &mut tw.receipts,
            |ci, meta, bytes, pos256, _| {
                dec_blocks[ci] = Some((*meta, bytes.to_vec(), pos256.to_vec()));
            },
        );
        reconcile_receipts(&wiki, &tw.cand_bits, &tw.receipts).unwrap();
        let mut d10_out = Vec::with_capacity(prod_out.len());
        let mut bit = 0u64;
        let mut ci = 0usize;
        loop {
            let at = (bit / 8) as usize;
            if at == wiki.len() {
                break;
            }
            bit += 32;
            loop {
                match crate::finder::read48(&wiki, bit) {
                    Some(crate::finder::END_MAGIC) => {
                        bit = (bit + 48 + 32).div_ceil(8) * 8;
                        break;
                    }
                    Some(crate::finder::BLOCK_MAGIC) => {
                        while tw.cand_bits[ci] < bit {
                            ci += 1;
                        }
                        let (meta, bytes, pos256) = dec_blocks[ci].as_ref().unwrap();
                        let mut u16s: Vec<u16> = bytes.iter().map(|&b| b as u16).collect();
                        for &p in pos256 {
                            u16s[p as usize] = 256;
                        }
                        u16s.push(meta.eob);
                        let s = mibz2::block::Symbols {
                            crc: meta.crc,
                            orig_ptr: meta.orig_ptr,
                            seq_to_unseq: meta.seq_to_unseq,
                            syms: u16s,
                            eob: meta.eob,
                            max_len: meta.max_len,
                        };
                        block_buf.clear();
                        let crc = mibz2::decode_block::<mibz2::bwt::OpenCells>(
                            &s,
                            kernels,
                            &mut dec_scratch,
                            &mut block_buf,
                        )
                        .unwrap();
                        assert_eq!(crc, meta.crc);
                        d10_out.extend_from_slice(&block_buf);
                        bit = tw.receipts[ci].end_bit;
                        ci += 1;
                    }
                    _ => panic!("bad magic in e2e"),
                }
            }
        }
        assert_eq!(d10_out, prod_out);
        println!(
            "  PASS wikidata.bz2 end-to-end byte-exact + CRC parity for D7 & D10 ({} decoded bytes)",
            d10_out.len()
        );
    }

    // Planted false-positive BLOCK_MAGIC rejection test (concat 37 blocks with 5 planted interior magics)
    {
        let text = std::fs::read(dir.join("text.bz2")).unwrap();
        crate::finder::find_avx2_5n_64b(&text, &mut tw.cand_bits);
        let mut fake_bits = tw.cand_bits.clone();
        for k in 0..5usize {
            let fake = 2000 + (k as u64) * 50_000;
            if !fake_bits.contains(&fake) {
                fake_bits.push(fake);
            }
        }
        fake_bits.sort_unstable();
        assign_cand_levels(&text, &fake_bits, &mut tw.cands);
        run_2lane_cands(
            &text,
            &tw.cands,
            true,
            &mut tw.lane_a,
            &mut tw.lane_b,
            &mut tw.receipts,
            |_, _, _, _, _| {},
        );
        let (nb, _, _) = reconcile_receipts(&text, &fake_bits, &tw.receipts).unwrap();
        assert_eq!(nb, 15, "planted fake magics must be cleanly discarded");
        println!("  PASS planted interior false-positive BLOCK_MAGIC rejection (5 fakes discarded, 15/15 real blocks reconciled)");
    }

    // Malformed-input parity (10 fixtures x D7, D9, D10)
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
    let mut bad_blk = valid_small.clone();
    bad_blk[4] ^= 0xff;
    malformed.push(("bad_block_magic", bad_blk));
    let mut rand_bit = valid_small.clone();
    rand_bit[14] |= 0x80;
    malformed.push(("randomised", rand_bit));
    let mut bad_orig = valid_small.clone();
    bad_orig[14] = (bad_orig[14] & 0x80) | 0x7f;
    bad_orig[15] = 0xff;
    malformed.push(("bad_orig_ptr", bad_orig));
    let mut trailing = valid_small.clone();
    trailing.extend_from_slice(b"XXXX");
    malformed.push(("trailing_garbage", trailing));

    for (label, buf) in &malformed {
        let want = mibz2::decode(buf).unwrap_err().kind;
        let g7 = scan_all_blocks_bitpos(
            buf,
            crate::bitpos_huff::DirectEngineMode::BlockScoped1Lane,
            GatePolicy::STOCK,
            true,
            &mut sc,
            &mut syms,
            |_, _, _| {},
        )
        .unwrap_err();
        assert_eq!(g7, want, "D7 malformed mismatch {label}");
        let g9 = scan_all_blocks_2lane_paid(buf, false, &mut tw, &mut sc, &mut syms).unwrap_err();
        assert_eq!(g9, want, "D9 malformed mismatch {label}");
        let g10 = scan_all_blocks_2lane_paid(buf, true, &mut tw, &mut sc, &mut syms).unwrap_err();
        assert_eq!(g10, want, "D10 malformed mismatch {label}");
    }
    println!("  PASS malformed-input parity: {} fixtures x 3 arms (D7, D9, D10)", malformed.len());
    println!("RULE 0 R4 PASS: {total_checks} block-arm checks, {total_syms} symbols, 0 mismatches.");
}

fn bench_slice_r4(label: &str, data: &[u8], rounds: usize, cold: bool) {
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut tw = TwoLaneScratch::default();
    let exact_cands = collect_exact_cands(data);
    let mut flush_buf = if cold {
        vec![0u8; 32 * 1024 * 1024]
    } else {
        Vec::new()
    };

    // Warmup + verify identical symbol count across all arms
    let mut expected_syms = 0usize;
    for &(_, arm) in R4_ARMS {
        let s = match arm {
            R4Arm::Stock => {
                let mut tot = 0usize;
                scan_all_blocks(
                    data,
                    DecodeVariant::Stock,
                    GatePolicy::STOCK,
                    &mut sc,
                    &mut syms,
                    None,
                    None,
                    None,
                    |_, b| tot += b.syms.bytes.len(),
                )
                .unwrap();
                tot
            }
            R4Arm::Direct1Lane {
                mode,
                gate,
                use_quad,
            } => {
                let mut tot = 0usize;
                scan_all_blocks_bitpos(data, mode, gate, use_quad, &mut sc, &mut syms, |_, _, len| {
                    tot += len
                })
                .unwrap();
                tot
            }
            R4Arm::Direct2LaneUnpaid { use_quad } => {
                scan_all_blocks_2lane_unpaid(data, &exact_cands, use_quad, &mut tw).1
            }
            R4Arm::Direct2LanePaid { use_quad } => {
                scan_all_blocks_2lane_paid(data, use_quad, &mut tw, &mut sc, &mut syms)
                    .unwrap()
                    .1
            }
        };
        if expected_syms == 0 {
            expected_syms = s;
        } else {
            assert_eq!(s, expected_syms);
        }
    }

    let mut times_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); R4_ARMS.len()];
    for r in 0..rounds {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..R4_ARMS.len()).collect()
        } else {
            (0..R4_ARMS.len()).rev().collect()
        };
        for i in order {
            if cold {
                flush_cache(&mut flush_buf);
            }
            let (_, arm) = R4_ARMS[i];
            let t0 = thread_cpu_ns();
            let sum_syms = match arm {
                R4Arm::Stock => {
                    let mut tot = 0usize;
                    scan_all_blocks(
                        data,
                        DecodeVariant::Stock,
                        GatePolicy::STOCK,
                        &mut sc,
                        &mut syms,
                        None,
                        None,
                        None,
                        |_, b| tot += b.syms.bytes.len(),
                    )
                    .unwrap();
                    tot
                }
                R4Arm::Direct1Lane {
                    mode,
                    gate,
                    use_quad,
                } => {
                    let mut tot = 0usize;
                    scan_all_blocks_bitpos(
                        data,
                        mode,
                        gate,
                        use_quad,
                        &mut sc,
                        &mut syms,
                        |_, _, len| tot += len,
                    )
                    .unwrap();
                    tot
                }
                R4Arm::Direct2LaneUnpaid { use_quad } => {
                    scan_all_blocks_2lane_unpaid(data, &exact_cands, use_quad, &mut tw).1
                }
                R4Arm::Direct2LanePaid { use_quad } => {
                    scan_all_blocks_2lane_paid(data, use_quad, &mut tw, &mut sc, &mut syms)
                        .unwrap()
                        .1
                }
            };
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
        "{:<22} {:>9} {:>9} {:>19} {:>7}",
        "Arm", "Med ms", "Ratio", "95% CI", "Wins"
    );
    let base_raw = &times_ms[0];
    let mut base_sorted = base_raw.clone();
    let base_med = median(&mut base_sorted);
    for (i, &(name, _)) in R4_ARMS.iter().enumerate() {
        let mut s = times_ms[i].clone();
        let med = median(&mut s);
        if i == 0 {
            println!("{:<22} {:>9.3} {:>9.4} {:>19} {:>7}", name, med, 1.0, "[ref]", "-");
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
            "{:<22} {:>9.3} {:>9.4} [{:.4}, {:.4}] {:>4}/{:<2} (delta {:+.2} ms)",
            name,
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

fn run_bench_r4(dir: &Path, rounds: usize, cold: bool, filter: Option<&str>) {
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
        bench_slice_r4(name, bytes, rounds, cold);
    }
}

fn run_callgrind_r4(corpus_path: &Path, arm_name: &str) {
    let data = std::fs::read(corpus_path).unwrap();
    let &(_, arm) = R4_ARMS
        .iter()
        .find(|&&(n, _)| n == arm_name)
        .unwrap_or_else(|| panic!("unknown R4 arm {arm_name}"));
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut tw = TwoLaneScratch::default();
    let total = match arm {
        R4Arm::Stock => {
            let mut t = 0usize;
            scan_all_blocks(
                &data,
                DecodeVariant::Stock,
                GatePolicy::STOCK,
                &mut sc,
                &mut syms,
                None,
                None,
                None,
                |_, b| t += b.syms.bytes.len(),
            )
            .unwrap();
            t
        }
        R4Arm::Direct1Lane {
            mode,
            gate,
            use_quad,
        } => {
            let mut t = 0usize;
            scan_all_blocks_bitpos(&data, mode, gate, use_quad, &mut sc, &mut syms, |_, _, len| {
                t += len
            })
            .unwrap();
            t
        }
        R4Arm::Direct2LaneUnpaid { use_quad } => {
            let cands = collect_exact_cands(&data);
            scan_all_blocks_2lane_unpaid(&data, &cands, use_quad, &mut tw).1
        }
        R4Arm::Direct2LanePaid { use_quad } => {
            scan_all_blocks_2lane_paid(&data, use_quad, &mut tw, &mut sc, &mut syms)
                .unwrap()
                .1
        }
    };
    println!("callgrind-r4 {} {}: {} syms", corpus_path.display(), arm_name, total);
}

fn run_bench_e2e(dir: &Path, rounds: usize, filter: Option<&str>) {
    let corpora = ["wikidata.bz2", "text.bz2", "records.bz2", "random.bz2"];
    let kernels = mibz2::Kernels::detect();
    let mut dec_scratch = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
    let mut block_buf = Vec::new();
    let mut sc = ScanScratch::default();
    let mut syms = SymBuf::default();
    let mut tw = TwoLaneScratch::default();

    for name in corpora {
        if let Some(f) = filter {
            if !name.contains(f) {
                continue;
            }
        }
        let data = std::fs::read(dir.join(name)).unwrap();
        let prod_out = mibz2::decode(&data).unwrap();
        let mut t_s0 = Vec::with_capacity(rounds);
        let mut t_d7 = Vec::with_capacity(rounds);
        let mut t_d10 = Vec::with_capacity(rounds);

        for r in 0..rounds {
            let order = if r % 2 == 0 { [0, 1, 2] } else { [2, 1, 0] };
            for arm in order {
                let mut total_bytes = 0usize;
                let mut xor_crc = 0u32;
                let t0 = thread_cpu_ns();
                match arm {
                    0 => {
                        scan_all_blocks(
                            &data,
                            DecodeVariant::Stock,
                            GatePolicy::STOCK,
                            &mut sc,
                            &mut syms,
                            None,
                            None,
                            None,
                            |_, blk| {
                                let mut u16s: Vec<u16> =
                                    blk.syms.bytes.iter().map(|&b| b as u16).collect();
                                for &p in &blk.syms.pos256 {
                                    u16s[p as usize] = 256;
                                }
                                u16s.push(blk.eob);
                                let s = mibz2::block::Symbols {
                                    crc: blk.crc,
                                    orig_ptr: blk.orig_ptr,
                                    seq_to_unseq: blk.seq_to_unseq,
                                    syms: u16s,
                                    eob: blk.eob,
                                    max_len: blk.max_len,
                                };
                                block_buf.clear();
                                let crc = mibz2::decode_block::<mibz2::bwt::OpenCells>(
                                    &s,
                                    kernels,
                                    &mut dec_scratch,
                                    &mut block_buf,
                                )
                                .unwrap();
                                assert_eq!(crc, blk.crc);
                                total_bytes += block_buf.len();
                                xor_crc ^= crc;
                            },
                        )
                        .unwrap();
                    }
                    1 => {
                        scan_all_blocks_bitpos(
                            &data,
                            crate::bitpos_huff::DirectEngineMode::Adaptive1Lane,
                            GatePolicy::PER_GROUP_DEFAULT,
                            true,
                            &mut sc,
                            &mut syms,
                            |_, blk, sym_len| {
                                let mut u16s: Vec<u16> =
                                    blk.syms.bytes[..sym_len].iter().map(|&b| b as u16).collect();
                                for &p in &blk.syms.pos256 {
                                    u16s[p as usize] = 256;
                                }
                                u16s.push(blk.eob);
                                let s = mibz2::block::Symbols {
                                    crc: blk.crc,
                                    orig_ptr: blk.orig_ptr,
                                    seq_to_unseq: blk.seq_to_unseq,
                                    syms: u16s,
                                    eob: blk.eob,
                                    max_len: blk.max_len,
                                };
                                block_buf.clear();
                                let crc = mibz2::decode_block::<mibz2::bwt::OpenCells>(
                                    &s,
                                    kernels,
                                    &mut dec_scratch,
                                    &mut block_buf,
                                )
                                .unwrap();
                                assert_eq!(crc, blk.crc);
                                total_bytes += block_buf.len();
                                xor_crc ^= crc;
                            },
                        )
                        .unwrap();
                    }
                    _ => {
                        crate::finder::find_avx2_5n_64b(&data, &mut tw.cand_bits);
                        assign_cand_levels(&data, &tw.cand_bits, &mut tw.cands);
                        run_2lane_cands(
                            &data,
                            &tw.cands,
                            true,
                            &mut tw.lane_a,
                            &mut tw.lane_b,
                            &mut tw.receipts,
                            |_ci, meta, bytes, pos256, _| {
                                let mut u16s: Vec<u16> = bytes.iter().map(|&b| b as u16).collect();
                                for &p in pos256 {
                                    u16s[p as usize] = 256;
                                }
                                u16s.push(meta.eob);
                                let s = mibz2::block::Symbols {
                                    crc: meta.crc,
                                    orig_ptr: meta.orig_ptr,
                                    seq_to_unseq: meta.seq_to_unseq,
                                    syms: u16s,
                                    eob: meta.eob,
                                    max_len: meta.max_len,
                                };
                                block_buf.clear();
                                let crc = mibz2::decode_block::<mibz2::bwt::OpenCells>(
                                    &s,
                                    kernels,
                                    &mut dec_scratch,
                                    &mut block_buf,
                                )
                                .unwrap();
                                assert_eq!(crc, meta.crc);
                                total_bytes += block_buf.len();
                                xor_crc ^= crc;
                            },
                        );
                        reconcile_receipts(&data, &tw.cand_bits, &tw.receipts).unwrap();
                    }
                }
                let dt = (thread_cpu_ns() - t0) as f64 / 1e6;
                assert_eq!(total_bytes, prod_out.len());
                std::hint::black_box(xor_crc);
                match arm {
                    0 => t_s0.push(dt),
                    1 => t_d7.push(dt),
                    _ => t_d10.push(dt),
                }
            }
        }
        let mut s0_s = t_s0.clone();
        let mut d7_s = t_d7.clone();
        let mut d10_s = t_d10.clone();
        let m0 = median(&mut s0_s);
        let m7 = median(&mut d7_s);
        let m10 = median(&mut d10_s);
        let mut r7: Vec<f64> = t_d7.iter().zip(&t_s0).map(|(a, b)| a / b).collect();
        let mut r10: Vec<f64> = t_d10.iter().zip(&t_s0).map(|(a, b)| a / b).collect();
        let mr7 = median(&mut r7);
        let mr10 = median(&mut r10);
        let w7 = r7.iter().filter(|&&x| x < 1.0).count();
        let w10 = r10.iter().filter(|&&x| x < 1.0).count();
        println!(
            "E2E {name:<14} ({} decoded B, n={rounds}): S0={m0:.2} ms | D7_1L={m7:.2} ms ({mr7:.4}x, {w7}/{rounds}) | D10_2L_paid={m10:.2} ms ({mr10:.4}x, {w10}/{rounds})",
            prod_out.len()
        );
    }
    println!("  VmHWM: {} KiB", vm_hwm_kib());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage:\n  {} census|verify|bench|pdep-census|verify-r2|bench-r2|verify-r3|bench-r3|verify-r4|bench-r4|bench-e2e <corpora_dir> [--rounds N] [--cold] [--corpus NAME]\n  {} callgrind|callgrind-r2|callgrind-r3|callgrind-r4 <corpus.bz2> <arm>",
            args[0], args[0]
        );
        std::process::exit(1);
    }
    match args[1].as_str() {
        "census" => run_census(Path::new(&args[2])),
        "verify" => run_verify(Path::new(&args[2])),
        "pdep-census" => run_pdep_census(Path::new(&args[2])),
        "verify-r2" => run_verify_r2(Path::new(&args[2])),
        "verify-r3" => run_verify_r3(Path::new(&args[2])),
        "verify-r4" => run_verify_r4(Path::new(&args[2])),
        "bench" | "bench-r2" | "bench-r3" | "bench-r4" | "bench-e2e" => {
            let cmd = args[1].as_str();
            let dir = Path::new(&args[2]);
            let mut rounds = if cmd == "bench-e2e" { 7usize } else { 11usize };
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
            match cmd {
                "bench-r2" => run_bench_r2(dir, rounds, cold, filter.as_deref()),
                "bench-r3" => run_bench_r3(dir, rounds, cold, filter.as_deref()),
                "bench-r4" => run_bench_r4(dir, rounds, cold, filter.as_deref()),
                "bench-e2e" => run_bench_e2e(dir, rounds, filter.as_deref()),
                _ => run_bench(dir, rounds, cold, filter.as_deref()),
            }
        }
        "callgrind" => run_callgrind(Path::new(&args[2]), &args[3]),
        "callgrind-r2" => run_callgrind_r2(Path::new(&args[2]), &args[3]),
        "callgrind-r3" => run_callgrind_r3(Path::new(&args[2]), &args[3]),
        "callgrind-r4" => run_callgrind_r4(Path::new(&args[2]), &args[3]),
        other => panic!("unknown subcommand {other}"),
    }
}
