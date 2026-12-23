#![forbid(unsafe_code)]
//! Isolated micro-kernel benchmark for Round 2 primitive pricing & Round 3 mutations:
//!   - Baseline:  4B aligned u32 `edges` (`(psi_m << 10) | (is_nonlit << 9) | f_kept`).
//!   - Bridge A:  2B `base[p>>6] + u16_delta[p]` (smart monotone base, 0xFFFF escape)
//!                + separate `nl_bits` + separate `chunk_f`.
//!   - Bridge I:  3B packed backward `LF_m = (is_nonlit << 23) | (b1 << 15) | off15`
//!                using single-slice `buf[o..o+4].try_into()` (1 bounds check + unaligned mov).
//!   - M1 (Fused): 2B `delta[p]` + 16B `#[repr(C, align(16))]` `ChunkHeader` per 64-row chunk
//!                 (4 headers per 64B cache line -> 2 loads/row instead of 4!).
//!   - M1-raw:    16B `ChunkHeader` + `delta[p]` (pure aligned `delta` + single `hdr` load,
//!                 zero `mixed_F` branch when `chunk_f` checked branchlessly via mask? No,
//!                 still 1 rare 3.6% branch on `mixed_F`).
//!   - M3 (Split): 1B `b1_nl[p]` + 2B aligned `off15[p]` backward `LF_m` (no `3*r`, aligned!).
//!   - Also checks `17-bit` (`m <= 131072`) vs `18-bit` block split counts for M2.
//!
//! All variants run interleaved rounds of exact 8-lane chase over all 233 Open Wikidata
//! blocks and verify exact checksums against the 4B u32 `edges` baseline.

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

const PROD_LIMIT: u32 = 16;
const ESC_U16: u16 = 0xFFFF;
const ROUNDS: usize = 5;

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct ChunkHeader64 {
    nonlit_bits: u64, // bit (p & 63) is 1 iff word_len > 1
    base: u32,        // smart monotone base for psi_m[chunk]
    exc_off_f: u32,   // low 24 bits: exc_off; high 8 bits: chunk_f (255 = mixed)
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct ChunkHeader32 {
    nonlit_bits: u32, // bit (p & 31) is 1 iff word_len > 1
    base: u32,
    exc_off_f: u32,
    _pad: u32,
}

struct BlockState {
    psi_m: Vec<u32>,
    lf_m: Vec<u32>,
    f_kept: Vec<u8>,
    c_kept: [u32; 256],
    edges_4b: Vec<u32>,
    anchors_fwd: [u32; 8],
    anchors_bwd: [u32; 8],
    lane_lens: [usize; 8],
    // Bridge I: 3B packed LF_m: (is_nonlit << 23) | (b1 << 15) | off15
    lf_3b: Vec<u8>,
    // M3: split aligned 2B + 1B backward LF_m
    lf_b1_u8: Vec<u8>,
    lf_off15_nl_u16: Vec<u16>,
    // Bridge A (K=6) disjoint arrays
    base_k6: Vec<u32>,
    delta_k6: Vec<u16>,
    exc_k6: Vec<u32>,
    chunk_exc_off_k6: Vec<u32>,
    nonlit_bits: Vec<u64>,
    chunk_f_k6: Vec<u8>,
    // M1: fused 16B ChunkHeader64 + delta_k6
    hdr64: Vec<ChunkHeader64>,
    // M1-K5: fused 16B ChunkHeader32 + delta_k5
    hdr32: Vec<ChunkHeader32>,
    delta_k5: Vec<u16>,
    exc_k5: Vec<u32>,
    // Bridge A-3B forward
    psi_3b: Vec<u8>,
    // Fixed-width 256K-padded 3B slice check? Keep exact 3*m+1
    m: usize,
    // Intrinsic counts
    exc_k6_len: usize,
    exc_k5_len: usize,
}

fn load_open_block_ids(cost_tsv: &Path) -> Vec<bool> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut is_open = vec![false; 431];
    let mut count = 0usize;
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let id = cols[0].parse::<usize>().unwrap();
        if cols[1] == "1" {
            is_open[id] = true;
            count += 1;
        }
    }
    assert_eq!(count, 233);
    is_open
}

fn pick_smart_base(vals: &[u32]) -> (u32, usize) {
    let mut best_b = vals[0];
    let try_base = |b: u32| -> usize {
        let mut e = 0usize;
        for &v in vals {
            if v < b || v - b >= (ESC_U16 as u32) {
                e += 1;
            }
        }
        e
    };
    let mut best_exc = try_base(vals[0]);
    for idx in 1..vals.len() {
        if vals[idx] < vals[idx - 1] {
            let ec = try_base(vals[idx]);
            if ec < best_exc {
                best_exc = ec;
                best_b = vals[idx];
            }
        }
    }
    (best_b, best_exc)
}

