#!/usr/bin/env python3
"""Exact per-block Open + non-Open census and pre-MTF Open-predictor benchmark across all 6 corpora.

Builds a scratch copy of `src/` under `target/cost-map-census/` (never touching the checkout or
Cargo.lock), compiles with `--release --locked --features par-fused,split-flatq`, and emits:
  - research/cost-map/results/all-corpora-blocks.tsv
  - research/cost-map/results/open-predictor-eval.json
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
RES = HERE / "results"
WORK = ROOT / "target" / "cost-map-census"

CORPORA = [
    ("wikidata", ROOT / "corpora/wikidata.bz2"),
    ("text", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"),
    ("runs", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2"),
    ("pattern", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2"),
    ("records", ROOT / "research/pooled-division/corpora/records.bz2"),
    ("random", ROOT / "research/pooled-division/corpora/random.bz2"),
]

CENSUS_MOD_RS = r"""
use std::hint::black_box;
use std::time::Instant;
use crate::{bits, block, bwt, open, runs, Kernels, Scratch};

pub struct BlockRow {
    pub corpus: String,
    pub block: usize,
    pub max_len: usize,
    pub orig_ptr: u32,
    pub huff_syms: usize,
    pub in_use_syms: usize,
    pub run_syms: usize,
    pub lit_syms: usize,
    pub takes_runs: bool,
    pub sym_open: bool,
    pub seq_injective: bool,
    pub has_pos256: bool,
    pub n: usize,
    pub out_bytes: usize,
    pub mtf_runs: usize,
    pub records: usize,
    pub r_over_n: f64,
    pub cap_kind: &'static str,
    pub is_open_10t: bool,
    pub is_open_1t: bool,
    pub route_10t: &'static str,
    pub sf_entered: bool,
    pub sf_accepted: bool,
    pub sf_wasted: bool,
    pub within_cap_records: usize,
    pub within_cap_passed: bool,
    pub m: u32,
    pub strips: usize,
    pub steps: u64,
    pub bands: usize,
    pub long_spells: u64,
    pub outq_bytes: usize,
    pub flatq_bytes: usize,
    pub rle1_runs: usize,
    pub rle1_extra_bytes: usize,
    pub runs_le16: usize,
    pub rows_le16: usize,
    pub runs_gt16: usize,
    pub rows_gt16: usize,
    pub mean_run_len: f64,
    pub p_jump: f64,
    pub frac_rows_thin: f64,
    pub tt_bytes: usize,
    pub uses_plain_walk: bool,
    pub uses_build_lf: bool,
    // Pre-MTF predictor outcomes
    pub pred_hmin_4096: bool,
    pub pred_hmin_16384: bool,
    pub pred_hmin_16384_runfrac: bool,
    pub pred_rle2_w16_64: bool,
    pub pred_rle2_w32_64: bool,
    pub pred_rle2_w64_64: bool,
    pub pred_rle2_exact: bool,
    pub pred_rle2_hybrid_32_64: bool,
    pub pred_rle2_exact_r_only: bool,
    pub est_r_over_n_exact: f64,
    pub est_m_over_n_exact: f64,
    pub est_r_over_n_w32: f64,
    pub est_m_over_n_w32: f64,
}

