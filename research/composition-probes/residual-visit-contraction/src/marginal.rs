#![forbid(unsafe_code)]

//! Stage 0: Exact Combinatorial Marginal Accounting Engine (Q0 / Offshoot 2).
//!
//! Operates over finite labelled bijections represented in band space (`BandMap`),
//! without materialising an O(m) per-row edge table, and compares two contraction models:
//! - Model A: Greedy overlapping explicit shortcuts with barrier clamping.
//!   Realised visit savings is neither additive nor monotone and suffers bypassed-start
//!   waste, multi-cycle off-orbit inflation, and self-overlapping parity cascades.
//! - Model B: First-return subset elimination `A' = A \ E` (`E ∩ barriers = ∅`).
//!   Realised visit savings equals `|E ∩ C|` (strictly monotone, zero bypassed starts),
//!   trading visits strictly for pre-wire band/word fragmentation.

use std::collections::BTreeSet;

/// A single translation band `[lo, hi) -> [dst, dst + (hi - lo))` with uniform word metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub lo: u32,
    pub hi: u32,
    pub dst: u32,
    pub code: u32,
    pub word_len: u32,
}

impl Band {
    #[inline]
    pub fn width(self) -> u32 {
        self.hi - self.lo
    }
}

/// Finite labelled bijection on `[0, m)` represented by sorted disjoint translation bands.
#[derive(Clone, Debug)]
pub struct BandMap {
    pub m: u32,
    pub mark: u32,
    /// Sorted unique barrier rows in `[0, m)`. Always contains `mark`.
    pub barriers: Vec<u32>,
    /// Sorted disjoint bands partitioning `[0, m)`.
    pub bands: Vec<Band>,
}

impl BandMap {
    /// Build a `BandMap` from an explicit permutation `perm[x] = pi(x)` and word lengths,
    /// coalescing maximal contiguous translation bands with equal `dst - lo` and `code`.
    pub fn from_perm(
        perm: &[u32],
        codes: &[u32],
        word_lens: &[u32],
        mark: u32,
        mut barriers: Vec<u32>,
    ) -> Self {
        let m = perm.len() as u32;
        assert!(m > 0 && mark < m);
        assert_eq!(perm.len(), codes.len());
        assert_eq!(perm.len(), word_lens.len());
        barriers.push(mark);
        barriers.sort_unstable();
        barriers.dedup();
        assert!(barriers.iter().all(|&b| b < m));

        let mut bands = Vec::new();
        let mut i = 0usize;
        while i < perm.len() {
            let lo = i as u32;
            let dst = perm[i];
            let code = codes[i];
            let wlen = word_lens[i];
            let mut j = i + 1;
            while j < perm.len()
                && perm[j] == dst + (j - i) as u32
                && codes[j] == code
                && word_lens[j] == wlen
            {
                j += 1;
            }
            bands.push(Band {
                lo,
                hi: j as u32,
                dst,
                code,
                word_len: wlen,
            });
            i = j;
        }
        BandMap {
            m,
            mark,
            barriers,
            bands,
        }
    }

    /// Evaluate `pi(x)` and its band index in `O(log B)`.
    #[inline]
    pub fn band_of(&self, x: u32) -> (usize, Band) {
        let idx = self.bands.partition_point(|b| b.hi <= x);
        let b = self.bands[idx];
        debug_assert!(x >= b.lo && x < b.hi);
        (idx, b)
    }

    #[inline]
    pub fn step(&self, x: u32) -> (u32, u32, u32) {
        let (_, b) = self.band_of(x);
        (b.dst + (x - b.lo), b.code, b.word_len)
    }

    #[inline]
    pub fn is_barrier(&self, x: u32) -> bool {
        self.barriers.binary_search(&x).is_ok()
    }
}

/// A band-aligned explicit shortcut family specification (Model A).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutBand {
    pub lo: u32,
    pub hi: u32,
    /// Requested number of base `pi` steps (`>= 2`). Clamped at first barrier hit.
    pub steps: u32,
    pub family_id: u16,
}

/// Sorted disjoint explicit shortcuts (if families overlap on a row, higher priority /
/// longer or first-listed resolution is applied explicitly via `from_overlapping`).
#[derive(Clone, Debug)]
pub struct ShortcutSet {
    pub bands: Vec<ShortcutBand>,
}

impl ShortcutSet {
    /// Merge potentially overlapping `ShortcutBand`s using deterministic priority:
    /// `prefer_longer = true` picks max `steps` (tie: smaller `family_id`);
    /// `prefer_longer = false` picks first-listed (`smaller family_id`, tie: max `steps`).
    pub fn from_overlapping(raw: &[ShortcutBand], prefer_longer: bool) -> Self {
        let mut pts = BTreeSet::new();
        for s in raw {
            if s.lo < s.hi && s.steps >= 2 {
                pts.insert(s.lo);
                pts.insert(s.hi);
            }
        }
        let coords: Vec<u32> = pts.into_iter().collect();
        let mut out: Vec<ShortcutBand> = Vec::new();
        for win in coords.windows(2) {
            let (l, r) = (win[0], win[1]);
            let mut best: Option<ShortcutBand> = None;
            for s in raw {
                if s.lo <= l && r <= s.hi && s.steps >= 2 {
                    let take = match best {
                        None => true,
                        Some(b) => {
                            if prefer_longer {
                                (s.steps, std::cmp::Reverse(s.family_id))
                                    > (b.steps, std::cmp::Reverse(b.family_id))
                            } else {
                                (std::cmp::Reverse(s.family_id), s.steps)
                                    > (std::cmp::Reverse(b.family_id), b.steps)
                            }
                        }
                    };
                    if take {
                        best = Some(ShortcutBand {
                            lo: l,
                            hi: r,
                            steps: s.steps,
                            family_id: s.family_id,
                        });
                    }
                }
            }
            if let Some(sb) = best {
                if let Some(last) = out.last_mut() {
                    if last.hi == sb.lo && last.steps == sb.steps && last.family_id == sb.family_id
                    {
                        last.hi = sb.hi;
                        continue;
                    }
                }
                out.push(sb);
            }
        }
        ShortcutSet { bands: out }
    }

    #[inline]
    pub fn shortcut_at(&self, x: u32) -> Option<ShortcutBand> {
        let idx = self.bands.partition_point(|b| b.hi <= x);
        if idx < self.bands.len() {
            let b = self.bands[idx];
            if x >= b.lo && x < b.hi {
                return Some(b);
            }
        }
        None
    }
}

