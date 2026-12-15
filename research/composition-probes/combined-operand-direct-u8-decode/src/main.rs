mod bits;
mod operand;
mod stock_u8;

use bits::Bits;
use mibz2::block::{read_item, Item, Symbols};
use mibz2::{decode_block, ErrorKind, Kernels, Scratch};
use operand::{scan_block_operand, OperandScratch, OperandStats, OperandTable};
use std::path::Path;
use stock_u8::{
    parse_block_header_only, scan_block_stock_u8, HeaderOrEnd, ScanItem, StockScratch, SymBuf,
    MAX_SELECTORS,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    S0StockU8,
    C1W7Ov1Pshufb,
    C2W7Ov1Scalar,
    C3W7NoovScalar,
    C4W6Ov1Scalar,
    C5W6NoovScalar,
}

impl Arm {
    const ALL: [Arm; 6] = [
        Arm::S0StockU8,
        Arm::C1W7Ov1Pshufb,
        Arm::C2W7Ov1Scalar,
        Arm::C3W7NoovScalar,
        Arm::C4W6Ov1Scalar,
        Arm::C5W6NoovScalar,
    ];

    fn name(self) -> &'static str {
        match self {
            Arm::S0StockU8 => "S0_stock_u8",
            Arm::C1W7Ov1Pshufb => "C1_w7_ov1_pshufb",
            Arm::C2W7Ov1Scalar => "C2_w7_ov1_scalar",
            Arm::C3W7NoovScalar => "C3_w7_noov",
            Arm::C4W6Ov1Scalar => "C4_w6_ov1",
            Arm::C5W6NoovScalar => "C5_w6_noov",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == s)
    }
}

struct StreamSummary {
    blocks: usize,
    total_syms: usize,
    total_pos256: usize,
    hash: u64,
    build_ns: u64,
    exec_ns: u64,
    stats: OperandStats,
}

#[inline(always)]
fn fnv_mix(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Scan an entire (possibly multi-stream) `.bz2` buffer with the chosen `arm`.
/// When `HASH_OUT` is true, hashes every block's `SymBuf` (`bytes`, `pos256`, final `bit_pos`)
/// for verification; when false, measures pure scan work with zero hashing overhead.
#[inline(never)]
fn scan_stream<const HASH_OUT: bool, const STATS: bool>(
    data: &[u8],
    arm: Arm,
    timing_split: bool,
) -> Result<StreamSummary, ErrorKind> {
    let mut pos = 0usize;
    let mut blocks = 0usize;
    let mut total_syms = 0usize;
    let mut total_pos256 = 0usize;
    let mut hash = 0xcbf29ce484222325u64;
    let mut build_ns = 0u64;
    let mut exec_ns = 0u64;
    let mut stats = OperandStats::default();
    let mut syms = SymBuf::default();

    let mut sc_stock = StockScratch::default();
    let mut sc_7_ov = OperandScratch::<7, true>::default();
    let mut sc_7_no = OperandScratch::<7, false>::default();
    let mut sc_6_ov = OperandScratch::<6, true>::default();
    let mut sc_6_no = OperandScratch::<6, false>::default();

    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }

    while pos < data.len() {
        let hdr = data.get(pos..pos + 4).ok_or(ErrorKind::NotBz2)?;
        if &hdr[..3] != b"BZh" || !(b'1'..=b'9').contains(&hdr[3]) {
            return Err(ErrorKind::NotBz2);
        }
        let level = (hdr[3] - b'0') as u32;
        let mut br = Bits::at(data, ((pos + 4) as u64) * 8);

        loop {
            let item = match arm {
                Arm::S0StockU8 => scan_block_stock_u8(
                    &mut br,
                    level,
                    &mut syms,
                    &mut sc_stock,
                    &mut build_ns,
                    &mut exec_ns,
                    timing_split,
                ),
                Arm::C1W7Ov1Pshufb => scan_block_operand::<7, true, false, STATS>(
                    &mut br,
                    level,
                    &mut syms,
                    &mut sc_7_ov,
                    &mut stats,
                    &mut build_ns,
                    &mut exec_ns,
                    timing_split,
                ),
                Arm::C2W7Ov1Scalar => scan_block_operand::<7, true, true, STATS>(
                    &mut br,
                    level,
                    &mut syms,
                    &mut sc_7_ov,
                    &mut stats,
                    &mut build_ns,
                    &mut exec_ns,
                    timing_split,
                ),
                Arm::C3W7NoovScalar => scan_block_operand::<7, false, true, STATS>(
                    &mut br,
                    level,
                    &mut syms,
                    &mut sc_7_no,
                    &mut stats,
                    &mut build_ns,
                    &mut exec_ns,
                    timing_split,
                ),
                Arm::C4W6Ov1Scalar => scan_block_operand::<6, true, true, STATS>(
                    &mut br,
                    level,
                    &mut syms,
                    &mut sc_6_ov,
                    &mut stats,
                    &mut build_ns,
                    &mut exec_ns,
                    timing_split,
                ),
                Arm::C5W6NoovScalar => scan_block_operand::<6, false, true, STATS>(
                    &mut br,
                    level,
                    &mut syms,
                    &mut sc_6_no,
                    &mut stats,
                    &mut build_ns,
                    &mut exec_ns,
                    timing_split,
                ),
            };

            if br.overran() {
                return Err(ErrorKind::Truncated);
            }
            match item? {
                ScanItem::Block(_b) => {
                    blocks += 1;
                    total_syms += syms.bytes.len();
                    total_pos256 += syms.pos256.len();
                    if HASH_OUT {
                        hash = fnv_mix(hash, &syms.bytes);
                        for &p in &syms.pos256 {
                            hash = fnv_mix(hash, &p.to_le_bytes());
                        }
                        hash = fnv_mix(hash, &br.bit_pos().to_le_bytes());
                    }
                }
                ScanItem::End(_crc) => {
                    let next_byte = (br.bit_pos() as usize).div_ceil(8);
                    pos = next_byte;
                    break;
                }
            }
        }
    }

    Ok(StreamSummary {
        blocks,
        total_syms,
        total_pos256,
        hash,
        build_ns,
        exec_ns,
        stats,
    })
}

