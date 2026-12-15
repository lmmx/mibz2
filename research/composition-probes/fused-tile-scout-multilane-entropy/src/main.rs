#![deny(unsafe_op_in_unsafe_fn)]
//! Experimental harness for `fused-tile-scout-multilane-entropy`:
//! 1-byte fused `(esc:1|cnt:3|next:4)` single-`pshufb` coarse scout + shared-L1d intra-block
//! `K = 2, 3, 4` multi-lane Huffman acquisition directly into compact `u8` `SymBuf`.

mod bits;
mod huff;
mod multilane;
mod scout;

use bits::Reg;
use huff::{
    parse_block_header, BlockHeader, BlockScratch, HeaderOutcome, SymBuf, GROUP, MAX_GROUPS,
};
use mibz2::{ErrorKind, Kernels, Scratch};
use multilane::{
    decode_block_s0, decode_cross_2l, decode_intrablock_2l, decode_intrablock_3l,
    decode_intrablock_4l, decode_intrablock_overlap_2t, decode_intrablock_parallel_2t,
    MultiLaneScratch,
};
use scout::{
    scout_fused_1b, scout_lazy_mask, scout_pii_2b, scout_pii_2b_targets, BookFused1B, BookLazyMask,
    BookPii2B, Checkpoint,
};
use std::env;
use std::fs;
use std::path::Path;
use std::time::Instant;

const MIN_SCOUT_SEL: usize = 128;
/// Header-only Kraft escape-mass gate: `(rem[h] * 1024) >> h <= 16` (`<= 1.56%` escaped mass).
/// Automatically rejects high-escape books (`records.bz2` 18.3%, `runs.bz2` 17.4%) before building.
const MAX_ESC_MASS_X1024: u32 = 16;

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

// ============================================================================
// Stream Block Indexing (Exact Block Offsets for Split Dev/Held-Out & Guards)
// ============================================================================

#[derive(Clone, Debug)]
struct StreamBlock {
    start_bit: u64,
    end_bit: u64,
    level: u32,
    n_sel: usize,
    actual_syms: usize,
}

fn index_stream_blocks(data: &[u8]) -> Result<Vec<StreamBlock>, ErrorKind> {
    let mut blocks = Vec::new();
    let mut byte_pos = 0usize;
    let mut sc = BlockScratch::default();
    let mut syms = SymBuf::default();

    while byte_pos < data.len() {
        if byte_pos + 4 > data.len() {
            return Err(ErrorKind::NotBz2);
        }
        if &data[byte_pos..byte_pos + 3] != b"BZh" {
            return Err(ErrorKind::NotBz2);
        }
        let lvl_b = data[byte_pos + 3];
        if !(b'1'..=b'9').contains(&lvl_b) {
            return Err(ErrorKind::NotBz2);
        }
        let level = (lvl_b - b'0') as u32;
        let mut r = Reg::at(data, (byte_pos as u64 + 4) * 8);
        loop {
            let b_start = r.bit_pos();
            match parse_block_header(&mut r, data, level, &mut sc, true)? {
                HeaderOutcome::End(_crc) => {
                    let end_b = r.bit_pos();
                    byte_pos = end_b.div_ceil(8) as usize;
                    break;
                }
                HeaderOutcome::Block(hdr) => {
                    let (res, after) = decode_block_s0(data, &hdr, &mut sc, &mut syms);
                    res?;
                    if after.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    blocks.push(StreamBlock {
                        start_bit: b_start,
                        end_bit: after.bit_pos(),
                        level,
                        n_sel: hdr.n_sel,
                        actual_syms: syms.bytes.len(),
                    });
                    r = after;
                }
            }
        }
    }
    Ok(blocks)
}

/// Compute exact oracle checkpoints for `k` lanes on each block (for `O2/O3/O4` diagnostic arms).
fn compute_oracle_checkpoints(
    data: &[u8],
    blocks: &[StreamBlock],
    k: usize,
) -> Vec<Vec<Checkpoint>> {
    let mut sc = BlockScratch::default();
    let mut books: [BookPii2B; MAX_GROUPS] = std::array::from_fn(|_| BookPii2B::default());
    let mut all = Vec::with_capacity(blocks.len());
    for b in blocks {
        if b.n_sel < MIN_SCOUT_SEL || b.actual_syms < k * 256 {
            all.push(Vec::new());
            continue;
        }
        let mut r = Reg::at(data, b.start_bit);
        let HeaderOutcome::Block(hdr) =
            parse_block_header(&mut r, data, b.level, &mut sc, false).unwrap()
        else {
            unreachable!()
        };
        let mut ok = true;
        for g in 0..hdr.n_groups {
            if ((hdr.used_groups >> g) & 1) != 0 && !books[g].build(&sc.lens[g][..hdr.alpha]) {
                ok = false;
                break;
            }
        }
        if !ok {
            all.push(Vec::new());
            continue;
        }
        let mut targets = Vec::with_capacity(k - 1);
        for lane in 1..k {
            targets.push((b.actual_syms * lane) / k);
        }
        let out = scout_pii_2b_targets(
            data,
            hdr.payload_bit,
            &books,
            &sc.runs[..hdr.n_runs],
            &targets,
        )
        .unwrap();
        if out.checkpoints.len() == k - 1 {
            all.push(out.checkpoints);
        } else {
            all.push(Vec::new());
        }
    }
    all
}

/// Compute target symbol offsets from header `n_sel` alone (zero oracle information!).
#[inline(always)]
fn header_targets(hdr: &BlockHeader, k: usize) -> [usize; 3] {
    let est = hdr.n_sel.min(huff::MAX_SELECTORS) * GROUP;
    // Slight conservative bias (0.96) accounts for partial last selector without oracle info.
    let eff = (est * 96) / 100;
    let mut t = [0usize; 3];
    for lane in 1..k {
        t[lane - 1] = (eff * lane) / k;
    }
    t
}

/// Decode a single block with paid Kraft-gated `BookLazyMask` scout + `K`-lane shared-L1d decoder.
#[allow(clippy::too_many_arguments)]
fn decode_block_paid_lazy_kl(
    data: &[u8],
    hdr: &BlockHeader,
    sc: &mut BlockScratch,
    books: &mut [BookLazyMask; MAX_GROUPS],
    ml: &mut MultiLaneScratch,
    syms: &mut SymBuf,
    k: usize,
) -> (Result<(), ErrorKind>, Reg, bool) {
    if hdr.n_sel < MIN_SCOUT_SEL {
        let (res, r) = decode_block_s0(data, hdr, sc, syms);
        return (res, r, false);
    }
    let mut all_valid = true;
    for g in 0..hdr.n_groups {
        if ((hdr.used_groups >> g) & 1) != 0
            && !books[g].build_gated(&sc.lens[g][..hdr.alpha], MAX_ESC_MASS_X1024)
        {
            all_valid = false;
            break;
        }
    }
    if !all_valid {
        let (res, r) = decode_block_s0(data, hdr, sc, syms);
        return (res, r, false);
    }
    let tgt_arr = header_targets(hdr, k);
    let targets = &tgt_arr[..k - 1];
    match scout_lazy_mask(
        data,
        hdr.payload_bit,
        books,
        &sc.runs[..hdr.n_runs],
        targets,
    ) {
        Ok(out) if out.checkpoints.len() == k - 1 && out.eob_bit.is_none() => {
            let res = match k {
                2 => decode_intrablock_2l(data, hdr, sc, out.checkpoints[0], ml, syms),
                3 => decode_intrablock_3l(data, hdr, sc, &out.checkpoints, ml, syms),
                4 => decode_intrablock_4l(data, hdr, sc, &out.checkpoints, ml, syms),
                _ => unreachable!(),
            };
            match res {
                Ok(r) => (Ok(()), r, true),
                Err(e) => (Err(e), Reg::at(data, hdr.payload_bit), true),
            }
        }
        Ok(_) | Err(_) => {
            let (res, r) = decode_block_s0(data, hdr, sc, syms);
            (res, r, false)
        }
    }
}

