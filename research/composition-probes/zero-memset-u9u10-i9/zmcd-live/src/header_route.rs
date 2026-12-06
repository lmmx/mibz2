#![forbid(unsafe_code)]
//! Pre-Huffman bzip2 block-header feature extractor and fail-safe route classifier.
//!
//! Reads only the ~100-300 byte block header starting at `start_bit` (zero heap allocation,
//! zero Huffman symbol decoding) and computes:
//! - `orig_ptr`, `n_in_use`, `n_groups`, `n_sel`
//! - `est_syms = n_sel * 50`
//! - `p_run_q16`: selector-weighted Q16 Huffman probability mass of `RUNA` (sym 0) + `RUNB` (sym 1):
//!   `E_g[2^{-L_g(0)} + 2^{-L_g(1)}] * 65536`
//! - `est_runs`: predicted non-zero MTF symbol count `est_syms * (1 - p_run)` (1-to-1 with
//!   maximal BWT runs `r`).
//!
//! Fail-safe error-parity invariant: on ANY malformed, truncated, randomised, or out-of-range
//! header field, `peek_header_features` returns `None` (`HeaderRoute::Uncertain`), delegating
//! error generation exclusively to the canonical full parser (`read_item_fused` or
//! `read_item_with_scratch`).

use mibz2::bits::Bits;
use mibz2::block::BLOCK_MAGIC;