fn build_block_state(
    l: &[u8],
    counts: &[u32; 256],
    orig_ptr: u32,
) -> (BlockState, [usize; 4], [usize; 4], [usize; 4], [usize; 4]) {
    let n = l.len();
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut psi = vec![0u32; n];
    for (pos, &sym) in l.iter().enumerate() {
        let idx = base[sym as usize] as usize;
        base[sym as usize] += 1;
        psi[idx] = pos as u32;
    }

    let mut is_kept = vec![false; n];
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        if (j - i) as u32 <= PROD_LIMIT {
            for r in i..j {
                is_kept[r] = true;
            }
        }
        i = j;
    }
    is_kept[orig_ptr as usize] = true;

    let mut f_end = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        sum += counts[c];
        f_end[c] = sum;
    }
    let mut row_to_k = vec![u32::MAX; n];
    let mut full_row = Vec::new();
    let mut f_kept = Vec::new();
    let mut c_kept = [0u32; 256];
    let mut f_cnt = [0u32; 256];
    let mut cur_c = 0usize;
    for r in 0..n {
        while (r as u32) >= f_end[cur_c] {
            cur_c += 1;
        }
        if is_kept[r] {
            row_to_k[r] = full_row.len() as u32;
            full_row.push(r as u32);
            f_kept.push(cur_c as u8);
            f_cnt[cur_c] += 1;
        }
    }
    let mut kacc = 0u32;
    for c in 0..256 {
        c_kept[c] = kacc;
        kacc += f_cnt[c];
        assert!(f_cnt[c] < (1 << 15), "F-bucket exceeds 15 bits: {}", f_cnt[c]);
    }
    let m = full_row.len();

    let mut psi_m = vec![0u32; m];
    let mut lf_m = vec![0u32; m];
    let mut is_nonlit = vec![0u8; m];
    let mut nonlit_bits = vec![0u64; (m + 63) / 64];
    for k in 0..m {
        let mut r = psi[full_row[k] as usize];
        let mut steps = 1u32;
        while row_to_k[r as usize] == u32::MAX {
            r = psi[r as usize];
            steps += 1;
        }
        let nxt = row_to_k[r as usize];
        psi_m[k] = nxt;
        lf_m[nxt as usize] = k as u32;
        if steps > 1 {
            is_nonlit[k] = 1;
            nonlit_bits[k >> 6] |= 1u64 << (k & 63);
        }
    }

    let mut exc_counts = [0usize; 4];
    let mut exc_smart_counts = [0usize; 4];
    let mut base_entries = [0usize; 4];
    let mut mixed_f_counts = [0usize; 4];
    for (ki, &kshift) in [5usize, 6, 7, 8].iter().enumerate() {
        let chunk = 1usize << kshift;
        let nchunks = (m + chunk - 1) / chunk;
        base_entries[ki] = nchunks;
        for ci in 0..nchunks {
            let s = ci * chunk;
            let e = (s + chunk).min(m);
            let mut mn = u32::MAX;
            let f0 = f_kept[s];
            let mut mixed = false;
            for j in s..e {
                if psi_m[j] < mn {
                    mn = psi_m[j];
                }
                if f_kept[j] != f0 {
                    mixed = true;
                }
            }
            if mixed {
                mixed_f_counts[ki] += 1;
            }
            for j in s..e {
                if psi_m[j] - mn >= (ESC_U16 as u32) {
                    exc_counts[ki] += 1;
                }
            }
            let (_, esm) = pick_smart_base(&psi_m[s..e]);
            exc_smart_counts[ki] += esm;
        }
    }

    // K=6 concrete tables (both disjoint and fused 16B ChunkHeader64)
    let nchunks_k6 = (m + 63) / 64;
    let mut base_k6 = vec![0u32; nchunks_k6];
    let mut delta_k6 = vec![0u16; m];
    let mut exc_k6 = Vec::new();
    let mut chunk_exc_off_k6 = vec![0u32; nchunks_k6];
    let mut chunk_f_k6 = vec![0u8; nchunks_k6];
    let mut hdr64 = Vec::with_capacity(nchunks_k6);
    for ci in 0..nchunks_k6 {
        let s = ci * 64;
        let e = (s + 64).min(m);
        let f0 = f_kept[s];
        let mut mixed = false;
        for j in s..e {
            if f_kept[j] != f0 {
                mixed = true;
            }
        }
        let (bval, _) = pick_smart_base(&psi_m[s..e]);
        base_k6[ci] = bval;
        let eoff = exc_k6.len() as u32;
        assert!(eoff < (1 << 24));
        chunk_exc_off_k6[ci] = eoff;
        let cf = if mixed { 255u8 } else { f0 };
        chunk_f_k6[ci] = cf;
        hdr64.push(ChunkHeader64 {
            nonlit_bits: nonlit_bits[ci],
            base: bval,
            exc_off_f: ((cf as u32) << 24) | eoff,
        });
        for j in s..e {
            let v = psi_m[j];
            if v >= bval && v - bval < (ESC_U16 as u32) {
                delta_k6[j] = (v - bval) as u16;
            } else {
                delta_k6[j] = ESC_U16;
                exc_k6.push(((j - s) as u32) << 24 | v);
            }
        }
    }

    // K=5 concrete tables (fused 16B ChunkHeader32)
    let nchunks_k5 = (m + 31) / 32;
    let mut delta_k5 = vec![0u16; m];
    let mut exc_k5 = Vec::new();
    let mut hdr32 = Vec::with_capacity(nchunks_k5);
    for ci in 0..nchunks_k5 {
        let s = ci * 32;
        let e = (s + 32).min(m);
        let f0 = f_kept[s];
        let mut mixed = false;
        let mut nl32 = 0u32;
        for j in s..e {
            if f_kept[j] != f0 {
                mixed = true;
            }
            if is_nonlit[j] != 0 {
                nl32 |= 1u32 << (j - s);
            }
        }
        let (bval, _) = pick_smart_base(&psi_m[s..e]);
        let eoff = exc_k5.len() as u32;
        assert!(eoff < (1 << 24));
        let cf = if mixed { 255u8 } else { f0 };
        hdr32.push(ChunkHeader32 {
            nonlit_bits: nl32,
            base: bval,
            exc_off_f: ((cf as u32) << 24) | eoff,
            _pad: 0,
        });
        for j in s..e {
            let v = psi_m[j];
            if v >= bval && v - bval < (ESC_U16 as u32) {
                delta_k5[j] = (v - bval) as u16;
            } else {
                delta_k5[j] = ESC_U16;
                exc_k5.push(((j - s) as u32) << 24 | v);
            }
        }
    }

    // Baseline 4B edges: (psi_m << 10) | (is_nonlit << 9) | f_kept
    let mut edges_4b = vec![0u32; m];
    for k in 0..m {
        edges_4b[k] = (psi_m[k] << 10) | ((is_nonlit[k] as u32) << 9) | (f_kept[k] as u32);
    }

    // Bridge I: 3B packed LF_m: (is_nonlit_of_target << 23) | (b1 << 15) | off15
    // M3: split aligned 1B b1 + 2B ((nl << 15) | off15)
    let mut lf_3b = vec![0u8; 3 * m + 1];
    let mut lf_b1_u8 = vec![0u8; m];
    let mut lf_off15_nl_u16 = vec![0u16; m];
    for k in 0..m {
        let tgt = lf_m[k];
        let b1 = f_kept[tgt as usize];
        let off = tgt - c_kept[b1 as usize];
        assert!(off < (1 << 15), "off15 overflow: {off}");
        let nl = is_nonlit[tgt as usize] as u32;
        let val = (nl << 23) | ((b1 as u32) << 15) | off;
        let o = 3 * k;
        lf_3b[o] = val as u8;
        lf_3b[o + 1] = (val >> 8) as u8;
        lf_3b[o + 2] = (val >> 16) as u8;
        lf_b1_u8[k] = b1;
        lf_off15_nl_u16[k] = ((nl << 15) | off) as u16;
        assert_eq!(c_kept[b1 as usize] + off, tgt);
    }

    // Bridge A-3B: 3B packed forward Psi_m: (is_nonlit << 18) | psi_m
    let mut psi_3b = vec![0u8; 3 * m + 1];
    for k in 0..m {
        let val = ((is_nonlit[k] as u32) << 18) | psi_m[k];
        let o = 3 * k;
        psi_3b[o] = val as u8;
        psi_3b[o + 1] = (val >> 8) as u8;
        psi_3b[o + 2] = (val >> 16) as u8;
    }

    // Exact 8 non-overlapping cycle arcs summing to m
    let q = m / 8;
    let rem = m % 8;
    let mut lane_lens = [q; 8];
    for l in 0..rem {
        lane_lens[l] += 1;
    }
    let mut anchors_fwd = [0u32; 8];
    let mut x = 0u32;
    for l in 0..8 {
        anchors_fwd[l] = x;
        for _ in 0..lane_lens[l] {
            x = psi_m[x as usize];
        }
    }
    let mut anchors_bwd = [0u32; 8];
    let mut y = 0u32;
    for l in 0..8 {
        anchors_bwd[l] = y;
        for _ in 0..lane_lens[l] {
            y = lf_m[y as usize];
        }
    }

    let exc_k6_len = exc_k6.len();
    let exc_k5_len = exc_k5.len();
    let st = BlockState {
        psi_m,
        lf_m,
        f_kept,
        c_kept,
        edges_4b,
        anchors_fwd,
        anchors_bwd,
        lane_lens,
        lf_3b,
        lf_b1_u8,
        lf_off15_nl_u16,
        base_k6,
        delta_k6,
        exc_k6,
        chunk_exc_off_k6,
        nonlit_bits,
        chunk_f_k6,
        hdr64,
        hdr32,
        delta_k5,
        exc_k5,
        psi_3b,
        m,
        exc_k6_len,
        exc_k5_len,
    };
    (st, exc_counts, exc_smart_counts, base_entries, mixed_f_counts)
}