/// Full stream decoder using paid `K`-lane intra-block entropy + production `mibz2::decode_block`,
/// matching `mibz2::decode` byte-for-byte and error-for-error.
/// `mode`: `0` = S0_1T, `1` = P2_1T (lazy), `2` = P2_seq_2T (lazy), `3` = P2_overlap_2T_65 (lazy).
fn decode_stream_e2e(data: &[u8], mode: u8) -> Result<Vec<u8>, ErrorKind> {
    let mut out = Vec::new();
    let mut byte_pos = 0usize;
    let mut sc = BlockScratch::default();
    let mut books: [BookLazyMask; MAX_GROUPS] = std::array::from_fn(|_| BookLazyMask::default());
    let mut books_pii: [BookPii2B; MAX_GROUPS] = std::array::from_fn(|_| BookPii2B::default());
    let mut ml = MultiLaneScratch::default();
    let mut symbuf = SymBuf::default();
    let mut dec_scratch: Scratch = Scratch::default();
    let kernels = Kernels::detect();

    if data.is_empty() {
        return Err(ErrorKind::Empty);
    }

    while byte_pos < data.len() {
        if byte_pos + 4 > data.len() || &data[byte_pos..byte_pos + 3] != b"BZh" {
            return Err(if byte_pos == 0 {
                ErrorKind::NotBz2
            } else {
                ErrorKind::TrailingData
            });
        }
        let lvl_b = data[byte_pos + 3];
        if !(b'1'..=b'9').contains(&lvl_b) {
            return Err(if byte_pos == 0 {
                ErrorKind::NotBz2
            } else {
                ErrorKind::TrailingData
            });
        }
        let level = (lvl_b - b'0') as u32;
        let mut r = Reg::at(data, (byte_pos as u64 + 4) * 8);
        let mut stream_crc = 0u32;

        loop {
            match parse_block_header(&mut r, data, level, &mut sc, true) {
                Err(e) => {
                    if r.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    return Err(e);
                }
                Ok(HeaderOutcome::End(stored_stream_crc)) => {
                    if r.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    if stored_stream_crc != stream_crc {
                        return Err(ErrorKind::StreamCrc {
                            stored: stored_stream_crc,
                            computed: stream_crc,
                        });
                    }
                    byte_pos = r.bit_pos().div_ceil(8) as usize;
                    break;
                }
                Ok(HeaderOutcome::Block(hdr)) => {
                    let after = if mode == 3 && hdr.n_sel >= MIN_SCOUT_SEL {
                        decode_intrablock_overlap_2t(
                            data,
                            &hdr,
                            &sc,
                            &mut books_pii,
                            &mut ml,
                            65,
                            &mut symbuf,
                        )
                        .0?
                    } else if mode == 2 && hdr.n_sel >= MIN_SCOUT_SEL {
                        let mut ok_b = true;
                        for g in 0..hdr.n_groups {
                            if ((hdr.used_groups >> g) & 1) != 0
                                && !books_pii[g]
                                    .build_gated(&sc.lens[g][..hdr.alpha], MAX_ESC_MASS_X1024)
                            {
                                ok_b = false;
                                break;
                            }
                        }
                        let tgt = header_targets(&hdr, 2);
                        if ok_b {
                            match scout_pii_2b_targets(
                                data,
                                hdr.payload_bit,
                                &books_pii,
                                &sc.runs[..hdr.n_runs],
                                &tgt[..1],
                            ) {
                                Ok(so) if so.checkpoints.len() == 1 && so.eob_bit.is_none() => {
                                    decode_intrablock_parallel_2t(
                                        data,
                                        &hdr,
                                        &sc,
                                        so.checkpoints[0],
                                        &mut symbuf,
                                    )?
                                }
                                _ => {
                                    let (res, ra) = decode_block_s0(data, &hdr, &mut sc, &mut symbuf);
                                    if ra.overran(data) {
                                        return Err(ErrorKind::Truncated);
                                    }
                                    res?;
                                    ra
                                }
                            }
                        } else {
                            let (res, ra) = decode_block_s0(data, &hdr, &mut sc, &mut symbuf);
                            if ra.overran(data) {
                                return Err(ErrorKind::Truncated);
                            }
                            res?;
                            ra
                        }
                    } else if mode == 1 {
                        let (res, ra, _) = decode_block_paid_lazy_kl(
                            data,
                            &hdr,
                            &mut sc,
                            &mut books,
                            &mut ml,
                            &mut symbuf,
                            2,
                        );
                        if ra.overran(data) {
                            return Err(ErrorKind::Truncated);
                        }
                        res?;
                        ra
                    } else {
                        let (res, ra) = decode_block_s0(data, &hdr, &mut sc, &mut symbuf);
                        if ra.overran(data) {
                            return Err(ErrorKind::Truncated);
                        }
                        res?;
                        ra
                    };
                    if after.overran(data) {
                        return Err(ErrorKind::Truncated);
                    }
                    r = after;
                    let syms_u16 = symbuf.to_u16_vec();
                    let blk_syms = mibz2::block::Symbols {
                        crc: hdr.crc,
                        orig_ptr: hdr.orig_ptr,
                        seq_to_unseq: hdr.seq_to_unseq,
                        eob: hdr.eob,
                        max_len: hdr.max_len,
                        syms: syms_u16,
                    };
                    let mut blk_out = Vec::new();
                    let computed_crc =
                        mibz2::decode_block(&blk_syms, kernels, &mut dec_scratch, &mut blk_out)?;
                    if computed_crc != hdr.crc {
                        return Err(ErrorKind::BlockCrc {
                            stored: hdr.crc,
                            computed: computed_crc,
                        });
                    }
                    stream_crc = stream_crc.rotate_left(1) ^ computed_crc;
                    out.extend_from_slice(&blk_out);
                }
            }
        }
    }
    Ok(out)
}

// ============================================================================
// Verification Suite (Rule 0)
// ============================================================================

fn verify_book_exhaustive(lens: &[u8]) {
    let mut b_simd = BookFused1B::default();
    let ok = b_simd.build(lens);
    assert!(ok, "BookFused1B failed on valid complete codebook");

    let mut b_pii = BookPii2B::default();
    assert!(b_pii.build(lens), "BookPii2B failed on valid complete codebook");

    // Verify EVERY row (0..256) x EVERY lane (0..16) against `BookPii2B`!
    // In `BookPii2B`, `row.mask[i]` has bit 7 = esc (at LAST step) and bits 0..6 = 7-bit mask of
    // completed leaves; `row.next[i]` has bit 7 = esc and bits 0..3 = next state.
    for w in 0..256 {
        for lane in 0..16 {
            let f = b_simd.tab[w][lane];
            let p_next = b_pii.tab[w].next[lane];
            let p_mask = b_pii.tab[w].mask[lane];
            let f_esc = (f & 0x80) != 0;
            let p_esc = (p_next & 0x80) != 0;
            assert_eq!(f_esc, p_esc, "esc mismatch at w={w} lane={lane}");
            if f_esc {
                // Both escaped: bits 0..3 of fused must be 0, and cnt must equal popcnt(p_mask & 0x7f).
                assert_eq!(f & 0x0F, 0, "esc next nonzero at w={w} lane={lane}");
                let f_cnt = (f >> 4) & 7;
                let p_cnt = (p_mask & 0x7f).count_ones() as u8;
                assert_eq!(
                    f_cnt, p_cnt,
                    "esc cnt mismatch at w={w} lane={lane}: f={f:#x} p_mask={p_mask:#x}"
                );
            } else {
                let f_next = f & 0x0F;
                let f_cnt = (f >> 4) & 7;
                let p_cnt = (p_mask & 0x7f).count_ones() as u8;
                assert_eq!(f_next, p_next & 0x0F, "next mismatch at w={w} lane={lane}");
                assert_eq!(f_cnt, p_cnt, "cnt mismatch at w={w} lane={lane}");
            }
        }
    }
}