const MAX_GROUPS: usize = 6;
const MAX_SELECTORS: usize = 18_002;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderRoute {
    /// Predicted Open-eligible block (or tiny/ambiguous block): enter fused Open path.
    OpenCandidate,
    /// Predicted Non-Open block: dispatch directly to zero-`ll` `read_item_with_scratch`
    /// + `runs::front` + `Segmented::invert_runs` (or `mtf` + `Segmented::invert_in_place`).
    NonOpenRuns,
    /// Header malformed, truncated, or ambiguous: defer to canonical parser without altering errors.
    Uncertain,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HeaderFeatures {
    pub orig_ptr: u32,
    pub max_len: usize,
    pub n_in_use: usize,
    pub n_groups: usize,
    pub n_sel: usize,
    pub est_syms: usize,
    /// Selector-weighted `E[2^{-L(RUNA)} + 2^{-L(RUNB)}]` in Q16 (`65536 == 1.0`).
    pub p_run_q16: u32,
    /// Predicted maximal BWT runs `r_hat = est_syms * (1 - p_run)`.
    pub est_runs: usize,
    /// Predicted `1000 * est_runs / max_len`.
    pub est_rn_permille: u32,
    /// Selector-weighted mean `RUNA` length in Q8.
    pub mean_runa_len_q8: u32,
    /// Selector-weighted mean `RUNB` length in Q8.
    pub mean_runb_len_q8: u32,
}

/// Classification policy frozen after Stage 0 census (or configured for ablation).
#[derive(Clone, Copy, Debug)]
pub struct RoutePolicy {
    /// Disable header routing completely (always `OpenCandidate`).
    pub enabled: bool,
    /// Fast upper bound on `100 * est_syms / max_len`: above this, route `NonOpenRuns`
    /// immediately without parsing selectors/code lengths (~30 ns).
    pub fast_nonopen_est_syms_pct: usize,
    /// Fast lower bound on `100 * est_syms / max_len`: below this, route `OpenCandidate`
    /// immediately without parsing selectors/code lengths (~30 ns).
    pub fast_open_est_syms_pct: usize,
    /// In the ambiguous band, route `NonOpenRuns` when `est_rn_permille >= rn_permille_thresh`.
    pub rn_permille_thresh: u32,
    /// Optional secondary cut: also route `NonOpenRuns` when `p_run_q16 <= max_prun_q16`
    /// AND `est_syms * 100 >= min_syms_pct_for_prun * max_len` (0 disables).
    pub max_prun_q16: u32,
    pub min_syms_pct_for_prun: usize,
}

impl RoutePolicy {
    pub const DISABLED: Self = Self {
        enabled: false,
        fast_nonopen_est_syms_pct: usize::MAX,
        fast_open_est_syms_pct: 0,
        rn_permille_thresh: u32::MAX,
        max_prun_q16: 0,
        min_syms_pct_for_prun: usize::MAX,
    };

    /// Stage 0 pre-timing closed-form rule aligned solely to `OPEN_BAND = 21/100`:
    /// `est_syms < 21%` -> `OpenCandidate` (~30 ns), `est_syms >= 65%` -> `NonOpenRuns` (~30 ns),
    /// else `est_rn_permille >= 210` -> `NonOpenRuns`.
    /// Stage 1 ablation showed this cured `keyed_r13` (`0.673x` vs `C2`, `0.939x` vs `C0_ship`)
    /// and `repo_docs_md` (`0.833x` vs `C2`, `0.952x` vs `C0_ship`), while exposing that 100% of
    /// `est_syms >= 32%` prose/code blocks (`12` `text`, `6` `repo_src_rs`) overflow `Cap::dense`
    /// inside the Open kernel after paying `KeepMaxRuns` + Open graph construction.
    pub const STAGE0_210: Self = Self {
        enabled: true,
        fast_nonopen_est_syms_pct: 65,
        fast_open_est_syms_pct: 21,
        rn_permille_thresh: 210,
        max_prun_q16: 0,
        min_syms_pct_for_prun: usize::MAX,
    };

    /// Stage 1 `V3_rescue` closed-form rule unifying two existing structural boundaries (zero
    /// corpus-tuned constants):
    /// - `est_syms < 21%` of `max_len` (`OPEN_BAND = 21/100`) -> mathematically guarantees
    ///   `est_rn < 0.21` even at `p_run = 0`, so `OpenCandidate` in ~30 ns (`229/233 = 98.3%`
    ///   of real Wikidata full blocks, `100%` of `open_low_rn`/`open_mid_rn`/`keyed_r08`/`runs`/
    ///   `pattern`/`onebyte`).
    /// - `est_syms >= 32%` of `max_len` (`#2391`/`#2436`'s existing `KeepMaxRuns` ceiling, where
    ///   high short-run `RUNA`/`RUNB` density `run_syms >= 15%` causes `Cap::dense` rejection on
    ///   100% of prose/source-code blocks while 100% of true Open blocks have `est_syms <= 22%`)
    ///   -> `NonOpenRuns` directly in ~30 ns (`29/30` `text`, `6/7` `repo_src_rs`, `10/10`
    ///   `repo_docs_md`, `22/22` `records`, `18/18` `random`).
    /// - In `[21%, 32%)`, read selector-weighted `p_run_q16` and route `NonOpenRuns` iff
    ///   `est_rn_permille >= 210` (preserves `233/233` real Wikidata Open blocks, `max = 201`,
    ///   while routing `12/12` `keyed_r13` Non-Open blocks directly to `NonOpenRuns`).
    pub const CALIBRATED_DEFAULT: Self = Self {
        enabled: true,
        fast_nonopen_est_syms_pct: 32,
        fast_open_est_syms_pct: 21,
        rn_permille_thresh: 210,
        max_prun_q16: 0,
        min_syms_pct_for_prun: usize::MAX,
    };
}

/// Fast-path classifier that skips selector/length parsing outside the ambiguous `est_syms` band.
#[inline]
pub fn classify_block_header(
    data: &[u8],
    start_bit: u64,
    level: u32,
    policy: RoutePolicy,
) -> HeaderRoute {
    if !policy.enabled {
        return HeaderRoute::OpenCandidate;
    }
    let max_len = 100_000 * level as usize;
    if max_len == 0 || max_len > 900_000 {
        return HeaderRoute::Uncertain;
    }
    let mut br = Bits::at(data, start_bit);
    let magic = (u64::from(br.bits(24)) << 24) | u64::from(br.bits(24));
    if br.overran() || magic != BLOCK_MAGIC {
        return HeaderRoute::Uncertain;
    }
    let _crc = br.bits(32);
    if br.bit() {
        return HeaderRoute::Uncertain;
    }
    let orig_ptr = br.bits(24);
    if br.overran() || orig_ptr as usize > 10 + max_len {
        return HeaderRoute::Uncertain;
    }

    let in_use16 = br.bits(16) as u16;
    let mut n_in_use = 0usize;
    let groups16 = in_use16.count_ones();
    for _ in 0..groups16 {
        n_in_use += (br.bits(16) as u16).count_ones() as usize;
    }
    if br.overran() || n_in_use == 0 {
        return HeaderRoute::Uncertain;
    }
    let alpha = n_in_use + 2;
    let n_groups = br.bits(3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        return HeaderRoute::Uncertain;
    }
    let n_sel = br.bits(15) as usize;
    if br.overran() || n_sel < 1 {
        return HeaderRoute::Uncertain;
    }

    let est_syms = n_sel.saturating_mul(50);
    // Fast-path bounds: skip reading selectors and code lengths entirely when unambiguous.
    if est_syms * 100 >= max_len * policy.fast_nonopen_est_syms_pct {
        return HeaderRoute::NonOpenRuns;
    }
    if est_syms * 100 < max_len * policy.fast_open_est_syms_pct {
        return HeaderRoute::OpenCandidate;
    }

    let Some(feat) =
        finish_header_features(&mut br, orig_ptr, max_len, n_in_use, alpha, n_groups, n_sel)
    else {
        return HeaderRoute::Uncertain;
    };
    if feat.est_rn_permille >= policy.rn_permille_thresh
        || (policy.max_prun_q16 > 0
            && feat.p_run_q16 <= policy.max_prun_q16
            && est_syms * 100 >= max_len * policy.min_syms_pct_for_prun)
    {
        HeaderRoute::NonOpenRuns
    } else {
        HeaderRoute::OpenCandidate
    }
}

/// Full pre-Huffman header feature extraction (used by Stage 0 census and unit tests).
pub fn peek_header_features(data: &[u8], start_bit: u64, level: u32) -> Option<HeaderFeatures> {
    let max_len = 100_000 * level as usize;
    if max_len == 0 || max_len > 900_000 {
        return None;
    }
    let mut br = Bits::at(data, start_bit);
    let magic = (u64::from(br.bits(24)) << 24) | u64::from(br.bits(24));
    if br.overran() || magic != BLOCK_MAGIC {
        return None;
    }
    let _crc = br.bits(32);
    if br.bit() {
        return None;
    }
    let orig_ptr = br.bits(24);
    if br.overran() || orig_ptr as usize > 10 + max_len {
        return None;
    }

    let in_use16 = br.bits(16) as u16;
    let mut n_in_use = 0usize;
    let groups16 = in_use16.count_ones();
    for _ in 0..groups16 {
        n_in_use += (br.bits(16) as u16).count_ones() as usize;
    }
    if br.overran() || n_in_use == 0 {
        return None;
    }
    let alpha = n_in_use + 2;
    let n_groups = br.bits(3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        return None;
    }
    let n_sel = br.bits(15) as usize;
    if br.overran() || n_sel < 1 {
        return None;
    }

    finish_header_features(&mut br, orig_ptr, max_len, n_in_use, alpha, n_groups, n_sel)
}

#[inline]
fn finish_header_features(
    br: &mut Bits<'_>,
    orig_ptr: u32,
    max_len: usize,
    n_in_use: usize,
    alpha: usize,
    n_groups: usize,
    n_sel: usize,
) -> Option<HeaderFeatures> {
    // Decode MTF-coded selectors into per-group selector counts (no array storage needed).
    let mut mtf = [0u8, 1, 2, 3, 4, 5];
    let mut group_counts = [0u32; MAX_GROUPS];
    let mut total_counted = 0u32;
    let mut used_mask = 0u8;

    for i in 0..n_sel {
        let mut j = 0usize;
        while br.bit() {
            j += 1;
            if j >= n_groups {
                return None;
            }
        }
        if br.overran() {
            return None;
        }
        if i < MAX_SELECTORS {
            let g = mtf[j];
            if j > 0 {
                mtf.copy_within(0..j, 1);
                mtf[0] = g;
            }
            group_counts[g as usize] += 1;
            total_counted += 1;
            used_mask |= 1u8 << g;
        }
    }
    if total_counted == 0 {
        return None;
    }

    // Read delta-coded Huffman lengths for each group; we only need L_g(0) (RUNA) and L_g(1) (RUNB),
    // but must advance cleanly through all `alpha` lengths of each table prior to the last used group.
    let mut runa_len = [20u8; MAX_GROUPS];
    let mut runb_len = [20u8; MAX_GROUPS];
    let last_used = (0..n_groups)
        .rev()
        .find(|&g| (used_mask >> g) & 1 != 0)
        .unwrap_or(0);

    for g in 0..=last_used {
        let mut cur = br.bits(5) as i32;
        if br.overran() || !(1..=20).contains(&cur) {
            return None;
        }
        for sym in 0..alpha {
            while br.bit() {
                let down = br.bit();
                cur += if down { -1 } else { 1 };
                if !(1..=20).contains(&cur) {
                    return None;
                }
            }
            if br.overran() {
                return None;
            }
            if sym == 0 {
                runa_len[g] = cur as u8;
            } else if sym == 1 {
                runb_len[g] = cur as u8;
                // On the very last used group, we don't need symbols 2..alpha!
                if g == last_used {
                    break;
                }
            }
        }
    }

    let mut weighted_mass: u64 = 0;
    let mut weighted_runa: u64 = 0;
    let mut weighted_runb: u64 = 0;
    for g in 0..n_groups {
        let cnt = u64::from(group_counts[g]);
        if cnt == 0 {
            continue;
        }
        let m0 = 65_536u64 >> runa_len[g].min(16);
        let m1 = 65_536u64 >> runb_len[g].min(16);
        weighted_mass += cnt * (m0 + m1).min(65_536);
        weighted_runa += cnt * (u64::from(runa_len[g]) << 8);
        weighted_runb += cnt * (u64::from(runb_len[g]) << 8);
    }

    let denom = u64::from(total_counted);
    let p_run_q16 = (weighted_mass / denom).min(65_536) as u32;
    let mean_runa_len_q8 = (weighted_runa / denom) as u32;
    let mean_runb_len_q8 = (weighted_runb / denom) as u32;

    let est_syms = n_sel.saturating_mul(50);
    let non_run_q16 = 65_536u64.saturating_sub(u64::from(p_run_q16));
    let est_runs = ((est_syms as u64 * non_run_q16) >> 16) as usize;
    let est_rn_permille = ((est_runs as u64 * 1000) / max_len as u64).min(1000) as u32;

    Some(HeaderFeatures {
        orig_ptr,
        max_len,
        n_in_use,
        n_groups,
        n_sel,
        est_syms,
        p_run_q16,
        est_runs,
        est_rn_permille,
        mean_runa_len_q8,
        mean_runb_len_q8,
    })
}