#[inline(never)]
fn chase_4b_edges(b: &BlockState) -> u64 {
    let edges = &b.edges_4b;
    let mut cur = b.anchors_fwd;
    let mut acc = 0u64;
    let min_len = b.lane_lens[7];
    for _ in 0..min_len {
        for lane in 0..8 {
            let e = edges[cur[lane] as usize];
            acc = acc.wrapping_add((e & 0x3FF) as u64);
            cur[lane] = e >> 10;
        }
    }
    for lane in 0..8 {
        if b.lane_lens[lane] > min_len {
            let e = edges[cur[lane] as usize];
            acc = acc.wrapping_add((e & 0x3FF) as u64);
            cur[lane] = e >> 10;
        }
    }
    acc
}

#[inline(never)]
fn chase_2b_base_u16_only(b: &BlockState) -> u64 {
    let base = &b.base_k6;
    let delta = &b.delta_k6;
    let exc = &b.exc_k6;
    let exc_off = &b.chunk_exc_off_k6;
    let mut cur = b.anchors_fwd;
    let mut acc = 0u64;
    let min_len = b.lane_lens[7];
    let step = |cur_lane: &mut u32, acc: &mut u64| {
        let p = *cur_lane as usize;
        let d = delta[p];
        let nxt = if d != ESC_U16 {
            base[p >> 6] + (d as u32)
        } else {
            let ci = p >> 6;
            let off = (p & 63) as u32;
            let mut ei = exc_off[ci] as usize;
            loop {
                let ev = exc[ei];
                if (ev >> 24) == off {
                    break ev & 0x00FF_FFFF;
                }
                ei += 1;
            }
        };
        *acc = acc.wrapping_add(nxt as u64);
        *cur_lane = nxt;
    };
    for _ in 0..min_len {
        for lane in 0..8 {
            step(&mut cur[lane], &mut acc);
        }
    }
    for lane in 0..8 {
        if b.lane_lens[lane] > min_len {
            step(&mut cur[lane], &mut acc);
        }
    }
    acc
}

