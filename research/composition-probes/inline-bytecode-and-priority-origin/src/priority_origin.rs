#![forbid(unsafe_code)]
//! Part B (`header-priority-partial-piece-origin`):
//! Complete paid acquisition-to-delivery cost ledger for Persistent III's 16:40 & 16:52
//! header-priority selector ranking, scattered entrance discovery, anonymous MTF queue
//! binding, vertex-attached local RLE1 count corrections (`D = Psi^4(I(aaaa))`), unplaced
//! piece spelling with linear GF(2) CRC combination, and late relocation on real `.bz2` bits.

use crate::crc_gf2::{combine_zero, finalize_from_zero};
use crate::inline_bc::thread_cpu_ns;
use mibz2::{
    bits::Bits,
    block::{BLOCK_MAGIC, END_MAGIC},
    ErrorKind, Kernels,
};
use std::time::Instant;

const MAX_GROUPS: usize = 6;
const MAX_ALPHA: usize = 258;
const GROUP_SIZE: usize = 50;
const LUT_BITS: usize = 10;
const LUT_SIZE: usize = 1 << LUT_BITS;

/// Fast canonical Huffman decode table for real bitstream entrance discovery.
pub(crate) struct FastHuff {
    /// Entry: `(sym as u32) | ((len as u32) << 16)` if `len <= LUT_BITS`, else `0` (slow path).
    lut: [u32; LUT_SIZE],
    base: [i32; 22],
    limit: [i32; 22],
    perm: [u16; MAX_ALPHA],
    min_len: usize,
    max_len: usize,
    runa_len: u8,
    runb_len: u8,
}

impl FastHuff {
    fn build(lens: &[u8]) -> Self {
        let mut min_len = 20usize;
        let mut max_len = 1usize;
        for &l in lens {
            let lu = l as usize;
            if lu < min_len {
                min_len = lu;
            }
            if lu > max_len {
                max_len = lu;
            }
        }
        let mut perm = [0u16; MAX_ALPHA];
        let mut pp = 0usize;
        for len in min_len..=max_len {
            for (sym, &l) in lens.iter().enumerate() {
                if l as usize == len {
                    perm[pp] = sym as u16;
                    pp += 1;
                }
            }
        }
        let mut base = [0i32; 22];
        let mut limit = [0i32; 22];
        let mut count = [0i32; 22];
        for &l in lens {
            count[l as usize] += 1;
        }
        let mut vec = 0i32;
        for len in min_len..=max_len {
            vec += count[len];
            limit[len] = vec - 1;
            vec <<= 1;
        }
        let mut b = 0i32;
        for len in min_len..=max_len {
            base[len] = b;
            b += count[len];
        }
        // Adjust base as libbzip2 does: `perm[code - base_adj[len]]`.
        let mut code = 0i32;
        let mut base_adj = [0i32; 22];
        let mut p_idx = 0i32;
        for len in min_len..=max_len {
            base_adj[len] = code - p_idx;
            p_idx += count[len];
            code = (code + count[len]) << 1;
        }
        let mut lut = [0u32; LUT_SIZE];
        let mut c = 0u32;
        let mut pi = 0usize;
        for len in min_len..=max_len {
            let cnt = count[len] as usize;
            if len <= LUT_BITS {
                let shift = LUT_BITS - len;
                let span = 1usize << shift;
                for _ in 0..cnt {
                    let sym = perm[pi];
                    let entry = (sym as u32) | ((len as u32) << 16);
                    let start = (c as usize) << shift;
                    for slot in &mut lut[start..start + span] {
                        *slot = entry;
                    }
                    c += 1;
                    pi += 1;
                }
            } else {
                c += cnt as u32;
                pi += cnt;
            }
            c <<= 1;
        }
        let _ = base;
        Self {
            lut,
            base: base_adj,
            limit,
            perm,
            min_len,
            max_len,
            runa_len: lens[0],
            runb_len: lens[1],
        }
    }

    #[inline(always)]
    fn decode(&self, br: &mut Bits) -> u16 {
        let peek = br.peek(LUT_BITS as u32) as usize;
        let e = self.lut[peek];
        if e != 0 {
            br.skip_short(e >> 16);
            return (e & 0xFFFF) as u16;
        }
        let mut len = self.min_len;
        let mut zn = br.bits(len as u32) as i32;
        while zn > self.limit[len] {
            len += 1;
            debug_assert!(len <= self.max_len);
            zn = (zn << 1) | (br.bit() as i32);
        }
        self.perm[(zn - self.base[len]) as usize]
    }
}

pub struct BlockHeader {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub n_in_use: usize,
    pub eob: u16,
    pub selectors: Vec<u8>,
    pub tables: Vec<FastHuff>,
    pub payload_start_bit: u64,
}

