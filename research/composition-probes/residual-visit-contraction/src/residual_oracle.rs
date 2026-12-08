#![forbid(unsafe_code)]

//! Stage 1: Exact Baseline-Conditioned Residual-Visit Oracle on real `OpenCells` blocks.
//!
//! Compares four candidate families strictly on realised `OpenCells(L=16)` visits avoided
//! (charging added strips/bands, word/dict bytes, `LONG%`, bypassed starts, and persistent
//! memory) and validates Stage 0 band-level marginal accounting on real Wikidata blocks:
//! - F0: Frequency-ranked (raw byte coverage) k-step shortcuts (`tau >= 2`, `U_1 = 0%`).
//! - F1: Baseline-conditioned residual-visit-ranked k-step shortcuts (`tau >= 2`, `U_1 = 0%`),
//!   including literal-only (`word_len == k <= 16`, zero LONG blowup) variants.
//! - F2: Pre-wire residual-byte / thin-run selective elimination inside `Pass 1 + endpoint::induced`.
//! - F3: Pre-wire band-space Model B elimination on `FL_open` (`BandMap`), charging band
//!   fragmentation, elimination steps, and word/LONG growth.

use std::collections::HashMap;
use std::time::Instant;

use crate::marginal::{
    band_eliminate_model_b, band_exact_sweep_model_a, band_upper_bound_model_a, oracle_model_a,
    oracle_model_b, BandMap, ShortcutBand, ShortcutSet,
};
use crate::open::{Kernel, Selection};

/// Extracted raw bzip2 block ready for inverse BWT + RLE1 + CRC32 evaluation.
pub struct CorpusBlock {
    pub index: usize,
    pub records: Vec<u16>,
    pub n: usize,
    pub orig_ptr: u32,
    pub expected_crc: u32,
    pub expected_bwt_out: Vec<u8>,
    pub expected_final_out: Vec<u8>,
    #[allow(dead_code)]
    pub is_open_admitted: bool,
}

/// Thin L-run and per-byte counts from a block's maximal runs under `L = 16`.
pub struct RunAnatomy {
    pub thin_runs_by_width: [u64; 17],
    pub thin_rows_by_width: [u64; 17],
    pub thick_runs: u64,
    pub thick_rows_total: u64,
    pub thin_by_byte: [u32; 256],
    pub thin_runs_by_byte: [u32; 256],
    pub all_by_byte: [u32; 256],
}

pub fn scan_run_anatomy(records: &[u16], p: u32, limit: u32) -> RunAnatomy {
    let mut a = RunAnatomy {
        thin_runs_by_width: [0; 17],
        thin_rows_by_width: [0; 17],
        thick_runs: 0,
        thick_rows_total: 0,
        thin_by_byte: [0; 256],
        thin_runs_by_byte: [0; 256],
        all_by_byte: [0; 256],
    };
    let mut pos = 0u32;
    let mut i = 0usize;
    while i < records.len() {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut w = u32::from(rec & 255);
        i += 1;
        while i < records.len() && (records[i] >> 8) as u8 == c {
            w += u32::from(records[i] & 255);
            i += 1;
        }
        a.all_by_byte[usize::from(c)] += w;
        let end = pos + w;
        if w > limit && (pos..end).contains(&p) {
            if pos < p {
                a.thick_runs += 1;
                a.thick_rows_total += (p - pos) as u64;
            }
            a.thin_runs_by_width[1] += 1;
            a.thin_rows_by_width[1] += 1;
            a.thin_by_byte[usize::from(c)] += 1;
            a.thin_runs_by_byte[usize::from(c)] += 1;
            if p + 1 < end {
                a.thick_runs += 1;
                a.thick_rows_total += (end - p - 1) as u64;
            }
        } else if w <= limit {
            let wb = (w as usize).min(16);
            a.thin_runs_by_width[wb] += 1;
            a.thin_rows_by_width[wb] += w as u64;
            a.thin_by_byte[usize::from(c)] += w;
            a.thin_runs_by_byte[usize::from(c)] += 1;
        } else {
            a.thick_runs += 1;
            a.thick_rows_total += w as u64;
        }
        pos = end;
    }
    a
}