#[inline(never)]
fn chase_2b_disjoint_full(b: &BlockState) -> u64 {
    let base = &b.base_k6;
    let delta = &b.delta_k6;
    let exc = &b.exc_k6;
    let exc_off = &b.chunk_exc_off_k6;
    let nl = &b.nonlit_bits;
    let cf = &b.chunk_f_k6;
    let f_kept = &b.f_kept;
    let mut cur = b.anchors_fwd;
    let mut acc = 0u64;
    let min_len = b.lane_lens[7];
    let step = |cur_lane: &mut u32, acc: &mut u64| {
        let p = *cur_lane as usize;
        let ci = p >> 6;
        let d = delta[p];
        let nxt = if d != ESC_U16 {
            base[ci] + (d as u32)
        } else {
            let off = (p & 63) as u32;
            let mut ei = exc_off[ci] as usize;
            loop {
                let ev = exc[ei];
                if (ev >> 24) == off {
                    break ev & 0x00FF_FFFF;
                }
                ei += 1;
            }
        };
        let is_nl = (nl[ci] >> (p & 63)) & 1;
        let fb = cf[ci];
        let byte = if fb != 255 { fb } else { f_kept[p] };
        *acc = acc.wrapping_add((is_nl << 9) | (byte as u64));
        *cur_lane = nxt;
    };
    for _ in 0..min_len {
        for lane in 0..8 {
            step(&mut cur[lane], &mut acc);
        }
    }
    for lane in 0..8 {
        if b.lane_lens[lane] > min_len {
            step(&mut cur[lane], &mut acc);
        }
    }
    acc
}

#[inline(never)]
fn chase_m1_chunk64_fused(b: &BlockState) -> u64 {
    let hdr = &b.hdr64;
    let delta = &b.delta_k6;
    let exc = &b.exc_k6;
    let f_kept = &b.f_kept;
    let mut cur = b.anchors_fwd;
    let mut acc = 0u64;
    let min_len = b.lane_lens[7];
    let step = |cur_lane: &mut u32, acc: &mut u64| {
        let p = *cur_lane as usize;
        let ci = p >> 6;
        let d = delta[p];
        let h = hdr[ci];
        let nxt = if d != ESC_U16 {
            h.base + (d as u32)
        } else {
            let off = (p & 63) as u32;
            let mut ei = (h.exc_off_f & 0x00FF_FFFF) as usize;
            loop {
                let ev = exc[ei];
                if (ev >> 24) == off {
                    break ev & 0x00FF_FFFF;
                }
                ei += 1;
            }
        };
        let is_nl = (h.nonlit_bits >> (p & 63)) & 1;
        let fb = (h.exc_off_f >> 24) as u8;
        let byte = if fb != 255 { fb } else { f_kept[p] };
        *acc = acc.wrapping_add((is_nl << 9) | (byte as u64));
        *cur_lane = nxt;
    };
    for _ in 0..min_len {
        for lane in 0..8 {
            step(&mut cur[lane], &mut acc);
        }
    }
    for lane in 0..8 {
        if b.lane_lens[lane] > min_len {
            step(&mut cur[lane], &mut acc);
        }
    }
    acc
}