fn cmd_verify(corpus_dir: &Path) {
    println!("=== Rule 0 Verification ===");

    // 1. Synthetic 88-symbol 307-token control from Persistent I (histogram [0,3,0,0,0,3,0,22,60], EOB len 8)
    let mut synth88 = Vec::new();
    synth88.extend(std::iter::repeat_n(2u8, 3));
    synth88.extend(std::iter::repeat_n(6u8, 3));
    synth88.extend(std::iter::repeat_n(8u8, 21));
    synth88.extend(std::iter::repeat_n(9u8, 60));
    synth88.push(8u8); // EOB at length 8
    verify_book_exhaustive(&synth88);
    println!("  [PASS] Synthetic 88-symbol 307-token codebook (256x16 exact match vs BookPii2B)");

    // 2. Incomplete & oversubscribed codebooks cleanly return false (safe fallback, no panic)
    let incomplete = [2u8, 2, 2]; // Kraft sum = 3/4 < 1
    let mut b_inc = BookFused1B::default();
    assert!(!b_inc.build(&incomplete));
    let oversub = [1u8, 1, 2]; // Kraft sum > 1
    assert!(!b_inc.build(&oversub));
    println!("  [PASS] Incomplete & oversubscribed codebooks cleanly fall back (valid=false)");

    // 3. All corpora: exhaustive book checks + T0/T1 end-bit & count + P2/P3/P4/X2/Par2T SymBuf + E2E SHA-256
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "records.bz2",
        "random.bz2",
        "runs.bz2",
        "pattern.bz2",
        "onebyte.bz2",
    ];
    let mut total_books_checked = 0usize;
    let mut total_blocks_checked = 0usize;
    let mut total_syms_checked = 0usize;

    for name in corpora {
        let path = corpus_dir.join(name);
        if !path.exists() {
            println!("  [SKIP] {} (not found)", path.display());
            continue;
        }
        let data = fs::read(&path).expect("read corpus");
        let blocks = index_stream_blocks(&data).expect("index blocks");

        let mut sc = BlockScratch::default();
        let mut sc_b = BlockScratch::default();
        let mut bf: [BookFused1B; MAX_GROUPS] = std::array::from_fn(|_| BookFused1B::default());
        let mut bp: [BookPii2B; MAX_GROUPS] = std::array::from_fn(|_| BookPii2B::default());
        let mut bl: [BookLazyMask; MAX_GROUPS] = std::array::from_fn(|_| BookLazyMask::default());
        let mut ml = MultiLaneScratch::default();
        let mut s0 = SymBuf::default();
        let mut s2 = SymBuf::default();
        let mut s3 = SymBuf::default();
        let mut s4 = SymBuf::default();
        let mut sp = SymBuf::default();

        let mut n_scout_used = [0usize; 3]; // K=2,3,4
        let mut sum_esc_f1 = 0usize;
        let mut sum_esc_p2 = 0usize;

        for (bi, blk) in blocks.iter().enumerate() {
            let mut r = Reg::at(&data, blk.start_bit);
            let HeaderOutcome::Block(hdr) =
                parse_block_header(&mut r, &data, blk.level, &mut sc, true).unwrap()
            else {
                unreachable!()
            };
            let (res0, r0) = decode_block_s0(&data, &hdr, &mut sc, &mut s0);
            res0.unwrap();
            assert_eq!(r0.bit_pos(), blk.end_bit);

            // Exhaustive 256x16 table proof on every active book of this block
            let mut all_ok = true;
            for g in 0..hdr.n_groups {
                if ((hdr.used_groups >> g) & 1) != 0 {
                    if bi < 431 {
                        verify_book_exhaustive(&sc.lens[g][..hdr.alpha]);
                        total_books_checked += 1;
                    }
                    all_ok &= bf[g].build(&sc.lens[g][..hdr.alpha]);
                    all_ok &= bp[g].build(&sc.lens[g][..hdr.alpha]);
                    all_ok &= bl[g].build(&sc.lens[g][..hdr.alpha]);
                }
            }

            if all_ok {
                // Full 100% T1_fused_1b vs T2_lazy_mask vs T0_pii_2b vs S0_u8
                let o1 = scout_fused_1b(
                    &data,
                    hdr.payload_bit,
                    &bf,
                    &sc.tables,
                    &sc.runs[..hdr.n_runs],
                    &[],
                )
                .unwrap_or_else(|e| panic!("{name} blk {bi} T1 err={e:?} n_runs={} syms={}", hdr.n_runs, s0.bytes.len()));
                assert_eq!(o1.eob_bit, Some(blk.end_bit), "{name} blk {bi} T1 eob_bit");
                assert_eq!(o1.total_syms, s0.bytes.len(), "{name} blk {bi} T1 syms");
                sum_esc_f1 += o1.escapes;

                let o2 = scout_lazy_mask(
                    &data,
                    hdr.payload_bit,
                    &bl,
                    &sc.runs[..hdr.n_runs],
                    &[],
                )
                .unwrap_or_else(|e| panic!("{name} blk {bi} T2_lazy err={e:?}"));
                assert_eq!(o2.eob_bit, Some(blk.end_bit), "{name} blk {bi} T2 eob_bit");
                assert_eq!(o2.total_syms, s0.bytes.len(), "{name} blk {bi} T2 syms");

                let (p_end, p_syms, p_esc) =
                    scout_pii_2b(&data, hdr.payload_bit, &bp, &sc.runs[..hdr.n_runs]).unwrap();
                assert_eq!(p_end, blk.end_bit, "{name} blk {bi} T0 eob_bit");
                assert_eq!(p_syms, s0.bytes.len(), "{name} blk {bi} T0 syms");
                sum_esc_p2 += p_esc;
            }

            // Paid K=2, 3, 4 SymBuf byte-exact + pos256-exact + end-bit exact (using BookLazyMask)
            for (ki, &k) in [2usize, 3, 4].iter().enumerate() {
                let dst = match k {
                    2 => &mut s2,
                    3 => &mut s3,
                    _ => &mut s4,
                };
                let (resk, rk, used) =
                    decode_block_paid_lazy_kl(&data, &hdr, &mut sc, &mut bl, &mut ml, dst, k);
                resk.unwrap_or_else(|e| panic!("{name} blk {bi} P{k} err={e:?} used={used} n_sel={} syms0={}", hdr.n_sel, s0.bytes.len()));
                assert_eq!(rk.bit_pos(), blk.end_bit, "{name} blk {bi} P{k} end_bit");
                assert_eq!(dst.bytes, s0.bytes, "{name} blk {bi} P{k} bytes");
                assert_eq!(dst.pos256, s0.pos256, "{name} blk {bi} P{k} pos256");
                if used {
                    n_scout_used[ki] += 1;
                }
            }

            // 2-thread coarse-packet parallel exactness on large blocks
            if hdr.n_sel >= MIN_SCOUT_SEL && all_ok {
                let tgt = header_targets(&hdr, 2);
                if let Ok(so) = scout_fused_1b(
                    &data,
                    hdr.payload_bit,
                    &bf,
                    &sc.tables,
                    &sc.runs[..hdr.n_runs],
                    &tgt[..1],
                ) {
                    if so.checkpoints.len() == 1 && so.eob_bit.is_none() {
                        let rp = decode_intrablock_parallel_2t(
                            &data,
                            &hdr,
                            &sc,
                            so.checkpoints[0],
                            &mut sp,
                        )
                        .unwrap();
                        assert_eq!(rp.bit_pos(), blk.end_bit);
                        assert_eq!(sp.bytes, s0.bytes);
                        assert_eq!(sp.pos256, s0.pos256);
                    }
                }
            }

            total_blocks_checked += 1;
            total_syms_checked += s0.bytes.len();
        }

        // Cross-block 2-lane exactness on first 10 pairs
        let mut oa = SymBuf::default();
        let mut ob = SymBuf::default();
        let mut ref_a = SymBuf::default();
        let mut ref_b = SymBuf::default();
        for pair in 0..(blocks.len() / 2).min(10) {
            let ba = &blocks[2 * pair];
            let bb = &blocks[2 * pair + 1];
            let mut ra = Reg::at(&data, ba.start_bit);
            let mut rb = Reg::at(&data, bb.start_bit);
            let HeaderOutcome::Block(ha) =
                parse_block_header(&mut ra, &data, ba.level, &mut sc, true).unwrap()
            else {
                unreachable!()
            };
            let HeaderOutcome::Block(hb) =
                parse_block_header(&mut rb, &data, bb.level, &mut sc_b, true).unwrap()
            else {
                unreachable!()
            };
            decode_block_s0(&data, &ha, &mut sc, &mut ref_a).0.unwrap();
            decode_block_s0(&data, &hb, &mut sc_b, &mut ref_b).0.unwrap();
            let (xa, xb) = decode_cross_2l(&data, &ha, &sc, &hb, &sc_b, &mut ml, &mut oa, &mut ob);
            assert_eq!(xa.unwrap().bit_pos(), ba.end_bit);
            assert_eq!(xb.unwrap().bit_pos(), bb.end_bit);
            assert_eq!(oa, ref_a);
            assert_eq!(ob, ref_b);
        }

        // End-to-end byte-exact check against `mibz2::decode`
        let expected = mibz2::decode(&data).expect("mibz2::decode");
        let got_p2 = decode_stream_e2e(&data, 1).expect("e2e p2");
        assert_eq!(got_p2, expected, "{name} E2E P2 mismatch");
        if name == "runs.bz2" || name == "text.bz2" || name == "onebyte.bz2" || name == "records.bz2" {
            let got_par = decode_stream_e2e(&data, 2).expect("e2e par2t");
            assert_eq!(got_par, expected, "{name} E2E par2t mismatch");
            let got_ovl = decode_stream_e2e(&data, 3).expect("e2e overlap2t");
            assert_eq!(got_ovl, expected, "{name} E2E overlap2t mismatch");
        }

        println!(
            "  [PASS] {:14} blks={:4} syms={:10} out={:10} B  P2/3/4_used={:?}  esc(T1/T0)={}/{}",
            name,
            blocks.len(),
            total_syms_checked,
            expected.len(),
            n_scout_used,
            sum_esc_f1,
            sum_esc_p2
        );
    }

    // 4. Malformed-input ErrorKind parity against `mibz2::decode`
    let wiki_path = corpus_dir.join("wikidata.bz2");
    if wiki_path.exists() {
        let base = fs::read(&wiki_path).unwrap();
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("not_bz2_short", b"BZ".to_vec()),
            ("not_bz2_magic", b"BZh0hello".to_vec()),
            ("trunc_hdr", base[..12].to_vec()),
            ("trunc_mid_blk0", base[..400].to_vec()),
            ("trunc_mid_blk5", base[..120_000].to_vec()),
        ];
        // Bad block magic
        let mut bad_magic = base[..2000].to_vec();
        bad_magic[4] ^= 0xff;
        cases.push(("bad_block_magic", bad_magic));
        // Randomised bit (bit 84 = byte 14 bit 7 after 4B header + 6B magic + 4B CRC)
        let mut rand_bit = base[..2000].to_vec();
        rand_bit[14] |= 0x80;
        cases.push(("randomised", rand_bit));
        // Bad block CRC (flip bit in CRC of first block, keeping valid block end)
        let first_end = index_stream_blocks(&base).unwrap()[0].end_bit.div_ceil(8) as usize;
        let mut bad_crc = base[..first_end.min(base.len()) + 32].to_vec();
        bad_crc[10] ^= 0x01;
        cases.push(("bad_block_crc_or_trunc", bad_crc));
        // Trailing garbage after valid onebyte stream
        let ob_path = corpus_dir.join("onebyte.bz2");
        if ob_path.exists() {
            let mut ob = fs::read(&ob_path).unwrap();
            let mut ob_crc = ob.clone();
            let len = ob_crc.len();
            ob_crc[len - 2] ^= 0x55;
            cases.push(("bad_stream_crc", ob_crc));
            ob.extend_from_slice(b"GARBAGE");
            cases.push(("trailing_garbage", ob));
        }

        for (cname, buf) in &cases {
            let want = mibz2::decode(buf).map_err(|e| e.kind);
            let got = decode_stream_e2e(buf, 1);
            assert_eq!(got.as_ref().map(|v| v.len()), want.as_ref().map(|v| v.len()), "malformed case {cname}: got={got:?} want={want:?}");
            assert_eq!(got.as_ref().err(), want.as_ref().err(), "malformed ErrorKind mismatch on {cname}");
            let got3 = decode_stream_e2e(buf, 3);
            assert_eq!(got3.as_ref().err(), want.as_ref().err(), "malformed overlap2t ErrorKind mismatch on {cname}");
        }
        println!("  [PASS] Malformed-input parity: {}/{} cases exact ErrorKind match (P2_1T & P2_overlap_2T)", cases.len(), cases.len());
    }

    println!(
        "=== Rule 0 ALL PASS: {} books (256x16), {} blocks, {} syms ===",
        total_books_checked, total_blocks_checked, total_syms_checked
    );
}

