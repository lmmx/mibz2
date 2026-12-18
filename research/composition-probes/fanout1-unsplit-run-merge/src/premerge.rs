//! Pre-construction merging of runs that never split under LF.
//!
//! Supports:
//! - `M0`: Baseline Open(LIMIT=16) (thick strips w > 16 only).
//! - `M1`: Fanout-1 zero-split pullback (Neon #4): absorb thin runs (min_w <= w <= LIMIT)
//!         whose LF image [to, to+w) falls wholly inside a single thick strip's domain [from_t, from_t+w_t).
//! - `M2`: Exact 1:1 bijective thin-run chain welding (Carbon #3): weld thin runs (min_w <= w <= LIMIT)
//!         with exact 1:1 LF tunnels (to_i == from_j && w_i == w_j, p not in D_j) into multi-byte
//!         ribbons BEFORE construction, adding ZERO strips to endpoint elimination.
//! - `M3`: Combined M2 (1:1 thin chain welding) + M1 (fanout-1 thick pullback of chain tails).
//! - `M4`: Unsplit w >= min_w contraction (Carbon #3/#4) for dense non-Wikidata blocks:
//!         eliminate all runs with w >= min_w (not containing p) whose LF image lands wholly
//!         inside a single maximal run (no split), plus thick runs w > LIMIT.

#![forbid(unsafe_code)]

pub const PROD_LIMIT: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeMode {
    /// Baseline Open(limit): only runs with w > limit are eliminated strips.
    Baseline { limit: u32 },
    /// Neon #4: Fanout-1 zero-split pullback of thin runs (min_w <= w <= limit) into thick strips.
    /// `max_strips` caps total eliminated strips (0 = uncapped).
    Fanout1 {
        limit: u32,
        min_w: u32,
        rounds: u32,
        max_strips: usize,
    },
    /// Carbon #3: Exact 1:1 bijective thin-run welding (zero extra strips in endpoint elimination).
    Weld1to1 { limit: u32, min_w: u32 },
    /// Combined: 1:1 thin-run welding + Fanout-1 thick pullback.
    Combined {
        limit: u32,
        weld_min_w: u32,
        fanout_min_w: u32,
        max_strips: usize,
    },
    /// Carbon #3/#4: Eliminate all runs (w > limit) plus all unsplit runs (min_w <= w <= limit)
    /// whose LF image falls inside a single maximal run.
    UnsplitDense {
        limit: u32,
        min_w: u32,
        max_strips: usize,
    },
}

impl MergeMode {
    pub fn name(&self) -> String {
        match *self {
            MergeMode::Baseline { limit } => format!("M0_base_L{limit}"),
            MergeMode::Fanout1 {
                limit,
                min_w,
                rounds,
                max_strips,
            } => {
                if max_strips == 0 {
                    format!("M1_f1_L{limit}_w{min_w}_r{rounds}")
                } else {
                    format!("M1_f1_L{limit}_w{min_w}_r{rounds}_c{max_strips}")
                }
            }
            MergeMode::Weld1to1 { limit, min_w } => format!("M2_w11_L{limit}_w{min_w}"),
            MergeMode::Combined {
                limit,
                weld_min_w,
                fanout_min_w,
                max_strips,
            } => {
                if max_strips == 0 {
                    format!("M3_comb_L{limit}_w{weld_min_w}_f{fanout_min_w}")
                } else {
                    format!("M3_comb_L{limit}_w{weld_min_w}_f{fanout_min_w}_c{max_strips}")
                }
            }
            MergeMode::UnsplitDense {
                limit,
                min_w,
                max_strips,
            } => {
                if max_strips == 0 {
                    format!("M4_unsplit_L{limit}_w{min_w}")
                } else {
                    format!("M4_unsplit_L{limit}_w{min_w}_c{max_strips}")
                }
            }
        }
    }
}

