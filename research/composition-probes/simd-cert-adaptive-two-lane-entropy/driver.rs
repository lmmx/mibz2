//! Unified verification, malformed-input parity, and paired measurement driver for
//! `simd-cert-adaptive-two-lane-entropy` (Experiments 1, 2, 3).
#![forbid(unsafe_code)]

use std::io::Read;
use std::path::Path;
use std::time::Instant;

use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use mibz2::cert_pool::{
    decode_bz2l, decode_cert_pool, thread_schedstat_ns, CertPoolConfig,
};
use mibz2::discovery::{
    exhaustive_finder_check, find_f0_ref, find_m1_f4_block, find_m2_swar_2b, find_m3_avx2_2b,
    find_m4_avx2_3b, header_prefilter, read48,
};
use mibz2::entropy2l::{
    certify_header, decode_certified_single, decode_two_certified_adaptive, CertResult,
    TwoLaneScratch, BUDGET_SELECTOR_LOCALITY,
};
use mibz2::pooled::{block_magics, decode_pooled_with, find_blocks_inline};
use mibz2::{decode_parallel, BzReader};

/// Ordered little-endian u64 stream fold (matches pool-vs-reader-regime & flat-spelling-tour-factorial).
struct StreamFold {
    acc: u64,
    len: u64,
    tail: [u8; 8],
    tlen: usize,
}

impl StreamFold {
    fn new() -> Self {
        Self {
            acc: 0,
            len: 0,
            tail: [0; 8],
            tlen: 0,
        }
    }

    #[inline]
    fn update(&mut self, mut bytes: &[u8]) {
        self.len += bytes.len() as u64;
        if self.tlen > 0 {
            let need = (8 - self.tlen).min(bytes.len());
            self.tail[self.tlen..self.tlen + need].copy_from_slice(&bytes[..need]);
            self.tlen += need;
            bytes = &bytes[need..];
            if self.tlen == 8 {
                let w = u64::from_le_bytes(self.tail);
                self.acc = self.acc.rotate_left(7).wrapping_add(w);
                self.tlen = 0;
            }
        }
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            let w = u64::from_le_bytes(c.try_into().unwrap());
            self.acc = self.acc.rotate_left(7).wrapping_add(w);
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            self.tail[..rem.len()].copy_from_slice(rem);
            self.tlen = rem.len();
        }
    }

    fn finish(mut self) -> (u64, u64) {
        if self.tlen > 0 {
            for b in &mut self.tail[self.tlen..] {
                *b = 0;
            }
            let w = u64::from_le_bytes(self.tail);
            self.acc = self.acc.rotate_left(7).wrapping_add(w);
        }
        (self.len, self.acc)
    }
}

/// Read Linux `/proc/self/status` `VmHWM` (KiB) and `/proc/self/stat` CPU ticks / faults.
fn read_proc_metrics() -> (u64, u64, u64, u64) {
    let mut vm_hwm = 0u64;
    let mut nvcsw = 0u64;
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                vm_hwm = rest
                    .split_whitespace()
                    .next()
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("voluntary_ctxt_switches:") {
                nvcsw = rest
                    .split_whitespace()
                    .next()
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(0);
            }
        }
    }
    let mut minflt = 0u64;
    let mut cpu_ticks = 0u64;
    if let Ok(s) = std::fs::read_to_string("/proc/self/stat") {
        if let Some(rparen) = s.rfind(')') {
            let fields: Vec<&str> = s[rparen + 2..].split_whitespace().collect();
            // After comm+state: index 7 is minflt (field 10), 11 is utime (field 14), 12 is stime (field 15)
            minflt = fields.get(7).and_then(|x| x.parse().ok()).unwrap_or(0);
            let utime: u64 = fields.get(11).and_then(|x| x.parse().ok()).unwrap_or(0);
            let stime: u64 = fields.get(12).and_then(|x| x.parse().ok()).unwrap_or(0);
            cpu_ticks = utime + stime;
        }
    }
    (vm_hwm, minflt, nvcsw, cpu_ticks)
}

#[cfg(feature = "ft_overlay")]
fn enable_ft(on: bool) {
    mibz2::configure(on);
}

#[cfg(not(feature = "ft_overlay"))]
fn enable_ft(_on: bool) {}

#[cfg(feature = "ft_overlay")]
fn ft_stats() -> [usize; 5] {
    mibz2::stats()
}

#[cfg(not(feature = "ft_overlay"))]
fn ft_stats() -> [usize; 5] {
    [0; 5]
}

fn thrash_l3(mb: usize) -> u64 {
    if mb == 0 {
        return 0;
    }
    let n = mb * 1024 * 1024;
    let mut buf = vec![0xA5u8; n];
    let mut acc = 0u64;
    for i in (0..n).step_by(64) {
        buf[i] = buf[i].wrapping_add(1);
        acc = acc.wrapping_add(buf[i] as u64);
    }
    std::hint::black_box(acc)
}

// ============================================================================
// Experiment 2: Paid full-stream entropy acquisition (E0..E5)
// ============================================================================

struct EntropySummary {
    blocks: usize,
    total_syms: u64,
    syms_hash: u64,
    discovery_ns: u64,
    pairs_2l: usize,
    table_hist: [usize; 7],
    runt_blocks: usize,
}

#[inline]
fn hash_syms(h: &mut u64, crc: u32, orig_ptr: u32, end_bit: u64, syms: &[u16]) {
    *h = h.rotate_left(5) ^ (crc as u64);
    *h = h.rotate_left(7) ^ (orig_ptr as u64);
    *h = h.rotate_left(9) ^ end_bit;
    *h = h.rotate_left(11) ^ (syms.len() as u64);
    for &s in syms {
        *h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(s as u64);
    }
}