/// Build the 16 sampled anchor barriers used by `OpenCells` 4-lane walk (`mark + k*m/16 mod m`).
pub fn sample_16_barriers(m: u32, mark: u32) -> Vec<u32> {
    if m < 256 {
        return vec![mark];
    }
    let mut bars = Vec::with_capacity(16);
    for k in 0..16u64 {
        let r = ((mark as u64 + k * (m as u64) / 16) % (m as u64)) as u32;
        bars.push(r);
    }
    bars.sort_unstable();
    bars.dedup();
    bars
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KGramRankMode {
    /// Comparator F0: rank by raw decoded bytes covered (`reuse * word_bytes`).
    RawByteCoverage,
    /// Family F1a: rank by residual Open visits avoided (`reuse * (k - 1)`), any word.
    ResidualVisitsAny,
    /// Family F1b: rank by residual visits avoided per dict byte, literal-only (`code < 256` at all k steps -> 0 LONG).
    ResidualVisitsLitOnly,
}

#[derive(Default, Clone, Debug)]
pub struct KGramSummary {
    pub base_visits: u64,
    pub realised_visits: u64,
    pub saved_visits: u64,
    pub fired_starts: u64,
    pub bypassed_starts: u64,
    pub barrier_clamped_loss: u64,
    pub raw_additive_claim: u64,
    pub band_safe_upper: u64,
    pub band_bound_violations: usize,
    pub band_sweep_mismatches: usize,
    pub band_sweep_ops: u64,
    pub stride_folds: u64,
    pub dict_entries: u64,
    pub dict_bytes: u64,
    pub long_fired: u64,
    pub active_rows: u64,
}

/// Evaluate F0 / F1 k-step shortcut selection on a single `OpenCells(L=16)` block using exact
/// Stage 0 Model A marginal accounting (`oracle_model_a` + `band_upper_bound_model_a` + `band_exact_sweep_model_a`).
#[allow(clippy::too_many_arguments)]
pub fn eval_kgram_family_on_block(
    map: &BandMap,
    next_row: &[u32],
    row_code: &[u32],
    row_wlen: &[u32],
    k: usize,
    tau: u32,
    dict_cap: usize,
    mode: KGramRankMode,
    acc: &mut KGramSummary,
) {
    assert!((2..=4).contains(&k));
    let m = next_row.len();

    // Group retained rows by their k-step word-code tuple `(c0, c1, ..., c_{k-1})`.
    // In `LitOnly` mode, require all k steps to be 1-byte literals (`code < 256`), guaranteeing
    // `total_wlen == k <= 4 <= 16` (ZERO LONG words created!).
    let mut groups: HashMap<[u32; 4], (u32, u32, Vec<u32>)> = HashMap::new();
    for start in 0..m {
        let mut key = [0u32; 4];
        let mut cur = start as u32;
        let mut wbytes = 0u32;
        let mut ok = true;
        for slot in key.iter_mut().take(k) {
            let c = row_code[cur as usize];
            if mode == KGramRankMode::ResidualVisitsLitOnly && c >= 256 {
                ok = false;
                break;
            }
            *slot = c;
            wbytes = wbytes.saturating_add(row_wlen[cur as usize]);
            cur = next_row[cur as usize];
        }
        if !ok {
            continue;
        }
        let e = groups.entry(key).or_insert_with(|| (0, wbytes, Vec::new()));
        e.0 += 1;
        e.2.push(start as u32);
    }

    // Filter by reuse >= tau (`U_1 == 0%`) and rank according to `mode`.
    let mut cands: Vec<(u64, u32, u32, Vec<u32>)> = Vec::new();
    for (_, (cnt, wbytes, rows)) in groups {
        if cnt < tau {
            continue;
        }
        let score = match mode {
            KGramRankMode::RawByteCoverage => (cnt as u64) * (wbytes as u64),
            KGramRankMode::ResidualVisitsAny => (cnt as u64) * ((k - 1) as u64),
            KGramRankMode::ResidualVisitsLitOnly => {
                // Visits saved per dict byte (`wbytes == k`), ties by `cnt`.
                ((cnt as u64) * ((k - 1) as u64) * 1024) / (wbytes.max(1) as u64)
            }
        };
        cands.push((score, cnt, wbytes, rows));
    }
    cands.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    if cands.len() > dict_cap {
        cands.truncate(dict_cap);
    }

    // Build contiguous shortcut intervals from selected rows.
    let mut active = vec![false; m];
    let mut is_long_start = vec![false; m];
    let mut dict_entries = 0u64;
    let mut dict_bytes = 0u64;
    for (_, _, wbytes, rows) in &cands {
        dict_entries += 1;
        dict_bytes += *wbytes as u64;
        let is_long = *wbytes > 16;
        for &r in rows {
            active[r as usize] = true;
            if is_long {
                is_long_start[r as usize] = true;
            }
        }
    }

    let mut raw_bands = Vec::new();
    let mut active_rows = 0u64;
    let mut i = 0usize;
    while i < m {
        if active[i] {
            let lo = i as u32;
            while i < m && active[i] {
                i += 1;
            }
            active_rows += (i as u32 - lo) as u64;
            raw_bands.push(ShortcutBand {
                lo,
                hi: i as u32,
                steps: k as u32,
                family_id: 0,
            });
        } else {
            i += 1;
        }
    }

    let sset = ShortcutSet::from_overlapping(&raw_bands, true);
    let oa = oracle_model_a(map, &sset);
    let bnd = band_upper_bound_model_a(map, &sset);
    let sw = band_exact_sweep_model_a(map, &sset);

    if bnd.safe_upper_saved < oa.saved_visits {
        acc.band_bound_violations += 1;
    }
    if sw.saved_visits != oa.saved_visits
        || sw.base_visits != oa.base_visits
        || sw.fired_starts != oa.fired_starts
    {
        acc.band_sweep_mismatches += 1;
    }

    // Count how many fired starts emit LONG (>16 B) words.
    let mut long_fired = 0u64;
    if mode != KGramRankMode::ResidualVisitsLitOnly {
        let mut pos = map.mark;
        loop {
            if let Some(sb) = sset.shortcut_at(pos) {
                let (eff, target) = crate::marginal::effective_shortcut_at(map, pos, sb.steps);
                if eff >= 2 {
                    if is_long_start[pos as usize] {
                        long_fired += 1;
                    }
                    pos = target;
                } else {
                    if row_wlen[pos as usize] > 16 {
                        long_fired += 1;
                    }
                    pos = next_row[pos as usize];
                }
            } else {
                if row_wlen[pos as usize] > 16 {
                    long_fired += 1;
                }
                pos = next_row[pos as usize];
            }
            if pos == map.mark {
                break;
            }
        }
    } else {
        // Count residual base LONG visits that were not bypassed.
        let mut pos = map.mark;
        loop {
            if let Some(sb) = sset.shortcut_at(pos) {
                let (eff, target) = crate::marginal::effective_shortcut_at(map, pos, sb.steps);
                if eff >= 2 {
                    pos = target;
                } else {
                    if row_wlen[pos as usize] > 16 {
                        long_fired += 1;
                    }
                    pos = next_row[pos as usize];
                }
            } else {
                if row_wlen[pos as usize] > 16 {
                    long_fired += 1;
                }
                pos = next_row[pos as usize];
            }
            if pos == map.mark {
                break;
            }
        }
    }

    acc.base_visits += oa.base_visits;
    acc.realised_visits += oa.realised_visits;
    acc.saved_visits += oa.saved_visits;
    acc.fired_starts += oa.fired_starts;
    acc.bypassed_starts += oa.bypassed_starts;
    acc.barrier_clamped_loss += oa.barrier_clamped_loss;
    acc.raw_additive_claim += oa.raw_additive_claim;
    acc.band_safe_upper += bnd.safe_upper_saved;
    acc.band_sweep_ops += sw.sweep_ops;
    acc.stride_folds += sw.stride_folds;
    acc.dict_entries += dict_entries;
    acc.dict_bytes += dict_bytes;
    acc.long_fired += long_fired;
    acc.active_rows += active_rows;
}

/// Summary of Family F2 (pre-wire per-byte / thin-run selective elimination inside `open::Kernel`).
#[derive(Default, Clone, Debug)]
pub struct F2Summary {
    pub name: String,
    pub total_m: u64,
    pub total_ns: u64,
    pub total_steps: u64,
    pub total_bands: u64,
    pub total_words: u64,
    pub total_long_words: u64,
    pub total_spelling_bytes: u64,
    pub total_edges_bytes: u64,
    pub total_extra_bytes: u64,
    pub lanes_blocks: usize,
    pub wide_link_blocks: usize,
    pub wide_edge_blocks: usize,
    pub wall_ms: f64,
    pub mismatches: usize,
}

#[derive(Clone, Copy)]
pub enum F2RankRule {
    Uniform(u32),
    TopByAllFreq {
        k_bytes: usize,
        elim_w_min: u32,
    },
    TopByThinVisits {
        k_bytes: usize,
        elim_w_min: u32,
    },
    TopByThinEfficiency {
        k_bytes: usize,
        elim_w_min: u32,
    },
    /// Eliminate thin runs of width `>= elim_w_min` ONLY on bytes whose `thin[c]/thin_runs[c] >= min_mean_x10 / 10`.
    EfficiencyGate {
        min_mean_x10: u64,
        elim_w_min: u32,
    },
}

pub fn build_f2_selection(anatomy: &RunAnatomy, rule: F2RankRule) -> Selection {
    match rule {
        F2RankRule::Uniform(limit) => Selection::Uniform {
            limit,
            fast_wide_outq: limit > 16,
        },
        F2RankRule::TopByAllFreq {
            k_bytes,
            elim_w_min,
        } => {
            let mut order: Vec<(u32, usize)> =
                (0..256).map(|c| (anatomy.all_by_byte[c], c)).collect();
            order.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
            let mut limits = Box::new([16u32; 256]);
            for &(_, c) in order.iter().take(k_bytes) {
                limits[c] = elim_w_min.saturating_sub(1);
            }
            Selection::PerByte {
                limits,
                fast_wide_outq: false,
            }
        }
        F2RankRule::TopByThinVisits {
            k_bytes,
            elim_w_min,
        } => {
            let mut order: Vec<(u32, usize)> =
                (0..256).map(|c| (anatomy.thin_by_byte[c], c)).collect();
            order.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
            let mut limits = Box::new([16u32; 256]);
            for &(_, c) in order.iter().take(k_bytes) {
                limits[c] = elim_w_min.saturating_sub(1);
            }
            Selection::PerByte {
                limits,
                fast_wide_outq: false,
            }
        }
        F2RankRule::TopByThinEfficiency {
            k_bytes,
            elim_w_min,
        } => {
            let mut order: Vec<(u64, u32, usize)> = (0..256)
                .filter(|&c| anatomy.thin_runs_by_byte[c] > 0)
                .map(|c| {
                    let eff = (anatomy.thin_by_byte[c] as u64 * 1000)
                        / anatomy.thin_runs_by_byte[c] as u64;
                    (eff, anatomy.thin_by_byte[c], c)
                })
                .collect();
            order.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
            let mut limits = Box::new([16u32; 256]);
            for &(_, _, c) in order.iter().take(k_bytes) {
                limits[c] = elim_w_min.saturating_sub(1);
            }
            Selection::PerByte {
                limits,
                fast_wide_outq: false,
            }
        }
        F2RankRule::EfficiencyGate {
            min_mean_x10,
            elim_w_min,
        } => {
            let mut limits = Box::new([16u32; 256]);
            for c in 0..256 {
                let r = anatomy.thin_runs_by_byte[c] as u64;
                let t = anatomy.thin_by_byte[c] as u64;
                if r > 0 && t * 10 >= min_mean_x10 * r {
                    limits[c] = elim_w_min.saturating_sub(1);
                }
            }
            Selection::PerByte {
                limits,
                fast_wide_outq: false,
            }
        }
    }
}

pub fn eval_f2_policy(
    blocks: &[CorpusBlock],
    anatomies: &[RunAnatomy],
    name: &str,
    rule: F2RankRule,
) -> F2Summary {
    let mut s = F2Summary {
        name: name.to_string(),
        ..Default::default()
    };
    let mut kernel = Kernel::default();
    let mut out = Vec::new();
    let t0 = Instant::now();
    for (blk, anat) in blocks.iter().zip(anatomies.iter()) {
        let sel = build_f2_selection(anat, rule);
        let met = kernel.run_policy(&blk.records, blk.n, blk.orig_ptr, &sel, &mut out);
        if out != blk.expected_bwt_out {
            s.mismatches += 1;
        }
        s.total_m += met.counts.retained as u64;
        s.total_ns += met.counts.thick as u64;
        s.total_steps += met.counts.steps as u64;
        s.total_bands += met.counts.bands as u64;
        s.total_words += met.counts.words as u64;
        s.total_long_words += met.long_words as u64;
        s.total_spelling_bytes += met.spelling_bytes as u64;
        s.total_edges_bytes += met.edges_bytes as u64;
        s.total_extra_bytes += met.extra_bytes as u64;
        if met.used_lanes {
            s.lanes_blocks += 1;
        }
        if met.used_wide_links {
            s.wide_link_blocks += 1;
        }
        if met.used_wide_edges {
            s.wide_edge_blocks += 1;
        }
    }
    s.wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    s
}

/// Summary of Family F3 (pre-wire band-space Model B elimination on `FL_open`).
#[derive(Default, Clone, Debug)]
pub struct F3Summary {
    pub name: String,
    pub base_m: u64,
    pub base_bands: u64,
    pub new_m: u64,
    pub saved_visits: u64,
    pub elim_steps: u64,
    pub new_bands: u64,
    pub new_long_rows: u64,
    pub max_word_len: u32,
    pub oracle_mismatches: usize,
}

#[derive(Clone, Copy)]
pub enum F3Rule {
    /// Eliminate all non-barrier literal bands (`code < 256`) of width `>= min_w`.
    LitBandsMinWidth(u32),
    /// Eliminate all non-barrier literal rows belonging to the top-K bytes by literal-visit count.
    TopLitBytes(usize),
    /// Eliminate non-barrier literal rows of the top-K bytes ONLY when their band width `>= min_w`.
    TopLitBytesMinWidth { k_bytes: usize, min_w: u32 },
}

pub fn eval_f3_on_block(map: &BandMap, rule: F3Rule, acc: &mut F3Summary) {
    let mut lit_counts = [0u64; 256];
    for b in &map.bands {
        if b.code < 256 {
            lit_counts[b.code as usize] += b.width() as u64;
        }
    }
    let mut byte_allowed = [false; 256];
    match rule {
        F3Rule::LitBandsMinWidth(_) => byte_allowed.fill(true),
        F3Rule::TopLitBytes(k) | F3Rule::TopLitBytesMinWidth { k_bytes: k, .. } => {
            let mut ord: Vec<(u64, usize)> = (0..256).map(|c| (lit_counts[c], c)).collect();
            ord.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
            for &(_, c) in ord.iter().take(k) {
                if lit_counts[c] > 0 {
                    byte_allowed[c] = true;
                }
            }
        }
    }
    let min_w = match rule {
        F3Rule::LitBandsMinWidth(w) | F3Rule::TopLitBytesMinWidth { min_w: w, .. } => w,
        F3Rule::TopLitBytes(_) => 1,
    };

    // Collect candidate eliminated intervals, splitting around `map.barriers`.
    let mut elim: Vec<(u32, u32)> = Vec::new();
    for b in &map.bands {
        if b.code < 256 && byte_allowed[b.code as usize] && b.width() >= min_w {
            let mut cur = b.lo;
            let bi = map.barriers.partition_point(|&br| br < b.lo);
            let mut k = bi;
            while k < map.barriers.len() && map.barriers[k] < b.hi {
                let br = map.barriers[k];
                if cur < br {
                    elim.push((cur, br));
                }
                cur = br + 1;
                k += 1;
            }
            if cur < b.hi {
                elim.push((cur, b.hi));
            }
        }
    }

    let ob = oracle_model_b(map, &elim);
    let eb = band_eliminate_model_b(map, &elim);

    // Verify exactness on contracted BandMap (on blocks with single cycle, check `new_m == ob.realised_visits`).
    if eb.contracted.m as u64 != map.m as u64 - eb.eliminated_rows as u64
        || (eb.eliminated_rows as u64) != ob.saved_visits + ob.off_orbit_eliminated
    {
        acc.oracle_mismatches += 1;
    }

    acc.base_m += map.m as u64;
    acc.base_bands += map.bands.len() as u64;
    acc.new_m += eb.contracted.m as u64;
    acc.saved_visits += ob.saved_visits;
    acc.elim_steps += eb.elim_steps;
    acc.new_bands += eb.output_bands as u64;
    acc.new_long_rows += eb.long_rows;
    acc.max_word_len = acc.max_word_len.max(eb.max_word_len);
}