/// A maximal run in L (after splitting around marked row `p` if needed for thick strips).
#[derive(Clone, Copy, Debug)]
pub struct MaxRun {
    pub from: u32,
    pub to: u32,
    pub width: u32,
    pub byte: u8,
}

/// A strip passed to endpoint elimination (eliminated from retained set R).
/// For standard strips, `word_len == 1` and `word_off` is unused (`byte` is used).
/// For pre-welded multi-byte strips, `word_off..word_off + word_len` indexes `Plan::weld_bytes`.
#[derive(Clone, Copy, Debug)]
pub struct StripSpec {
    pub from: u32,
    pub to: u32,
    pub width: u32,
    pub byte: u8,
    pub word_off: u32,
    pub word_len: u32,
}

/// A retained thin run (in L-order) or a welded thin chain.
/// - For an unwelded retained run: `from..from+width` is in R, `to..to+width` is its F-interval,
///   `word_len == 1` (`byte`).
/// - For a 1:1 welded chain `r_0 -> r_1 -> ... -> r_L` (where `D_{r_1..=r_L}` are eliminated from R):
///   `from = from(r_0)` (the surviving retained domain in R),
///   `to = to(r_L)` (the F-interval that enters the chain),
///   `width = w`,
///   `word = [byte(r_L), ..., byte(r_0)]` (length `L+1`, stored in `weld_bytes[word_off..+word_len]`).
#[derive(Clone, Copy, Debug)]
pub struct KeptRun {
    pub from: u32,
    pub to: u32,
    pub width: u32,
    /// L-rank in R_0 = [0, n) \ D_T (equals new L-rank when welded_runs == 0).
    pub j0: u32,
    /// F-rank in I_{R_0} = [0, n) \ I_T of the chain's entry F-interval `to`.
    pub z0: u32,
    pub byte: u8,
    pub word_off: u32,
    pub word_len: u32,
}

/// Output of pre-merge discovery, ready for endpoint elimination + wiring.
pub struct MergePlan {
    pub n: u32,
    pub p: u32,
    /// Surviving retained rows after welding (|R'|).
    pub m: u32,
    /// Non-strip rows before welding (|R_0| = n - sum(strip widths)).
    pub m0: u32,
    pub mark: u32,
    pub mark_byte: u8,
    pub maximal_runs: usize,
    pub first: [u32; 256],
    pub counts: [u32; 256],
    /// Non-strip row counts per byte (for endpoint.rs band bucket boundaries).
    pub thin_m0: [u32; 256],
    /// Eliminated strips passed to endpoint elimination (sorted by `from`).
    pub strips: Vec<StripSpec>,
    /// Retained runs in L-order (sorted by `from`; sum of widths == `m`).
    pub kept: Vec<KeptRun>,
    /// Multi-byte words for 1:1 welded thin chains or welded strips.
    pub weld_bytes: Vec<u8>,
    /// Number of thin runs removed by 1:1 welding.
    pub welded_runs: usize,
    /// Number of thin runs absorbed into `strips` by fanout-1 / unsplit selection.
    pub absorbed_runs: usize,
    /// Number of rows removed by 1:1 welding.
    pub welded_rows: usize,
    /// Number of rows absorbed into `strips`.
    pub absorbed_rows: usize,
    /// Scratch reused across calls (charged to working set).
    runs_buf: Vec<MaxRun>,
    flags_buf: Vec<u8>,
    succ_buf: Vec<u32>,
    welded_buf: Vec<u8>,
    z0_buf: Vec<u32>,
}

impl Default for MergePlan {
    fn default() -> Self {
        Self {
            n: 0,
            p: 0,
            m: 0,
            m0: 0,
            mark: 0,
            mark_byte: 0,
            maximal_runs: 0,
            first: [0; 256],
            counts: [0; 256],
            thin_m0: [0; 256],
            strips: Vec::new(),
            kept: Vec::new(),
            weld_bytes: Vec::new(),
            welded_runs: 0,
            absorbed_runs: 0,
            welded_rows: 0,
            absorbed_rows: 0,
            runs_buf: Vec::new(),
            flags_buf: Vec::new(),
            succ_buf: Vec::new(),
            welded_buf: Vec::new(),
            z0_buf: Vec::new(),
        }
    }
}