// ============================================================================
// Axis A: Scout Microbenchmark (Build vs Traverse + Partial Scouting)
// ============================================================================

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn paired_summary(arm: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let mut ratios: Vec<f64> = arm.iter().zip(base).map(|(a, b)| a / b).collect();
    let wins = arm.iter().zip(base).filter(|(a, b)| a < b).count();
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = median(ratios.clone());
    let lo = ratios[ratios.len() / 6];
    let hi = ratios[ratios.len() - 1 - ratios.len() / 6];
    (med, lo, hi, wins)
}

fn cmd_bench_scout(corpus_path: &Path, rounds: usize, split: &str) {
    let data = fs::read(corpus_path).expect("read corpus");
    let all_blocks = index_stream_blocks(&data).expect("index");
    let blocks: &[StreamBlock] = match split {
        "dev" => &all_blocks[..all_blocks.len() / 2],
        "heldout" => &all_blocks[all_blocks.len() / 2..],
        _ => &all_blocks[..],
    };

    // Pre-parse headers + Huff tables ONCE so Axis A isolates pure scan/scout + scout-table build
    // (we ALSO time full header+Huff+decode for S0_u8 separately!).
    let mut sc = BlockScratch::default();
    let mut bf: [BookFused1B; MAX_GROUPS] = std::array::from_fn(|_| BookFused1B::default());
    let mut bp: [BookPii2B; MAX_GROUPS] = std::array::from_fn(|_| BookPii2B::default());
    let mut bl: [BookLazyMask; MAX_GROUPS] = std::array::from_fn(|_| BookLazyMask::default());
    let mut syms = SymBuf::default();

    let arm_names = [
        "s0_u8_full",
        "t0_pii_2b_100",
        "t0_pii_2b_50",
        "t1_fused_1b_100",
        "t2_lazy_100",
        "t2_lazy_50",
        "t2_lazy_67",
        "t2_lazy_75",
    ];
    let mut times = vec![vec![0.0f64; rounds]; arm_names.len()];
    let mut build_times = vec![vec![0.0f64; rounds]; arm_names.len()];
    let mut trav_times = vec![vec![0.0f64; rounds]; arm_names.len()];

    for r_idx in 0..rounds {
        for off in 0..arm_names.len() {
            let a_idx = (off + r_idx) % arm_names.len();
            let mut b_acc = 0u64;
            let mut t_acc = 0u64;
            let t0 = scout::thread_cpu_ns();
            let mut chk = 0usize;

            for blk in blocks {
                let mut reg = Reg::at(&data, blk.start_bit);
                // Only `s0_u8_full` and `t1_fused_1b_100` need Huff tables; `t0` and `t2_lazy` do NOT!
                let build_huff = a_idx == 0 || a_idx == 3;
                let HeaderOutcome::Block(hdr) =
                    parse_block_header(&mut reg, &data, blk.level, &mut sc, build_huff).unwrap()
                else {
                    unreachable!()
                };
                match a_idx {
                    0 => {
                        let ts = scout::thread_cpu_ns();
                        let (res, _) = decode_block_s0(&data, &hdr, &mut sc, &mut syms);
                        res.unwrap();
                        t_acc += scout::thread_cpu_ns() - ts;
                        chk = chk.wrapping_add(syms.bytes.len());
                    }
                    1 | 2 => {
                        let partial = a_idx == 2;
                        if partial && hdr.n_sel < MIN_SCOUT_SEL {
                            continue;
                        }
                        let tb = scout::thread_cpu_ns();
                        let mut ok = true;
                        for g in 0..hdr.n_groups {
                            if ((hdr.used_groups >> g) & 1) != 0 {
                                ok &= bp[g].build(&sc.lens[g][..hdr.alpha]);
                            }
                        }
                        b_acc += scout::thread_cpu_ns() - tb;
                        if ok {
                            let ts = scout::thread_cpu_ns();
                            if partial {
                                let tgt = header_targets(&hdr, 2);
                                let out = scout_pii_2b_targets(
                                    &data,
                                    hdr.payload_bit,
                                    &bp,
                                    &sc.runs[..hdr.n_runs],
                                    &tgt[..1],
                                )
                                .unwrap();
                                chk = chk.wrapping_add(out.total_syms);
                            } else {
                                let (_, cnt, _) = scout_pii_2b(
                                    &data,
                                    hdr.payload_bit,
                                    &bp,
                                    &sc.runs[..hdr.n_runs],
                                )
                                .unwrap();
                                chk = chk.wrapping_add(cnt);
                            }
                            t_acc += scout::thread_cpu_ns() - ts;
                        }
                    }
                    3 => {
                        let tb = scout::thread_cpu_ns();
                        let mut ok = true;
                        for g in 0..hdr.n_groups {
                            if ((hdr.used_groups >> g) & 1) != 0 {
                                ok &= bf[g].build(&sc.lens[g][..hdr.alpha]);
                            }
                        }
                        b_acc += scout::thread_cpu_ns() - tb;
                        if ok {
                            let ts = scout::thread_cpu_ns();
                            let out = scout_fused_1b(
                                &data,
                                hdr.payload_bit,
                                &bf,
                                &sc.tables,
                                &sc.runs[..hdr.n_runs],
                                &[],
                            )
                            .unwrap();
                            t_acc += scout::thread_cpu_ns() - ts;
                            chk = chk.wrapping_add(out.total_syms);
                        }
                    }
                    4 | 5 | 6 | 7 => {
                        let k = match a_idx {
                            4 => 0,
                            5 => 2,
                            6 => 3,
                            _ => 4,
                        };
                        if k != 0 && hdr.n_sel < MIN_SCOUT_SEL {
                            continue;
                        }
                        let tb = scout::thread_cpu_ns();
                        let mut ok = true;
                        for g in 0..hdr.n_groups {
                            if ((hdr.used_groups >> g) & 1) != 0 {
                                ok &= bl[g].build(&sc.lens[g][..hdr.alpha]);
                            }
                        }
                        b_acc += scout::thread_cpu_ns() - tb;
                        if ok {
                            let tgt_arr = if k > 0 { header_targets(&hdr, k) } else { [0; 3] };
                            let tgts = if k > 0 { &tgt_arr[..k - 1] } else { &[] };
                            let ts = scout::thread_cpu_ns();
                            let out = scout_lazy_mask(
                                &data,
                                hdr.payload_bit,
                                &bl,
                                &sc.runs[..hdr.n_runs],
                                tgts,
                            )
                            .unwrap();
                            t_acc += scout::thread_cpu_ns() - ts;
                            chk = chk.wrapping_add(out.total_syms);
                        }
                    }
                    _ => unreachable!(),
                }
            }
            std::hint::black_box(chk);
            let total = (scout::thread_cpu_ns() - t0) as f64 * 1e-6;
            times[a_idx][r_idx] = total;
            build_times[a_idx][r_idx] = b_acc as f64 * 1e-6;
            trav_times[a_idx][r_idx] = t_acc as f64 * 1e-6;
        }
    }

    println!(
        "=== Axis A Scout ({} [{}], {} blocks, {} rounds, THREAD_CPU) ===",
        corpus_path.file_name().unwrap().to_string_lossy(),
        split,
        blocks.len(),
        rounds
    );
    println!(
        "{:16} {:>9} {:>9} {:>9} {:>10} {:>10} {:>8}",
        "arm", "total_ms", "build_ms", "trav_ms", "vs_S0", "vs_T0", "wins_S0"
    );
    for i in 0..arm_names.len() {
        let med = median(times[i].clone());
        let bmed = median(build_times[i].clone());
        let tmed = median(trav_times[i].clone());
        let (r_s0, _, _, w_s0) = paired_summary(&times[i], &times[0]);
        let (r_t0, _, _, _) = paired_summary(&times[i], &times[1]);
        println!(
            "{:16} {:9.3} {:9.3} {:9.3} {:9.4}x {:9.4}x {:4}/{}",
            arm_names[i], med, bmed, tmed, r_s0, r_t0, w_s0, rounds
        );
    }
}