/// Decode RLE2 run lengths from raw compact symbols `[lo, hi)` WITHOUT running MTF.
/// Returns `(rows, records_cap127, thin_rows_le16, thick_strips_gt16, lit_count)`.
/// Assumes `syms[lo]` is the start of a run or literal; callers align to a non-run symbol
/// when sampling interior windows.
#[inline]
fn scan_rle2_slice(syms: &[u8]) -> (u64, u64, u64, u64, u64) {
    let mut rows = 0u64;
    let mut recs = 0u64;
    let mut thin_rows = 0u64;
    let mut strips = 0u64;
    let mut lits = 0u64;
    let mut i = 0usize;
    let len = syms.len();
    while i < len {
        let s = syms[i];
        if s <= 1 {
            // RUNA/RUNB run of previous literal
            let mut run = 0u64;
            let mut pow = 1u64;
            while i < len && syms[i] <= 1 {
                run += (syms[i] as u64 + 1) * pow;
                pow = pow.saturating_mul(2);
                i += 1;
                if pow == 0 || run > 900_000 {
                    break;
                }
            }
            // Note: in bzip2, a literal + following RUNA/B is ONE maximal run of width `1 + run`.
            // We already counted the literal as width=1 (in thin_rows & recs) when we saw it,
            // so here adjust: if this run merges with the previous literal, total = 1 + run.
            if lits > 0 {
                // Undo previous literal's width=1 contribution and add full width `1 + run`
                let w = 1 + run;
                rows += run;
                if w <= 16 {
                    thin_rows += run;
                } else {
                    thin_rows = thin_rows.saturating_sub(1);
                    strips += 1;
                }
                recs = recs.saturating_sub(1) + (w + 126) / 127;
            } else {
                // Window started mid-run; treat as standalone run
                let w = run;
                rows += w;
                if w <= 16 {
                    thin_rows += w;
                } else {
                    strips += 1;
                }
                recs += (w + 126) / 127;
            }
        } else {
            lits += 1;
            rows += 1;
            thin_rows += 1;
            recs += 1;
            i += 1;
        }
    }
    (rows, recs, thin_rows, strips, lits)
}

#[inline]
fn admit_from_est(est_n: f64, est_r: f64, est_m: f64, est_strips: f64) -> bool {
    if est_n <= 0.0 {
        return false;
    }
    let rn = est_r / est_n;
    if !(rn >= 1.0 / 64.0 && rn < 0.21) {
        return false;
    }
    if rn < 0.10 {
        return true;
    }
    let mn = est_m / est_n;
    mn <= 0.27 && est_strips <= 16_384.0
}

#[inline]
fn pred_rle2_exact(b: &block::CompactSymbols) -> (bool, f64, f64, bool) {
    let syms = &b.syms.bytes;
    let h = syms.len() + 1;
    if h == 0 || b.max_len == 0 || b.max_len > 900_000 {
        return (false, 0.0, 0.0, false);
    }
    // O(1) upper/lower bound pre-check: each symbol produces >= 1 row (except RUNA/B after lit),
    // and we know records <= h. Actually just scan directly (1-byte sequential).
    let (rows, recs, thin_rows, strips, _) = scan_rle2_slice(syms);
    if rows == 0 || rows > 900_000 || (b.orig_ptr as u64) >= rows {
        return (false, 0.0, 0.0, false);
    }
    let rn = recs as f64 / rows as f64;
    let mn = thin_rows as f64 / rows as f64;
    let r_only = rn >= (1.0 / 64.0) && rn < 0.21;
    let full = admit_from_est(rows as f64, recs as f64, thin_rows as f64, strips as f64);
    (full, rn, mn, r_only)
}

#[inline]
fn pred_rle2_sampled(b: &block::CompactSymbols, windows: usize, win_len: usize) -> (bool, f64, f64) {
    let syms = &b.syms.bytes;
    let len = syms.len();
    if len == 0 || b.max_len == 0 || b.max_len > 900_000 {
        return (false, 0.0, 0.0);
    }
    if len <= windows * win_len {
        let (rows, recs, thin_rows, strips, _) = scan_rle2_slice(syms);
        if rows == 0 || rows > 900_000 {
            return (false, 0.0, 0.0);
        }
        return (
            admit_from_est(rows as f64, recs as f64, thin_rows as f64, strips as f64),
            recs as f64 / rows as f64,
            thin_rows as f64 / rows as f64,
        );
    }
    let (mut rows, mut recs, mut thin_rows, mut strips) = (0u64, 0u64, 0u64, 0u64);
    let span = len - win_len;
    for w in 0..windows {
        let mut s = (w * span) / (windows - 1).max(1);
        // Align forward past any partial run so window starts cleanly on a literal
        let mut guard = 0usize;
        while s < len && syms[s] <= 1 && guard < 24 {
            s += 1;
            guard += 1;
        }
        let e = (s + win_len).min(len);
        if s >= e {
            continue;
        }
        let (rw, rc, th, st, _) = scan_rle2_slice(&syms[s..e]);
        rows += rw;
        recs += rc;
        thin_rows += th;
        strips += st;
    }
    if rows == 0 {
        return (false, 0.0, 0.0);
    }
    // Scale strips to estimated full block size
    let scale = len as f64 / (windows * win_len) as f64;
    let est_strips = strips as f64 * scale;
    let rn = recs as f64 / rows as f64;
    let mn = thin_rows as f64 / rows as f64;
    (admit_from_est(rows as f64, recs as f64, thin_rows as f64, est_strips), rn, mn)
}