const FLAG_THICK: u8 = 1;
const FLAG_ABSORBED: u8 = 2;
const FLAG_WELDED_OUT: u8 = 4; // D_j eliminated by 1:1 weld
const NONE_RUN: u32 = u32::MAX;

#[inline(always)]
pub fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut out = [0u32; 256];
    let mut acc = 0u32;
    for i in 0..256 {
        out[i] = acc;
        acc += counts[i];
    }
    out
}

impl MergePlan {
    pub fn scratch_bytes(&self) -> usize {
        self.strips.capacity() * std::mem::size_of::<StripSpec>()
            + self.kept.capacity() * std::mem::size_of::<KeptRun>()
            + self.weld_bytes.capacity()
            + self.runs_buf.capacity() * std::mem::size_of::<MaxRun>()
            + self.flags_buf.capacity()
            + self.succ_buf.capacity() * 4
            + self.welded_buf.capacity()
            + self.z0_buf.capacity() * 4
    }

    /// Build a MergePlan from 127-capped `records`, block length `n`, marked row `p`, and `mode`.
    pub fn build(&mut self, records: &[u16], n: u32, p: u32, mode: MergeMode) {
        self.n = n;
        self.p = p;
        self.strips.clear();
        self.kept.clear();
        self.weld_bytes.clear();
        self.runs_buf.clear();
        self.welded_runs = 0;
        self.absorbed_runs = 0;
        self.welded_rows = 0;
        self.absorbed_rows = 0;

        let limit = match mode {
            MergeMode::Baseline { limit }
            | MergeMode::Fanout1 { limit, .. }
            | MergeMode::Weld1to1 { limit, .. }
            | MergeMode::Combined { limit, .. }
            | MergeMode::UnsplitDense { limit, .. } => limit,
        };

        // Pass 1: Extract maximal runs (splitting any run > limit that contains p into
        // [pos, p), [p, p+1), [p+1, end), matching Open's exact split semantics).
        let mut counts = [0u32; 256];
        let mut pos = 0u32;
        let mut i = 0usize;
        let mut maximal_runs = 0usize;
        while i < records.len() {
            let rec = records[i];
            let c = (rec >> 8) as u8;
            let mut width = u32::from(rec & 0xFF);
            i += 1;
            while i < records.len() && (records[i] >> 8) as u8 == c {
                width += u32::from(records[i] & 0xFF);
                i += 1;
            }
            maximal_runs += 1;
            let a = usize::from(c);
            let rel = counts[a];
            counts[a] = rel + width;

            let end = pos + width;
            if width > limit && pos <= p && p < end {
                if pos < p {
                    let w1 = p - pos;
                    self.runs_buf.push(MaxRun {
                        from: pos,
                        to: rel,
                        width: w1,
                        byte: c,
                    });
                }
                self.runs_buf.push(MaxRun {
                    from: p,
                    to: rel + (p - pos),
                    width: 1,
                    byte: c,
                });
                if p + 1 < end {
                    let w2 = end - p - 1;
                    self.runs_buf.push(MaxRun {
                        from: p + 1,
                        to: rel + (p + 1 - pos),
                        width: w2,
                        byte: c,
                    });
                }
            } else {
                self.runs_buf.push(MaxRun {
                    from: pos,
                    to: rel,
                    width,
                    byte: c,
                });
            }
            pos = end;
        }
        debug_assert_eq!(pos, n);
        self.maximal_runs = maximal_runs;
        self.counts = counts;
        let first = starts(counts);
        self.first = first;

        // Convert `to` from relative-in-bucket to absolute F-position, and mark initial thick strips.
        let rlen = self.runs_buf.len();
        self.flags_buf.clear();
        self.flags_buf.resize(rlen, 0);
        let mut thick_count = 0usize;
        for (idx, r) in self.runs_buf.iter_mut().enumerate() {
            r.to += first[usize::from(r.byte)];
            // Note: fragments of a split thick run (width > limit containing p) are also thick
            // EXCEPT the singleton at p!
            let contains_p = r.from <= p && p < r.from + r.width;
            if r.width > limit && !contains_p {
                self.flags_buf[idx] = FLAG_THICK;
                thick_count += 1;
            }
        }
        // Also handle split fragments of a thick run containing p: check if neighbors of p's singleton
        // have same byte and were split from a thick run.
        // In Open::split, the two fragments around p keep `false` (thick) even if <= limit.
        // We check: if a run has from + width == p (same byte as p's run) or from == p + 1 (same byte),
        // it came from splitting a thick run > limit.
        if let Some(p_idx) = self.runs_buf.iter().position(|r| r.from <= p && p < r.from + r.width) {
            let p_run = self.runs_buf[p_idx];
            if p_run.width == 1 {
                if p_idx > 0 && self.runs_buf[p_idx - 1].byte == p_run.byte {
                    if self.flags_buf[p_idx - 1] == 0 {
                        self.flags_buf[p_idx - 1] = FLAG_THICK;
                        thick_count += 1;
                    }
                }
                if p_idx + 1 < rlen && self.runs_buf[p_idx + 1].byte == p_run.byte {
                    if self.flags_buf[p_idx + 1] == 0 {
                        self.flags_buf[p_idx + 1] = FLAG_THICK;
                        thick_count += 1;
                    }
                }
            }
        }

        match mode {
            MergeMode::Baseline { .. } => {}
            MergeMode::Fanout1 {
                min_w,
                rounds,
                max_strips,
                ..
            } => {
                self.run_fanout1(p, min_w, rounds, max_strips, thick_count);
            }
            MergeMode::Weld1to1 { min_w, .. } => {
                self.run_weld_1to1(p, min_w);
            }
            MergeMode::Combined {
                weld_min_w,
                fanout_min_w,
                max_strips,
                ..
            } => {
                // First weld 1:1 thin chains (zero extra strips), then pull back fanout-1
                // non-welded thin runs (or whole 1:1 chains) into thick strips.
                self.run_weld_1to1(p, weld_min_w);
                self.run_fanout1_after_weld(p, fanout_min_w, max_strips, thick_count);
            }
            MergeMode::UnsplitDense {
                min_w, max_strips, ..
            } => {
                self.run_unsplit_dense(p, min_w, max_strips, thick_count);
            }
        }

        // Materialize `strips` (sorted by `from`) and `kept` (sorted by `from`).
        self.materialize(p);
    }