fn thread_cpu_ns() -> u64 {
    let mut ts = libc_timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[repr(C)]
struct libc_timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut libc_timespec) -> i32;
}

/// Verify exhaustive compiler self-checks on all books in `data`, exact `SymBuf` parity across
/// all arms vs `mibz2::block::read_item`, and end-to-end byte-exact + CRC parity on `full_decode`.
fn verify_corpus(name: &str, data: &[u8], full_decode: bool) -> Result<(), String> {
    // 1. Reference via shipped `mibz2::block::read_item` + optional `decode_block`.
    let mut ref_hash = 0xcbf29ce484222325u64;
    let mut ref_blocks = 0usize;
    let mut ref_syms_total = 0usize;
    let mut pos = 0usize;
    let mut u16_syms = Vec::new();
    let mut ref_decoded = Vec::new();
    let mut bwt_scratch: Scratch = Scratch::default();
    let mut block_out = Vec::new();

    // Also run exhaustive compiler self-checks on every unique book we encounter!
    let mut runs_buf = Box::new([(0u8, 0u16); MAX_SELECTORS]);
    let mut total_self_checks = 0u64;

    while pos < data.len() {
        let level = (data[pos + 3] - b'0') as u32;
        let mut br_ref = mibz2::bits::Bits::at(data, ((pos + 4) as u64) * 8);
        let mut br_hdr = Bits::at(data, ((pos + 4) as u64) * 8);

        loop {
            // Check compiler tables on this block's codebooks (only if not End).
            let hdr_pos = br_ref.bit_pos();
            br_hdr = Bits::at(data, hdr_pos);
            if let Ok(HeaderOrEnd::Block(h)) = parse_block_header_only(&mut br_hdr, level, &mut runs_buf) {
                for g in 0..h.n_groups {
                    if (h.used_groups >> g) & 1 != 0 {
                        let lens = &h.lens[g][..h.alpha];
                        let mut t7o = OperandTable::<7, true>::default();
                        if t7o.build_from_lens(lens) {
                            total_self_checks += t7o.self_verify_against_lens(lens)?;
                        }
                        let mut t7n = OperandTable::<7, false>::default();
                        if t7n.build_from_lens(lens) {
                            total_self_checks += t7n.self_verify_against_lens(lens)?;
                        }
                        let mut t6o = OperandTable::<6, true>::default();
                        if t6o.build_from_lens(lens) {
                            total_self_checks += t6o.self_verify_against_lens(lens)?;
                        }
                        let mut t6n = OperandTable::<6, false>::default();
                        if t6n.build_from_lens(lens) {
                            total_self_checks += t6n.self_verify_against_lens(lens)?;
                        }
                    }
                }
            }

            let item = read_item(&mut br_ref, level, u16_syms)
                .map_err(|(e, _)| format!("{name}: ref read_item err {e}"))?;
            match item {
                Item::Block(b) => {
                    ref_blocks += 1;
                    // Build equivalent SymBuf from `b.syms` (excluding trailing EOB).
                    let mut sb = SymBuf::default();
                    for &s in &b.syms[..b.syms.len() - 1] {
                        if s == 256 {
                            sb.pos256.push(sb.bytes.len() as u32);
                            sb.bytes.push(255);
                        } else {
                            sb.bytes.push(s as u8);
                        }
                    }
                    ref_syms_total += sb.bytes.len();
                    ref_hash = fnv_mix(ref_hash, &sb.bytes);
                    for &p in &sb.pos256 {
                        ref_hash = fnv_mix(ref_hash, &p.to_le_bytes());
                    }
                    ref_hash = fnv_mix(ref_hash, &br_ref.bit_pos().to_le_bytes());
                    if full_decode {
                        let crc = decode_block(&b, Kernels::detect(), &mut bwt_scratch, &mut block_out)
                            .map_err(|e| format!("{name}: decode_block err {e}"))?;
                        if crc != b.crc {
                            return Err(format!("{name}: ref CRC mismatch"));
                        }
                        ref_decoded.extend_from_slice(&block_out);
                    }
                    u16_syms = b.syms;
                }
                Item::End(_) => {
                    pos = (br_ref.bit_pos() as usize).div_ceil(8);
                    u16_syms = Vec::new();
                    break;
                }
            }
        }
    }

    // 2. Compare every arm against reference hash, block count, symbol count, and bit_pos!
    for arm in Arm::ALL {
        let sum = scan_stream::<true, true>(data, arm, false)
            .map_err(|e| format!("{name} {}: scan error {e}", arm.name()))?;
        if sum.blocks != ref_blocks || sum.total_syms != ref_syms_total || sum.hash != ref_hash {
            return Err(format!(
                "{name} {}: MISMATCH blocks {}/{} syms {}/{} hash {:016x}/{:016x}",
                arm.name(),
                sum.blocks,
                ref_blocks,
                sum.total_syms,
                ref_syms_total,
                sum.hash,
                ref_hash
            ));
        }
    }

    // 3. Full end-to-end decode verification via C2_w7_ov1_scalar -> decode_block -> byte parity!
    if full_decode {
        let mut sc = OperandScratch::<7, true>::default();
        let mut syms = SymBuf::default();
        let mut stats = OperandStats::default();
        let mut bns = 0u64;
        let mut ens = 0u64;
        let mut got_decoded = Vec::with_capacity(ref_decoded.len());
        let mut u16_buf = Vec::new();
        let mut p = 0usize;
        while p < data.len() {
            let level = (data[p + 3] - b'0') as u32;
            let mut br = Bits::at(data, ((p + 4) as u64) * 8);
            let mut stream_crcs = Vec::new();
            loop {
                match scan_block_operand::<7, true, true, false>(
                    &mut br, level, &mut syms, &mut sc, &mut stats, &mut bns, &mut ens, false,
                )
                .map_err(|e| format!("{name} e2e err {e}"))?
                {
                    ScanItem::Block(b) => {
                        syms.to_u16_with_eob(b.eob, &mut u16_buf);
                        let sym_obj = Symbols {
                            crc: b.crc,
                            orig_ptr: b.orig_ptr,
                            seq_to_unseq: b.seq_to_unseq,
                            syms: std::mem::take(&mut u16_buf),
                            eob: b.eob,
                            max_len: b.max_len,
                        };
                        let crc = decode_block(&sym_obj, Kernels::detect(), &mut bwt_scratch, &mut block_out)
                            .map_err(|e| format!("{name} e2e decode_block err {e}"))?;
                        if crc != b.crc {
                            return Err(format!("{name} e2e block CRC mismatch"));
                        }
                        stream_crcs.push(crc);
                        got_decoded.extend_from_slice(&block_out);
                        u16_buf = sym_obj.syms;
                    }
                    ScanItem::End(stored_crc) => {
                        if mibz2::combine(stream_crcs.into_iter()) != stored_crc {
                            return Err(format!("{name} e2e stream CRC mismatch"));
                        }
                        p = (br.bit_pos() as usize).div_ceil(8);
                        break;
                    }
                }
            }
        }
        if got_decoded != ref_decoded {
            return Err(format!("{name} e2e decoded bytes mismatch"));
        }
    }

    println!(
        "PASS {:<12} blocks={:<4} syms={:<10} hash={:016x} self_checks={}",
        name, ref_blocks, ref_syms_total, ref_hash, total_self_checks
    );
    Ok(())
}