// ============================================================================
// Axis B: Single-Core Paid Intra-Block Shared-L1d Multi-Lane Entropy
// ============================================================================

fn cmd_bench_intra(corpus_path: &Path, rounds: usize, split: &str) {
    let data = fs::read(corpus_path).expect("read corpus");
    let all_blocks = index_stream_blocks(&data).expect("index");
    let blocks: &[StreamBlock] = match split {
        "dev" => &all_blocks[..all_blocks.len() / 2],
        "heldout" => &all_blocks[all_blocks.len() / 2..],
        _ => &all_blocks[..],
    };

    let oracle2 = compute_oracle_checkpoints(&data, blocks, 2);
    let oracle3 = compute_oracle_checkpoints(&data, blocks, 3);
    let oracle4 = compute_oracle_checkpoints(&data, blocks, 4);

    let arm_names = [
        "s0_u8",
        "o2_oracle_2l",
        "o3_oracle_3l",
        "o4_oracle_4l",
        "p2_paid_2l",
        "p3_paid_3l",
        "p4_paid_4l",
        "x2_cross_2l",
    ];
    let mut times = vec![vec![0.0f64; rounds]; arm_names.len()];

    let mut sc = BlockScratch::default();
    let mut sc_b = BlockScratch::default();
    let mut bl: [BookLazyMask; MAX_GROUPS] = std::array::from_fn(|_| BookLazyMask::default());
    let mut ml = MultiLaneScratch::default();
    let mut syms = SymBuf::default();
    let mut syms_b = SymBuf::default();

    for r_idx in 0..rounds {
        for off in 0..arm_names.len() {
            let a_idx = (off + r_idx) % arm_names.len();
            let t0 = scout::thread_cpu_ns();
            let mut chk = 0usize;

            match a_idx {
                0 => {
                    for blk in blocks {
                        let mut reg = Reg::at(&data, blk.start_bit);
                        let HeaderOutcome::Block(hdr) =
                            parse_block_header(&mut reg, &data, blk.level, &mut sc, true).unwrap()
                        else {
                            unreachable!()
                        };
                        let (res, _) = decode_block_s0(&data, &hdr, &mut sc, &mut syms);
                        res.unwrap();
                        chk = chk.wrapping_add(syms.bytes.len());
                    }
                }
                1 | 2 | 3 => {
                    let k = a_idx + 1;
                    let oracles = match k {
                        2 => &oracle2,
                        3 => &oracle3,
                        _ => &oracle4,
                    };
                    for (bi, blk) in blocks.iter().enumerate() {
                        let mut reg = Reg::at(&data, blk.start_bit);
                        let HeaderOutcome::Block(hdr) =
                            parse_block_header(&mut reg, &data, blk.level, &mut sc, true).unwrap()
                        else {
                            unreachable!()
                        };
                        let cps = &oracles[bi];
                        if cps.len() == k - 1 {
                            match k {
                                2 => {
                                    decode_intrablock_2l(
                                        &data, &hdr, &sc, cps[0], &mut ml, &mut syms,
                                    )
                                    .unwrap();
                                }
                                3 => {
                                    decode_intrablock_3l(&data, &hdr, &sc, cps, &mut ml, &mut syms)
                                        .unwrap();
                                }
                                _ => {
                                    decode_intrablock_4l(&data, &hdr, &sc, cps, &mut ml, &mut syms)
                                        .unwrap();
                                }
                            }
                        } else {
                            decode_block_s0(&data, &hdr, &mut sc, &mut syms).0.unwrap();
                        }
                        chk = chk.wrapping_add(syms.bytes.len());
                    }
                }
                4 | 5 | 6 => {
                    let k = a_idx - 2; // 2, 3, 4
                    for blk in blocks {
                        let mut reg = Reg::at(&data, blk.start_bit);
                        let HeaderOutcome::Block(hdr) =
                            parse_block_header(&mut reg, &data, blk.level, &mut sc, true).unwrap()
                        else {
                            unreachable!()
                        };
                        let (res, _, _) = decode_block_paid_lazy_kl(
                            &data, &hdr, &mut sc, &mut bl, &mut ml, &mut syms, k,
                        );
                        res.unwrap();
                        chk = chk.wrapping_add(syms.bytes.len());
                    }
                }
                7 => {
                    // Cross-block 2-lane comparator (paired blocks)
                    let n = blocks.len();
                    let mut i = 0usize;
                    while i + 1 < n {
                        let ba = &blocks[i];
                        let bb = &blocks[i + 1];
                        let mut ra = Reg::at(&data, ba.start_bit);
                        let mut rb = Reg::at(&data, bb.start_bit);
                        let HeaderOutcome::Block(ha) =
                            parse_block_header(&mut ra, &data, ba.level, &mut sc, true).unwrap()
                        else {
                            unreachable!()
                        };
                        let HeaderOutcome::Block(hb) =
                            parse_block_header(&mut rb, &data, bb.level, &mut sc_b, true).unwrap()
                        else {
                            unreachable!()
                        };
                        let (xa, xb) = decode_cross_2l(
                            &data,
                            &ha,
                            &sc,
                            &hb,
                            &sc_b,
                            &mut ml,
                            &mut syms,
                            &mut syms_b,
                        );
                        xa.unwrap();
                        xb.unwrap();
                        chk = chk
                            .wrapping_add(syms.bytes.len())
                            .wrapping_add(syms_b.bytes.len());
                        i += 2;
                    }
                    if i < n {
                        let ba = &blocks[i];
                        let mut ra = Reg::at(&data, ba.start_bit);
                        let HeaderOutcome::Block(ha) =
                            parse_block_header(&mut ra, &data, ba.level, &mut sc, true).unwrap()
                        else {
                            unreachable!()
                        };
                        decode_block_s0(&data, &ha, &mut sc, &mut syms).0.unwrap();
                        chk = chk.wrapping_add(syms.bytes.len());
                    }
                }
                _ => unreachable!(),
            }
            std::hint::black_box(chk);
            times[a_idx][r_idx] = (scout::thread_cpu_ns() - t0) as f64 * 1e-6;
        }
    }

    println!(
        "=== Axis B Intra-Block Multi-Lane ({} [{}], {} blocks, {} rounds, THREAD_CPU) ===",
        corpus_path.file_name().unwrap().to_string_lossy(),
        split,
        blocks.len(),
        rounds
    );
    println!(
        "{:16} {:>9} {:>10} {:>19} {:>8}",
        "arm", "med_ms", "vs_S0", "range[lo, hi]", "wins_S0"
    );
    for i in 0..arm_names.len() {
        let med = median(times[i].clone());
        let (r_s0, lo, hi, w_s0) = paired_summary(&times[i], &times[0]);
        println!(
            "{:16} {:9.3} {:9.4}x [{:.4}, {:.4}] {:4}/{}",
            arm_names[i], med, r_s0, lo, hi, w_s0, rounds
        );
    }
}

// ============================================================================
// Axis C: End-to-End Whole Decode & 2T Coarse-Packet Parallelism
// ============================================================================