#[inline]
fn within_cap_counted(records: &[u16], p: u32, limit: u32, cap: open::Cap) -> (bool, usize) {
    let (mut pos, mut m, mut ns) = (0u32, 0u32, 0usize);
    let mut i = 0usize;
    while i < records.len() {
        let rec = records[i];
        let c = rec >> 8;
        let mut width = u32::from(rec & 0xFF);
        i += 1;
        while i < records.len() && (records[i] >> 8) == c {
            width += u32::from(records[i] & 0xFF);
            i += 1;
        }
        if width <= limit {
            m += width;
        } else if p.wrapping_sub(pos) >= width {
            ns += 1;
        } else {
            m += 1;
            ns += usize::from(pos < p) + usize::from(p + 1 < pos + width);
        }
        if m > cap.m || ns > cap.strips {
            return (false, i);
        }
        pos += width;
    }
    (true, records.len())
}

fn count_rle1(bwt_bytes: &[u8]) -> (usize, usize, usize) {
    let mut runs = 0usize;
    let mut extra = 0usize;
    let mut out_len = 0usize;
    let mut i = 0usize;
    while i < bwt_bytes.len() {
        let c = bwt_bytes[i];
        let mut j = i + 1;
        while j < bwt_bytes.len() && j - i < 4 && bwt_bytes[j] == c {
            j += 1;
        }
        if j - i == 4 {
            let rep = if j < bwt_bytes.len() { bwt_bytes[j] as usize } else { 0 };
            j += 1;
            runs += 1;
            extra += rep;
            out_len += 4 + rep;
            i = j;
        } else {
            out_len += 1;
            i += 1;
        }
    }
    (out_len, runs, extra)
}

pub struct SavedBlocks(Vec<block::CompactSymbols>);