fn header_level(data: &[u8], bit: u64) -> Option<u32> {
    if bit % 8 != 0 || bit < 32 {
        return None;
    }
    match data.get((bit / 8 - 4) as usize..(bit / 8) as usize)? {
        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => Some((l - b'0') as u32),
        _ => None,
    }
}

fn run_entropy_e0_serial(data: &[u8]) -> Result<EntropySummary, String> {
    let mut sc = ScanScratch::default();
    let mut syms = Vec::new();
    let mut bit = 0u64;
    let mut first = true;
    let mut blocks = 0usize;
    let mut total_syms = 0u64;
    let mut sh = 0u64;
    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && !first {
            break;
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(format!("bad stream header at {at}")),
        };
        first = false;
        bit += 32;
        loop {
            let mut br = Bits::at(data, bit);
            match read_item_with_scratch(&mut br, level, std::mem::take(&mut syms), &mut sc) {
                Ok(Item::Block(b)) if !br.overran() => {
                    let end = br.bit_pos();
                    blocks += 1;
                    total_syms += b.syms.len() as u64;
                    hash_syms(&mut sh, b.crc, b.orig_ptr, end, &b.syms);
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) if !br.overran() => {
                    bit = br.bit_pos().div_ceil(8) * 8;
                    break;
                }
                Ok(_) => return Err(format!("overran at bit {bit}")),
                Err((k, _)) => return Err(format!("err {k} at bit {bit}")),
            }
        }
    }
    Ok(EntropySummary {
        blocks,
        total_syms,
        syms_hash: sh,
        discovery_ns: 0,
        pairs_2l: 0,
        table_hist: [0; 7],
        runt_blocks: 0,
    })
}

fn run_entropy_cert(data: &[u8], l1_budget: u8) -> Result<EntropySummary, String> {
    let dt0 = Instant::now();
    let mut cands = Vec::new();
    let mut cold = 0u64;
    find_m3_avx2_2b(data, 0, data.len(), &mut cands, &mut cold);
    let discovery_ns = dt0.elapsed().as_nanos() as u64;

    let mut ts = TwoLaneScratch::default();
    let mut syms_a = Vec::new();
    let mut syms_b = Vec::new();
    let mut bit = 0u64;
    let mut first = true;
    let mut blocks = 0usize;
    let mut total_syms = 0u64;
    let mut sh = 0u64;
    let mut pairs_2l = 0usize;
    let mut table_hist = [0usize; 7];
    let mut runt_blocks = 0usize;

    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && !first {
            break;
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(format!("bad stream header at {at}")),
        };
        first = false;
        bit += 32;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    match read_item_with_scratch(&mut br, level, Vec::new(), &mut ts.a) {
                        Ok(Item::End(_)) if !br.overran() => {
                            bit = br.bit_pos().div_ceil(8) * 8;
                            break;
                        }
                        _ => return Err(format!("bad end at {bit}")),
                    }
                }
                Some(BLOCK_MAGIC) => {
                    let next_cand = if l1_budget > 0 {
                        cands
                            .binary_search(&bit)
                            .ok()
                            .and_then(|p| cands.get(p + 1).copied())
                            .filter(|&nb| header_level(data, nb).is_none())
                    } else {
                        None
                    };
                    if let Some(bit_b) = next_cand {
                        let ha = certify_header(data, bit, level, &mut ts.a, &mut ts.hdr_a);
                        let hb = certify_header(data, bit_b, level, &mut ts.b, &mut ts.hdr_b);
                        if matches!(ha, Ok(CertResult::Block)) && matches!(hb, Ok(CertResult::Block))
                        {
                            let out = decode_two_certified_adaptive(
                                data,
                                &mut ts,
                                std::mem::take(&mut syms_a),
                                std::mem::take(&mut syms_b),
                                l1_budget,
                            );
                            if out.used_two_lane {
                                pairs_2l += 1;
                            }
                            match (out.a, out.b) {
                                (Ok((sa, end_a)), Ok((sb, end_b))) if end_a == bit_b => {
                                    table_hist[ts.hdr_a.active_tables as usize] += 1;
                                    table_hist[ts.hdr_b.active_tables as usize] += 1;
                                    if ts.hdr_a.n_sel < 64 {
                                        runt_blocks += 1;
                                    }
                                    if ts.hdr_b.n_sel < 64 {
                                        runt_blocks += 1;
                                    }
                                    blocks += 2;
                                    total_syms += (sa.syms.len() + sb.syms.len()) as u64;
                                    hash_syms(&mut sh, sa.crc, sa.orig_ptr, end_a, &sa.syms);
                                    hash_syms(&mut sh, sb.crc, sb.orig_ptr, end_b, &sb.syms);
                                    syms_a = sa.syms;
                                    syms_b = sb.syms;
                                    bit = end_b;
                                    continue;
                                }
                                (Ok((sa, end_a)), rb) => {
                                    // bit_b was a false magic inside block A
                                    table_hist[ts.hdr_a.active_tables as usize] += 1;
                                    if ts.hdr_a.n_sel < 64 {
                                        runt_blocks += 1;
                                    }
                                    blocks += 1;
                                    total_syms += sa.syms.len() as u64;
                                    hash_syms(&mut sh, sa.crc, sa.orig_ptr, end_a, &sa.syms);
                                    syms_a = sa.syms;
                                    syms_b = match rb {
                                        Ok((sb, _)) => sb.syms,
                                        Err((_, s)) => s,
                                    };
                                    bit = end_a;
                                    continue;
                                }
                                _ => return Err(format!("pair decode fail at {bit}")),
                            }
                        }
                    }
                    // Single block
                    match certify_header(data, bit, level, &mut ts.a, &mut ts.hdr_a) {
                        Ok(CertResult::Block) => {
                            let (sa, end_a) = decode_certified_single(
                                data,
                                &ts.hdr_a,
                                &mut ts.a,
                                std::mem::take(&mut syms_a),
                            )
                            .map_err(|(k, _)| format!("single err {k} at {bit}"))?;
                            table_hist[ts.hdr_a.active_tables as usize] += 1;
                            if ts.hdr_a.n_sel < 64 {
                                runt_blocks += 1;
                            }
                            blocks += 1;
                            total_syms += sa.syms.len() as u64;
                            hash_syms(&mut sh, sa.crc, sa.orig_ptr, end_a, &sa.syms);
                            syms_a = sa.syms;
                            bit = end_a;
                        }
                        _ => return Err(format!("cert fail at {bit}")),
                    }
                }
                _ => return Err(format!("unexpected magic at {bit}")),
            }
        }
    }

    Ok(EntropySummary {
        blocks,
        total_syms,
        syms_hash: sh,
        discovery_ns,
        pairs_2l,
        table_hist,
        runt_blocks,
    })
}