    /// Neon #4: O(R + ns) zero-sort two-pointer fanout-1 discovery using per-byte cursors.
    fn run_fanout1(&mut self, p: u32, min_w: u32, rounds: u32, max_strips: usize, mut total_strips: usize) {
        let rlen = self.runs_buf.len();
        let cap = if max_strips == 0 { usize::MAX } else { max_strips };
        for _round in 0..rounds {
            // Build per-byte cursors into runs_buf (pointing to first run with from+width > first[c]).
            let mut cur = [0usize; 256];
            let mut j = 0usize;
            for c in 0..256 {
                let fc = self.first[c];
                while j < rlen && self.runs_buf[j].from + self.runs_buf[j].width <= fc {
                    j += 1;
                }
                cur[c] = j;
            }
            let mut newly_absorbed = 0usize;
            for idx in 0..rlen {
                if self.flags_buf[idx] != 0 {
                    continue;
                }
                if total_strips >= cap {
                    break;
                }
                let r = self.runs_buf[idx];
                if r.width < min_w {
                    continue;
                }
                if r.from <= p && p < r.from + r.width {
                    continue;
                }
                let a = usize::from(r.byte);
                let mut k = cur[a];
                while k < rlen && self.runs_buf[k].from + self.runs_buf[k].width <= r.to {
                    k += 1;
                }
                cur[a] = k;
                if k < rlen {
                    let target = self.runs_buf[k];
                    if (self.flags_buf[k] & (FLAG_THICK | FLAG_ABSORBED)) != 0
                        && target.from <= r.to
                        && r.to + r.width <= target.from + target.width
                    {
                        self.flags_buf[idx] = FLAG_ABSORBED;
                        self.absorbed_runs += 1;
                        self.absorbed_rows += r.width as usize;
                        total_strips += 1;
                        newly_absorbed += 1;
                    }
                }
            }
            if newly_absorbed == 0 {
                break;
            }
        }
    }