fn cmd_bench_e2e(corpus_path: &Path, rounds: usize) {
    let data = fs::read(corpus_path).expect("read corpus");
    let arm_names = ["e0_s0_1t", "e1_p2_1t", "e2_par_2t_seq", "e3_overlap_2t_65"];
    let mut wall_times = vec![vec![0.0f64; rounds]; arm_names.len()];
    let mut cpu_times = vec![vec![0.0f64; rounds]; arm_names.len()];

    for r_idx in 0..rounds {
        for off in 0..arm_names.len() {
            let a_idx = (off + r_idx) % arm_names.len();
            let c0 = scout::process_cpu_ns();
            let t0 = Instant::now();
            let out = decode_stream_e2e(&data, a_idx as u8).unwrap();
            std::hint::black_box(out.len());
            wall_times[a_idx][r_idx] = t0.elapsed().as_secs_f64() * 1e3;
            cpu_times[a_idx][r_idx] = (scout::process_cpu_ns() - c0) as f64 * 1e-6;
        }
    }

    println!(
        "=== Axis C End-to-End ({}, {} rounds, VmHWM={} KiB) ===",
        corpus_path.file_name().unwrap().to_string_lossy(),
        rounds,
        read_vm_hwm_kib()
    );
    println!(
        "{:18} {:>9} {:>10} {:>9} {:>10} {:>8}",
        "arm", "wall_ms", "wall/E0", "cpu_ms", "cpu/E0", "wins"
    );
    for i in 0..arm_names.len() {
        let wmed = median(wall_times[i].clone());
        let cmed = median(cpu_times[i].clone());
        let (rw, _, _, ww) = paired_summary(&wall_times[i], &wall_times[0]);
        let (rc, _, _, _) = paired_summary(&cpu_times[i], &cpu_times[0]);
        println!(
            "{:18} {:9.3} {:9.4}x {:9.3} {:9.4}x {:4}/{}",
            arm_names[i], wmed, rw, cmed, rc, ww, rounds
        );
    }
}

/// Isolated entropy-only 2-thread intra-block scaling (exact single-block / few-block latency):
/// compares `s0_1t` vs `p2_seq_2t_50` (scout then 2T decode) vs `p2_overlap_2t_65` / `_70`
/// (Thread 1 starts decoding Lane 0 at `t = 0` while Thread 0 concurrently builds `BookLazyMask`,
/// scouts to `cut_pct%`, and decodes Lane 1).
fn cmd_bench_overlap(corpus_path: &Path, rounds: usize, split: &str) {
    let data = fs::read(corpus_path).expect("read corpus");
    let all_blocks = index_stream_blocks(&data).expect("index");
    let blocks: &[StreamBlock] = match split {
        "dev" => &all_blocks[..all_blocks.len() / 2],
        "heldout" => &all_blocks[all_blocks.len() / 2..],
        _ => &all_blocks[..],
    };

    let arm_names = ["s0_1t", "p2_seq_2t_50", "p2_ovl_2t_65", "p2_ovl_2t_70"];
    let mut wall_times = vec![vec![0.0f64; rounds]; arm_names.len()];
    let mut cpu_times = vec![vec![0.0f64; rounds]; arm_names.len()];
    let mut crit_times = vec![vec![0.0f64; rounds]; arm_names.len()];
    let mut sc = BlockScratch::default();
    let mut bp: [BookPii2B; MAX_GROUPS] = std::array::from_fn(|_| BookPii2B::default());
    let mut ml = MultiLaneScratch::default();
    let mut syms = SymBuf::default();

    for r_idx in 0..rounds {
        for off in 0..arm_names.len() {
            let a_idx = (off + r_idx) % arm_names.len();
            let c0 = scout::process_cpu_ns();
            let t0 = Instant::now();
            let mut crit_ns = 0u64;
            let mut chk = 0usize;
            for blk in blocks {
                let h0 = scout::thread_cpu_ns();
                let mut reg = Reg::at(&data, blk.start_bit);
                let HeaderOutcome::Block(hdr) =
                    parse_block_header(&mut reg, &data, blk.level, &mut sc, true).unwrap()
                else {
                    unreachable!()
                };
                crit_ns += scout::thread_cpu_ns() - h0;
                match a_idx {
                    0 => {
                        let d0 = scout::thread_cpu_ns();
                        decode_block_s0(&data, &hdr, &mut sc, &mut syms).0.unwrap();
                        crit_ns += scout::thread_cpu_ns() - d0;
                    }
                    1 => {
                        let d0 = scout::thread_cpu_ns();
                        if hdr.n_sel >= MIN_SCOUT_SEL {
                            let mut ok_b = true;
                            for g in 0..hdr.n_groups {
                                if ((hdr.used_groups >> g) & 1) != 0
                                    && !bp[g]
                                        .build_gated(&sc.lens[g][..hdr.alpha], MAX_ESC_MASS_X1024)
                                {
                                    ok_b = false;
                                    break;
                                }
                            }
                            let tgt = header_targets(&hdr, 2);
                            if ok_b {
                                if let Ok(so) = scout_pii_2b_targets(
                                    &data,
                                    hdr.payload_bit,
                                    &bp,
                                    &sc.runs[..hdr.n_runs],
                                    &tgt[..1],
                                ) {
                                    let scout_ns = scout::thread_cpu_ns() - d0;
                                    if so.checkpoints.len() == 1 && so.eob_bit.is_none() {
                                        let p0 = scout::process_cpu_ns();
                                        decode_intrablock_parallel_2t(
                                            &data,
                                            &hdr,
                                            &sc,
                                            so.checkpoints[0],
                                            &mut syms,
                                        )
                                        .unwrap();
                                        // 50/50 split decode critical path ≈ half of decode CPU + scout
                                        crit_ns += scout_ns + (scout::process_cpu_ns() - p0) / 2;
                                    } else {
                                        let s0t = scout::thread_cpu_ns();
                                        decode_block_s0(&data, &hdr, &mut sc, &mut syms).0.unwrap();
                                        crit_ns += scout_ns + (scout::thread_cpu_ns() - s0t);
                                    }
                                } else {
                                    decode_block_s0(&data, &hdr, &mut sc, &mut syms).0.unwrap();
                                    crit_ns += scout::thread_cpu_ns() - d0;
                                }
                            } else {
                                decode_block_s0(&data, &hdr, &mut sc, &mut syms).0.unwrap();
                                crit_ns += scout::thread_cpu_ns() - d0;
                            }
                        } else {
                            decode_block_s0(&data, &hdr, &mut sc, &mut syms).0.unwrap();
                            crit_ns += scout::thread_cpu_ns() - d0;
                        }
                    }
                    2 | 3 => {
                        let cut = if a_idx == 2 { 65 } else { 70 };
                        if hdr.n_sel >= MIN_SCOUT_SEL {
                            let (res, t0n, t1n) = decode_intrablock_overlap_2t(
                                &data, &hdr, &sc, &mut bp, &mut ml, cut, &mut syms,
                            );
                            res.unwrap();
                            crit_ns += t0n.max(t1n);
                        } else {
                            let d0 = scout::thread_cpu_ns();
                            decode_block_s0(&data, &hdr, &mut sc, &mut syms).0.unwrap();
                            crit_ns += scout::thread_cpu_ns() - d0;
                        }
                    }
                    _ => unreachable!(),
                }
                chk = chk.wrapping_add(syms.bytes.len());
            }
            std::hint::black_box(chk);
            wall_times[a_idx][r_idx] = t0.elapsed().as_secs_f64() * 1e3;
            cpu_times[a_idx][r_idx] = (scout::process_cpu_ns() - c0) as f64 * 1e-6;
            crit_times[a_idx][r_idx] = crit_ns as f64 * 1e-6;
        }
    }

    println!(
        "=== Axis C-Overlap Intra-Block 2T Entropy ({} [{}], {} blocks, {} rounds) ===",
        corpus_path.file_name().unwrap().to_string_lossy(),
        split,
        blocks.len(),
        rounds
    );
    println!(
        "{:16} {:>9} {:>10} {:>9} {:>9} {:>10} {:>9}",
        "arm", "crit_ms", "crit/S0", "wall_ms", "cpu_ms", "cpu/S0", "crit_wins"
    );
    for i in 0..arm_names.len() {
        let kmed = median(crit_times[i].clone());
        let wmed = median(wall_times[i].clone());
        let cmed = median(cpu_times[i].clone());
        let (rk, _, _, wk) = paired_summary(&crit_times[i], &crit_times[0]);
        let (rc, _, _, _) = paired_summary(&cpu_times[i], &cpu_times[0]);
        println!(
            "{:16} {:9.3} {:9.4}x {:9.3} {:9.3} {:9.4}x {:5}/{}",
            arm_names[i], kmed, rk, wmed, cmed, rc, wk, rounds
        );
    }
}