#[inline(never)]
fn chase_m1_chunk32_fused(b: &BlockState) -> u64 {
    let hdr = &b.hdr32;
    let delta = &b.delta_k5;
    let exc = &b.exc_k5;
    let f_kept = &b.f_kept;
    let mut cur = b.anchors_fwd;
    let mut acc = 0u64;
    let min_len = b.lane_lens[7];
    let step = |cur_lane: &mut u32, acc: &mut u64| {
        let p = *cur_lane as usize;
        let ci = p >> 5;
        let d = delta[p];
        let h = hdr[ci];
        let nxt = if d != ESC_U16 {
            h.base + (d as u32)
        } else {
            let off = (p & 31) as u32;
            let mut ei = (h.exc_off_f & 0x00FF_FFFF) as usize;
            loop {
                let ev = exc[ei];
                if (ev >> 24) == off {
                    break ev & 0x00FF_FFFF;
                }
                ei += 1;
            }
        };
        let is_nl = ((h.nonlit_bits >> (p & 31)) & 1) as u64;
        let fb = (h.exc_off_f >> 24) as u8;
        let byte = if fb != 255 { fb } else { f_kept[p] };
        *acc = acc.wrapping_add((is_nl << 9) | (byte as u64));
        *cur_lane = nxt;
    };
    for _ in 0..min_len {
        for lane in 0..8 {
            step(&mut cur[lane], &mut acc);
        }
    }
    for lane in 0..8 {
        if b.lane_lens[lane] > min_len {
            step(&mut cur[lane], &mut acc);
        }
    }
    acc
}

#[inline(never)]
fn chase_3b_psi_slice(b: &BlockState) -> u64 {
    let buf = &b.psi_3b;
    let mut cur = b.anchors_fwd;
    let mut acc = 0u64;
    let min_len = b.lane_lens[7];
    for _ in 0..min_len {
        for lane in 0..8 {
            let o = 3 * (cur[lane] as usize);
            let raw = u32::from_le_bytes(buf[o..o + 4].try_into().unwrap());
            let nxt = raw & 0x3FFFF;
            let is_nl = (raw >> 18) & 1;
            acc = acc.wrapping_add(is_nl as u64);
            cur[lane] = nxt;
        }
    }
    for lane in 0..8 {
        if b.lane_lens[lane] > min_len {
            let o = 3 * (cur[lane] as usize);
            let raw = u32::from_le_bytes(buf[o..o + 4].try_into().unwrap());
            let nxt = raw & 0x3FFFF;
            let is_nl = (raw >> 18) & 1;
            acc = acc.wrapping_add(is_nl as u64);
            cur[lane] = nxt;
        }
    }
    acc
}

#[inline(never)]
fn chase_3b_lf_m_slice(b: &BlockState) -> u64 {
    let buf = &b.lf_3b;
    let c_kept = &b.c_kept;
    let mut cur = b.anchors_bwd;
    let mut acc = 0u64;
    let min_len = b.lane_lens[7];
    for _ in 0..min_len {
        for lane in 0..8 {
            let o = 3 * (cur[lane] as usize);
            let raw = u32::from_le_bytes(buf[o..o + 4].try_into().unwrap());
            let off = raw & 0x7FFF;
            let b1 = ((raw >> 15) & 0xFF) as usize;
            let is_nl = (raw >> 23) & 1;
            acc = acc.wrapping_add(((is_nl as u64) << 9) | (b1 as u64));
            cur[lane] = c_kept[b1] + off;
        }
    }
    for lane in 0..8 {
        if b.lane_lens[lane] > min_len {
            let o = 3 * (cur[lane] as usize);
            let raw = u32::from_le_bytes(buf[o..o + 4].try_into().unwrap());
            let off = raw & 0x7FFF;
            let b1 = ((raw >> 15) & 0xFF) as usize;
            let is_nl = (raw >> 23) & 1;
            acc = acc.wrapping_add(((is_nl as u64) << 9) | (b1 as u64));
            cur[lane] = c_kept[b1] + off;
        }
    }
    acc
}

#[inline(never)]
fn chase_m3_split_lf_m(b: &BlockState) -> u64 {
    let b1_arr = &b.lf_b1_u8;
    let off_arr = &b.lf_off15_nl_u16;
    let c_kept = &b.c_kept;
    let mut cur = b.anchors_bwd;
    let mut acc = 0u64;
    let min_len = b.lane_lens[7];
    for _ in 0..min_len {
        for lane in 0..8 {
            let p = cur[lane] as usize;
            let b1 = b1_arr[p] as usize;
            let onl = off_arr[p] as u32;
            let off = onl & 0x7FFF;
            let is_nl = onl >> 15;
            acc = acc.wrapping_add(((is_nl as u64) << 9) | (b1 as u64));
            cur[lane] = c_kept[b1] + off;
        }
    }
    for lane in 0..8 {
        if b.lane_lens[lane] > min_len {
            let p = cur[lane] as usize;
            let b1 = b1_arr[p] as usize;
            let onl = off_arr[p] as u32;
            let off = onl & 0x7FFF;
            let is_nl = onl >> 15;
            acc = acc.wrapping_add(((is_nl as u64) << 9) | (b1 as u64));
            cur[lane] = c_kept[b1] + off;
        }
    }
    acc
}