/// Attempt 2 rolling cross-stream / cross-runt large-block pairing with exact 1-slot cache.
/// Pairs every large block (`n_sel >= 64`) with the next large block ahead in `cands` even across
/// runt blocks or stream headers, verifying exact bit-chain order and hashing in exact stream order.
fn run_entropy_cert_r1(data: &[u8], l1_budget: u8) -> Result<EntropySummary, String> {
    let dt0 = Instant::now();
    let mut raw_cands = Vec::new();
    let mut cold = 0u64;
    find_m3_avx2_2b(data, 0, data.len(), &mut raw_cands, &mut cold);
    let mut last_lv = 9u32;
    let mut large_cands: Vec<(u64, u32)> = Vec::with_capacity(raw_cands.len());
    for &b in &raw_cands {
        if let Some(lv) = header_level(data, b) {
            last_lv = lv;
        }
        if let Some(n_sel) = header_prefilter(data, b, last_lv) {
            if n_sel >= 64 {
                large_cands.push((b, last_lv));
            }
        }
    }
    let discovery_ns = dt0.elapsed().as_nanos() as u64;

    let mut ts = TwoLaneScratch::default();
    let mut syms_a = Vec::new();
    let mut syms_b = Vec::new();
    let mut cached: Option<(u64, u32, mibz2::block::Symbols, u64, u8)> = None;
    let mut bit = 0u64;
    let mut first = true;
    let mut blocks = 0usize;
    let mut total_syms = 0u64;
    let mut sh = 0u64;
    let mut pairs_2l = 0usize;
    let mut table_hist = [0usize; 7];
    let mut runt_blocks = 0usize;
    let mut large_cursor = 0usize;

    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && !first {
            break;
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(format!("bad stream header at {at}")),
        };
        first = false;
        bit += 32;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    match read_item_with_scratch(&mut br, level, Vec::new(), &mut ts.a) {
                        Ok(Item::End(_)) if !br.overran() => {
                            bit = br.bit_pos().div_ceil(8) * 8;
                            break;
                        }
                        _ => return Err(format!("bad end at {bit}")),
                    }
                }
                Some(BLOCK_MAGIC) => {
                    // Check if exact 1-slot lookahead cache already holds this block!
                    if let Some((cb, clv, sym, end_c, act_tbl)) = cached.take() {
                        if cb == bit && clv == level {
                            table_hist[act_tbl as usize] += 1;
                            blocks += 1;
                            total_syms += sym.syms.len() as u64;
                            hash_syms(&mut sh, sym.crc, sym.orig_ptr, end_c, &sym.syms);
                            syms_b = sym.syms;
                            bit = end_c;
                            continue;
                        } else if cb > bit {
                            // Keep cache for its upcoming large block while we decode intervening runt!
                            cached = Some((cb, clv, sym, end_c, act_tbl));
                        } else {
                            // False magic or skipped candidate: drop and recycle its vec
                            syms_b = sym.syms;
                        }
                    }

                    // Advance large_cursor to >= bit
                    while large_cursor < large_cands.len() && large_cands[large_cursor].0 < bit {
                        large_cursor += 1;
                    }
                    let is_cur_large =
                        large_cursor < large_cands.len() && large_cands[large_cursor].0 == bit;
                    if l1_budget > 0 && cached.is_none() && is_cur_large && large_cursor + 1 < large_cands.len() {
                        let (bit_b, lv_b) = large_cands[large_cursor + 1];
                        let ha = certify_header(data, bit, level, &mut ts.a, &mut ts.hdr_a);
                        let hb = certify_header(data, bit_b, lv_b, &mut ts.b, &mut ts.hdr_b);
                        if matches!(ha, Ok(CertResult::Block)) && matches!(hb, Ok(CertResult::Block)) {
                            let out = decode_two_certified_adaptive(
                                data,
                                &mut ts,
                                std::mem::take(&mut syms_a),
                                std::mem::take(&mut syms_b),
                                l1_budget,
                            );
                            if out.used_two_lane {
                                pairs_2l += 1;
                            }
                            match (out.a, out.b) {
                                (Ok((sa, end_a)), Ok((sb, end_b))) => {
                                    table_hist[ts.hdr_a.active_tables as usize] += 1;
                                    blocks += 1;
                                    total_syms += sa.syms.len() as u64;
                                    hash_syms(&mut sh, sa.crc, sa.orig_ptr, end_a, &sa.syms);
                                    syms_a = sa.syms;
                                    if end_a == bit_b && lv_b == level {
                                        // Adjacent same-stream: consume B immediately!
                                        table_hist[ts.hdr_b.active_tables as usize] += 1;
                                        blocks += 1;
                                        total_syms += sb.syms.len() as u64;
                                        hash_syms(&mut sh, sb.crc, sb.orig_ptr, end_b, &sb.syms);
                                        syms_b = sb.syms;
                                        bit = end_b;
                                    } else if bit_b >= end_a {
                                        // Non-adjacent (intervening runt or stream header): cache B!
                                        cached = Some((bit_b, lv_b, sb, end_b, ts.hdr_b.active_tables));
                                        bit = end_a;
                                    } else {
                                        // bit_b was inside block A (false magic): discard B
                                        syms_b = sb.syms;
                                        bit = end_a;
                                    }
                                    continue;
                                }
                                (Ok((sa, end_a)), Err((_, sb_v))) => {
                                    table_hist[ts.hdr_a.active_tables as usize] += 1;
                                    blocks += 1;
                                    total_syms += sa.syms.len() as u64;
                                    hash_syms(&mut sh, sa.crc, sa.orig_ptr, end_a, &sa.syms);
                                    syms_a = sa.syms;
                                    syms_b = sb_v;
                                    bit = end_a;
                                    continue;
                                }
                                _ => return Err(format!("r1 pair decode fail at {bit}")),
                            }
                        }
                    }

                    // Single block (runt, tail large block, or l1_budget == 0)
                    match certify_header(data, bit, level, &mut ts.a, &mut ts.hdr_a) {
                        Ok(CertResult::Block) => {
                            let (sa, end_a) = decode_certified_single(
                                data,
                                &ts.hdr_a,
                                &mut ts.a,
                                std::mem::take(&mut syms_a),
                            )
                            .map_err(|(k, _)| format!("r1 single err {k} at {bit}"))?;
                            table_hist[ts.hdr_a.active_tables as usize] += 1;
                            if ts.hdr_a.n_sel < 64 {
                                runt_blocks += 1;
                            }
                            blocks += 1;
                            total_syms += sa.syms.len() as u64;
                            hash_syms(&mut sh, sa.crc, sa.orig_ptr, end_a, &sa.syms);
                            syms_a = sa.syms;
                            bit = end_a;
                        }
                        _ => return Err(format!("r1 cert fail at {bit}")),
                    }
                }
                _ => return Err(format!("unexpected magic at {bit}")),
            }
        }
    }

    Ok(EntropySummary {
        blocks,
        total_syms,
        syms_hash: sh,
        discovery_ns,
        pairs_2l,
        table_hist,
        runt_blocks,
    })
}