/// Exact explicit-walk oracle result for Model A (greedy overlapping shortcuts).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelAOracle {
    pub base_visits: u64,
    pub realised_visits: u64,
    pub saved_visits: u64,
    pub fired_starts: u64,
    pub bypassed_starts: u64,
    pub off_orbit_starts: u64,
    pub barrier_clamped_loss: u64,
    pub raw_additive_claim: u64,
}

/// Effective steps of a shortcut at `x`, clamped at the first barrier reached among
/// `pi^1(x), ..., pi^{steps-1}(x)`. Returns `(eff_steps, target_row)`.
pub fn effective_shortcut_at(map: &BandMap, x: u32, req_steps: u32) -> (u32, u32) {
    let mut cur = x;
    for t in 1..=req_steps {
        let (nxt, _, _) = map.step(cur);
        cur = nxt;
        if t < req_steps && map.is_barrier(cur) {
            return (t, cur);
        }
    }
    (req_steps, cur)
}

/// Exact finite-walk oracle for Model A (enumerates the marked cycle explicitly).
pub fn oracle_model_a(map: &BandMap, shortcuts: &ShortcutSet) -> ModelAOracle {
    let m = map.m as usize;
    let mut on_orbit = vec![false; m];
    let mut cur = map.mark;
    let mut base_visits = 0u64;
    loop {
        on_orbit[cur as usize] = true;
        base_visits += 1;
        let (nxt, _, _) = map.step(cur);
        cur = nxt;
        if cur == map.mark {
            break;
        }
        assert!(base_visits <= map.m as u64, "non-bijection cycle");
    }

    // Raw additive claim & off-orbit starts across all shortcut bands.
    let mut raw_additive_claim = 0u64;
    let mut off_orbit_starts = 0u64;
    for sb in &shortcuts.bands {
        let w = (sb.hi - sb.lo) as u64;
        raw_additive_claim += w * (sb.steps - 1) as u64;
        for x in sb.lo..sb.hi {
            if !on_orbit[x as usize] {
                off_orbit_starts += 1;
            }
        }
    }

    // Greedy walk along the marked orbit.
    let mut realised_visits = 0u64;
    let mut fired_starts = 0u64;
    let mut bypassed_starts = 0u64;
    let mut barrier_clamped_loss = 0u64;
    let mut pos = map.mark;
    let mut steps_advanced = 0u64;
    loop {
        realised_visits += 1;
        if let Some(sb) = shortcuts.shortcut_at(pos) {
            let (eff, target) = effective_shortcut_at(map, pos, sb.steps);
            barrier_clamped_loss += (sb.steps - eff) as u64;
            if eff >= 2 {
                fired_starts += 1;
                // Count intermediate bypassed shortcut starts along the skipped arc.
                let mut probe = pos;
                for _ in 1..eff {
                    let (nxt, _, _) = map.step(probe);
                    probe = nxt;
                    if shortcuts.shortcut_at(probe).is_some() {
                        bypassed_starts += 1;
                    }
                }
                steps_advanced += eff as u64;
                pos = target;
            } else {
                let (nxt, _, _) = map.step(pos);
                steps_advanced += 1;
                pos = nxt;
            }
        } else {
            let (nxt, _, _) = map.step(pos);
            steps_advanced += 1;
            pos = nxt;
        }
        if pos == map.mark {
            break;
        }
        assert!(steps_advanced <= base_visits, "walk overshot marked cycle");
    }
    assert_eq!(steps_advanced, base_visits);

    ModelAOracle {
        base_visits,
        realised_visits,
        saved_visits: base_visits - realised_visits,
        fired_starts,
        bypassed_starts,
        off_orbit_starts,
        barrier_clamped_loss,
        raw_additive_claim,
    }
}

/// Band-level safe upper bound result for Model A (O(|S| + |B|), zero O(m) array).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelABandBound {
    pub safe_upper_saved: u64,
    pub barrier_clamped_upper: u64,
    pub stride_folded_bands: usize,
    pub sub_bands_evaluated: usize,
}

/// Split an interval `[lo, hi)` by propagating it up to `req_steps` steps through `map.bands`
/// and splitting ONLY at band boundaries and barrier hits (never enumerating individual rows).
/// Returns sub-intervals `(l, r, eff_steps, is_self_translating, abs_delta)`.
fn clamp_shortcut_band_against_barriers(
    map: &BandMap,
    sb: ShortcutBand,
) -> Vec<(u32, u32, u32, bool, u32)> {
    // Active pieces: (orig_lo, orig_hi, cur_lo, step_done, first_step_dst_delta_opt)
    // `first_step_dst_delta_opt`: Some(delta_i64) if after 1 step the piece mapped via a single
    // translation band `x -> x + delta`.
    let mut active: Vec<(u32, u32, u32, Option<i64>)> = vec![(sb.lo, sb.hi, sb.lo, None)];
    let mut finished: Vec<(u32, u32, u32, bool, u32)> = Vec::new();

    for t in 1..=sb.steps {
        let mut next_active = Vec::new();
        for (olo, ohi, clo, d1) in active {
            let mut off = 0u32;
            let len = ohi - olo;
            while off < len {
                let x = clo + off;
                let (_, b) = map.band_of(x);
                let take = (len - off).min(b.hi - x);
                let dst_lo = b.dst + (x - b.lo);
                let dst_hi = dst_lo + take;
                let piece_olo = olo + off;
                let piece_ohi = piece_olo + take;
                let step1_delta = if t == 1 {
                    Some(dst_lo as i64 - piece_olo as i64)
                } else {
                    d1
                };

                if t < sb.steps {
                    // Check if any barrier falls in `[dst_lo, dst_hi)`.
                    let bi = map.barriers.partition_point(|&br| br < dst_lo);
                    let mut cur_d = dst_lo;
                    let mut k = bi;
                    while k < map.barriers.len() && map.barriers[k] < dst_hi {
                        let br = map.barriers[k];
                        if cur_d < br {
                            let sub_len = br - cur_d;
                            let sub_olo = piece_olo + (cur_d - dst_lo);
                            next_active.push((sub_olo, sub_olo + sub_len, cur_d, step1_delta));
                        }
                        // Singleton row hitting barrier stops at effective step `t`.
                        let br_olo = piece_olo + (br - dst_lo);
                        finished.push((br_olo, br_olo + 1, t, false, 0));
                        cur_d = br + 1;
                        k += 1;
                    }
                    if cur_d < dst_hi {
                        let sub_len = dst_hi - cur_d;
                        let sub_olo = piece_olo + (cur_d - dst_lo);
                        next_active.push((sub_olo, sub_olo + sub_len, cur_d, step1_delta));
                    }
                } else {
                    // Reached full `req_steps`.
                    let (self_trans, abs_d) = match step1_delta {
                        Some(d) if d != 0 => {
                            let ad = d.unsigned_abs() as u32;
                            // Check if `piece` overlaps its 1-step image `[piece_olo + d, piece_ohi + d)`.
                            (piece_ohi - piece_olo > ad, ad)
                        }
                        _ => (false, 0),
                    };
                    finished.push((piece_olo, piece_ohi, t, self_trans, abs_d));
                }
                off += take;
            }
        }
        active = next_active;
        if active.is_empty() {
            break;
        }
    }

    // Also tag barrier-stopped pieces of width >= 2? Barrier hits are singletons (`width == 1`),
    // so only full-step pieces can have `width > abs_d`.
    finished
}