    /// Carbon #3: O(R) zero-sort exact 1:1 thin-run welding.
    /// Finds thin runs i (flags == 0, w >= min_w) whose LF image I_i == D_j for a thin run j
    /// (flags == 0, j != i, p not in D_j). Marks D_j as FLAG_WELDED_OUT and records succ_buf[i] = j.
    fn run_weld_1to1(&mut self, p: u32, min_w: u32) {
        let rlen = self.runs_buf.len();
        self.succ_buf.clear();
        self.succ_buf.resize(rlen, NONE_RUN);
        self.welded_buf.clear();
        self.welded_buf.resize(rlen, 0);

        let mut cur = [0usize; 256];
        let mut j = 0usize;
        for c in 0..256 {
            let fc = self.first[c];
            while j < rlen && self.runs_buf[j].from + self.runs_buf[j].width <= fc {
                j += 1;
            }
            cur[c] = j;
        }

        for i in 0..rlen {
            if self.flags_buf[i] != 0 {
                continue;
            }
            let r = self.runs_buf[i];
            if r.width < min_w {
                continue;
            }
            let a = usize::from(r.byte);
            let mut k = cur[a];
            while k < rlen && self.runs_buf[k].from < r.to {
                k += 1;
            }
            cur[a] = k;
            if k < rlen && k != i && self.flags_buf[k] == 0 {
                let target = self.runs_buf[k];
                if target.from == r.to
                    && target.width == r.width
                    && !(target.from <= p && p < target.from + target.width)
                {
                    self.succ_buf[i] = k as u32;
                    self.welded_buf[k] = 1; // D_k has an incoming 1:1 weld from i
                }
            }
        }

        // Break any closed cycles in succ_buf (if every node in a cycle has welded_buf == 1,
        // pick the lowest-index node in the cycle and clear its incoming weld so it stays retained).
        // State: 0 = unvisited, 1 = visiting, 2 = done.
        // We reuse welded_buf's high bits for visit state (bit 0 = is_welded, bits 1..3 = visit).
        for start in 0..rlen {
            if self.succ_buf[start] == NONE_RUN || (self.welded_buf[start] & 6) != 0 {
                continue;
            }
            // Walk forward until hitting NONE_RUN or visited.
            let mut u = start;
            while u != NONE_RUN as usize && (self.welded_buf[u] & 6) == 0 {
                self.welded_buf[u] |= 2; // visiting
                let nxt = self.succ_buf[u];
                if nxt == NONE_RUN {
                    break;
                }
                let v = nxt as usize;
                if (self.welded_buf[v] & 6) == 2 {
                    // Found a cycle! Break edge u -> v so v becomes a chain root (not welded out).
                    self.succ_buf[u] = NONE_RUN;
                    self.welded_buf[v] &= !1;
                    break;
                }
                u = v;
            }
            // Mark path done.
            let mut w = start;
            while w != NONE_RUN as usize && (self.welded_buf[w] & 6) == 2 {
                self.welded_buf[w] = (self.welded_buf[w] & 1) | 4;
                let nxt = self.succ_buf[w];
                if nxt == NONE_RUN {
                    break;
                }
                w = nxt as usize;
            }
        }

        for idx in 0..rlen {
            if (self.welded_buf[idx] & 1) != 0 {
                self.flags_buf[idx] = FLAG_WELDED_OUT;
                self.welded_runs += 1;
                self.welded_rows += self.runs_buf[idx].width as usize;
            }
        }
    }