// ============================================================================
// Verification & Malformed-Input Parity Suite
// ============================================================================

fn run_bz_fold(data: &[u8], workers: usize, slots: usize) -> Result<(u64, u64), mibz2::Error> {
    let owned: std::sync::Arc<[u8]> = std::sync::Arc::from(data);
    let mut reader = BzReader::parallel_with(
        std::io::Cursor::new(owned),
        workers,
        slots,
        mibz2::Kernels::detect(),
    );
    let mut buf = vec![0u8; 256 * 1024];
    let mut fold = StreamFold::new();
    loop {
        let n = reader.read(&mut buf).map_err(|_| {
            // Fall back to decode_parallel error extraction on IO error
            decode_parallel(data, workers).unwrap_err()
        })?;
        if n == 0 {
            break;
        }
        fold.update(&buf[..n]);
    }
    Ok(fold.finish())
}

fn cmd_verify(corpus_dir: &Path) {
    enable_ft(cfg!(feature = "ft_overlay"));
    // 1. Exhaustive finder mathematical proof test
    let n_cases = exhaustive_finder_check().expect("exhaustive finder check failed");
    println!("PASS exhaustive_finder: cases={n_cases}");

    // 2. Real-corpus finder + entropy + full end-to-end verification
    let corpora = ["wikidata.bz2", "text.bz2", "random.bz2", "runs.bz2", "multistream.bz2"];
    for name in corpora {
        let path = corpus_dir.join(name);
        let data = std::fs::read(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));

        // Finder parity across all 5 finders (note: M0_pooled uses block_magics)
        let mut r0 = Vec::new();
        let mut r1 = Vec::new();
        let mut r2 = Vec::new();
        let mut r3 = Vec::new();
        let mut r4 = Vec::new();
        let mut c1 = 0u64;
        let mut c2 = 0u64;
        let mut c3 = 0u64;
        let mut c4 = 0u64;
        find_f0_ref(&data, 0, data.len(), &mut r0);
        let rm0 = block_magics(&data, 1);
        find_m1_f4_block(&data, 0, data.len(), &mut r1, &mut c1);
        find_m2_swar_2b(&data, 0, data.len(), &mut r2, &mut c2);
        find_m3_avx2_2b(&data, 0, data.len(), &mut r3, &mut c3);
        find_m4_avx2_3b(&data, 0, data.len(), &mut r4, &mut c4);
        assert_eq!(rm0, r0, "{name}: M0_pooled != F0");
        assert_eq!(r1, r0, "{name}: M1_f4_block != F0");
        assert_eq!(r2, r0, "{name}: M2_swar_2b != F0");
        assert_eq!(r3, r0, "{name}: M3_avx2_2b != F0");
        assert_eq!(r4, r0, "{name}: M4_avx2_3b != F0");

        // Entropy symbol-for-symbol parity across E0..E4 + Attempt 2 rolling pairing R1
        let e0 = run_entropy_e0_serial(&data).expect("E0 failed");
        for (ename, bud) in [("E1_1L", 0u8), ("E2_2L_all", 12), ("E3_2L_7", 7), ("E4_2L_6", 6)] {
            let ex = run_entropy_cert(&data, bud).expect(ename);
            assert_eq!(ex.blocks, e0.blocks, "{name} {ename} blocks");
            assert_eq!(ex.total_syms, e0.total_syms, "{name} {ename} total_syms");
            assert_eq!(ex.syms_hash, e0.syms_hash, "{name} {ename} syms_hash");
        }
        for (ename, bud) in [
            ("E2_r1_all", 12u8),
            ("E6_r1_sel", BUDGET_SELECTOR_LOCALITY),
        ] {
            let ex = run_entropy_cert_r1(&data, bud).expect(ename);
            assert_eq!(ex.blocks, e0.blocks, "{name} {ename} blocks");
            assert_eq!(ex.total_syms, e0.total_syms, "{name} {ename} total_syms");
            assert_eq!(ex.syms_hash, e0.syms_hash, "{name} {ename} syms_hash");
        }
        let e3 = run_entropy_cert(&data, 7).unwrap();
        let e2_r1 = run_entropy_cert_r1(&data, 12).unwrap();
        let e6_r1 = run_entropy_cert_r1(&data, BUDGET_SELECTOR_LOCALITY).unwrap();

        // Full end-to-end byte-fold parity across BZ, BZ2L, P0, CP1, CP2, CP2_r1, CP2_sel_r1
        let want_bytes = decode_parallel(&data, 2).expect("decode_parallel ref");
        let mut wf = StreamFold::new();
        wf.update(&want_bytes);
        let want = wf.finish();

        let bz = run_bz_fold(&data, 2, 8).expect("BZ");
        assert_eq!(bz, want, "{name}: BZ mismatch");

        let mut f_bz2l = StreamFold::new();
        let st_bz2l = decode_bz2l(&data, 2, 8, 7, |b| f_bz2l.update(b)).expect("BZ2L");
        assert_eq!(f_bz2l.finish(), want, "{name}: BZ2L mismatch");
        assert!(!st_bz2l.fallback, "{name}: unexpected BZ2L fallback");

        let mut f_p0 = StreamFold::new();
        decode_pooled_with(&data, 2, 2, |b| f_p0.update(b)).expect("P0");
        assert_eq!(f_p0.finish(), want, "{name}: P0 mismatch");

        for (cname, cfg) in [
            (
                "CP1",
                CertPoolConfig {
                    workers: 2,
                    window: 4,
                    l1_table_budget: 0,
                    caller_assist: true,
                    use_avx2: true,
                    coalesce_runts: true,
                },
            ),
            (
                "CP2",
                CertPoolConfig {
                    workers: 2,
                    window: 4,
                    l1_table_budget: 7,
                    caller_assist: true,
                    use_avx2: true,
                    coalesce_runts: true,
                },
            ),
            (
                "CP2_r1",
                CertPoolConfig {
                    workers: 2,
                    window: 4,
                    l1_table_budget: 12,
                    caller_assist: false,
                    use_avx2: true,
                    coalesce_runts: true,
                },
            ),
            (
                "CP2_sel_r1",
                CertPoolConfig {
                    workers: 2,
                    window: 4,
                    l1_table_budget: BUDGET_SELECTOR_LOCALITY,
                    caller_assist: false,
                    use_avx2: true,
                    coalesce_runts: true,
                },
            ),
            (
                "CP2_f4",
                CertPoolConfig {
                    workers: 2,
                    window: 4,
                    l1_table_budget: 7,
                    caller_assist: false,
                    use_avx2: false,
                    coalesce_runts: true,
                },
            ),
        ] {
            let mut f = StreamFold::new();
            let st = decode_cert_pool(&data, cfg, |b| f.update(b)).expect(cname);
            assert_eq!(f.finish(), want, "{name}: {cname} mismatch");
            assert!(!st.fallback, "{name}: unexpected {cname} fallback");
        }

        println!(
            "PASS corpus={name}: blocks={} raw={} fold={} hits={} cold(M1/M2/M3/M4)={}/{}/{}/{} pairs2L(b7/r1_all/r1_sel)={}/{}/{} runts={} tbl_hist={:?}",
            e0.blocks,
            want.0,
            want.1,
            r0.len(),
            c1,
            c2,
            c3,
            c4,
            e3.pairs_2l,
            e2_r1.pairs_2l,
            e6_r1.pairs_2l,
            e3.runt_blocks,
            &e3.table_hist[1..]
        );
    }

    // 3. Malformed-input exact Error { kind, block, bit } parity (>= 48 damaged streams)
    let base_data = std::fs::read(corpus_dir.join("multistream.bz2")).unwrap();
    let mut damaged: Vec<(String, Vec<u8>)> = Vec::new();
    // Empty, short, garbage
    for (label, bytes) in [
        ("empty", vec![]),
        ("len1", vec![b'B']),
        ("len3", b"BZh".to_vec()),
        ("bad_level0", b"BZh0".to_vec()),
        ("bad_levelA", b"BZhA".to_vec()),
        ("hdr_only", b"BZh9".to_vec()),
        ("bad_magic", b"BZh9\x00\x00\x00\x00\x00\x00\x00\x00".to_vec()),
    ] {
        damaged.push((label.into(), bytes));
    }
    // Truncations across stream headers, block headers, payloads, and end trailers
    for frac in [5usize, 10, 14, 20, 32, 64, 128, 512, 2048, 8192, 32768, 100000, 300000] {
        if frac < base_data.len() {
            damaged.push((format!("trunc_{frac}"), base_data[..frac].to_vec()));
        }
    }
    damaged.push(("trunc_end_1".into(), base_data[..base_data.len() - 1].to_vec()));
    damaged.push(("trunc_end_4".into(), base_data[..base_data.len() - 4].to_vec()));
    // Trailing garbage
    {
        let mut g = base_data.clone();
        g.push(0x42);
        damaged.push(("trailing_1b".into(), g));
        let mut g2 = base_data.clone();
        g2.extend_from_slice(b"BZh9");
        damaged.push(("trailing_hdr".into(), g2));
    }
    // Bit flips at 24 distinct offsets (header, CRC, randomised bit, orig_ptr, selectors, Huffman, trailer)
    for &off in &[
        0usize, 3, 4, 9, 10, 12, 14, 16, 18, 22, 30, 50, 100, 250, 1000, 4000, 12000, 40000,
        90000, 200000, 400000,
    ] {
        if off < base_data.len() {
            let mut v = base_data.clone();
            v[off] ^= 0x80;
            damaged.push((format!("flip_hi_{off}"), v));
            let mut v2 = base_data.clone();
            v2[off] ^= 0x01;
            damaged.push((format!("flip_lo_{off}"), v2));
        }
    }
    // Planted literal BLOCK_MAGIC inside trailing garbage after valid stream
    {
        let mut v = base_data.clone();
        v.extend_from_slice(&BLOCK_MAGIC.to_be_bytes()[2..8]);
        damaged.push(("trailing_planted_magic".into(), v));
    }

    let mut errs_checked = 0usize;
    let mut oks_checked = 0usize;
    for (label, bytes) in &damaged {
        let want = decode_parallel(bytes, 2);
        let got_cp1 = {
            let mut out = Vec::new();
            decode_cert_pool(
                bytes,
                CertPoolConfig {
                    workers: 2,
                    window: 4,
                    l1_table_budget: 0,
                    caller_assist: true,
                    use_avx2: true,
                    coalesce_runts: true,
                },
                |b| out.extend_from_slice(b),
            )
            .map(|_| out)
        };
        let got_cp2 = {
            let mut out = Vec::new();
            decode_cert_pool(
                bytes,
                CertPoolConfig {
                    workers: 2,
                    window: 4,
                    l1_table_budget: 7,
                    caller_assist: true,
                    use_avx2: true,
                    coalesce_runts: true,
                },
                |b| out.extend_from_slice(b),
            )
            .map(|_| out)
        };
        let got_cp2_r1 = {
            let mut out = Vec::new();
            decode_cert_pool(
                bytes,
                CertPoolConfig {
                    workers: 2,
                    window: 4,
                    l1_table_budget: 12,
                    caller_assist: false,
                    use_avx2: true,
                    coalesce_runts: true,
                },
                |b| out.extend_from_slice(b),
            )
            .map(|_| out)
        };
        let got_bz2l = {
            let mut out = Vec::new();
            decode_bz2l(bytes, 2, 8, 7, |b| out.extend_from_slice(b)).map(|_| out)
        };
        match (&want, &got_cp1, &got_cp2, &got_cp2_r1, &got_bz2l) {
            (Ok(w), Ok(a), Ok(b), Ok(r1), Ok(c)) => {
                assert_eq!(a, w, "damaged {label}: CP1 bytes mismatch");
                assert_eq!(b, w, "damaged {label}: CP2 bytes mismatch");
                assert_eq!(r1, w, "damaged {label}: CP2_r1 bytes mismatch");
                assert_eq!(c, w, "damaged {label}: BZ2L bytes mismatch");
                oks_checked += 1;
            }
            (Err(ew), Err(ea), Err(eb), Err(er1), Err(ec)) => {
                assert_eq!(ea, ew, "damaged {label}: CP1 err {ea:?} != {ew:?}");
                assert_eq!(eb, ew, "damaged {label}: CP2 err {eb:?} != {ew:?}");
                assert_eq!(er1, ew, "damaged {label}: CP2_r1 err {er1:?} != {ew:?}");
                assert_eq!(ec, ew, "damaged {label}: BZ2L err {ec:?} != {ew:?}");
                errs_checked += 1;
            }
            _ => panic!(
                "damaged {label}: Ok/Err divergence want={:?} cp1={:?} cp2={:?} cp2_r1={:?} bz2l={:?}",
                want.as_ref().map(|v| v.len()),
                got_cp1.as_ref().map(|v| v.len()),
                got_cp2.as_ref().map(|v| v.len()),
                got_cp2_r1.as_ref().map(|v| v.len()),
                got_bz2l.as_ref().map(|v| v.len()),
            ),
        }
    }
    println!(
        "PASS malformed_parity: total={} exact_errs={} exact_oks={}",
        damaged.len(),
        errs_checked,
        oks_checked
    );
}