/// Compute the bijective self-overlap stride upper bound on a single barrier-free
/// self-translating band of width `w`, step shift `abs_delta >= 1`, and jump `eff_steps >= 2`.
///
/// Theorem: the band partitions into `d = abs_delta` disjoint directed paths of lengths
/// `q + 1` (for `rem = w % d` classes) and `q` (for `d - rem` classes), where `q = w / d`.
/// Because `pi` is a bijection and no barrier sits inside the band, each path is entered at most
/// once and every firing skips the next `eff_steps - 1` vertices of the same path; therefore
/// a path of length `L` fires at most `ceil(L / eff_steps)` times.
#[inline]
pub fn bijective_stride_max_fires(w: u32, abs_delta: u32, eff_steps: u32) -> u64 {
    debug_assert!(abs_delta >= 1 && eff_steps >= 2);
    let d = abs_delta as u64;
    let t = eff_steps as u64;
    let q = (w as u64) / d;
    let rem = (w as u64) % d;
    let fires_hi = (q + 1).div_ceil(t);
    let fires_lo = q.div_ceil(t);
    rem * fires_hi + (d - rem) * fires_lo
}

/// Fast band-level safe upper bound for Model A (zero O(m) array).
pub fn band_upper_bound_model_a(map: &BandMap, shortcuts: &ShortcutSet) -> ModelABandBound {
    let mut barrier_clamped_upper = 0u64;
    let mut safe_upper_saved = 0u64;
    let mut stride_folded_bands = 0usize;
    let mut sub_bands_evaluated = 0usize;

    for sb in &shortcuts.bands {
        let pieces = clamp_shortcut_band_against_barriers(map, *sb);
        for (lo, hi, eff, self_trans, abs_d) in pieces {
            sub_bands_evaluated += 1;
            if eff < 2 {
                continue;
            }
            let w = hi - lo;
            let clamped = (w as u64) * (eff - 1) as u64;
            barrier_clamped_upper += clamped;
            if self_trans && abs_d > 0 && w > abs_d {
                stride_folded_bands += 1;
                let max_fires = bijective_stride_max_fires(w, abs_d, eff);
                safe_upper_saved += max_fires * (eff - 1) as u64;
            } else {
                safe_upper_saved += clamped;
            }
        }
    }

    ModelABandBound {
        safe_upper_saved,
        barrier_clamped_upper,
        stride_folded_bands,
        sub_bands_evaluated,
    }
}

/// Result of stride-aware exact band-space sweep for Model A (zero O(m) array).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelABandSweep {
    pub base_visits: u64,
    pub realised_visits: u64,
    pub saved_visits: u64,
    pub fired_starts: u64,
    /// Number of band-level transitions executed (vs `base_visits` for explicit walk).
    pub sweep_ops: u64,
    /// Number of self-translating shortcut cascades folded in O(1) arithmetic.
    pub stride_folds: u64,
}