pub fn run_corpus(
    corpus_name: &str,
    data: &[u8],
) -> (Vec<BlockRow>, SavedBlocks) {
    let k = Kernels::detect();
    assert!(data.len() >= 4 && &data[..3] == b"BZh");
    let level = (data[3] - b'0') as u32;
    let mut br = bits::Bits::at(data, 32);
    let mut rows = Vec::new();
    let mut saved_blocks = Vec::new();
    let mut blk_idx = 0usize;
    let mut r_scratch = runs::Runs::default();
    let mut sf_scratch = runs::Runs::default();
    let mut s_full = Scratch::<open::OpenCells>::default();
    let mut out = Vec::new();

    loop {
        let syms = block::SymBuf::default();
        let (item, _) = match block::read_item_compact(&mut br, level, syms) {
            Ok(v) => v,
            Err((e, _)) => panic!("{corpus_name} block {blk_idx} read error: {e:?}"),
        };
        let b = match item {
            block::CompactItem::End(_) => {
                // Handle concatenated bzip2 streams
                let next_byte = ((br.bit_pos() + 7) / 8) as usize;
                if next_byte + 4 <= data.len() && &data[next_byte..next_byte + 3] == b"BZh" {
                    let lvl = (data[next_byte + 3] - b'0') as u32;
                    assert_eq!(lvl, level);
                    br = bits::Bits::at(data, (next_byte as u64 + 4) * 8);
                    continue;
                }
                break;
            }
            block::CompactItem::Block(b) => b,
        };

        let huff_syms = b.syms.bytes.len() + 1;
        let run_syms = b.syms.bytes.iter().filter(|&&s| s <= 1).count();
        let lit_syms = b.syms.bytes.len() - run_syms;
        let takes_runs = runs::takes_runs_compact(&b);
        let sym_open = open::sym_open_compact(&b);
        let has_pos256 = !b.syms.pos256.is_empty();
        let seq_injective = {
            let mut seen = [false; 256];
            let mut ok = true;
            for i in 0..b.eob.saturating_sub(1) as usize {
                let v = b.seq_to_unseq[i] as usize;
                if seen[v] {
                    ok = false;
                    break;
                }
                seen[v] = true;
            }
            ok
        };
        let in_use_syms = b.eob.saturating_sub(1) as usize;

        // Pre-MTF predictors
        let pred_hmin_4096 = sym_open && huff_syms >= 4096;
        let pred_hmin_16384 = sym_open && huff_syms >= 16384;
        let run_frac = run_syms as f64 / huff_syms.max(1) as f64;
        let pred_hmin_16384_runfrac = sym_open && huff_syms >= 16384 && run_frac >= 0.08 && run_frac <= 0.70;
        let (pred_rle2_w16_64, _, _) = pred_rle2_sampled(&b, 16, 64);
        let (pred_rle2_w32_64, est_r_w32, est_m_w32) = pred_rle2_sampled(&b, 32, 64);
        let (pred_rle2_w64_64, _, _) = pred_rle2_sampled(&b, 64, 64);
        let (pred_rle2_exact, est_r_ex, est_m_ex, pred_rle2_exact_r_only) = pred_rle2_exact(&b);
        let pred_rle2_hybrid_32_64 = if huff_syms <= 4096 {
            pred_rle2_exact
        } else {
            pred_rle2_w32_64
        };

        // Run MTF front to get exact `n`, `records`, run distribution
        let mut n = 0usize;
        let mut records_len = 0usize;
        let mut mtf_runs = 0usize;
        let mut runs_le16 = 0usize;
        let mut rows_le16 = 0usize;
        let mut runs_gt16 = 0usize;
        let mut rows_gt16 = 0usize;
        let mut bwt_bytes = Vec::new();

        if takes_runs {
            n = runs::front_compact(&b, &mut r_scratch, k).expect("front_compact");
            let recs = r_scratch.records();
            records_len = recs.len();
            // Coalesce maximal runs
            let mut i = 0usize;
            while i < recs.len() {
                let c = recs[i] >> 8;
                let mut w = (recs[i] & 0xFF) as usize;
                i += 1;
                while i < recs.len() && (recs[i] >> 8) == c {
                    w += (recs[i] & 0xFF) as usize;
                    i += 1;
                }
                mtf_runs += 1;
                if w <= 16 {
                    runs_le16 += 1;
                    rows_le16 += w;
                } else {
                    runs_gt16 += 1;
                    rows_gt16 += w;
                }
            }
            // Invert with Segmented fallback to get exact bwt_bytes for RLE1 counts
            out.clear();
            let mut seg = bwt::Segmented::default();
            assert!(bwt::InverseBwt::invert_runs(&mut seg, &r_scratch, n, b.orig_ptr, &mut out, k));
            bwt_bytes.extend_from_slice(&out);
        } else {
            // Column route: use decode_block_compact logic via Scratch
            let mut ll = Vec::new();
            let mut counts = [0u32; 256];
            let mut syms_u16: Vec<u16> = b.syms.bytes.iter().map(|&x| x as u16).collect();
            for &pos in &b.syms.pos256 {
                syms_u16[pos as usize] = 256;
            }
            syms_u16.push(b.eob);
            let sym_obj = block::Symbols {
                crc: b.crc,
                orig_ptr: b.orig_ptr,
                seq_to_unseq: b.seq_to_unseq,
                syms: syms_u16,
                eob: b.eob,
                max_len: b.max_len,
            };
            let _ = crate::mtf::mtf(&sym_obj, &mut ll, &mut counts, k).expect("mtf");
            n = ll.len();
            // Count maximal runs in L column (exact run-length distribution!)
            let mut i = 0usize;
            while i < ll.len() {
                let c = ll[i];
                let mut j = i + 1;
                while j < ll.len() && ll[j] == c {
                    j += 1;
                }
                let w = j - i;
                mtf_runs += 1;
                records_len += (w + 126) / 127;
                if w <= 16 {
                    runs_le16 += 1;
                    rows_le16 += w;
                } else {
                    runs_gt16 += 1;
                    rows_gt16 += w;
                }
                i = j;
            }
            out.clear();
            let mut seg = bwt::Segmented::default();
            bwt::InverseBwt::invert(&mut seg, &ll, &counts, b.orig_ptr, &mut out);
            bwt_bytes.extend_from_slice(&out);
        }

        let (out_bytes, rle1_runs, rle1_extra_bytes) = count_rle1(&bwt_bytes);
        let r_over_n = records_len as f64 / n.max(1) as f64;

        // Exact OpenCells routing decision
        let cap_opt = if takes_runs {
            open::OpenCells::cap(records_len, n, b.orig_ptr)
        } else {
            None
        };
        let (cap_kind, within_cap_passed, within_cap_records) = match cap_opt {
            None => ("none", false, 0),
            Some(cap) if cap.m == u32::MAX => ("outright", true, 0),
            Some(cap) => {
                let (ok, scanned) = within_cap_counted(r_scratch.records(), b.orig_ptr, open::LIMIT, cap);
                ("dense", ok, scanned)
            }
        };
        let is_open_10t = takes_runs && within_cap_passed;
        let is_open_1t = is_open_10t && sym_open;

        // Exact split-flatq speculation outcome (mirrors src/lib.rs:798 + src/runs/split16.rs:171)
        let sf_entered = takes_runs
            && k.avx2
            && b.max_len > 0
            && b.max_len <= 900_000
            && !has_pos256
            && sym_open
            && seq_injective;
        let sf_accepted = if sf_entered {
            runs::split16::try_front_split16_compact(&b, &mut sf_scratch, k)
                .expect("split16")
                .is_some()
        } else {
            false
        };
        let sf_wasted = sf_entered && !sf_accepted;

        // Exact Open stats & queue sizes when Open
        let (mut m, mut strips, mut steps, mut bands, mut long_spells, mut outq_bytes, mut flatq_bytes) =
            (0u32, 0usize, 0u64, 0usize, 0u64, 0usize, 0usize);
        if is_open_10t {
            // Compute exact m, strips, flatq_bytes, outq_bytes
            let mut active_bytes = 0usize;
            let mut m_u = 0u32;
            let mut ns_u = 0usize;
            let mut byte_thin = [0u32; 256];
            let recs = r_scratch.records();
            let mut pos = 0u32;
            let mut i = 0usize;
            while i < recs.len() {
                let c = (recs[i] >> 8) as usize;
                let mut w = (recs[i] & 0xFF) as u32;
                i += 1;
                while i < recs.len() && (recs[i] >> 8) as usize == c {
                    w += (recs[i] & 0xFF) as u32;
                    i += 1;
                }
                if w <= 16 {
                    byte_thin[c] += w;
                    m_u += w;
                } else if b.orig_ptr.wrapping_sub(pos) >= w {
                    ns_u += 1;
                } else {
                    byte_thin[c] += 1;
                    m_u += 1;
                    ns_u += usize::from(pos < b.orig_ptr) + usize::from(b.orig_ptr + 1 < pos + w);
                }
                pos += w;
            }
            for &tc in &byte_thin {
                if tc > 0 {
                    active_bytes += 1;
                }
            }
            m = m_u;
            strips = ns_u;
            // FlatQ16 active bytes = 2 * (m + 16 * active_bytes) rounded up to 64B
            flatq_bytes = (((m as usize + 16 * active_bytes) * 2) + 63) & !63;
            // OutQ16 active bytes: ceil(tc / 1008) * 1024 * 2 per active byte
            let mut oq_chunks = 0usize;
            for &tc in &byte_thin {
                if tc > 0 {
                    oq_chunks += (tc as usize + 1007) / 1008;
                }
            }
            outq_bytes = oq_chunks * 1024 * 2;
            // Sanity check OpenCells::invert_and_unrle_runs runs cleanly
            out.clear();
            let mut rr = Vec::new();
            let _ = bwt::InverseBwt::invert_and_unrle_runs(&mut s_full.inverse, &r_scratch, n, b.orig_ptr, &mut out, &mut rr, k);
            // bands/steps/long_spells are populated for Wikidata from existing block-costs.tsv in Python
            let _ = (steps, bands, long_spells);
        }

        let route_10t = if !takes_runs {
            "non_open_col_segmented"
        } else if cap_kind == "outright" && is_open_10t {
            "open_outright"
        } else if cap_kind == "dense" && is_open_10t {
            "open_dense"
        } else if cap_kind == "dense" && !is_open_10t {
            "non_open_cap_reject_segmented"
        } else {
            "non_open_runs_segmented"
        };

        let mean_run_len = n as f64 / mtf_runs.max(1) as f64;
        let p_jump = (mtf_runs as f64 / n.max(1) as f64).min(1.0);
        let frac_rows_thin = rows_le16 as f64 / n.max(1) as f64;
        let uses_plain_walk = n < bwt::MIN_SEGMENTED;
        let uses_build_lf = !takes_runs && n < (1 << 24);

        rows.push(BlockRow {
            corpus: corpus_name.to_string(),
            block: blk_idx,
            max_len: b.max_len,
            orig_ptr: b.orig_ptr,
            huff_syms,
            in_use_syms,
            run_syms,
            lit_syms,
            takes_runs,
            sym_open,
            seq_injective,
            has_pos256,
            n,
            out_bytes,
            mtf_runs,
            records: records_len,
            r_over_n,
            cap_kind,
            is_open_10t,
            is_open_1t,
            route_10t,
            sf_entered,
            sf_accepted,
            sf_wasted,
            within_cap_records,
            within_cap_passed,
            m,
            strips,
            steps,
            bands,
            long_spells,
            outq_bytes,
            flatq_bytes,
            rle1_runs,
            rle1_extra_bytes,
            runs_le16,
            rows_le16,
            runs_gt16,
            rows_gt16,
            mean_run_len,
            p_jump,
            frac_rows_thin,
            tt_bytes: 4 * n,
            uses_plain_walk,
            uses_build_lf,
            pred_hmin_4096,
            pred_hmin_16384,
            pred_hmin_16384_runfrac,
            pred_rle2_w16_64,
            pred_rle2_w32_64,
            pred_rle2_w64_64,
            pred_rle2_exact,
            pred_rle2_hybrid_32_64,
            pred_rle2_exact_r_only,
            est_r_over_n_exact: est_r_ex,
            est_m_over_n_exact: est_m_ex,
            est_r_over_n_w32: est_r_w32,
            est_m_over_n_w32: est_m_w32,
        });
        saved_blocks.push(b);
        blk_idx += 1;
    }
    (rows, SavedBlocks(saved_blocks))
}