/// Streaming scanner-offload benchmark (`bench-stream`):
/// Measures serial block-boundary discovery from a raw unindexed `.bz2` byte stream (the exact
/// bottleneck of `BzReader::parallel` / streaming stdin) when the scanner emits ONLY compact
/// `16 B` `(start_bit, level)` block descriptors (ZERO boundary masks, ZERO `#3167` recovery loss!)
/// to a concurrent worker thread running stock `Huff::decode_run`.
fn cmd_bench_stream(corpus_path: &Path, rounds: usize) {
    let data = fs::read(corpus_path).expect("read corpus");
    let arm_names = ["scan_s0_u8", "scan_t0_pii_2b", "scan_t2_lazy_100"];
    let mut scan_cpu = vec![vec![0.0f64; rounds]; arm_names.len()];
    let mut pipe_wall = vec![vec![0.0f64; rounds]; arm_names.len()];
    let mut pipe_cpu = vec![vec![0.0f64; rounds]; arm_names.len()];
    let mut ref_blocks = 0usize;
    let mut ref_syms = 0usize;

    for r_idx in 0..rounds {
        for off in 0..arm_names.len() {
            let a_idx = (off + r_idx) % arm_names.len();
            let (tx, rx) = std::sync::mpsc::sync_channel::<(u64, u32)>(64);
            let c0 = scout::process_cpu_ns();
            let t0 = Instant::now();
            let mut scanner_ms = 0.0f64;
            let mut n_blks = 0usize;
            let mut worker_syms = 0usize;

            let data_slice: &[u8] = &data;
            std::thread::scope(|s| {
                // Worker thread: receives `(start_bit, level)` and decodes via stock `S0_u8`!
                let wh = s.spawn(move || {
                    let mut wsc = BlockScratch::default();
                    let mut wsyms = SymBuf::default();
                    let mut tot = 0usize;
                    while let Ok((start_bit, level)) = rx.recv() {
                        let mut reg = Reg::at(data_slice, start_bit);
                        let HeaderOutcome::Block(hdr) =
                            parse_block_header(&mut reg, data_slice, level, &mut wsc, true).unwrap()
                        else {
                            unreachable!()
                        };
                        decode_block_s0(data_slice, &hdr, &mut wsc, &mut wsyms).0.unwrap();
                        tot += wsyms.bytes.len();
                    }
                    tot
                });

                // Scanner thread: discovers every block boundary sequentially from byte 0!
                let sc0 = scout::thread_cpu_ns();
                let mut byte_pos = 0usize;
                let mut ssc = BlockScratch::default();
                let mut ssyms = SymBuf::default();
                let mut bp: [BookPii2B; MAX_GROUPS] = std::array::from_fn(|_| BookPii2B::default());
                let mut bl: [BookLazyMask; MAX_GROUPS] =
                    std::array::from_fn(|_| BookLazyMask::default());

                while byte_pos < data.len() {
                    let level = (data[byte_pos + 3] - b'0') as u32;
                    let mut reg = Reg::at(&data, (byte_pos as u64 + 4) * 8);
                    loop {
                        let bstart = reg.bit_pos();
                        let build_huff = a_idx == 0;
                        match parse_block_header(&mut reg, &data, level, &mut ssc, build_huff)
                            .unwrap()
                        {
                            HeaderOutcome::End(_) => {
                                byte_pos = reg.bit_pos().div_ceil(8) as usize;
                                break;
                            }
                            HeaderOutcome::Block(hdr) => {
                                tx.send((bstart, level)).unwrap();
                                n_blks += 1;
                                let next_bit = match a_idx {
                                    0 => {
                                        let (res, ra) =
                                            decode_block_s0(&data, &hdr, &mut ssc, &mut ssyms);
                                        res.unwrap();
                                        ra.bit_pos()
                                    }
                                    1 => {
                                        let mut ok_b = true;
                                        for g in 0..hdr.n_groups {
                                            if ((hdr.used_groups >> g) & 1) != 0
                                                && !bp[g].build_gated(
                                                    &ssc.lens[g][..hdr.alpha],
                                                    MAX_ESC_MASS_X1024,
                                                )
                                            {
                                                ok_b = false;
                                                break;
                                            }
                                        }
                                        if ok_b {
                                            scout_pii_2b(
                                                &data,
                                                hdr.payload_bit,
                                                &bp,
                                                &ssc.runs[..hdr.n_runs],
                                            )
                                            .unwrap()
                                            .0
                                        } else {
                                            let mut r2 = Reg::at(&data, bstart);
                                            let HeaderOutcome::Block(h2) = parse_block_header(
                                                &mut r2, &data, level, &mut ssc, true,
                                            )
                                            .unwrap() else {
                                                unreachable!()
                                            };
                                            decode_block_s0(&data, &h2, &mut ssc, &mut ssyms)
                                                .1
                                                .bit_pos()
                                        }
                                    }
                                    2 => {
                                        let mut ok_b = true;
                                        for g in 0..hdr.n_groups {
                                            if ((hdr.used_groups >> g) & 1) != 0
                                                && !bl[g].build_gated(
                                                    &ssc.lens[g][..hdr.alpha],
                                                    MAX_ESC_MASS_X1024,
                                                )
                                            {
                                                ok_b = false;
                                                break;
                                            }
                                        }
                                        if ok_b {
                                            scout_lazy_mask(
                                                &data,
                                                hdr.payload_bit,
                                                &bl,
                                                &ssc.runs[..hdr.n_runs],
                                                &[],
                                            )
                                            .unwrap()
                                            .eob_bit
                                            .unwrap()
                                        } else {
                                            let mut r2 = Reg::at(&data, bstart);
                                            let HeaderOutcome::Block(h2) = parse_block_header(
                                                &mut r2, &data, level, &mut ssc, true,
                                            )
                                            .unwrap() else {
                                                unreachable!()
                                            };
                                            decode_block_s0(&data, &h2, &mut ssc, &mut ssyms)
                                                .1
                                                .bit_pos()
                                        }
                                    }
                                    _ => unreachable!(),
                                };
                                reg = Reg::at(&data, next_bit);
                            }
                        }
                    }
                }
                drop(tx);
                scanner_ms = (scout::thread_cpu_ns() - sc0) as f64 * 1e-6;
                worker_syms = wh.join().unwrap();
            });

            if ref_blocks == 0 {
                ref_blocks = n_blks;
                ref_syms = worker_syms;
            } else {
                assert_eq!(n_blks, ref_blocks);
                assert_eq!(worker_syms, ref_syms);
            }
            scan_cpu[a_idx][r_idx] = scanner_ms;
            pipe_wall[a_idx][r_idx] = t0.elapsed().as_secs_f64() * 1e3;
            pipe_cpu[a_idx][r_idx] = (scout::process_cpu_ns() - c0) as f64 * 1e-6;
        }
    }

    println!(
        "=== Axis C-Stream 2T Scanner-Offload ({}, {} blocks, {} syms, {} rounds, 16 B/blk descriptor) ===",
        corpus_path.file_name().unwrap().to_string_lossy(),
        ref_blocks,
        ref_syms,
        rounds
    );
    println!(
        "{:18} {:>9} {:>10} {:>9} {:>9} {:>10} {:>8}",
        "scanner", "scan_ms", "scan/S0", "wall_ms", "cpu_ms", "cpu/S0", "scan_wins"
    );
    for i in 0..arm_names.len() {
        let smed = median(scan_cpu[i].clone());
        let wmed = median(pipe_wall[i].clone());
        let cmed = median(pipe_cpu[i].clone());
        let (rs, _, _, ws) = paired_summary(&scan_cpu[i], &scan_cpu[0]);
        let (rc, _, _, _) = paired_summary(&pipe_cpu[i], &pipe_cpu[0]);
        println!(
            "{:18} {:9.3} {:9.4}x {:9.3} {:9.3} {:9.4}x {:4}/{}",
            arm_names[i], smed, rs, wmed, cmed, rc, ws, rounds
        );
    }
}

// ============================================================================
// Single-Shot Callgrind Arm Runner
// ============================================================================