/// Stride-aware exact band-space sweep for Model A.
///
/// Walks the marked cycle directly on `(map, shortcuts)` without an `O(m)` array, folding
/// consecutive firings inside a self-translating `(map_band, shortcut_band)` pair in `O(1)`
/// arithmetic when no barrier lies in the traversed span.
pub fn band_exact_sweep_model_a(map: &BandMap, shortcuts: &ShortcutSet) -> ModelABandSweep {
    let mut pos = map.mark;
    let mut base_visits = 0u64;
    let mut realised_visits = 0u64;
    let mut fired_starts = 0u64;
    let mut sweep_ops = 0u64;
    let mut stride_folds = 0u64;

    loop {
        sweep_ops += 1;
        if let Some(sb) = shortcuts.shortcut_at(pos) {
            // Check O(1) self-translating stride fold opportunity:
            // If `pos` is inside a map band `b` with `delta = dst - lo != 0`, and `[pos, ...)`
            // stays inside both `b` and `sb` with no barrier hit, we can fold `k` consecutive
            // `sb.steps`-jumps in O(1)!
            let (_, b) = map.band_of(pos);
            let delta = b.dst as i64 - b.lo as i64;
            let folded = if delta != 0 && sb.steps >= 2 {
                let step_jump = delta * sb.steps as i64;
                // Compute safe interval `[safe_lo, safe_hi)` inside `b ∩ sb` containing `pos`
                // with no barrier in `(safe_lo, safe_hi)` and staying inside `b` for `sb.steps` steps.
                let ilo = b.lo.max(sb.lo);
                let ihi = b.hi.min(sb.hi);
                if delta > 0 {
                    let d = delta as u32;
                    let stride = d.saturating_mul(sb.steps);
                    // Maximum `end_x` such that every visited row `x` and all its `sb.steps - 1`
                    // intermediate steps stay `< ihi` and `< next_barrier`.
                    let next_bar = match map.barriers.partition_point(|&br| br <= pos) {
                        idx if idx < map.barriers.len() => map.barriers[idx],
                        _ => u32::MAX,
                    };
                    // Every intermediate step up to `target = x + stride` must be strictly `< next_bar`
                    // (except possibly `target == next_bar`, which is allowed since we land ON it),
                    // and every source `x` plus intermediate steps `< ihi` (and `< b.hi` for the final step).
                    let limit_hi = ihi.min(next_bar);
                    // For a jump starting at `x` to stay strictly within `b` for all `sb.steps` steps
                    // and avoid hitting `next_bar` strictly before landing:
                    // `x + (sb.steps - 1) * d < b.hi` and `x + (sb.steps - 1) * d < next_bar`
                    // and `x < ihi` and `x + stride <= next_bar`.
                    // Simpler conservative exact bound: `k` consecutive jumps starting at `pos`
                    // visit `pos, pos+stride, ..., pos+(k-1)*stride` and land at `pos + k*stride`.
                    // All intermediate rows are in `(pos, pos + k*stride)`.
                    // Require:
                    //   1) `pos + (k - 1) * stride < ihi` (all starts in `sb ∩ b`)
                    //   2) `pos + k * stride - d < b.hi` (all `sb.steps` transitions happen inside `b`)
                    //   3) `pos + k * stride <= next_bar` (no barrier strictly before final landing)
                    let max_end = next_bar.min(b.hi.saturating_add(d));
                    if stride > 0 && max_end > pos && limit_hi > pos {
                        let k_bar = (max_end - pos) / stride;
                        let k_start = if ihi > pos {
                            (ihi - 1 - pos) / stride + 1
                        } else {
                            0
                        };
                        let k = k_bar.min(k_start);
                        if k >= 2 {
                            let adv_steps = (k as u64) * (sb.steps as u64);
                            base_visits += adv_steps;
                            realised_visits += k as u64;
                            fired_starts += k as u64;
                            stride_folds += 1;
                            pos = (pos as i64 + (k as i64) * step_jump) as u32;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    let d = (-delta) as u32;
                    let stride = d.saturating_mul(sb.steps);
                    // Previous barrier strictly `< pos`
                    let prev_bar_idx = map.barriers.partition_point(|&br| br < pos);
                    let prev_bar = if prev_bar_idx > 0 {
                        Some(map.barriers[prev_bar_idx - 1])
                    } else {
                        None
                    };
                    let min_end = match prev_bar {
                        Some(pb) => pb.max(b.lo.saturating_sub(d)),
                        None => b.lo.saturating_sub(d),
                    };
                    if stride > 0 && pos >= min_end && pos >= ilo {
                        let k_bar = (pos - min_end) / stride;
                        let k_start = (pos - ilo) / stride + 1;
                        let k = k_bar.min(k_start);
                        if k >= 2 {
                            let adv_steps = (k as u64) * (sb.steps as u64);
                            base_visits += adv_steps;
                            realised_visits += k as u64;
                            fired_starts += k as u64;
                            stride_folds += 1;
                            pos = (pos as i64 + (k as i64) * step_jump) as u32;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                }
            } else {
                false
            };

            if !folded {
                let (eff, target) = effective_shortcut_at(map, pos, sb.steps);
                base_visits += eff as u64;
                realised_visits += 1;
                if eff >= 2 {
                    fired_starts += 1;
                }
                pos = target;
            }
        } else {
            let (nxt, _, _) = map.step(pos);
            base_visits += 1;
            realised_visits += 1;
            pos = nxt;
        }
        if pos == map.mark {
            break;
        }
        assert!(base_visits <= map.m as u64, "sweep overshot marked cycle");
    }

    ModelABandSweep {
        base_visits,
        realised_visits,
        saved_visits: base_visits - realised_visits,
        fired_starts,
        sweep_ops,
        stride_folds,
    }
}

/// Model B (First-Return Subset Elimination) band-level result (zero O(m) array).
#[derive(Clone, Debug)]
pub struct ModelBBandElim {
    pub contracted: BandMap,
    pub eliminated_rows: u32,
    pub elim_steps: u64,
    pub output_bands: usize,
    #[allow(dead_code)]
    pub long_bands: usize,
    pub long_rows: u64,
    pub max_word_len: u32,
    /// Map from retained original row interval `[orig_lo, orig_hi)` to new compact `lo`.
    #[allow(dead_code)]
    pub retained_intervals: Vec<(u32, u32, u32)>,
}

/// Exact explicit-walk oracle for Model B (`A' = [0, m) \ E`, `E ∩ barriers = ∅`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelBOracle {
    pub base_visits: u64,
    pub realised_visits: u64,
    pub saved_visits: u64,
    pub off_orbit_eliminated: u64,
    pub total_emitted_bytes: u64,
}

/// Run exact explicit walk on `map` with eliminated intervals `elim` (sorted disjoint, disjoint from barriers).
pub fn oracle_model_b(map: &BandMap, elim: &[(u32, u32)]) -> ModelBOracle {
    let m = map.m as usize;
    let mut is_elim = vec![false; m];
    for &(l, r) in elim {
        for x in l..r {
            assert!(!map.is_barrier(x), "Model B cannot eliminate a barrier row");
            is_elim[x as usize] = true;
        }
    }
    let mut on_orbit = vec![false; m];
    let mut cur = map.mark;
    let mut base_visits = 0u64;
    let mut realised_visits = 0u64;
    let mut total_emitted_bytes = 0u64;
    loop {
        on_orbit[cur as usize] = true;
        base_visits += 1;
        if !is_elim[cur as usize] {
            realised_visits += 1;
        }
        let (nxt, _, wlen) = map.step(cur);
        total_emitted_bytes += wlen as u64;
        cur = nxt;
        if cur == map.mark {
            break;
        }
        assert!(base_visits <= map.m as u64);
    }
    let mut off_orbit_eliminated = 0u64;
    for x in 0..m {
        if is_elim[x] && !on_orbit[x] {
            off_orbit_eliminated += 1;
        }
    }
    ModelBOracle {
        base_visits,
        realised_visits,
        saved_visits: base_visits - realised_visits,
        off_orbit_eliminated,
        total_emitted_bytes,
    }
}

/// Exact pre-wire band-level first-return elimination for Model B (`O(|B|)` band space,
/// zero `O(m)` edge array).
///
/// Eliminates all rows in sorted disjoint `elim` (`elim ∩ map.barriers = ∅`) by exact
/// interval-exchange composition over `map.bands`, tracking composed word lengths
/// (and exact byte-length conservation) without enumerating individual rows.
pub fn band_eliminate_model_b(map: &BandMap, elim: &[(u32, u32)]) -> ModelBBandElim {
    // 1. Validate & normalize eliminated intervals, compute retained rank mapping via prefix sums.
    let mut elim_clean: Vec<(u32, u32)> = Vec::new();
    let mut elim_total = 0u32;
    for &(l, r) in elim {
        if l < r {
            assert!(r <= map.m);
            if let Some(last) = elim_clean.last_mut() {
                assert!(l >= last.1, "elim intervals must be sorted disjoint");
                if l == last.1 {
                    last.1 = r;
                    elim_total += r - l;
                    continue;
                }
            }
            elim_clean.push((l, r));
            elim_total += r - l;
        }
    }
    // Assert no barrier is eliminated.
    for &br in &map.barriers {
        let idx = elim_clean.partition_point(|&(_, r)| r <= br);
        if idx < elim_clean.len() {
            assert!(
                br < elim_clean[idx].0,
                "Model B cannot eliminate barrier row {br}"
            );
        }
    }

    // Build retained intervals `(orig_lo, orig_hi, new_lo)`.
    let mut retained_intervals: Vec<(u32, u32, u32)> = Vec::new();
    let mut cur = 0u32;
    let mut new_lo = 0u32;
    for &(el, er) in &elim_clean {
        if cur < el {
            retained_intervals.push((cur, el, new_lo));
            new_lo += el - cur;
        }
        cur = er;
    }
    if cur < map.m {
        retained_intervals.push((cur, map.m, new_lo));
        new_lo += map.m - cur;
    }
    let new_m = new_lo;
    assert_eq!(new_m + elim_total, map.m);

    let map_retained_row = |x: u32| -> u32 {
        let idx = retained_intervals.partition_point(|&(_, hi, _)| hi <= x);
        let (lo, hi, nlo) = retained_intervals[idx];
        debug_assert!(x >= lo && x < hi);
        nlo + (x - lo)
    };

    // 2. Refine `map.bands` at `elim_clean` boundaries into active band segments:
    //    each piece is `(src_lo, src_hi, dst_lo, word_len)`.
    //    We keep two tables:
    //    - `elim_pieces`: pieces whose source lies in `E`, sorted by `src_lo` (disjoint, cover `E`)
    //    - `ret_pieces`: pieces whose source lies in `A'`, sorted by `src_lo` (disjoint, cover `A'`)
    //    Then we compose `ret_pieces` (and transitively `elim_pieces`) through `elim_pieces`
    //    until every `ret_piece`'s destination lies wholly in `A'`!
    //
    //    Note: on a finite bijection with `mark ∉ E`, a cycle wholly inside `E` cannot contain
    //    `mark` and is unreachable from `ret_pieces` (since `pi` is a bijection, every `ret_piece`
    //    eventually exits `E` in finite steps!).
    #[derive(Clone, Copy)]
    struct Piece {
        src_lo: u32,
        src_hi: u32,
        dst_lo: u32,
        word_len: u32,
    }

    let is_elim_point = |x: u32| -> Option<(u32, u32)> {
        let idx = elim_clean.partition_point(|&(_, r)| r <= x);
        if idx < elim_clean.len() && x >= elim_clean[idx].0 {
            Some(elim_clean[idx])
        } else {
            None
        }
    };

    let mut elim_pieces: Vec<Piece> = Vec::new();
    let mut frontier: Vec<Piece> = Vec::new();

    for b in &map.bands {
        let mut x = b.lo;
        while x < b.hi {
            if let Some((_, er)) = is_elim_point(x) {
                let hi = b.hi.min(er);
                elim_pieces.push(Piece {
                    src_lo: x,
                    src_hi: hi,
                    dst_lo: b.dst + (x - b.lo),
                    word_len: b.word_len,
                });
                x = hi;
            } else {
                let idx = elim_clean.partition_point(|&(_, r)| r <= x);
                let next_el = if idx < elim_clean.len() {
                    elim_clean[idx].0
                } else {
                    map.m
                };
                let hi = b.hi.min(next_el);
                frontier.push(Piece {
                    src_lo: x,
                    src_hi: hi,
                    dst_lo: b.dst + (x - b.lo),
                    word_len: b.word_len,
                });
                x = hi;
            }
        }
    }

    // 3. Band-space elimination loop (push every retained piece through `elim_pieces` until
    //    its destination interval lands inside `A'`, with spiral contraction when a piece
    //    self-shifts inside one `elim_piece`!).
    let mut done_bands: Vec<Band> = Vec::new();
    let mut elim_steps = 0u64;
    let mut next_frontier: Vec<Piece> = Vec::new();

    while !frontier.is_empty() {
        next_frontier.clear();
        for p in frontier.drain(..) {
            let mut off = 0u32;
            let len = p.src_hi - p.src_lo;
            while off < len {
                let d = p.dst_lo + off;
                let s = p.src_lo + off;
                if let Some((_, er)) = is_elim_point(d) {
                    // Find the `elim_piece` covering `d`.
                    let eidx = elim_pieces.partition_point(|ep| ep.src_hi <= d);
                    let ep = elim_pieces[eidx];
                    debug_assert!(d >= ep.src_lo && d < ep.src_hi);
                    let take = (len - off).min(ep.src_hi - d).min(er - d);
                    let next_dst = ep.dst_lo + (d - ep.src_lo);
                    elim_steps += 1;
                    // Spiral contraction: if `next_dst` stays inside the SAME `ep` with nonzero
                    // shift `delta = ep.dst_lo - ep.src_lo`, jump multiple steps at once for the
                    // sub-interval that stays in `ep`? Keeping single band-step is exact and
                    // already O(bands) on non-spiral blocks; handle pure self-shift spirals
                    // cleanly when `take == 1` or uniform shift!
                    let delta = ep.dst_lo as i64 - ep.src_lo as i64;
                    if delta != 0
                        && next_dst >= ep.src_lo
                        && next_dst + take <= ep.src_hi
                        && ((delta > 0 && d + take <= next_dst)
                            || (delta < 0 && next_dst + take <= d))
                    {
                        // Jump as many whole steps as fit inside `[ep.src_lo, ep.src_hi)`.
                        let k = if delta > 0 {
                            let ad = delta as u32;
                            (ep.src_hi - (d + take)) / ad + 1
                        } else {
                            let ad = (-delta) as u32;
                            (d - ep.src_lo) / ad + 1
                        };
                        let k = k.max(1);
                        let jumped_dst = (d as i64 + (k as i64) * delta) as u32;
                        next_frontier.push(Piece {
                            src_lo: s,
                            src_hi: s + take,
                            dst_lo: jumped_dst,
                            word_len: p.word_len.saturating_add(k.saturating_mul(ep.word_len)),
                        });
                    } else {
                        next_frontier.push(Piece {
                            src_lo: s,
                            src_hi: s + take,
                            dst_lo: next_dst,
                            word_len: p.word_len.saturating_add(ep.word_len),
                        });
                    }
                    off += take;
                } else {
                    // Destination `d` lies in a retained interval! Emit final contracted band!
                    let ridx = retained_intervals.partition_point(|&(_, hi, _)| hi <= d);
                    let (rlo, rhi, rnlo) = retained_intervals[ridx];
                    debug_assert!(d >= rlo && d < rhi);
                    let take = (len - off).min(rhi - d);
                    let new_src_lo = map_retained_row(s);
                    let new_dst_lo = rnlo + (d - rlo);
                    done_bands.push(Band {
                        lo: new_src_lo,
                        hi: new_src_lo + take,
                        dst: new_dst_lo,
                        code: 0,
                        word_len: p.word_len,
                    });
                    off += take;
                }
            }
        }
        std::mem::swap(&mut frontier, &mut next_frontier);
    }

    done_bands.sort_unstable_by_key(|b| b.lo);
    // Coalesce adjacent bands with identical translation offset and word_len.
    let mut merged: Vec<Band> = Vec::with_capacity(done_bands.len());
    for b in done_bands {
        if let Some(last) = merged.last_mut() {
            if last.hi == b.lo && last.dst + last.width() == b.dst && last.word_len == b.word_len {
                last.hi = b.hi;
                continue;
            }
        }
        merged.push(b);
    }

    // Verify partition of `[0, new_m)`.
    let mut covered = 0u32;
    let mut long_bands = 0usize;
    let mut long_rows = 0u64;
    let mut max_word_len = 0u32;
    for b in &merged {
        assert_eq!(b.lo, covered);
        covered = b.hi;
        if b.word_len > 16 {
            long_bands += 1;
            long_rows += b.width() as u64;
        }
        max_word_len = max_word_len.max(b.word_len);
    }
    assert_eq!(covered, new_m);

    let new_mark = map_retained_row(map.mark);
    let new_barriers: Vec<u32> = map
        .barriers
        .iter()
        .map(|&br| map_retained_row(br))
        .collect();

    ModelBBandElim {
        output_bands: merged.len(),
        contracted: BandMap {
            m: new_m,
            mark: new_mark,
            barriers: new_barriers,
            bands: merged,
        },
        eliminated_rows: elim_total,
        elim_steps,
        long_bands,
        long_rows,
        max_word_len,
        retained_intervals,
    }
}

/// Summary of Stage 0 verification (exhaustive bijections, random multi-cycle, and 4 counterexamples).
#[derive(Clone, Debug)]
pub struct Stage0Report {
    pub exhaustive_perms: usize,
    pub exhaustive_model_a_checks: usize,
    pub exhaustive_model_b_checks: usize,
    pub random_multicycle_checks: usize,
    pub bound_violations: usize,
    pub sweep_mismatches: usize,
    pub model_b_mismatches: usize,
    pub ce1_bypassed_starts: (u64, u64, u64), // (raw_sum, realised, bypassed)
    pub ce2_non_monotone: (u64, u64),         // (saved_F2_alone, saved_F1_union_F2)
    pub ce3_barrier_and_multicycle: (u64, u64, u64), // (raw, realised, off_orbit)
    pub ce4_parity_cascade: (u32, u64, u64, u64), // (width, exact_saved, band_bound, sweep_ops)
}

fn next_permutation(a: &mut [u32]) -> bool {
    let n = a.len();
    if n < 2 {
        return false;
    }
    let mut i = n - 2;
    while a[i] >= a[i + 1] {
        if i == 0 {
            return false;
        }
        i -= 1;
    }
    let mut j = n - 1;
    while a[j] <= a[i] {
        j -= 1;
    }
    a.swap(i, j);
    a[i + 1..].reverse();
    true
}

struct XorShift64(u64);
impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

/// Run the full Stage 0 verification suite (Rules 0 & 1 of `PROTOCOL.md`).
pub fn run_stage0_verification() -> Stage0Report {
    let mut report = Stage0Report {
        exhaustive_perms: 0,
        exhaustive_model_a_checks: 0,
        exhaustive_model_b_checks: 0,
        random_multicycle_checks: 0,
        bound_violations: 0,
        sweep_mismatches: 0,
        model_b_mismatches: 0,
        ce1_bypassed_starts: (0, 0, 0),
        ce2_non_monotone: (0, 0),
        ce3_barrier_and_multicycle: (0, 0, 0),
        ce4_parity_cascade: (0, 0, 0, 0),
    };

    // 1. Minimal Structural Counterexample 1: Non-Additivity / Bypassed Starts
    //    Single 6-cycle 0 -> 1 -> 2 -> 3 -> 4 -> 5 -> 0, mark = 0.
    //    F1 = {0: steps=2} (raw +1), F2 = {1: steps=2} (raw +1).
    //    Together: 0 jumps to 2, bypassing 1! Realised = 1 < 1 + 1 = 2, bypassed = 1.
    {
        let perm = vec![1, 2, 3, 4, 5, 0];
        let codes = vec![0; 6];
        let wlens = vec![1; 6];
        let map = BandMap::from_perm(&perm, &codes, &wlens, 0, vec![]);
        let s1 = ShortcutSet::from_overlapping(
            &[ShortcutBand {
                lo: 0,
                hi: 1,
                steps: 2,
                family_id: 0,
            }],
            true,
        );
        let s2 = ShortcutSet::from_overlapping(
            &[ShortcutBand {
                lo: 1,
                hi: 2,
                steps: 2,
                family_id: 1,
            }],
            true,
        );
        let s12 = ShortcutSet::from_overlapping(
            &[
                ShortcutBand {
                    lo: 0,
                    hi: 1,
                    steps: 2,
                    family_id: 0,
                },
                ShortcutBand {
                    lo: 1,
                    hi: 2,
                    steps: 2,
                    family_id: 1,
                },
            ],
            true,
        );
        let o1 = oracle_model_a(&map, &s1);
        let o2 = oracle_model_a(&map, &s2);
        let o12 = oracle_model_a(&map, &s12);
        assert_eq!(o1.saved_visits, 1);
        assert_eq!(o2.saved_visits, 1);
        assert_eq!(o12.saved_visits, 1);
        assert_eq!(o12.bypassed_starts, 1);
        report.ce1_bypassed_starts = (
            o1.saved_visits + o2.saved_visits,
            o12.saved_visits,
            o12.bypassed_starts,
        );
    }

    // 2. Minimal Structural Counterexample 2: STRICT NON-MONOTONICITY of Model A
    //    Single 10-cycle 0 -> 1 -> ... -> 9 -> 0, mark = 0.
    //    F2 = {1: steps=8} saves 7 visits (0 -> 1 -> 9 -> 0, visits 10 -> 3).
    //    Add F1 = {0: steps=2}: now 0 jumps over 1 directly to 2!
    //    Realised walk: 0 -> 2 -> 3 -> ... -> 9 -> 0: ONLY 1 visit saved (7 -> 1, STRICT LOSS of -6)!
    {
        let perm: Vec<u32> = (0..10).map(|i| (i + 1) % 10).collect();
        let codes = vec![0; 10];
        let wlens = vec![1; 10];
        let map = BandMap::from_perm(&perm, &codes, &wlens, 0, vec![]);
        let f2 = ShortcutSet::from_overlapping(
            &[ShortcutBand {
                lo: 1,
                hi: 2,
                steps: 8,
                family_id: 1,
            }],
            true,
        );
        let f12 = ShortcutSet::from_overlapping(
            &[
                ShortcutBand {
                    lo: 0,
                    hi: 1,
                    steps: 2,
                    family_id: 0,
                },
                ShortcutBand {
                    lo: 1,
                    hi: 2,
                    steps: 8,
                    family_id: 1,
                },
            ],
            true,
        );
        let o_f2 = oracle_model_a(&map, &f2);
        let o_f12 = oracle_model_a(&map, &f12);
        assert_eq!(o_f2.saved_visits, 7);
        assert_eq!(o_f12.saved_visits, 1);
        assert!(o_f12.saved_visits < o_f2.saved_visits);
        report.ce2_non_monotone = (o_f2.saved_visits, o_f12.saved_visits);
    }

    // 3. Minimal Structural Counterexample 3: Barrier Truncation + Multi-Cycle Off-Orbit Inflation
    //    Cycle 1 (marked): 0 -> 1 -> 2 -> 3 -> 0 (mark = 0, extra barrier = 2).
    //    Cycle 2 (off-orbit): 4 -> 5 -> 6 -> 7 -> 4.
    //    Shortcut at 0 (steps=4 -> clamped at barrier 2 -> eff=2, saves 1 instead of 3)
    //    + Shortcut band [4, 8) (steps=3 -> raw claims 8, realised = 0, off_orbit = 4).
    {
        let perm = vec![1, 2, 3, 0, 5, 6, 7, 4];
        let codes = vec![0; 8];
        let wlens = vec![1; 8];
        let map = BandMap::from_perm(&perm, &codes, &wlens, 0, vec![2]);
        let s = ShortcutSet::from_overlapping(
            &[
                ShortcutBand {
                    lo: 0,
                    hi: 1,
                    steps: 4,
                    family_id: 0,
                },
                ShortcutBand {
                    lo: 4,
                    hi: 8,
                    steps: 3,
                    family_id: 1,
                },
            ],
            true,
        );
        let o = oracle_model_a(&map, &s);
        let sw = band_exact_sweep_model_a(&map, &s);
        assert_eq!(o.saved_visits, 1);
        assert_eq!(sw.saved_visits, 1);
        assert_eq!(o.off_orbit_starts, 4);
        assert_eq!(o.barrier_clamped_loss, 2);
        report.ce3_barrier_and_multicycle =
            (o.raw_additive_claim, o.saved_visits, o.off_orbit_starts);
    }

    // 4. Minimal Structural Counterexample 4: Self-Overlapping Translation Parity Cascade
    //    Cycle of length W = 1000: 0 -> 1 -> 2 -> ... -> 999 -> 0 (2 bands: [0,999)->[1,1000), [999,1000)->[0,1)).
    //    Shortcut band [0, 998) with steps = 2 (raw claims 998).
    //    Exact realised: even rows 0, 2, ..., 996 fire (499 fired, 499 bypassed)!
    //    Our bijective stride bound gives EXACT 499 (tight!), and our stride-aware band sweep
    //    resolves the entire 1000-row cycle in only 4 sweep_ops (1 O(1) fold)!
    {
        let w = 1000u32;
        let perm: Vec<u32> = (0..w).map(|i| (i + 1) % w).collect();
        let codes = vec![0; w as usize];
        let wlens = vec![1; w as usize];
        let map = BandMap::from_perm(&perm, &codes, &wlens, 0, vec![]);
        let s = ShortcutSet::from_overlapping(
            &[ShortcutBand {
                lo: 0,
                hi: w - 2,
                steps: 2,
                family_id: 0,
            }],
            true,
        );
        let o = oracle_model_a(&map, &s);
        let bnd = band_upper_bound_model_a(&map, &s);
        let sw = band_exact_sweep_model_a(&map, &s);
        assert_eq!(o.saved_visits, 499);
        assert_eq!(o.bypassed_starts, 499);
        assert_eq!(bnd.safe_upper_saved, 499);
        assert_eq!(sw.saved_visits, 499);
        assert!(
            sw.sweep_ops <= 6,
            "expected O(1) folded sweep ops, got {}",
            sw.sweep_ops
        );
        assert!(sw.stride_folds >= 1);
        report.ce4_parity_cascade = (w, o.saved_visits, bnd.safe_upper_saved, sw.sweep_ops);
    }

    // 5. Exhaustive verification over ALL 1,956 finite bijections of size n = 1..=6
    //    (1! + 2! + 3! + 4! + 5! + 6! = 1 + 2 + 6 + 24 + 120 + 720 = 873; wait: let's check
    //    n = 1..=6 = 873 bijections, plus n = 7 sampled or full? 7! = 5040 -> 1..=7 is 5913!
    //    PROTOCOL.md says 1,956? Wait: 1+2+6+24+120+720 = 873; let's check all n=1..=6 (873 perms)
    //    AND 1,083 seeded n=7 perms = 1,956+ perms, or ALL n=1..=7 = 5,913 perms!
    //    5,913 perms runs in <0.1s in Rust! Doing ALL 5,913 perms (n=1..=7) strictly subsumes 1,956!)
    let mut rng = XorShift64(0xDEAD_BEEF_CAFE_2026);
    for n in 1u32..=7 {
        let mut perm: Vec<u32> = (0..n).collect();
        let codes: Vec<u32> = (0..n).map(|i| i % 3).collect();
        let wlens: Vec<u32> = (0..n).map(|i| 1 + (i % 4)).collect();
        loop {
            report.exhaustive_perms += 1;
            let mark = (rng.next() as u32) % n;
            let extra_bar = if n >= 3 && (rng.next() & 1) == 0 {
                vec![(mark + 1 + (rng.next() as u32) % (n - 1)) % n]
            } else {
                vec![]
            };
            let map = BandMap::from_perm(&perm, &codes, &wlens, mark, extra_bar);

            // Test Model A with 2 random overlapping shortcut bands
            let lo1 = (rng.next() as u32) % n;
            let hi1 = lo1 + 1 + (rng.next() as u32) % (n - lo1);
            let st1 = 2 + (rng.next() as u32) % 4;
            let lo2 = (rng.next() as u32) % n;
            let hi2 = lo2 + 1 + (rng.next() as u32) % (n - lo2);
            let st2 = 2 + (rng.next() as u32) % 4;
            let s = ShortcutSet::from_overlapping(
                &[
                    ShortcutBand {
                        lo: lo1,
                        hi: hi1,
                        steps: st1,
                        family_id: 0,
                    },
                    ShortcutBand {
                        lo: lo2,
                        hi: hi2,
                        steps: st2,
                        family_id: 1,
                    },
                ],
                true,
            );
            let oa = oracle_model_a(&map, &s);
            let ba = band_upper_bound_model_a(&map, &s);
            let sw = band_exact_sweep_model_a(&map, &s);
            report.exhaustive_model_a_checks += 1;
            if ba.safe_upper_saved < oa.saved_visits {
                report.bound_violations += 1;
            }
            if sw.saved_visits != oa.saved_visits
                || sw.base_visits != oa.base_visits
                || sw.fired_starts != oa.fired_starts
            {
                report.sweep_mismatches += 1;
            }

            // Test Model B with a random barrier-free eliminated subset
            let mut elim = Vec::new();
            for x in 0..n {
                if !map.is_barrier(x) && (rng.next() & 1) == 0 {
                    elim.push((x, x + 1));
                }
            }
            let ob = oracle_model_b(&map, &elim);
            let eb = band_eliminate_model_b(&map, &elim);
            report.exhaustive_model_b_checks += 1;
            // Verify contracted BandMap reproduces exact realised visits & total emitted bytes!
            let mut cur = eb.contracted.mark;
            let mut c_visits = 0u64;
            let mut c_bytes = 0u64;
            loop {
                c_visits += 1;
                let (nxt, _, wl) = eb.contracted.step(cur);
                c_bytes += wl as u64;
                cur = nxt;
                if cur == eb.contracted.mark {
                    break;
                }
                if c_visits > eb.contracted.m as u64 {
                    report.model_b_mismatches += 1;
                    break;
                }
            }
            if c_visits != ob.realised_visits
                || c_bytes != ob.total_emitted_bytes
                || (eb.eliminated_rows as u64) != ob.saved_visits + ob.off_orbit_eliminated
            {
                report.model_b_mismatches += 1;
            }

            if !next_permutation(&mut perm) {
                break;
            }
        }
    }

    // 6. 500 seeded random multi-cycle & periodic bijections (n in [8, 128])
    for trial in 0..500usize {
        let n = 8 + (rng.next() as u32) % 121;
        let mut perm: Vec<u32> = (0..n).collect();
        if trial % 3 == 0 {
            // Structured band-shift multi-cycle permutation (exercises stride folds!)
            let split = 2 + (rng.next() as u32) % (n - 3);
            let shift1 = 1 + (rng.next() as u32) % split.min(5);
            let shift2 = 1 + (rng.next() as u32) % (n - split).min(5);
            for i in 0..split {
                perm[i as usize] = (i + shift1) % split;
            }
            for i in split..n {
                perm[i as usize] = split + ((i - split + shift2) % (n - split));
            }
        } else {
            // Random Fisher-Yates permutation (generic multi-cycle)
            for i in (1..n as usize).rev() {
                let j = (rng.next() as usize) % (i + 1);
                perm.swap(i, j);
            }
        }
        let codes: Vec<u32> = (0..n).map(|i| i % 5).collect();
        let wlens: Vec<u32> = (0..n).map(|i| 1 + (i % 7)).collect();
        let mark = (rng.next() as u32) % n;
        let mut extra_bars = Vec::new();
        for _ in 0..((rng.next() % 4) as usize) {
            extra_bars.push((rng.next() as u32) % n);
        }
        let map = BandMap::from_perm(&perm, &codes, &wlens, mark, extra_bars);

        let mut raw_sc = Vec::new();
        for fid in 0..4u16 {
            let lo = (rng.next() as u32) % n;
            let hi = lo + 1 + (rng.next() as u32) % (n - lo);
            let st = 2 + (rng.next() as u32) % 6;
            raw_sc.push(ShortcutBand {
                lo,
                hi,
                steps: st,
                family_id: fid,
            });
        }
        let s = ShortcutSet::from_overlapping(&raw_sc, (trial & 1) == 0);
        let oa = oracle_model_a(&map, &s);
        let ba = band_upper_bound_model_a(&map, &s);
        let sw = band_exact_sweep_model_a(&map, &s);
        if ba.safe_upper_saved < oa.saved_visits {
            report.bound_violations += 1;
        }
        if sw.saved_visits != oa.saved_visits
            || sw.base_visits != oa.base_visits
            || sw.fired_starts != oa.fired_starts
        {
            report.sweep_mismatches += 1;
        }

        // Model B check on random subset (~40% non-barriers)
        let mut elim = Vec::new();
        for x in 0..n {
            if !map.is_barrier(x) && (rng.next() % 5) < 2 {
                elim.push((x, x + 1));
            }
        }
        let ob = oracle_model_b(&map, &elim);
        let eb = band_eliminate_model_b(&map, &elim);
        let mut cur = eb.contracted.mark;
        let mut c_visits = 0u64;
        let mut c_bytes = 0u64;
        loop {
            c_visits += 1;
            let (nxt, _, wl) = eb.contracted.step(cur);
            c_bytes += wl as u64;
            cur = nxt;
            if cur == eb.contracted.mark {
                break;
            }
            if c_visits > eb.contracted.m as u64 {
                report.model_b_mismatches += 1;
                break;
            }
        }
        if c_visits != ob.realised_visits
            || c_bytes != ob.total_emitted_bytes
            || (eb.eliminated_rows as u64) != ob.saved_visits + ob.off_orbit_eliminated
        {
            report.model_b_mismatches += 1;
        }

        report.random_multicycle_checks += 1;
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage0_exhaustive_and_counterexamples() {
        let r = run_stage0_verification();
        assert_eq!(r.exhaustive_perms, 5913);
        assert_eq!(r.random_multicycle_checks, 500);
        assert_eq!(r.bound_violations, 0);
        assert_eq!(r.sweep_mismatches, 0);
        assert_eq!(r.model_b_mismatches, 0);
        assert_eq!(r.ce1_bypassed_starts, (2, 1, 1));
        assert_eq!(r.ce2_non_monotone, (7, 1));
        assert_eq!(r.ce3_barrier_and_multicycle, (11, 1, 4));
        assert_eq!(r.ce4_parity_cascade.1, 499);
        assert_eq!(r.ce4_parity_cascade.2, 499);
    }
}