#[derive(Default, Clone)]
pub struct PriorityLedger {
    pub blocks: usize,
    pub large_blocks: usize,
    pub total_selectors: usize,
    pub used_selectors: usize,
    pub early_selectors: usize,
    pub total_payload_bits: u64,
    pub early_payload_bits: u64,
    pub disjoint_early_regions: usize,
    pub anonymous_entrance_bytes: usize,
    pub late_mtf_shift_bytes: u64,
    pub early_raw_bytes_ge32: usize,
    pub early_pieces_ge32: usize,
    pub primary_attached_bytes: usize,
    pub total_pieces: usize,
    pub vertex_count_candidates: usize,
    pub vertex_count_accepted: usize,
    pub total_out_bytes: usize,
    // Paid stage timings (wall nanoseconds)
    pub header_and_rank_ns: u64,
    pub serial_huff_entrance_ns: u64,
    pub anon_mtf_bind_ns: u64,
    pub early_piece_build_ns: u64,
    pub vertex_rle1_chain_ns: u64,
    pub late_relocate_crc_ns: u64,
    // Paid stage timings (exact thread CPU nanoseconds)
    pub header_and_rank_cpu_ns: u64,
    pub serial_huff_entrance_cpu_ns: u64,
    pub anon_mtf_bind_cpu_ns: u64,
    pub early_piece_build_cpu_ns: u64,
    pub vertex_rle1_chain_cpu_ns: u64,
    pub late_relocate_crc_cpu_ns: u64,
}

impl PriorityLedger {
    pub fn total_ns(&self) -> u64 {
        self.header_and_rank_ns
            + self.serial_huff_entrance_ns
            + self.anon_mtf_bind_ns
            + self.early_piece_build_ns
            + self.vertex_rle1_chain_ns
            + self.late_relocate_crc_ns
    }

    pub fn total_cpu_ns(&self) -> u64 {
        self.header_and_rank_cpu_ns
            + self.serial_huff_entrance_cpu_ns
            + self.anon_mtf_bind_cpu_ns
            + self.early_piece_build_cpu_ns
            + self.vertex_rle1_chain_cpu_ns
            + self.late_relocate_crc_cpu_ns
    }
}

fn parse_block_header(br: &mut Bits) -> Option<Result<BlockHeader, u32>> {
    let hi = u64::from(br.bits(24));
    let lo = u64::from(br.bits(24));
    let magic = (hi << 24) | lo;
    if magic == END_MAGIC {
        let crc = br.bits(32);
        return Some(Err(crc));
    }
    assert_eq!(magic, BLOCK_MAGIC, "unexpected block magic");
    let crc = br.bits(32);
    let rand = br.bit();
    assert!(!rand, "randomized block unsupported");
    let orig_ptr = br.bits(24);

    let l1 = br.bits(16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if (l1 & (1 << (15 - i))) != 0 {
            let l2 = br.bits(16) as u16;
            for j in 0..16 {
                if (l2 & (1 << (15 - j))) != 0 {
                    seq_to_unseq[n_in_use] = (i * 16 + j) as u8;
                    n_in_use += 1;
                }
            }
        }
    }
    let alpha_size = n_in_use + 2;
    let eob = (n_in_use + 1) as u16;
    let n_groups = br.bits(3) as usize;
    let n_selectors = br.bits(15) as usize;

    let mut sel_mtf = [0u8, 1, 2, 3, 4, 5];
    let mut selectors = Vec::with_capacity(n_selectors);
    for _ in 0..n_selectors {
        let mut j = 0usize;
        while br.bit() {
            j += 1;
        }
        let g = sel_mtf[j];
        for k in (1..=j).rev() {
            sel_mtf[k] = sel_mtf[k - 1];
        }
        sel_mtf[0] = g;
        selectors.push(g);
    }

    let mut tables = Vec::with_capacity(n_groups);
    let mut lens = vec![0u8; alpha_size];
    for _ in 0..n_groups {
        let mut curr = br.bits(5) as i32;
        for l in &mut lens {
            while br.bit() {
                if br.bit() {
                    curr -= 1;
                } else {
                    curr += 1;
                }
            }
            *l = curr as u8;
        }
        tables.push(FastHuff::build(&lens));
    }
    let payload_start_bit = br.bit_pos();
    Some(Ok(BlockHeader {
        crc,
        orig_ptr,
        seq_to_unseq,
        n_in_use,
        eob,
        selectors,
        tables,
        payload_start_bit,
    }))
}

/// Persistent III (16:40) exact header-only selector ranking:
/// `H(g) = 2^(-len(RUNA)) + 2^(-len(RUNB))`, smoothed `3*H[i] + H[clamp(i-1)] + H[clamp(i+1)]`.
fn rank_early_selectors(hdr: &BlockHeader, frac_num: usize, frac_den: usize) -> Vec<bool> {
    let ns = hdr.selectors.len();
    let k = (ns * frac_num) / frac_den;
    let mut early = vec![false; ns];
    if k == 0 {
        return early;
    }
    if k >= ns {
        early.fill(true);
        return early;
    }
    let mut h_val = [0u64; MAX_GROUPS];
    for (g, t) in hdr.tables.iter().enumerate() {
        let ra = 20u32.saturating_sub(t.runa_len as u32);
        let rb = 20u32.saturating_sub(t.runb_len as u32);
        h_val[g] = (1u64 << ra) + (1u64 << rb);
    }
    let mut scored: Vec<(u64, usize)> = (0..ns)
        .map(|i| {
            let c = h_val[hdr.selectors[i] as usize];
            let l = h_val[hdr.selectors[i.saturating_sub(1)] as usize];
            let r = h_val[hdr.selectors[(i + 1).min(ns - 1)] as usize];
            (3 * c + l + r, i)
        })
        .collect();
    scored.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for &(_, idx) in &scored[..k] {
        early[idx] = true;
    }
    early
}