    /// After 1:1 welding, absorb non-welded thin runs (not part of any 1:1 chain) whose LF image
    /// lands wholly inside a single thick strip.
    fn run_fanout1_after_weld(&mut self, p: u32, min_w: u32, max_strips: usize, mut total_strips: usize) {
        let rlen = self.runs_buf.len();
        let cap = if max_strips == 0 { usize::MAX } else { max_strips };
        let mut cur = [0usize; 256];
        let mut j = 0usize;
        for c in 0..256 {
            let fc = self.first[c];
            while j < rlen && self.runs_buf[j].from + self.runs_buf[j].width <= fc {
                j += 1;
            }
            cur[c] = j;
        }
        for idx in 0..rlen {
            // Only absorb standalone thin runs (not thick, not welded out, not a 1:1 chain root).
            if self.flags_buf[idx] != 0 || self.succ_buf[idx] != NONE_RUN {
                continue;
            }
            if total_strips >= cap {
                break;
            }
            let r = self.runs_buf[idx];
            if r.width < min_w || (r.from <= p && p < r.from + r.width) {
                continue;
            }
            let a = usize::from(r.byte);
            let mut k = cur[a];
            while k < rlen && self.runs_buf[k].from + self.runs_buf[k].width <= r.to {
                k += 1;
            }
            cur[a] = k;
            if k < rlen {
                let target = self.runs_buf[k];
                if (self.flags_buf[k] & FLAG_THICK) != 0
                    && target.from <= r.to
                    && r.to + r.width <= target.from + target.width
                {
                    self.flags_buf[idx] = FLAG_ABSORBED;
                    self.absorbed_runs += 1;
                    self.absorbed_rows += r.width as usize;
                    total_strips += 1;
                }
            }
        }
    }

    /// Carbon #3/#4: On dense blocks, absorb any run with w >= min_w (not containing p)
    /// whose LF image falls wholly inside ANY single maximal run (zero split).
    fn run_unsplit_dense(&mut self, p: u32, min_w: u32, max_strips: usize, mut total_strips: usize) {
        let rlen = self.runs_buf.len();
        let cap = if max_strips == 0 { usize::MAX } else { max_strips };
        let mut cur = [0usize; 256];
        let mut j = 0usize;
        for c in 0..256 {
            let fc = self.first[c];
            while j < rlen && self.runs_buf[j].from + self.runs_buf[j].width <= fc {
                j += 1;
            }
            cur[c] = j;
        }
        for idx in 0..rlen {
            if self.flags_buf[idx] != 0 {
                continue;
            }
            if total_strips >= cap {
                break;
            }
            let r = self.runs_buf[idx];
            if r.width < min_w || (r.from <= p && p < r.from + r.width) {
                continue;
            }
            let a = usize::from(r.byte);
            let mut k = cur[a];
            while k < rlen && self.runs_buf[k].from + self.runs_buf[k].width <= r.to {
                k += 1;
            }
            cur[a] = k;
            if k < rlen {
                let target = self.runs_buf[k];
                if target.from <= r.to && r.to + r.width <= target.from + target.width {
                    self.flags_buf[idx] = FLAG_ABSORBED;
                    self.absorbed_runs += 1;
                    self.absorbed_rows += r.width as usize;
                    total_strips += 1;
                }
            }
        }
    }