// ============================================================================
// Timed Commands: exp1, exp2, exp3
// ============================================================================

fn cmd_exp1(corpus_path: &Path, arm: &str, cold_mb: usize) {
    let data = std::fs::read(corpus_path).expect("read corpus");
    let _ = thrash_l3(cold_mb);
    let mut out = Vec::with_capacity(2048);
    let mut cold_checks = 0u64;
    let (e0, w0) = thread_schedstat_ns();
    let t0 = Instant::now();
    match arm {
        "M0_pooled" => {
            out = block_magics(&data, 1);
        }
        "M1_f4_block" => find_m1_f4_block(&data, 0, data.len(), &mut out, &mut cold_checks),
        "M2_swar_2b" => find_m2_swar_2b(&data, 0, data.len(), &mut out, &mut cold_checks),
        "M3_avx2_2b" => find_m3_avx2_2b(&data, 0, data.len(), &mut out, &mut cold_checks),
        "M4_avx2_3b" => find_m4_avx2_3b(&data, 0, data.len(), &mut out, &mut cold_checks),
        _ => panic!("unknown exp1 arm: {arm}"),
    }
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (e1, w1) = thread_schedstat_ns();
    let exec_ns = e1.saturating_sub(e0);
    let wait_ns = w1.saturating_sub(w0);
    let gb_s_exec = if exec_ns > 0 {
        (data.len() as f64) / (exec_ns as f64)
    } else {
        0.0
    };
    let gb_s_wall = if wall_ns > 0 {
        (data.len() as f64) / (wall_ns as f64)
    } else {
        0.0
    };
    let hash: u64 = out.iter().fold(0u64, |a, &b| a.rotate_left(5) ^ b);
    println!(
        "arm={arm}\tbytes={}\twall_ms={:.4}\texec_ms={:.4}\twait_ms={:.4}\tgb_s_exec={:.3}\tgb_s_wall={:.3}\thits={}\tcold_checks={}\thash={hash}",
        data.len(),
        wall_ns as f64 / 1e6,
        exec_ns as f64 / 1e6,
        wait_ns as f64 / 1e6,
        gb_s_exec,
        gb_s_wall,
        out.len(),
        cold_checks,
    );
}