pub fn bench_predictors(
    all_blocks: &[(String, SavedBlocks)],
) -> Vec<(String, Vec<(String, f64)>)> {
    let mut results = Vec::new();
    let specs: &[(&str, fn(&block::CompactSymbols) -> bool)] = &[
        ("sym_open_and_takes_runs", |b| runs::takes_runs_compact(b) && open::sym_open_compact(b)),
        ("sym_open_hmin_4096", |b| runs::takes_runs_compact(b) && open::sym_open_compact(b) && (b.syms.bytes.len() + 1) >= 4096),
        ("sym_open_hmin_16384", |b| runs::takes_runs_compact(b) && open::sym_open_compact(b) && (b.syms.bytes.len() + 1) >= 16384),
        ("takes_runs_and_rle2_w16_64", |b| runs::takes_runs_compact(b) && pred_rle2_sampled(b, 16, 64).0),
        ("takes_runs_and_rle2_w32_64", |b| runs::takes_runs_compact(b) && pred_rle2_sampled(b, 32, 64).0),
        ("takes_runs_and_rle2_w64_64", |b| runs::takes_runs_compact(b) && pred_rle2_sampled(b, 64, 64).0),
        ("takes_runs_and_rle2_hybrid_32_64", |b| {
            runs::takes_runs_compact(b)
                && if b.syms.bytes.len() + 1 <= 4096 {
                    pred_rle2_exact(b).0
                } else {
                    pred_rle2_sampled(b, 32, 64).0
                }
        }),
        ("rle2_w16_64", |b| pred_rle2_sampled(b, 16, 64).0),
        ("rle2_w32_64", |b| pred_rle2_sampled(b, 32, 64).0),
        ("rle2_w64_64", |b| pred_rle2_sampled(b, 64, 64).0),
        ("rle2_hybrid_32_64", |b| if b.syms.bytes.len() + 1 <= 4096 { pred_rle2_exact(b).0 } else { pred_rle2_sampled(b, 32, 64).0 }),
        ("rle2_exact", |b| pred_rle2_exact(b).0),
        ("rle2_exact_r_only", |b| pred_rle2_exact(b).3),
    ];
    for (name, f) in specs {
        let mut per_corpus = Vec::new();
        for (cname, blks) in all_blocks {
            let reps = if cname == "wikidata" { 40 } else { 400 };
            for b in &blks.0 { black_box(f(b)); }
            let t0 = Instant::now();
            for _ in 0..reps {
                for b in &blks.0 {
                    black_box(f(b));
                }
            }
            let dt = t0.elapsed().as_nanos() as f64;
            let ns_per_blk = dt / (reps as f64 * blks.0.len().max(1) as f64);
            per_corpus.push((cname.clone(), ns_per_blk));
        }
        results.push((name.to_string(), per_corpus));
    }
    results
}
"""

CENSUS_BIN_RS = r"""
use std::io::Write;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out_tsv = Path::new(&args[1]);
    let out_bench = Path::new(&args[2]);
    let mut pairs = Vec::new();
    for a in &args[3..] {
        let (name, path) = a.split_once('=').expect("name=path");
        pairs.push((name.to_string(), path.to_string()));
    }

    let mut all_rows = Vec::new();
    let mut all_blocks = Vec::new();
    for (name, path) in &pairs {
        let data = std::fs::read(path).expect("read corpus");
        let (rows, blks) = mibz2::census_all::run_corpus(name, &data);
        eprintln!(
            "corpus {name:10}: {} blocks, open_10t={}, open_1t={}, sf_entered={}, sf_wasted={}",
            rows.len(),
            rows.iter().filter(|r| r.is_open_10t).count(),
            rows.iter().filter(|r| r.is_open_1t).count(),
            rows.iter().filter(|r| r.sf_entered).count(),
            rows.iter().filter(|r| r.sf_wasted).count(),
        );
        all_rows.extend(rows);
        all_blocks.push((name.clone(), blks));
    }

    let mut f = std::fs::File::create(out_tsv).expect("create tsv");
    writeln!(
        f,
        "corpus\tblock\tmax_len\torig_ptr\thuff_syms\tin_use_syms\trun_syms\tlit_syms\t\
         takes_runs\tsym_open\tseq_injective\thas_pos256\tn\tout_bytes\tmtf_runs\trecords\tr_over_n\t\
         cap_kind\tis_open_10t\tis_open_1t\troute_10t\tsf_entered\tsf_accepted\tsf_wasted\t\
         within_cap_records\twithin_cap_passed\tm\tstrips\toutq_bytes\tflatq_bytes\t\
         rle1_runs\trle1_extra_bytes\truns_le16\trows_le16\truns_gt16\trows_gt16\t\
         mean_run_len\tp_jump\tfrac_rows_thin\ttt_bytes\tuses_plain_walk\tuses_build_lf\t\
         pred_hmin_4096\tpred_hmin_16384\tpred_hmin_16384_runfrac\t\
         pred_rle2_w16_64\tpred_rle2_w32_64\tpred_rle2_w64_64\tpred_rle2_exact\tpred_rle2_hybrid_32_64\tpred_rle2_exact_r_only\t\
         est_r_over_n_exact\test_m_over_n_exact\test_r_over_n_w32\test_m_over_n_w32"
    ).unwrap();
    for r in &all_rows {
        writeln!(
            f,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{:.6}\t{:.6}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}",
            r.corpus, r.block, r.max_len, r.orig_ptr, r.huff_syms, r.in_use_syms, r.run_syms, r.lit_syms,
            u8::from(r.takes_runs), u8::from(r.sym_open), u8::from(r.seq_injective), u8::from(r.has_pos256),
            r.n, r.out_bytes, r.mtf_runs, r.records, r.r_over_n,
            r.cap_kind, u8::from(r.is_open_10t), u8::from(r.is_open_1t), r.route_10t,
            u8::from(r.sf_entered), u8::from(r.sf_accepted), u8::from(r.sf_wasted),
            r.within_cap_records, u8::from(r.within_cap_passed),
            r.m, r.strips, r.outq_bytes, r.flatq_bytes,
            r.rle1_runs, r.rle1_extra_bytes, r.runs_le16, r.rows_le16, r.runs_gt16, r.rows_gt16,
            r.mean_run_len, r.p_jump, r.frac_rows_thin, r.tt_bytes,
            u8::from(r.uses_plain_walk), u8::from(r.uses_build_lf),
            u8::from(r.pred_hmin_4096), u8::from(r.pred_hmin_16384), u8::from(r.pred_hmin_16384_runfrac),
            u8::from(r.pred_rle2_w16_64), u8::from(r.pred_rle2_w32_64), u8::from(r.pred_rle2_w64_64),
            u8::from(r.pred_rle2_exact), u8::from(r.pred_rle2_hybrid_32_64), u8::from(r.pred_rle2_exact_r_only),
            r.est_r_over_n_exact, r.est_m_over_n_exact, r.est_r_over_n_w32, r.est_m_over_n_w32,
        ).unwrap();
    }

    let bench = mibz2::census_all::bench_predictors(&all_blocks);
    let mut bf = std::fs::File::create(out_bench).expect("create bench json");
    writeln!(bf, "{{").unwrap();
    for (i, (nm, per)) in bench.iter().enumerate() {
        let comma = if i + 1 < bench.len() { "," } else { "" };
        let body = per
            .iter()
            .map(|(c, ns)| format!("\"{c}_ns_per_block\": {ns:.2}"))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(bf, "  \"{nm}\": {{{body}}}{comma}").unwrap();
    }
    writeln!(bf, "}}").unwrap();
    eprintln!("wrote {} rows to {}", all_rows.len(), out_tsv.display());
}
"""


def main() -> None:
    src_tree = WORK / "src_tree"
    tdir = WORK / "target"
    if src_tree.exists():
        shutil.rmtree(src_tree)
    src_tree.mkdir(parents=True)
    for fn in ("Cargo.toml", "Cargo.lock", "README.md"):
        if (ROOT / fn).exists():
            shutil.copy2(ROOT / fn, src_tree / fn)
    for dn in ("src", "examples", "tests", "benches"):
        if (ROOT / dn).exists():
            shutil.copytree(ROOT / dn, src_tree / dn)
    # Inject census_all module in scratch copy only
    (src_tree / "src" / "census_all.rs").write_text(CENSUS_MOD_RS, encoding="utf-8")
    (src_tree / "src" / "bin").mkdir(parents=True, exist_ok=True)
    (src_tree / "src" / "bin" / "census_all.rs").write_text(CENSUS_BIN_RS, encoding="utf-8")
    lib_rs = src_tree / "src" / "lib.rs"
    lib_txt = lib_rs.read_text(encoding="utf-8")
    lib_rs.write_text(lib_txt + "\n#[doc(hidden)]\npub mod census_all;\n", encoding="utf-8")

    # Build in scratch with --locked
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(tdir)
    subprocess.run(
        [
            "cargo", "build", "--release", "--locked",
            "--manifest-path", str(src_tree / "Cargo.toml"),
            "--features", "par-fused,split-flatq",
            "--bin", "census_all",
        ],
        cwd=src_tree,
        env=env,
        check=True,
    )
    exe = tdir / "release" / "census_all"
    out_tsv = RES / "all-corpora-blocks.tsv"
    out_bench = RES / "open-predictor-bench.json"
    args = [str(exe), str(out_tsv), str(out_bench)] + [f"{n}={p}" for n, p in CORPORA]
    subprocess.run(args, cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