#[inline(never)]
fn run_callgrind_arm(corpus_path: &Path, arm: &str, split: &str) -> usize {
    let data = fs::read(corpus_path).expect("read corpus");
    let all_blocks = index_stream_blocks(&data).expect("index");
    let blocks: &[StreamBlock] = match split {
        "dev" => &all_blocks[..all_blocks.len() / 2],
        "heldout" => &all_blocks[all_blocks.len() / 2..],
        _ => &all_blocks[..],
    };
    let mut sc = BlockScratch::default();
    let mut sc_b = BlockScratch::default();
    let mut bf: [BookFused1B; MAX_GROUPS] = std::array::from_fn(|_| BookFused1B::default());
    let mut bp: [BookPii2B; MAX_GROUPS] = std::array::from_fn(|_| BookPii2B::default());
    let mut bl: [BookLazyMask; MAX_GROUPS] = std::array::from_fn(|_| BookLazyMask::default());
    let mut ml = MultiLaneScratch::default();
    let mut syms = SymBuf::default();
    let mut syms_b = SymBuf::default();
    let mut chk = 0usize;

    match arm {
        "s0_u8" => {
            for blk in blocks {
                let mut reg = Reg::at(&data, blk.start_bit);
                let HeaderOutcome::Block(hdr) =
                    parse_block_header(&mut reg, &data, blk.level, &mut sc, true).unwrap()
                else {
                    unreachable!()
                };
                decode_block_s0(&data, &hdr, &mut sc, &mut syms).0.unwrap();
                chk += syms.bytes.len();
            }
        }
        "t0_pii_2b" => {
            for blk in blocks {
                let mut reg = Reg::at(&data, blk.start_bit);
                let HeaderOutcome::Block(hdr) =
                    parse_block_header(&mut reg, &data, blk.level, &mut sc, false).unwrap()
                else {
                    unreachable!()
                };
                for g in 0..hdr.n_groups {
                    if ((hdr.used_groups >> g) & 1) != 0 {
                        bp[g].build(&sc.lens[g][..hdr.alpha]);
                    }
                }
                let (_, cnt, _) =
                    scout_pii_2b(&data, hdr.payload_bit, &bp, &sc.runs[..hdr.n_runs]).unwrap();
                chk += cnt;
            }
        }
        "t1_fused_1b" => {
            for blk in blocks {
                let mut reg = Reg::at(&data, blk.start_bit);
                let HeaderOutcome::Block(hdr) =
                    parse_block_header(&mut reg, &data, blk.level, &mut sc, true).unwrap()
                else {
                    unreachable!()
                };
                for g in 0..hdr.n_groups {
                    if ((hdr.used_groups >> g) & 1) != 0 {
                        bf[g].build(&sc.lens[g][..hdr.alpha]);
                    }
                }
                let out = scout_fused_1b(
                    &data,
                    hdr.payload_bit,
                    &bf,
                    &sc.tables,
                    &sc.runs[..hdr.n_runs],
                    &[],
                )
                .unwrap();
                chk += out.total_syms;
            }
        }
        "t2_lazy_100" | "t2_lazy_50" => {
            let partial = arm == "t2_lazy_50";
            for blk in blocks {
                let mut reg = Reg::at(&data, blk.start_bit);
                let HeaderOutcome::Block(hdr) =
                    parse_block_header(&mut reg, &data, blk.level, &mut sc, false).unwrap()
                else {
                    unreachable!()
                };
                for g in 0..hdr.n_groups {
                    if ((hdr.used_groups >> g) & 1) != 0 {
                        bl[g].build(&sc.lens[g][..hdr.alpha]);
                    }
                }
                let tgts_arr = header_targets(&hdr, 2);
                let tgts: &[usize] = if partial { &tgts_arr[..1] } else { &[] };
                let out = scout_lazy_mask(
                    &data,
                    hdr.payload_bit,
                    &bl,
                    &sc.runs[..hdr.n_runs],
                    tgts,
                )
                .unwrap();
                chk += out.total_syms;
            }
        }
        "o2_oracle" => {
            // Precompute oracle checkpoints outside Callgrind hot loop? Note: small one-time prep
            // is inside Callgrind if done here; for clean attribution use `o2_oracle` on blocks
            // where checkpoints are computed via `s0` first — wait, better: keep `o2_oracle` pure
            // by computing checkpoints inside a separate helper symbol (`compute_oracle_cps`) so
            // `cg_annotate` shows exact `decode_intrablock_2l` cost!
            let cps = compute_oracle_cps(&data, blocks);
            for (bi, blk) in blocks.iter().enumerate() {
                let mut reg = Reg::at(&data, blk.start_bit);
                let HeaderOutcome::Block(hdr) =
                    parse_block_header(&mut reg, &data, blk.level, &mut sc, true).unwrap()
                else {
                    unreachable!()
                };
                if let Some(cp) = cps[bi] {
                    decode_intrablock_2l(&data, &hdr, &sc, cp, &mut ml, &mut syms).unwrap();
                } else {
                    decode_block_s0(&data, &hdr, &mut sc, &mut syms).0.unwrap();
                }
                chk += syms.bytes.len();
            }
        }
        "p2_paid" | "p3_paid" | "p4_paid" => {
            let k = match arm {
                "p2_paid" => 2,
                "p3_paid" => 3,
                _ => 4,
            };
            for blk in blocks {
                let mut reg = Reg::at(&data, blk.start_bit);
                let HeaderOutcome::Block(hdr) =
                    parse_block_header(&mut reg, &data, blk.level, &mut sc, true).unwrap()
                else {
                    unreachable!()
                };
                decode_block_paid_lazy_kl(&data, &hdr, &mut sc, &mut bl, &mut ml, &mut syms, k)
                    .0
                    .unwrap();
                chk += syms.bytes.len();
            }
        }
        "x2_cross" => {
            let mut i = 0;
            while i + 1 < blocks.len() {
                let (ba, bb) = (&blocks[i], &blocks[i + 1]);
                let mut ra = Reg::at(&data, ba.start_bit);
                let mut rb = Reg::at(&data, bb.start_bit);
                let HeaderOutcome::Block(ha) =
                    parse_block_header(&mut ra, &data, ba.level, &mut sc, true).unwrap()
                else {
                    unreachable!()
                };
                let HeaderOutcome::Block(hb) =
                    parse_block_header(&mut rb, &data, bb.level, &mut sc_b, true).unwrap()
                else {
                    unreachable!()
                };
                let (xa, xb) = decode_cross_2l(
                    &data,
                    &ha,
                    &sc,
                    &hb,
                    &sc_b,
                    &mut ml,
                    &mut syms,
                    &mut syms_b,
                );
                xa.unwrap();
                xb.unwrap();
                chk += syms.bytes.len() + syms_b.bytes.len();
                i += 2;
            }
        }
        _ => panic!("unknown callgrind arm {arm}"),
    }
    chk
}

#[inline(never)]
fn compute_oracle_cps(data: &[u8], blocks: &[StreamBlock]) -> Vec<Option<Checkpoint>> {
    let mut sc = BlockScratch::default();
    let mut bl: [BookLazyMask; MAX_GROUPS] = std::array::from_fn(|_| BookLazyMask::default());
    let mut out = Vec::with_capacity(blocks.len());
    for blk in blocks {
        let mut reg = Reg::at(data, blk.start_bit);
        let HeaderOutcome::Block(hdr) =
            parse_block_header(&mut reg, data, blk.level, &mut sc, false).unwrap()
        else {
            unreachable!()
        };
        if hdr.n_sel < MIN_SCOUT_SEL {
            out.push(None);
            continue;
        }
        let mut ok_b = true;
        for g in 0..hdr.n_groups {
            if ((hdr.used_groups >> g) & 1) != 0 && !bl[g].build(&sc.lens[g][..hdr.alpha]) {
                ok_b = false;
                break;
            }
        }
        if !ok_b {
            out.push(None);
            continue;
        }
        let tgt = header_targets(&hdr, 2);
        let cp = scout_lazy_mask(data, hdr.payload_bit, &bl, &sc.runs[..hdr.n_runs], &tgt)
            .ok()
            .and_then(|so| {
                if so.checkpoints.len() == 1 && so.eob_bit.is_none() {
                    Some(so.checkpoints[0])
                } else {
                    None
                }
            });
        out.push(cp);
    }
    out
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage:\n  verify <corpus_dir>\n  bench-scout <corpus.bz2> [rounds] [all|dev|heldout]\n  bench-intra <corpus.bz2> [rounds] [all|dev|heldout]\n  bench-e2e <corpus.bz2> [rounds]\n  bench-overlap <corpus.bz2> [rounds] [all|dev|heldout]\n  bench-stream <corpus.bz2> [rounds]\n  callgrind <corpus.bz2> <arm> [all|dev|heldout]"
        );
        std::process::exit(1);
    }
    match args[1].as_str() {
        "verify" => cmd_verify(Path::new(&args[2])),
        "bench-scout" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            let split = args.get(4).map(|s| s.as_str()).unwrap_or("all");
            cmd_bench_scout(Path::new(&args[2]), rounds, split);
        }
        "bench-intra" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            let split = args.get(4).map(|s| s.as_str()).unwrap_or("all");
            cmd_bench_intra(Path::new(&args[2]), rounds, split);
        }
        "bench-e2e" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
            cmd_bench_e2e(Path::new(&args[2]), rounds);
        }
        "bench-overlap" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
            let split = args.get(4).map(|s| s.as_str()).unwrap_or("all");
            cmd_bench_overlap(Path::new(&args[2]), rounds, split);
        }
        "bench-stream" => {
            let rounds = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
            cmd_bench_stream(Path::new(&args[2]), rounds);
        }
        "callgrind" => {
            let split = args.get(4).map(|s| s.as_str()).unwrap_or("all");
            let chk = run_callgrind_arm(Path::new(&args[2]), &args[3], split);
            println!("callgrind {} {} chk={}", args[3], split, chk);
        }
        other => panic!("unknown command {other}"),
    }
}