fn cmd_exp1_r1(corpus_path: &Path, arm: &str, cold_mb: usize, reps: usize) {
    let data = std::fs::read(corpus_path).expect("read corpus");
    let mut out = Vec::with_capacity(2048);
    let mut cold_checks = 0u64;
    let mut thrash_acc = 0u64;
    let t0 = Instant::now();
    for _ in 0..reps {
        if cold_mb > 0 {
            thrash_acc ^= thrash_l3(cold_mb);
        }
        out.clear();
        match arm {
            "M_noop" => {
                std::hint::black_box(data.len());
            }
            "M0_pooled" => {
                out = block_magics(&data, 1);
            }
            "M0_pooled_inline" => {
                out = find_blocks_inline(&data);
            }
            "M1_f4_block" => find_m1_f4_block(&data, 0, data.len(), &mut out, &mut cold_checks),
            "M2_swar_2b" => find_m2_swar_2b(&data, 0, data.len(), &mut out, &mut cold_checks),
            "M3_avx2_2b" => find_m3_avx2_2b(&data, 0, data.len(), &mut out, &mut cold_checks),
            "M4_avx2_3b" => find_m4_avx2_3b(&data, 0, data.len(), &mut out, &mut cold_checks),
            _ => panic!("unknown exp1_r1 arm: {arm}"),
        }
        std::hint::black_box(&out);
    }
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let hash: u64 = out.iter().fold(thrash_acc & 0, |a, &b| a.rotate_left(5) ^ b);
    println!(
        "arm={arm}\tbytes={}\treps={reps}\twall_ms={:.4}\thits={}\tcold_checks={}\thash={hash}",
        data.len(),
        wall_ns as f64 / 1e6,
        out.len(),
        cold_checks / (reps.max(1) as u64),
    );
}