    fn materialize(&mut self, p: u32) {
        let rlen = self.runs_buf.len();
        let has_weld = self.welded_runs > 0;

        // First compute thin_m0[256] (non-strip counts per byte) and z0 for every non-strip run.
        let mut thin_m0 = [0u32; 256];
        for idx in 0..rlen {
            if (self.flags_buf[idx] & (FLAG_THICK | FLAG_ABSORBED)) == 0 {
                let r = self.runs_buf[idx];
                thin_m0[usize::from(r.byte)] += r.width;
            }
        }
        self.thin_m0 = thin_m0;
        let mut stream_m0 = starts(thin_m0);
        let m0: u32 = thin_m0.iter().sum();
        self.m0 = m0;

        if has_weld {
            self.z0_buf.clear();
            self.z0_buf.resize(rlen, 0);
            for idx in 0..rlen {
                if (self.flags_buf[idx] & (FLAG_THICK | FLAG_ABSORBED)) == 0 {
                    let r = self.runs_buf[idx];
                    let a = usize::from(r.byte);
                    self.z0_buf[idx] = stream_m0[a];
                    stream_m0[a] += r.width;
                }
            }
        }

        let mut m = 0u32;
        let mut j0 = 0u32;
        let mut mark = u32::MAX;
        let mut mark_byte = 0u8;
        let mut chain_bytes = Vec::new();

        for idx in 0..rlen {
            let fl = self.flags_buf[idx];
            let r = self.runs_buf[idx];
            if (fl & (FLAG_THICK | FLAG_ABSORBED)) != 0 {
                self.strips.push(StripSpec {
                    from: r.from,
                    to: r.to,
                    width: r.width,
                    byte: r.byte,
                    word_off: 0,
                    word_len: 1,
                });
            } else if (fl & FLAG_WELDED_OUT) != 0 {
                // Eliminated by 1:1 weld; still advances j0 in R_0 = [0, n) \ D_T.
                j0 += r.width;
            } else {
                // Retained run (either standalone or 1:1 chain root r_0).
                if r.from <= p && p < r.from + r.width {
                    mark = m + (p - r.from);
                    mark_byte = r.byte;
                }
                if has_weld && self.succ_buf[idx] != NONE_RUN {
                    // Follow 1:1 chain r_0 -> r_1 -> ... -> r_L.
                    // In Psi (forward) order, entering I_{r_L} spells [byte(r_L), ..., byte(r_1), byte(r_0)]
                    // and exits to D_{r_0} (`r.from`).
                    chain_bytes.clear();
                    let mut u = idx;
                    chain_bytes.push(self.runs_buf[u].byte);
                    while self.succ_buf[u] != NONE_RUN {
                        u = self.succ_buf[u] as usize;
                        chain_bytes.push(self.runs_buf[u].byte);
                    }
                    let tail = self.runs_buf[u];
                    let z0 = self.z0_buf[u];
                    // Reverse so word is in forward Psi order: [byte(r_L), ..., byte(r_0)].
                    chain_bytes.reverse();
                    let word_off = self.weld_bytes.len() as u32;
                    let word_len = chain_bytes.len() as u32;
                    self.weld_bytes.extend_from_slice(&chain_bytes);
                    self.kept.push(KeptRun {
                        from: r.from,
                        to: tail.to,
                        width: r.width,
                        j0,
                        z0,
                        byte: tail.byte,
                        word_off,
                        word_len,
                    });
                } else {
                    let z0 = if has_weld {
                        self.z0_buf[idx]
                    } else {
                        let a = usize::from(r.byte);
                        let z = stream_m0[a];
                        stream_m0[a] += r.width;
                        z
                    };
                    self.kept.push(KeptRun {
                        from: r.from,
                        to: r.to,
                        width: r.width,
                        j0,
                        z0,
                        byte: r.byte,
                        word_off: 0,
                        word_len: 1,
                    });
                }
                m += r.width;
                j0 += r.width;
            }
        }
        assert!(mark != u32::MAX, "marked row p={p} not found in retained set");
        debug_assert_eq!(j0, m0);
        self.m = m;
        self.mark = mark;
        self.mark_byte = mark_byte;
    }
}