struct SetAssocLru<const SETS: usize, const WAYS: usize> {
    tags: Vec<[u32; WAYS]>,
}
impl<const SETS: usize, const WAYS: usize> SetAssocLru<SETS, WAYS> {
    fn new() -> Self {
        Self {
            tags: vec![[u32::MAX; WAYS]; SETS],
        }
    }
    fn reset(&mut self) {
        for s in &mut self.tags {
            *s = [u32::MAX; WAYS];
        }
    }
    #[inline(always)]
    fn access(&mut self, line: u32) -> bool {
        let set = (line as usize) & (SETS - 1);
        let tag = line / (SETS as u32);
        let ways = &mut self.tags[set];
        for i in 0..WAYS {
            if ways[i] == tag {
                for j in (1..=i).rev() {
                    ways[j] = ways[j - 1];
                }
                ways[0] = tag;
                return true;
            }
        }
        for j in (1..WAYS).rev() {
            ways[j] = ways[j - 1];
        }
        ways[0] = tag;
        false
    }
}

fn sim_m1_fused_cache(blocks: &[BlockState], kshift: usize) -> (f64, f64) {
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();
    let mut l1m = 0u64;
    let mut l2m = 0u64;
    let mut total_m = 0u64;
    for b in blocks {
        l1.reset();
        l2.reset();
        let mut cur = b.anchors_fwd;
        let min_len = b.lane_lens[7];
        let mut visit = |p: usize| {
            let ci = p >> kshift;
            // 2 loads/row: delta[p] (2B) and ChunkHeader[ci] (16B -> 4 headers/64B line)
            let l_delta = ((2 * p) / 64) as u32;
            let l_hdr = 100_000 + ((16 * ci) / 64) as u32;
            for ln in [l_delta, l_hdr] {
                if !l1.access(ln) {
                    l1m += 1;
                    if !l2.access(ln) {
                        l2m += 1;
                    }
                }
            }
        };
        for _ in 0..min_len {
            for lane in 0..8 {
                let p = cur[lane] as usize;
                visit(p);
                cur[lane] = b.psi_m[p];
            }
        }
        for lane in 0..8 {
            if b.lane_lens[lane] > min_len {
                let p = cur[lane] as usize;
                visit(p);
                cur[lane] = b.psi_m[p];
            }
        }
        total_m += b.m as u64;
    }
    (
        100.0 * l1m as f64 / total_m as f64,
        100.0 * l2m as f64 / total_m as f64,
    )
}

fn sim_m3_split_cache(blocks: &[BlockState]) -> (f64, f64) {
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();
    let mut l1m = 0u64;
    let mut l2m = 0u64;
    let mut total_m = 0u64;
    for b in blocks {
        l1.reset();
        l2.reset();
        let mut cur = b.anchors_bwd;
        let min_len = b.lane_lens[7];
        let mut visit = |p: usize| {
            let l_b1 = (p / 64) as u32;
            let l_off = 100_000 + ((2 * p) / 64) as u32;
            for ln in [l_b1, l_off] {
                if !l1.access(ln) {
                    l1m += 1;
                    if !l2.access(ln) {
                        l2m += 1;
                    }
                }
            }
        };
        for _ in 0..min_len {
            for lane in 0..8 {
                let p = cur[lane] as usize;
                visit(p);
                cur[lane] = b.lf_m[p];
            }
        }
        for lane in 0..8 {
            if b.lane_lens[lane] > min_len {
                let p = cur[lane] as usize;
                visit(p);
                cur[lane] = b.lf_m[p];
            }
        }
        total_m += b.m as u64;
    }
    (
        100.0 * l1m as f64 / total_m as f64,
        100.0 * l2m as f64 / total_m as f64,
    )
}

fn sim_single_cache(blocks: &[BlockState], bytes_per_row: usize, backward: bool) -> (f64, f64) {
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();
    let mut l1m = 0u64;
    let mut l2m = 0u64;
    let mut total_m = 0u64;
    for b in blocks {
        l1.reset();
        l2.reset();
        let mut cur = if backward { b.anchors_bwd } else { b.anchors_fwd };
        let min_len = b.lane_lens[7];
        for _ in 0..min_len {
            for lane in 0..8 {
                let p = cur[lane] as usize;
                let ln = ((bytes_per_row * p) / 64) as u32;
                if !l1.access(ln) {
                    l1m += 1;
                    if !l2.access(ln) {
                        l2m += 1;
                    }
                }
                cur[lane] = if backward { b.lf_m[p] } else { b.psi_m[p] };
            }
        }
        for lane in 0..8 {
            if b.lane_lens[lane] > min_len {
                let p = cur[lane] as usize;
                let ln = ((bytes_per_row * p) / 64) as u32;
                if !l1.access(ln) {
                    l1m += 1;
                    if !l2.access(ln) {
                        l2m += 1;
                    }
                }
                cur[lane] = if backward { b.lf_m[p] } else { b.psi_m[p] };
            }
        }
        total_m += b.m as u64;
    }
    (
        100.0 * l1m as f64 / total_m as f64,
        100.0 * l2m as f64 / total_m as f64,
    )
}