/// Run the full paid Part B pipeline directly from raw `.bz2` bytes at early fraction `frac_num / frac_den`
/// (e.g., `1/2` = 50% or `3/4` = 75%), verifying exact bytes, combined CRCs, and ordered u64 fold.
pub fn run_priority_origin_pipeline(
    data: &[u8],
    frac_num: usize,
    frac_den: usize,
    reference: Option<&[u8]>,
    k_simd: Kernels,
) -> (PriorityLedger, u64) {
    let mut ledger = PriorityLedger::default();
    let mut total_fold = 0u64;
    let mut ref_pos = 0usize;
    let mut pos = 0usize;

    // Reusable buffers across blocks
    let mut syms: Vec<u16> = Vec::with_capacity(900_000);
    let mut sym_is_early: Vec<bool> = Vec::with_capacity(900_000);
    let mut l_col: Vec<u8> = Vec::with_capacity(900_000);
    let mut row_is_early: Vec<bool> = Vec::with_capacity(900_000);
    let mut lf: Vec<u32> = Vec::with_capacity(900_000);
    let mut f_col: Vec<u8> = Vec::with_capacity(900_000);
    let mut piece_buf: Vec<u8> = Vec::with_capacity(900_512);
    let mut final_out: Vec<u8> = Vec::with_capacity(900_512);

    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut combined_crc = 0u32;

        loop {
            // Stage B1: Header parse + priority selector ranking
            let t0 = Instant::now();
            let c0 = thread_cpu_ns();
            let hdr = match parse_block_header(&mut br).unwrap() {
                Ok(h) => h,
                Err(end_crc) => {
                    assert_eq!(combined_crc, end_crc, "combined stream CRC mismatch");
                    break;
                }
            };
            let early_sel = rank_early_selectors(&hdr, frac_num, frac_den);
            ledger.header_and_rank_ns += t0.elapsed().as_nanos() as u64;
            ledger.header_and_rank_cpu_ns += thread_cpu_ns().saturating_sub(c0);

            ledger.blocks += 1;
            ledger.total_selectors += hdr.selectors.len();
            ledger.early_selectors += early_sel.iter().filter(|&&b| b).count();

            // Stage B2a: Paid serial Huffman bit-boundary entrance discovery
            // (Must decode variable-length Huffman symbols across ALL selector cells to find
            //  exact bit entrances of every disjoint early region.)
            let t1 = Instant::now();
            let c1 = thread_cpu_ns();
            syms.clear();
            sym_is_early.clear();
            let mut sel_idx = 0usize;
            let mut in_group = 0usize;
            let mut cur_early = early_sel[0];
            let mut prev_region_early = false;
            let mut group_start_bit = hdr.payload_start_bit;
            let mut block_early_bits = 0u64;
            let mut block_disjoint_early = 0usize;
            let mut block_used_sels = 0usize;

            loop {
                if in_group == 0 {
                    if sel_idx > 0 {
                        let now_bit = br.bit_pos();
                        if early_sel[sel_idx - 1] {
                            block_early_bits += now_bit - group_start_bit;
                        }
                        group_start_bit = now_bit;
                    }
                    cur_early = early_sel[sel_idx];
                    if cur_early && !prev_region_early {
                        block_disjoint_early += 1;
                    }
                    prev_region_early = cur_early;
                    block_used_sels = sel_idx + 1;
                    in_group = GROUP_SIZE;
                }
                let g = hdr.selectors[sel_idx] as usize;
                let sym = hdr.tables[g].decode(&mut br);
                syms.push(sym);
                sym_is_early.push(cur_early);
                if sym == hdr.eob {
                    let end_bit = br.bit_pos();
                    if cur_early {
                        block_early_bits += end_bit - group_start_bit;
                    }
                    ledger.total_payload_bits += end_bit - hdr.payload_start_bit;
                    ledger.early_payload_bits += block_early_bits;
                    break;
                }
                in_group -= 1;
                if in_group == 0 {
                    sel_idx += 1;
                }
            }
            ledger.serial_huff_entrance_ns += t1.elapsed().as_nanos() as u64;
            ledger.serial_huff_entrance_cpu_ns += thread_cpu_ns().saturating_sub(c1);
            ledger.used_selectors += block_used_sels;
            ledger.disjoint_early_regions += block_disjoint_early;

            // Stage B2b: Paid MTF + Anonymous Queue Binding & Late-Deletion Shift Cost
            let t2 = Instant::now();
            let c2 = thread_cpu_ns();
            l_col.clear();
            row_is_early.clear();
            let mut mtf = [0u8; 256];
            mtf[..hdr.n_in_use].copy_from_slice(&hdr.seq_to_unseq[..hdr.n_in_use]);
            let mut counts = [0u32; 256];

            let mut anon_touched = [false; 256];
            let mut fresh_touches = 0usize;
            let mut late_shifts = 0u64;
            let mut in_early_run = false;
            let mut run_power = 1usize;
            let mut run_len = 0usize;
            let mut run_early = false;

            let n_syms = syms.len() - 1; // exclude EOB
            for i in 0..n_syms {
                let sym = syms[i];
                let is_e = sym_is_early[i];
                if sym <= 1 {
                    if !in_early_run {
                        run_early = is_e;
                        in_early_run = true;
                        run_power = 1;
                        run_len = 0;
                    }
                    run_len += if sym == 0 { run_power } else { 2 * run_power };
                    run_power <<= 1;
                    run_early &= is_e;
                } else {
                    if in_early_run {
                        let b = mtf[0];
                        if run_early && !anon_touched[b as usize] {
                            anon_touched[b as usize] = true;
                            fresh_touches += 1;
                        }
                        l_col.resize(l_col.len() + run_len, b);
                        row_is_early.resize(row_is_early.len() + run_len, run_early);
                        counts[b as usize] += run_len as u32;
                        in_early_run = false;
                    }
                    let r = (sym - 1) as usize;
                    let b = mtf[r];
                    if r > 0 {
                        mtf.copy_within(0..r, 1);
                        mtf[0] = b;
                    }
                    if is_e {
                        if !anon_touched[b as usize] {
                            anon_touched[b as usize] = true;
                            fresh_touches += 1;
                        }
                    } else {
                        late_shifts += r as u64;
                    }
                    l_col.push(b);
                    row_is_early.push(is_e);
                    counts[b as usize] += 1;
                }
            }
            if in_early_run {
                let b = mtf[0];
                if run_early && !anon_touched[b as usize] {
                    fresh_touches += 1;
                }
                l_col.resize(l_col.len() + run_len, b);
                row_is_early.resize(row_is_early.len() + run_len, run_early);
                counts[b as usize] += run_len as u32;
            }
            ledger.anon_mtf_bind_ns += t2.elapsed().as_nanos() as u64;
            ledger.anon_mtf_bind_cpu_ns += thread_cpu_ns().saturating_sub(c2);
            ledger.late_mtf_shift_bytes += late_shifts;
            ledger.anonymous_entrance_bytes +=
                (fresh_touches * 5).div_ceil(2) + block_disjoint_early * 8 + hdr.n_in_use * 4;

            let n = l_col.len();
            if n >= 500_000 {
                ledger.large_blocks += 1;
            }
            let orig_ptr = hdr.orig_ptr as usize;

            // Stage B3a: Build LF, F, Psi + Vertex-Attached Local RLE1 Count Weighting
            let t3 = Instant::now();
            let c3 = thread_cpu_ns();
            let mut first = [0u32; 256];
            let mut sum = 0u32;
            for a in 0..256 {
                first[a] = sum;
                sum += counts[a];
            }
            let mut cur_c = first;
            lf.resize(n, 0);
            for i in 0..n {
                let a = l_col[i] as usize;
                lf[i] = cur_c[a];
                cur_c[a] += 1;
            }
            f_col.resize(n, 0);
            for a in 0..256 {
                let s = first[a] as usize;
                let e = s + counts[a] as usize;
                f_col[s..e].fill(a as u8);
            }
            let mut psi = vec![0u32; n];
            for (x, &u) in lf.iter().enumerate() {
                psi[u as usize] = x as u32;
            }
            let (accepted_counts, cand_cnt) =
                compute_vertex_rle1_accepted(&l_col, &counts, &first, &lf, &psi, orig_ptr)
                    .expect("unexpected RunUnfinished on valid corpus");
            ledger.vertex_count_candidates += cand_cnt;
            ledger.vertex_count_accepted += accepted_counts.len();
            ledger.vertex_rle1_chain_ns += t3.elapsed().as_nanos() as u64;
            ledger.vertex_rle1_chain_cpu_ns += thread_cpu_ns().saturating_sub(c3);

            // Stage B3b: Construct Early Unplaced Priority Pieces (with local vertex-weighted RLE1 + GF(2) CRC)
            let t4 = Instant::now();
            let c4 = thread_cpu_ns();
            let mut is_acc = vec![false; n];
            for &y in &accepted_counts {
                is_acc[y as usize] = true;
            }
            let mut early_next = vec![u32::MAX; n];
            let mut has_early_in = vec![false; n];
            for x in 0..n {
                if row_is_early[x] && x != orig_ptr {
                    let u = lf[x] as usize;
                    early_next[u] = x as u32;
                    has_early_in[x] = true;
                }
            }

            piece_buf.clear();
            struct Piece {
                start: u32,
                len: u32,
                zero_crc: u32,
                end_vertex: u32,
            }
            let mut piece_at_root = vec![u32::MAX; n];
            let mut pieces: Vec<Piece> = Vec::new();

            for root in 0..n {
                if has_early_in[root] {
                    continue;
                }
                let p_start = piece_buf.len();
                let mut cur = root;
                let mut raw_cnt = 0usize;
                loop {
                    if is_acc[cur] {
                        let cnt = f_col[cur] as usize;
                        let rep = l_col[cur];
                        piece_buf.resize(piece_buf.len() + cnt, rep);
                    } else {
                        piece_buf.push(f_col[cur]);
                    }
                    raw_cnt += 1;
                    let nxt = early_next[cur];
                    if nxt == u32::MAX {
                        break;
                    }
                    cur = nxt as usize;
                }
                let p_end = piece_buf.len();
                let slice = &piece_buf[p_start..p_end];
                let zcrc = mibz2::crc::update_with(0, slice, k_simd);
                if raw_cnt >= 32 {
                    ledger.early_raw_bytes_ge32 += raw_cnt;
                    ledger.early_pieces_ge32 += 1;
                }
                if root == orig_ptr {
                    ledger.primary_attached_bytes += raw_cnt;
                }
                let pid = pieces.len() as u32;
                piece_at_root[root] = pid;
                pieces.push(Piece {
                    start: p_start as u32,
                    len: slice.len() as u32,
                    zero_crc: zcrc,
                    end_vertex: cur as u32,
                });
            }
            ledger.total_pieces += pieces.len();
            ledger.early_piece_build_ns += t4.elapsed().as_nanos() as u64;
            ledger.early_piece_build_cpu_ns += thread_cpu_ns().saturating_sub(c4);

            // Stage B4: Late Relocation + Algebraic GF(2) CRC Combine + Ordered Consumption
            let t5 = Instant::now();
            let c5 = thread_cpu_ns();
            final_out.clear();
            let mut acc_crc = 0u32;
            let mut acc_len = 0usize;
            let mut cur_root = orig_ptr;
            let mut visited_pieces = 0usize;
            loop {
                let pid = piece_at_root[cur_root] as usize;
                debug_assert!(pid < pieces.len());
                let p = &pieces[pid];
                let s = p.start as usize;
                let e = s + p.len as usize;
                final_out.extend_from_slice(&piece_buf[s..e]);
                acc_crc = combine_zero(acc_crc, p.zero_crc, p.len as usize);
                acc_len += p.len as usize;
                visited_pieces += 1;
                let nxt_root = psi[p.end_vertex as usize] as usize;
                if nxt_root == orig_ptr {
                    break;
                }
                cur_root = nxt_root;
            }
            debug_assert_eq!(visited_pieces, pieces.len());
            let block_crc = finalize_from_zero(acc_crc, acc_len);
            assert_eq!(block_crc, hdr.crc, "GF(2) combined block CRC mismatch");
            combined_crc = combined_crc.rotate_left(1) ^ block_crc;
            total_fold = crate::island_ref::fold_u64(total_fold, &final_out);
            ledger.total_out_bytes += final_out.len();
            ledger.late_relocate_crc_ns += t5.elapsed().as_nanos() as u64;
            ledger.late_relocate_crc_cpu_ns += thread_cpu_ns().saturating_sub(c5);

            if let Some(raw) = reference {
                assert_eq!(
                    &final_out[..],
                    &raw[ref_pos..ref_pos + final_out.len()],
                    "Part B byte mismatch at offset {ref_pos}"
                );
                ref_pos += final_out.len();
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }

    (ledger, total_fold)
}

/// Exact Persistent III (16:52) vertex-local RLE1 count acceptance via `D = Psi^4(I(aaaa))`
/// and disjoint 1..=4 LF chains, including virtual terminal candidate `orig_ptr in D` for
/// exact `ErrorKind::RunUnfinished` certification.
pub fn compute_vertex_rle1_accepted(
    l_col: &[u8],
    counts: &[u32; 256],
    first: &[u32; 256],
    lf: &[u32],
    psi: &[u32],
    orig_ptr: usize,
) -> Result<(Vec<u32>, usize), ErrorKind> {
    let n = l_col.len();
    if n < 4 {
        return Ok((Vec::new(), 0));
    }
    let mut i_aaaa_ranges: Vec<(u32, u32)> = Vec::new();
    for a in 0..256usize {
        if counts[a] < 4 {
            continue;
        }
        let mut lo = first[a] as usize;
        let mut hi = lo + counts[a] as usize;
        let mut ok = true;
        for _step in 0..3 {
            let mut first_pos = None;
            let mut last_pos = None;
            for idx in lo..hi {
                if l_col[idx] == a as u8 {
                    if first_pos.is_none() {
                        first_pos = Some(idx);
                    }
                    last_pos = Some(idx);
                }
            }
            if let (Some(fp), Some(lp)) = (first_pos, last_pos) {
                lo = lf[fp] as usize;
                hi = lf[lp] as usize + 1;
            } else {
                ok = false;
                break;
            }
        }
        if ok && lo < hi {
            i_aaaa_ranges.push((lo as u32, hi as u32));
        }
    }
    if i_aaaa_ranges.is_empty() {
        return Ok((Vec::new(), 0));
    }

    let orig32 = orig_ptr as u32;
    let mut cand_flag = vec![false; n];
    let mut cands = Vec::new();
    let mut virtual_cand = false;

    for &(lo, hi) in &i_aaaa_ranges {
        for r in lo..hi {
            let y = psi[psi[psi[psi[r as usize] as usize] as usize] as usize];
            if y == orig32 {
                virtual_cand = true;
                continue;
            }
            if n < 5 {
                continue;
            }
            // Exclude positions 1, 2, 3 (within first 4 raw bytes; pos 0 is orig32 handled above).
            let mut forbidden = false;
            let mut z = y;
            for _ in 0..3 {
                z = lf[z as usize];
                if z == orig32 {
                    forbidden = true;
                    break;
                }
            }
            if !forbidden {
                cand_flag[y as usize] = true;
                cands.push(y);
            }
        }
    }

    let mut has_pred = vec![false; n];
    for &y in &cands {
        let mut z = y;
        for _step in 1..=4 {
            z = lf[z as usize];
            if z == orig32 {
                break;
            }
            if cand_flag[z as usize] {
                has_pred[y as usize] = true;
                break;
            }
        }
    }

    if virtual_cand {
        // If no real candidate lies 1..=4 LF steps behind orig_ptr, virtual candidate is a root -> RunUnfinished!
        let mut has_real_pred = false;
        let mut z = orig32;
        for _step in 1..=4 {
            z = lf[z as usize];
            if z == orig32 {
                break;
            }
            if cand_flag[z as usize] {
                has_real_pred = true;
                break;
            }
        }
        if !has_real_pred {
            return Err(ErrorKind::RunUnfinished);
        }
    }

    let mut accepted = Vec::new();
    for &root in &cands {
        if has_pred[root as usize] {
            continue;
        }
        accepted.push(root);
        let mut cur = root;
        let mut dist_from_accept = 0usize;
        loop {
            let mut found_next = None;
            let mut z = cur;
            for step in 1..=4 {
                z = psi[z as usize];
                if z == orig32 {
                    if virtual_cand && dist_from_accept + step >= 5 {
                        return Err(ErrorKind::RunUnfinished);
                    }
                    break;
                }
                if cand_flag[z as usize] {
                    found_next = Some((z, step));
                    break;
                }
            }
            if let Some((nxt, step)) = found_next {
                dist_from_accept += step;
                if dist_from_accept >= 5 {
                    accepted.push(nxt);
                    dist_from_accept = 0;
                }
                cur = nxt;
            } else {
                break;
            }
        }
    }
    Ok((accepted, cands.len()))
}

/// Exact 0..7-byte little-endian carry accumulator matching `island_ref::fold_u64`
/// across arbitrary ungathered piece slices (`#3178` `W` reader fold).
#[derive(Default)]
pub struct FoldCarry {
    acc: u64,
    rem: [u8; 8],
    rem_len: usize,
}

impl FoldCarry {
    #[inline]
    pub fn push(&mut self, mut bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        if self.rem_len > 0 {
            let need = 8 - self.rem_len;
            if bytes.len() < need {
                self.rem[self.rem_len..self.rem_len + bytes.len()].copy_from_slice(bytes);
                self.rem_len += bytes.len();
                return;
            }
            self.rem[self.rem_len..8].copy_from_slice(&bytes[..need]);
            self.acc = self.acc.wrapping_add(u64::from_le_bytes(self.rem));
            self.rem_len = 0;
            bytes = &bytes[need..];
        }
        let mut chunks = bytes.chunks_exact(8);
        for w in &mut chunks {
            self.acc = self
                .acc
                .wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        let tail = chunks.remainder();
        if !tail.is_empty() {
            self.rem[..tail.len()].copy_from_slice(tail);
            self.rem_len = tail.len();
        }
    }

    #[inline]
    pub fn finish_block(mut self) -> u64 {
        for &b in &self.rem[..self.rem_len] {
            self.acc = self.acc.wrapping_add(u64::from(b));
        }
        self.acc
    }
}

/// Post-#3178 Coarse-Cut Control Ledger (`Coarse_193_Gather` / `Coarse_193_Slice`).
#[derive(Default, Clone)]
pub struct CoarseLedger {
    pub blocks: usize,
    pub total_pieces: usize,
    pub total_out_bytes: usize,
    pub read_item_ns: u64,
    pub mtf_ns: u64,
    pub lf_psi_rle1_ns: u64,
    pub piece_build_ns: u64,
    pub relocate_crc_fold_ns: u64,
    pub read_item_cpu_ns: u64,
    pub mtf_cpu_ns: u64,
    pub lf_psi_rle1_cpu_ns: u64,
    pub piece_build_cpu_ns: u64,
    pub relocate_crc_fold_cpu_ns: u64,
}

impl CoarseLedger {
    pub fn total_ns(&self) -> u64 {
        self.read_item_ns
            + self.mtf_ns
            + self.lf_psi_rle1_ns
            + self.piece_build_ns
            + self.relocate_crc_fold_ns
    }

    pub fn total_cpu_ns(&self) -> u64 {
        self.read_item_cpu_ns
            + self.mtf_cpu_ns
            + self.lf_psi_rle1_cpu_ns
            + self.piece_build_cpu_ns
            + self.relocate_crc_fold_cpu_ns
    }
}

/// Post-#3178 Coarse-Cut Control: cuts each large block (`>= 500 KiB`) into `target_pieces_large`
/// (193) equal-stride coarse pieces (1 piece on small blocks), using identical `D = Psi^4(I(aaaa))`
/// vertex-attached RLE1 weighting and per-piece zero-init GF(2) CRC combination.
/// - `gather = true` (`Coarse_193_Gather`): gathers into contiguous `final_out` then folds.
/// - `gather = false` (`Coarse_193_Slice`): folds directly across ungathered piece slices via `FoldCarry`.
pub fn run_coarse_cut_pipeline(
    data: &[u8],
    target_pieces_large: usize,
    gather: bool,
    reference: Option<&[u8]>,
    k_simd: Kernels,
) -> (CoarseLedger, u64) {
    let mut led = CoarseLedger::default();
    let mut total_fold = 0u64;
    let mut ref_pos = 0usize;
    let mut pos = 0usize;

    let mut syms = Vec::new();
    let mut l_col: Vec<u8> = Vec::with_capacity(900_000);
    let mut lf: Vec<u32> = Vec::with_capacity(900_000);
    let mut f_col: Vec<u8> = Vec::with_capacity(900_000);
    let mut psi: Vec<u32> = Vec::with_capacity(900_000);
    let mut piece_buf: Vec<u8> = Vec::with_capacity(900_512);
    let mut final_out: Vec<u8> = Vec::with_capacity(900_512);

    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut combined_crc = 0u32;

        loop {
            let t0 = Instant::now();
            let c0 = thread_cpu_ns();
            let item = mibz2::block::read_item(&mut br, level, syms).unwrap();
            led.read_item_ns += t0.elapsed().as_nanos() as u64;
            led.read_item_cpu_ns += thread_cpu_ns().saturating_sub(c0);

            match item {
                mibz2::block::Item::Block(b) => {
                    led.blocks += 1;
                    let t1 = Instant::now();
                    let c1 = thread_cpu_ns();
                    l_col.clear();
                    let mut counts = [0u32; 256];
                    mibz2::mtf::mtf(&b, &mut l_col, &mut counts, k_simd).unwrap();
                    led.mtf_ns += t1.elapsed().as_nanos() as u64;
                    led.mtf_cpu_ns += thread_cpu_ns().saturating_sub(c1);

                    let n = l_col.len();
                    let orig_ptr = b.orig_ptr as usize;

                    let t2 = Instant::now();
                    let c2 = thread_cpu_ns();
                    let mut first = [0u32; 256];
                    let mut sum = 0u32;
                    for a in 0..256 {
                        first[a] = sum;
                        sum += counts[a];
                    }
                    let mut cur_c = first;
                    lf.resize(n, 0);
                    for i in 0..n {
                        let a = l_col[i] as usize;
                        lf[i] = cur_c[a];
                        cur_c[a] += 1;
                    }
                    f_col.resize(n, 0);
                    for a in 0..256 {
                        let s = first[a] as usize;
                        let e = s + counts[a] as usize;
                        f_col[s..e].fill(a as u8);
                    }
                    psi.resize(n, 0);
                    for (x, &u) in lf.iter().enumerate() {
                        psi[u as usize] = x as u32;
                    }
                    let (accepted_counts, _) =
                        compute_vertex_rle1_accepted(&l_col, &counts, &first, &lf, &psi, orig_ptr)
                            .expect("unexpected RunUnfinished on valid corpus");
                    led.lf_psi_rle1_ns += t2.elapsed().as_nanos() as u64;
                    led.lf_psi_rle1_cpu_ns += thread_cpu_ns().saturating_sub(c2);

                    let t3 = Instant::now();
                    let c3 = thread_cpu_ns();
                    let mut is_acc = vec![false; n];
                    for &y in &accepted_counts {
                        is_acc[y as usize] = true;
                    }
                    let k_cuts = if n >= 500_000 {
                        target_pieces_large.max(1)
                    } else {
                        1
                    };
                    let stride = n.div_ceil(k_cuts);
                    piece_buf.clear();
                    struct CoarsePiece {
                        start: u32,
                        len: u32,
                        zero_crc: u32,
                    }
                    let mut pieces: Vec<CoarsePiece> = Vec::with_capacity(k_cuts);
                    let mut cur = orig_ptr;
                    let mut rem = n;
                    while rem > 0 {
                        let take = rem.min(stride);
                        let p_start = piece_buf.len();
                        for _ in 0..take {
                            if is_acc[cur] {
                                let cnt = f_col[cur] as usize;
                                let rep = l_col[cur];
                                piece_buf.resize(piece_buf.len() + cnt, rep);
                            } else {
                                piece_buf.push(f_col[cur]);
                            }
                            cur = psi[cur] as usize;
                        }
                        let p_end = piece_buf.len();
                        let slice = &piece_buf[p_start..p_end];
                        let zcrc = mibz2::crc::update_with(0, slice, k_simd);
                        pieces.push(CoarsePiece {
                            start: p_start as u32,
                            len: slice.len() as u32,
                            zero_crc: zcrc,
                        });
                        rem -= take;
                    }
                    debug_assert_eq!(cur, orig_ptr);
                    led.total_pieces += pieces.len();
                    led.piece_build_ns += t3.elapsed().as_nanos() as u64;
                    led.piece_build_cpu_ns += thread_cpu_ns().saturating_sub(c3);

                    let t4 = Instant::now();
                    let c4 = thread_cpu_ns();
                    let mut acc_crc = 0u32;
                    let mut acc_len = 0usize;
                    if gather {
                        final_out.clear();
                        for p in &pieces {
                            let s = p.start as usize;
                            let e = s + p.len as usize;
                            final_out.extend_from_slice(&piece_buf[s..e]);
                            acc_crc = combine_zero(acc_crc, p.zero_crc, p.len as usize);
                            acc_len += p.len as usize;
                        }
                        let block_crc = finalize_from_zero(acc_crc, acc_len);
                        assert_eq!(block_crc, b.crc, "Coarse_193_Gather block CRC mismatch");
                        combined_crc = combined_crc.rotate_left(1) ^ block_crc;
                        total_fold = crate::island_ref::fold_u64(
                            total_fold,
                            std::hint::black_box(&final_out),
                        );
                    } else {
                        let mut fc = FoldCarry::default();
                        for p in &pieces {
                            let s = p.start as usize;
                            let e = s + p.len as usize;
                            let sl = std::hint::black_box(&piece_buf[s..e]);
                            fc.push(sl);
                            acc_crc = combine_zero(acc_crc, p.zero_crc, p.len as usize);
                            acc_len += p.len as usize;
                        }
                        let block_crc = finalize_from_zero(acc_crc, acc_len);
                        assert_eq!(block_crc, b.crc, "Coarse_193_Slice block CRC mismatch");
                        combined_crc = combined_crc.rotate_left(1) ^ block_crc;
                        total_fold = total_fold.wrapping_add(fc.finish_block());
                    }
                    led.total_out_bytes += acc_len;
                    led.relocate_crc_fold_ns += t4.elapsed().as_nanos() as u64;
                    led.relocate_crc_fold_cpu_ns += thread_cpu_ns().saturating_sub(c4);

                    if let Some(raw) = reference {
                        for p in &pieces {
                            let s = p.start as usize;
                            let e = s + p.len as usize;
                            let sl = &piece_buf[s..e];
                            assert_eq!(
                                sl,
                                &raw[ref_pos..ref_pos + sl.len()],
                                "Coarse_193 byte mismatch at offset {ref_pos}"
                            );
                            ref_pos += sl.len();
                        }
                    }

                    syms = b.syms;
                    syms.clear();
                }
                mibz2::block::Item::End(end_crc) => {
                    assert_eq!(combined_crc, end_crc);
                    syms = Vec::new();
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }

    (led, total_fold)
}

/// Paid baseline `Serial_Full`: `read_item` -> `runs::front` -> `OpenCells`/`LazyCells` -> `unrle` -> `crc32` -> `fold`.
#[derive(Default, Clone)]
pub struct SerialBaselineLedger {
    pub blocks: usize,
    pub total_out_bytes: usize,
    pub read_item_ns: u64,
    pub mtf_runs_ns: u64,
    pub bwt_open_ns: u64,
    pub unrle_ns: u64,
    pub crc_fold_ns: u64,
    pub read_item_cpu_ns: u64,
    pub mtf_runs_cpu_ns: u64,
    pub bwt_open_cpu_ns: u64,
    pub unrle_cpu_ns: u64,
    pub crc_fold_cpu_ns: u64,
}

impl SerialBaselineLedger {
    pub fn total_ns(&self) -> u64 {
        self.read_item_ns + self.mtf_runs_ns + self.bwt_open_ns + self.unrle_ns + self.crc_fold_ns
    }

    pub fn total_cpu_ns(&self) -> u64 {
        self.read_item_cpu_ns
            + self.mtf_runs_cpu_ns
            + self.bwt_open_cpu_ns
            + self.unrle_cpu_ns
            + self.crc_fold_cpu_ns
    }
}

pub fn run_serial_full_baseline(
    data: &[u8],
    reference: Option<&[u8]>,
    k: Kernels,
) -> (SerialBaselineLedger, u64) {
    use mibz2::bwt::{InverseBwt, LazyCells, OpenCells};
    use mibz2::runs::Runs;
    let mut led = SerialBaselineLedger::default();
    let mut total_fold = 0u64;
    let mut ref_pos = 0usize;
    let mut pos = 0usize;
    let mut syms = Vec::new();
    let mut runs = Runs::default();
    let mut inv = OpenCells::default();
    let mut fallback = LazyCells::default();
    let mut l_col = Vec::new();
    let mut raw_buf = Vec::new();
    let mut out_buf = Vec::new();

    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        let mut combined = 0u32;
        loop {
            let t0 = Instant::now();
            let c0 = thread_cpu_ns();
            let item = mibz2::block::read_item(&mut br, level, syms).unwrap();
            led.read_item_ns += t0.elapsed().as_nanos() as u64;
            led.read_item_cpu_ns += thread_cpu_ns().saturating_sub(c0);
            match item {
                mibz2::block::Item::Block(b) => {
                    led.blocks += 1;
                    let t1 = Instant::now();
                    let c1 = thread_cpu_ns();
                    let n = mibz2::runs::front(&b, &mut runs, k).unwrap();
                    led.mtf_runs_ns += t1.elapsed().as_nanos() as u64;
                    led.mtf_runs_cpu_ns += thread_cpu_ns().saturating_sub(c1);

                    let t2 = Instant::now();
                    let c2 = thread_cpu_ns();
                    raw_buf.clear();
                    if !inv.invert_runs(&runs, n, b.orig_ptr, &mut raw_buf, k) {
                        l_col.clear();
                        let mut counts = [0u32; 256];
                        mibz2::mtf::mtf(&b, &mut l_col, &mut counts, k).unwrap();
                        fallback.invert(&l_col, &counts, b.orig_ptr, &mut raw_buf);
                    }
                    led.bwt_open_ns += t2.elapsed().as_nanos() as u64;
                    led.bwt_open_cpu_ns += thread_cpu_ns().saturating_sub(c2);

                    let t3 = Instant::now();
                    let c3 = thread_cpu_ns();
                    out_buf.clear();
                    mibz2::rle::unrle(&raw_buf, &mut out_buf, k).unwrap();
                    led.unrle_ns += t3.elapsed().as_nanos() as u64;
                    led.unrle_cpu_ns += thread_cpu_ns().saturating_sub(c3);

                    let t4 = Instant::now();
                    let c4 = thread_cpu_ns();
                    let c = mibz2::crc::crc32(&out_buf, k);
                    assert_eq!(c, b.crc);
                    combined = combined.rotate_left(1) ^ c;
                    total_fold =
                        crate::island_ref::fold_u64(total_fold, std::hint::black_box(&out_buf));
                    led.crc_fold_ns += t4.elapsed().as_nanos() as u64;
                    led.crc_fold_cpu_ns += thread_cpu_ns().saturating_sub(c4);

                    led.total_out_bytes += out_buf.len();
                    if let Some(raw) = reference {
                        assert_eq!(&out_buf[..], &raw[ref_pos..ref_pos + out_buf.len()]);
                        ref_pos += out_buf.len();
                    }
                    syms = b.syms;
                    syms.clear();
                }
                mibz2::block::Item::End(end_crc) => {
                    assert_eq!(combined, end_crc);
                    syms = Vec::new();
                    break;
                }
            }
        }
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    (led, total_fold)
}