/// Explicitly test Persistent I's 88-symbol 307-token synthetic counterexample codebook:
/// depths 1..9 = [0, 3, 0, 0, 0, 3, 0, 22, 60], EOB length 8.
fn verify_synthetic_counterexample() -> Result<(), String> {
    let mut lens = Vec::new();
    // 3 symbols of len 2, 3 of len 6, 21 ordinary + 1 EOB of len 8, 60 of len 9 -> 88 symbols.
    for _ in 0..3 {
        lens.push(2u8);
    }
    for _ in 0..3 {
        lens.push(6u8);
    }
    for _ in 0..21 {
        lens.push(8u8);
    }
    for _ in 0..60 {
        lens.push(9u8);
    }
    lens.push(8u8); // EOB (symbol 87) has length 8!
    assert_eq!(lens.len(), 88);

    let mut t7o = OperandTable::<7, true>::default();
    let ok7o = t7o.build_from_lens(&lens);
    let c7o = t7o.self_verify_against_lens(&lens)?;

    let mut t7n = OperandTable::<7, false>::default();
    let ok7n = t7n.build_from_lens(&lens);
    let c7n = t7n.self_verify_against_lens(&lens)?;

    let mut t6o = OperandTable::<6, true>::default();
    let ok6o = t6o.build_from_lens(&lens);
    let c6o = t6o.self_verify_against_lens(&lens)?;

    let mut t6n = OperandTable::<6, false>::default();
    let ok6n = t6n.build_from_lens(&lens);
    let c6n = t6n.self_verify_against_lens(&lens)?;

    println!(
        "PASS synthetic_88_307tok: W7_ov1(ok={ok7o}, H={}, tok={}, chk={c7o}) W7_noov(ok={ok7n}, H={}, tok={}, chk={c7n}) W6_ov1(ok={ok6o}, H={}, tok={}, chk={c6o}) W6_noov(ok={ok6n}, H={}, tok={}, chk={c6n})",
        t7o.ceiling, t7o.n_tokens, t7n.ceiling, t7n.n_tokens, t6o.ceiling, t6o.n_tokens, t6n.ceiling, t6n.n_tokens
    );
    Ok(())
}