fn cmd_exp2(corpus_path: &Path, arm: &str) {
    let data = std::fs::read(corpus_path).expect("read corpus");
    let (e0, w0) = thread_schedstat_ns();
    let t0 = Instant::now();
    let res = match arm {
        "E0_serial" => run_entropy_e0_serial(&data),
        "E1_cert_1l" => run_entropy_cert(&data, 0),
        "E2_cert_2l_all" => run_entropy_cert(&data, 12),
        "E3_cert_2l_adapt7" => run_entropy_cert(&data, 7),
        "E4_cert_2l_adapt6" => run_entropy_cert(&data, 6),
        "E5_cert_2l_adapt8" => run_entropy_cert(&data, 8),
        "E2_2l_all_r1" => run_entropy_cert_r1(&data, 12),
        "E3_2l_adapt7_r1" => run_entropy_cert_r1(&data, 7),
        "E6_2l_sel_r1" => run_entropy_cert_r1(&data, BUDGET_SELECTOR_LOCALITY),
        _ => panic!("unknown exp2 arm: {arm}"),
    }
    .expect("entropy arm failed");
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (e1, w1) = thread_schedstat_ns();
    let (vm_hwm, minflt, _, cpu_ticks) = read_proc_metrics();
    println!(
        "arm={arm}\twall_ms={:.3}\texec_ms={:.3}\twait_ms={:.3}\tdisc_ms={:.3}\tblocks={}\tsyms={}\tpairs2l={}\tcpu_ticks={cpu_ticks}\trss_kib={vm_hwm}\tminflt={minflt}\thash={}",
        wall_ns as f64 / 1e6,
        e1.saturating_sub(e0) as f64 / 1e6,
        w1.saturating_sub(w0) as f64 / 1e6,
        res.discovery_ns as f64 / 1e6,
        res.blocks,
        res.total_syms,
        res.pairs_2l,
        res.syms_hash,
    );
}