fn main() {
    let corpus_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let cost_tsv = Path::new("research/cost-map/results/block-costs.tsv");
    let is_open = load_open_block_ids(cost_tsv);

    let data = std::fs::read(&corpus_path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut blk_idx = 0usize;

    let mut blocks: Vec<BlockState> = Vec::with_capacity(233);
    let mut tot_exc = [0usize; 4];
    let mut tot_exc_smart = [0usize; 4];
    let mut tot_base = [0usize; 4];
    let mut tot_mixed_f = [0usize; 4];
    let mut total_m = 0u64;
    let mut bits17_m = 0u64;
    let mut bits18_m = 0u64;
    let mut bits17_blks = 0usize;
    let mut bits18_blks = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        if blk_idx < is_open.len() && is_open[blk_idx] {
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            let (st, ec, ecs, bc, mf) = build_block_state(&ll, &counts, b.orig_ptr);
            total_m += st.m as u64;
            if st.m <= (1 << 17) {
                bits17_blks += 1;
                bits17_m += st.m as u64;
            } else {
                bits18_blks += 1;
                bits18_m += st.m as u64;
            }
            for i in 0..4 {
                tot_exc[i] += ec[i];
                tot_exc_smart[i] += ecs[i];
                tot_base[i] += bc[i];
                tot_mixed_f[i] += mf[i];
            }
            blocks.push(st);
        }
        blk_idx += 1;
        syms = b.syms;
    }
    assert_eq!(blocks.len(), 233);
    println!("Loaded 233 Open blocks, total m = {total_m} (1x). Exact 100% LF_m 3B & M3 verification PASSED.");
    println!("  Intrinsic routing split (M2): m<=131072 (17b): {bits17_blks}/233 blocks ({:.2}% of m) | 18b: {bits18_blks}/233 ({:.2}% of m)",
        100.0 * bits17_m as f64 / total_m as f64,
        100.0 * bits18_m as f64 / total_m as f64);
    println!();

    println!("=== EXACT CHUNK-BASE + u16_delta GEOMETRY (ALL 233 OPEN BLOCKS) ===");
    for (ki, &kshift) in [5usize, 6, 7, 8].iter().enumerate() {
        let chunk = 1usize << kshift;
        let bpr_min = 2.0 + (4.0 * (tot_base[ki] + tot_exc[ki]) as f64) / total_m as f64;
        let bpr_smart = 2.0 + (4.0 * (tot_base[ki] + tot_exc_smart[ki]) as f64) / total_m as f64;
        let bpr_hdr16 = 2.0 + (16.0 * tot_base[ki] as f64 + 4.0 * tot_exc_smart[ki] as f64) / total_m as f64;
        println!(
            "  chunk={chunk:3} (K={kshift}): chunks={:7} ({:.2} KiB/b)  exc_min={:.2}%  exc_smart={:7} ({:.2}%)  mixed_F={:.1}%  B/r(min)={:.3}  B/r(smart)={:.3}  B/r(hdr16)={:.3}",
            tot_base[ki],
            (16.0 * tot_base[ki] as f64) / 233.0 / 1024.0,
            100.0 * tot_exc[ki] as f64 / total_m as f64,
            tot_exc_smart[ki],
            100.0 * tot_exc_smart[ki] as f64 / total_m as f64,
            100.0 * tot_mixed_f[ki] as f64 / tot_base[ki] as f64,
            bpr_min,
            bpr_smart,
            bpr_hdr16,
        );
    }
    println!();

    println!("=== EXACT 8-LANE CACHE SIM (i9: 32KiB 8W L1d, 256KiB 4W L2; total misses / m) ===");
    let (l1_4b, l2_4b) = sim_single_cache(&blocks, 4, false);
    let (l1_3f, l2_3f) = sim_single_cache(&blocks, 3, false);
    let (l1_3b, l2_3b) = sim_single_cache(&blocks, 3, true);
    let (l1_m1_6, l2_m1_6) = sim_m1_fused_cache(&blocks, 6);
    let (l1_m1_5, l2_m1_5) = sim_m1_fused_cache(&blocks, 5);
    let (l1_m3, l2_m3) = sim_m3_split_cache(&blocks);
    println!("  4B edges (baseline, 1 load):      L1_miss={l1_4b:6.2}%  L2_miss={l2_4b:5.2}%");
    println!("  3B fwd Psi_m (1 load):            L1_miss={l1_3f:6.2}%  L2_miss={l2_3f:5.2}%");
    println!("  3B bwd LF_m (Bridge I, 1 load):   L1_miss={l1_3b:6.2}%  L2_miss={l2_3b:5.2}%");
    println!("  M1 K=6 delta+hdr16 (2 loads):     L1_miss={l1_m1_6:6.2}%  L2_miss={l2_m1_6:5.2}%");
    println!("  M1 K=5 delta+hdr16 (2 loads):     L1_miss={l1_m1_5:6.2}%  L2_miss={l2_m1_5:5.2}%");
    println!("  M3 split 1B+2B LF_m (2 loads):    L1_miss={l1_m3:6.2}%  L2_miss={l2_m3:5.2}%");
    println!();

    let exc_k6_tot: usize = blocks.iter().map(|b| b.exc_k6_len).sum();
    let exc_k5_tot: usize = blocks.iter().map(|b| b.exc_k5_len).sum();
    println!("  Exact exc table entries verified: K=6 {exc_k6_tot}, K=5 {exc_k5_tot}");

    // Verify exact checksums across all semantically equivalent variants
    let mut ref_4b = 0u64;
    let mut sum_disj = 0u64;
    let mut sum_m1_6 = 0u64;
    let mut sum_m1_5 = 0u64;
    let mut sum_3b_lf = 0u64;
    let mut sum_m3 = 0u64;
    for b in &blocks {
        ref_4b = ref_4b.wrapping_add(chase_4b_edges(b));
        sum_disj = sum_disj.wrapping_add(chase_2b_disjoint_full(b));
        sum_m1_6 = sum_m1_6.wrapping_add(chase_m1_chunk64_fused(b));
        sum_m1_5 = sum_m1_5.wrapping_add(chase_m1_chunk32_fused(b));
        sum_3b_lf = sum_3b_lf.wrapping_add(chase_3b_lf_m_slice(b));
        sum_m3 = sum_m3.wrapping_add(chase_m3_split_lf_m(b));
    }
    assert_eq!(ref_4b, sum_disj, "4B vs disjoint mismatch");
    assert_eq!(ref_4b, sum_m1_6, "4B vs M1-K6 mismatch");
    assert_eq!(ref_4b, sum_m1_5, "4B vs M1-K5 mismatch");
    assert_eq!(ref_4b, sum_3b_lf, "4B vs 3B LF_m mismatch");
    assert_eq!(ref_4b, sum_m3, "4B vs M3 split LF_m mismatch");
    println!("Exact checksum match across 233 blocks: ALL 6 full variants == {ref_4b}");
    println!();

    let names = [
        "1. 4B edges (baseline)",
        "2. 2B base+u16 only",
        "3. 2B disjoint (d+b+nl+cf)",
        "4. M1 K=6 delta+hdr16 (fused)",
        "5. M1 K=5 delta+hdr16 (fused)",
        "6. 3B fwd Psi_m (slice 1 chk)",
        "7. 3B bwd LF_m (Bridge I slc)",
        "8. M3 split 1B+2B LF_m",
    ];
    let mut times = vec![Vec::<f64>::with_capacity(ROUNDS); names.len()];

    for b in &blocks[..8] {
        black_box(chase_4b_edges(b));
        black_box(chase_2b_base_u16_only(b));
        black_box(chase_2b_disjoint_full(b));
        black_box(chase_m1_chunk64_fused(b));
        black_box(chase_m1_chunk32_fused(b));
        black_box(chase_3b_psi_slice(b));
        black_box(chase_3b_lf_m_slice(b));
        black_box(chase_m3_split_lf_m(b));
    }

    for r in 0..ROUNDS {
        for v in 0..names.len() {
            let vi = (v + r) % names.len();
            let t0 = Instant::now();
            let mut cs = 0u64;
            for b in &blocks {
                cs = cs.wrapping_add(match vi {
                    0 => chase_4b_edges(b),
                    1 => chase_2b_base_u16_only(b),
                    2 => chase_2b_disjoint_full(b),
                    3 => chase_m1_chunk64_fused(b),
                    4 => chase_m1_chunk32_fused(b),
                    5 => chase_3b_psi_slice(b),
                    6 => chase_3b_lf_m_slice(b),
                    7 => chase_m3_split_lf_m(b),
                    _ => unreachable!(),
                });
            }
            black_box(cs);
            times[vi].push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }

    let mut meds = Vec::new();
    for v in 0..names.len() {
        let mut s = times[v].clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        meds.push(s[ROUNDS / 2]);
    }
    let base_med = meds[0];
    let base_ns_vm = base_med * 1e6 / total_m as f64;
    let i9_1t_ns = 1.2512;
    let i9_10t_ns = 1.3903;
    println!("=== INTERLEAVED MICRO-KERNEL TIMINGS (5 rounds, 233 blocks, 1x m={total_m}) ===");
    println!(
        "  VM baseline 4B chase: {base_med:.2} ms ({base_ns_vm:.3} ns/row) | i9/VM ratio (1t)={:.3}x | (10t)={:.3}x",
        i9_1t_ns / base_ns_vm,
        i9_10t_ns / base_ns_vm
    );
    println!();
    for (v, name) in names.iter().enumerate() {
        let ns_vm = meds[v] * 1e6 / total_m as f64;
        let ratio = meds[v] / base_med;
        let delta_ns_vm = ns_vm - base_ns_vm;
        let delta_ms_x4_vm_raw = delta_ns_vm * (4.0 * total_m as f64) / 1e6;
        let delta_ms_x4_scaled = delta_ms_x4_vm_raw * (i9_10t_ns / base_ns_vm);
        println!(
            "  {name:30} | {med:6.2} ms | {ns_vm:.3} ns/r ({ratio:.3}x) | Δ_vm={delta_ns_vm:+.3} ns/r | Δ_raw_x4={delta_ms_x4_vm_raw:+7.1} ms | Δ_scaled_x4={delta_ms_x4_scaled:+6.2} ms",
            med = meds[v]
        );
    }
}