/// Verify malformed-input `ErrorKind` parity between `mibz2::decode` / `S0_stock_u8` and all operand arms.
fn verify_malformed(valid_sample: &[u8]) -> Result<(), String> {
    let mut cases: Vec<(&str, Vec<u8>)> = Vec::new();
    cases.push(("empty", vec![]));
    cases.push(("short_magic", b"BZh".to_vec()));
    cases.push(("bad_magic", b"BZh0hello".to_vec()));
    cases.push(("bad_block_magic", b"BZh9\x00\x00\x00\x00\x00\x00\x00\x00".to_vec()));
    cases.push(("trunc_header_12", valid_sample[..12.min(valid_sample.len())].to_vec()));
    cases.push(("trunc_header_32", valid_sample[..32.min(valid_sample.len())].to_vec()));
    cases.push(("trunc_payload_mid", valid_sample[..valid_sample.len() / 2].to_vec()));
    cases.push(("trunc_payload_near_end", valid_sample[..valid_sample.len().saturating_sub(5)].to_vec()));
    // Randomised bit set (bit 84 of block = byte 14 bit 0x80? Block starts at byte 4: 48 magic + 32 crc = 80 bits = byte 14 MSB).
    if valid_sample.len() > 20 {
        let mut rand_bit = valid_sample.to_vec();
        rand_bit[14] |= 0x80;
        cases.push(("randomised_bit", rand_bit));
        // Bad orig_ptr (set high bits of 24-bit orig_ptr at bits 81..104 -> bytes 14..17).
        let mut bad_op = valid_sample.to_vec();
        bad_op[14] |= 0x7f;
        bad_op[15] = 0xff;
        cases.push(("bad_orig_ptr", bad_op));
    }

    for (cname, buf) in &cases {
        let want = scan_stream::<false, false>(buf, Arm::S0StockU8, false).err();
        for arm in &Arm::ALL[1..] {
            let got = scan_stream::<false, false>(buf, *arm, false).err();
            if got != want {
                return Err(format!(
                    "malformed {cname} {}: got {:?}, want {:?}",
                    arm.name(),
                    got,
                    want
                ));
            }
        }
    }
    println!("PASS malformed_parity ({} cases across all {} arms)", cases.len(), Arm::ALL.len());
    Ok(())
}