fn cmd_exp3(corpus_path: &Path, arm: &str, workers: usize) {
    enable_ft(cfg!(feature = "ft_overlay"));
    let data = std::fs::read(corpus_path).expect("read corpus");
    let (_, _, _, ticks0) = read_proc_metrics();
    let t0 = Instant::now();
    let mut fold = StreamFold::new();
    let mut ttfc_ms = 0.0f64;
    let mut disc_ms = 0.0f64;
    let mut work_exec_ms = 0.0f64;
    let mut work_wait_ms = 0.0f64;
    let mut work_idle_ms = 0.0f64;
    let mut scan_exec_ms = 0.0f64;
    let caller_exec_ms;
    let mut pairs2l = 0u64;
    let mut runts = 0u64;
    let mut helped = 0u64;
    let mut fallback = false;

    match arm {
        "BZ" => {
            let (e0, _) = thread_schedstat_ns();
            let slots = (workers * 4).max(4);
            let mut reader = BzReader::parallel_with(
                std::io::Cursor::new(data),
                workers,
                slots,
                mibz2::Kernels::detect(),
            );
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let n = reader.read(&mut buf).expect("BZ read");
                if n == 0 {
                    break;
                }
                fold.update(&buf[..n]);
            }
            let (e1, _) = thread_schedstat_ns();
            caller_exec_ms = e1.saturating_sub(e0) as f64 / 1e6;
        }
        "BZ_2W" => {
            let (e0, _) = thread_schedstat_ns();
            let slots = (workers * 2).max(4);
            let mut reader = BzReader::parallel_with(
                std::io::Cursor::new(data),
                workers,
                slots,
                mibz2::Kernels::detect(),
            );
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let n = reader.read(&mut buf).expect("BZ_2W read");
                if n == 0 {
                    break;
                }
                fold.update(&buf[..n]);
            }
            let (e1, _) = thread_schedstat_ns();
            caller_exec_ms = e1.saturating_sub(e0) as f64 / 1e6;
        }
        "BZ2L" | "BZ2L_all" => {
            let slots = (workers * 2).max(4);
            let bud = if arm == "BZ2L_all" { 12 } else { 7 };
            let st = decode_bz2l(&data, workers, slots, bud, |b| fold.update(b)).expect(arm);
            disc_ms = st.discovery_ns as f64 / 1e6;
            scan_exec_ms = st.scanner_exec_ns as f64 / 1e6;
            work_exec_ms = st.worker_exec_ns as f64 / 1e6;
            work_wait_ms = st.worker_wait_ns as f64 / 1e6;
            work_idle_ms = st.worker_idle_ns as f64 / 1e6;
            caller_exec_ms = st.caller_exec_ns as f64 / 1e6;
            pairs2l = st.pairs_used_2l;
            fallback = st.fallback;
        }
        "P0" => {
            let (e0, _) = thread_schedstat_ns();
            decode_pooled_with(&data, workers + 1, workers, |b| fold.update(b)).expect("P0");
            let (e1, _) = thread_schedstat_ns();
            caller_exec_ms = e1.saturating_sub(e0) as f64 / 1e6;
        }
        "CP1" | "CP1_noassist" | "CP1_f4" | "CP2" | "CP2_noassist"
        | "CP1_r1" | "CP2_r1" | "CP2_sel_r1" => {
            let (l1_table_budget, caller_assist, use_avx2) = match arm {
                "CP1_r1" => (0, false, true),
                "CP2_r1" => (12, false, true),
                "CP2_sel_r1" => (BUDGET_SELECTOR_LOCALITY, false, true),
                _ => (
                    if arm.starts_with("CP2") { 7 } else { 0 },
                    !arm.ends_with("noassist"),
                    arm != "CP1_f4",
                ),
            };
            let cfg = CertPoolConfig {
                workers,
                window: (workers * 2).max(4),
                l1_table_budget,
                caller_assist,
                use_avx2,
                coalesce_runts: true,
            };
            let st = decode_cert_pool(&data, cfg, |b| fold.update(b)).expect(arm);
            ttfc_ms = st.ttfc_ns as f64 / 1e6;
            disc_ms = st.discovery_ns as f64 / 1e6;
            work_exec_ms = st.worker_exec_ns as f64 / 1e6;
            work_wait_ms = st.worker_wait_ns as f64 / 1e6;
            work_idle_ms = st.worker_idle_ns as f64 / 1e6;
            caller_exec_ms = st.caller_exec_ns as f64 / 1e6;
            pairs2l = st.pairs_used_2l;
            runts = st.runt_batches;
            helped = st.caller_helped_blocks;
            fallback = st.fallback;
        }
        _ => panic!("unknown exp3 arm: {arm}"),
    }

    let wall_ms = t0.elapsed().as_nanos() as f64 / 1e6;
    let (vm_hwm, minflt, nvcsw, ticks1) = read_proc_metrics();
    let (raw_len, acc) = fold.finish();
    let fts = ft_stats();
    println!(
        "arm={arm}\tw={workers}\twall_ms={wall_ms:.3}\tpass_ticks={}\trss_kib={vm_hwm}\tminflt={minflt}\tnvcsw={nvcsw}\tttfc_ms={ttfc_ms:.3}\tdisc_ms={disc_ms:.3}\tscan_ms={scan_exec_ms:.3}\twork_exec_ms={work_exec_ms:.3}\twork_wait_ms={work_wait_ms:.3}\twork_idle_ms={work_idle_ms:.3}\tcaller_exec_ms={caller_exec_ms:.3}\tpairs2l={pairs2l}\trunts={runts}\thelped={helped}\tfb={}\topen_tours={}\tflat_fb={}\traw={raw_len}\tfold={acc}",
        ticks1.saturating_sub(ticks0),
        u8::from(fallback),
        fts[1],
        fts[4],
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("verify") => cmd_verify(Path::new(&args[2])),
        Some("exp1") => cmd_exp1(
            Path::new(&args[2]),
            &args[3],
            args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0),
        ),
        Some("exp1_r1") => cmd_exp1_r1(
            Path::new(&args[2]),
            &args[3],
            args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0),
            args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1),
        ),
        Some("exp2") => cmd_exp2(Path::new(&args[2]), &args[3]),
        Some("exp3") => cmd_exp3(
            Path::new(&args[2]),
            &args[3],
            args[4].parse().expect("workers"),
        ),
        _ => {
            eprintln!("Usage: driver verify <corpus_dir> | exp1 <file> <arm> [cold_mb] | exp1_r1 <file> <arm> <cold_mb> <reps> | exp2 <file> <arm> | exp3 <file> <arm> <w>");
            std::process::exit(2);
        }
    }
}