fn cmd_verify(corpus_dir: &Path) -> Result<(), String> {
    verify_synthetic_counterexample()?;
    let corpora = [
        ("onebyte", true),
        ("pattern", true),
        ("runs", true),
        ("text", true),
        ("records", false),
        ("random", false),
        ("wikidata", true),
    ];
    let mut sample = Vec::new();
    for (name, full_dec) in corpora {
        let path = corpus_dir.join(format!("{name}.bz2"));
        let data = std::fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        if name == "runs" {
            sample = data.clone();
        }
        verify_corpus(name, &data, full_dec)?;
    }
    verify_malformed(&sample)?;
    println!("ALL RULE 0 VERIFICATION GATES PASSED.");
    Ok(())
}

fn cmd_census(corpus_dir: &Path) -> Result<(), String> {
    let corpora = ["wikidata", "text", "runs", "records", "random", "pattern", "onebyte"];
    println!(
        "{:<10} {:<18} {:>6} {:>6} {:>6} {:>6} {:>9} {:>7} {:>9} {:>9} {:>9}",
        "corpus", "arm", "books", "op_bk", "fb_bk", "avg_H", "escapes", "esc%", "build_ms", "exec_ms", "tot_ms"
    );
    for name in corpora {
        let data = std::fs::read(corpus_dir.join(format!("{name}.bz2")))
            .map_err(|e| format!("read {name}: {e}"))?;
        // Warm once
        let _ = scan_stream::<false, false>(&data, Arm::S0StockU8, false);
        for arm in Arm::ALL {
            let t0 = thread_cpu_ns();
            let sum = scan_stream::<false, true>(&data, arm, true)
                .map_err(|e| format!("{name} {}: {e}", arm.name()))?;
            let tot_ms = (thread_cpu_ns() - t0) as f64 / 1e6;
            let avg_h = if sum.stats.books_operand > 0 {
                sum.stats.ceiling_sum as f64 / sum.stats.books_operand as f64
            } else {
                0.0
            };
            let esc_pct = if sum.total_syms > 0 {
                100.0 * sum.stats.escapes as f64 / sum.total_syms as f64
            } else {
                0.0
            };
            println!(
                "{:<10} {:<18} {:>6} {:>6} {:>6} {:>6.2} {:>9} {:>6.3}% {:>9.2} {:>9.2} {:>9.2}",
                name,
                arm.name(),
                sum.stats.books_used,
                sum.stats.books_operand,
                sum.stats.books_fallback,
                avg_h,
                sum.stats.escapes,
                esc_pct,
                sum.build_ns as f64 / 1e6,
                sum.exec_ns as f64 / 1e6,
                tot_ms
            );
        }
    }
    Ok(())
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn cmd_bench_scan(corpus_dir: &Path, rounds: usize, only_corpora: &[String]) -> Result<(), String> {
    let default_corpora = vec![
        "wikidata".to_string(),
        "wikidata_x4".to_string(),
        "text".to_string(),
        "runs".to_string(),
        "records".to_string(),
        "random".to_string(),
        "pattern".to_string(),
        "onebyte".to_string(),
    ];
    let corpora = if only_corpora.is_empty() {
        &default_corpora
    } else {
        only_corpora
    };

    println!(
        "{:<12} {:<18} {:>10} {:>10} {:>22} {:>8}",
        "corpus", "arm", "med_ms", "vs_S0", "order_stat_CI", "wins"
    );

    for name in corpora {
        let data = std::fs::read(corpus_dir.join(format!("{name}.bz2")))
            .map_err(|e| format!("read {name}: {e}"))?;

        // Warm all arms once.
        for arm in Arm::ALL {
            let _ = scan_stream::<false, false>(&data, arm, false)
                .map_err(|e| format!("{name} {}: {e}", arm.name()))?;
        }

        let mut samples = vec![Vec::<f64>::with_capacity(rounds); Arm::ALL.len()];
        for r in 0..rounds {
            // Rotate arm order each round to cancel thermal/hypervisor drift.
            for k in 0..Arm::ALL.len() {
                let idx = (k + r) % Arm::ALL.len();
                let arm = Arm::ALL[idx];
                let t0 = thread_cpu_ns();
                let sum = scan_stream::<false, false>(&data, arm, false)
                    .map_err(|e| format!("{name} {}: {e}", arm.name()))?;
                let dt_ms = (thread_cpu_ns() - t0) as f64 / 1e6;
                std::hint::black_box(sum.total_syms);
                samples[idx].push(dt_ms);
            }
        }

        let s0_med = median(samples[0].clone());
        println!(
            "{:<12} {:<18} {:>10.3} {:>10.4} {:>22} {:>8}",
            name,
            Arm::S0StockU8.name(),
            s0_med,
            1.0000,
            "control",
            "-"
        );

        for idx in 1..Arm::ALL.len() {
            let mut ratios: Vec<f64> = (0..rounds)
                .map(|r| samples[idx][r] / samples[0][r])
                .collect();
            let wins = ratios.iter().filter(|&&x| x < 1.0).count();
            ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let med_r = ratios[rounds / 2];
            let lo_i = (rounds / 6).min(rounds - 1);
            let hi_i = rounds.saturating_sub(1 + lo_i);
            let med_ms = median(samples[idx].clone());
            println!(
                "{:<12} {:<18} {:>10.3} {:>10.4} [{:>8.4}, {:>8.4}] {:>3}/{:<3}",
                name,
                Arm::ALL[idx].name(),
                med_ms,
                med_r,
                ratios[lo_i],
                ratios[hi_i],
                wins,
                rounds
            );
        }
    }
    Ok(())
}

fn cmd_callgrind(arm_name: &str, corpus_path: &Path) -> Result<(), String> {
    let arm = Arm::from_name(arm_name).ok_or_else(|| format!("unknown arm {arm_name}"))?;
    let data = std::fs::read(corpus_path).map_err(|e| format!("read {}: {e}", corpus_path.display()))?;
    let sum = scan_stream::<false, false>(&data, arm, false)
        .map_err(|e| format!("{arm_name}: {e}"))?;
    println!("{} blocks={} syms={}", arm.name(), sum.blocks, sum.total_syms);
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: driver <verify|census|bench-scan|callgrind> <args...>");
        std::process::exit(2);
    }
    let res = match args[1].as_str() {
        "verify" => cmd_verify(Path::new(&args[2])),
        "census" => cmd_census(Path::new(&args[2])),
        "bench-scan" => {
            let dir = Path::new(&args[2]);
            let mut rounds = 11usize;
            let mut corpora = Vec::new();
            let mut i = 3;
            while i < args.len() {
                if args[i] == "--rounds" && i + 1 < args.len() {
                    rounds = args[i + 1].parse().unwrap_or(11);
                    i += 2;
                } else {
                    corpora.push(args[i].clone());
                    i += 1;
                }
            }
            cmd_bench_scan(dir, rounds, &corpora)
        }
        "callgrind" => {
            if args.len() < 4 {
                Err("usage: driver callgrind <arm> <corpus_path>".to_string())
            } else {
                cmd_callgrind(&args[2], Path::new(&args[3]))
            }
        }
        other => Err(format!("unknown cmd {other}")),
    };
    if let Err(e) = res {
        eprintln!("ERROR: {e}");
        std::process::exit(1);
    }
}
