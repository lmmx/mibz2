//! Diagonal-run quartet, output-extent, and sparse RLE1 count-site acquisition directly
//! from already-paid MTF `Runs` (`records: &[u16]`, `counts: &[u32; 256]`), without
//! materialising dense `L`, building a 15M-run index, or holding a dense Ψ table.
//!
//! Mathematical basis:
//! Let `C[a]` be the start of byte `a`'s F-bucket (`first[a]`) and `f_a(s) = C[a] + rank_a(L[0..s))`.
//! Then `I(a) = [C[a], C[a+1])`, and every subsequent interval `I(aa)`, `I(aaa)`, `I(aaaa)`
//! lies strictly inside `F[a] = [C[a], C[a+1])`. Consequently:
//! 1. Computing `I(aa)`, `I(aaa)`, `I(aaaa)` for all 256 bytes consults *only* diagonal runs
//!    (`L[r] == F[r]`).
//! 2. Stepping forward `q -> r1 = Ψ(q) -> r2 = Ψ(r1) -> r3 = Ψ(r2)` from every `q in I(aaaa)`
//!    stays *strictly* inside `F[a]` and uses *only* diagonal runs.
//! 3. Only `r4 = Ψ(r3)` (and `r5 = Ψ(r4)` for accepted counts) leave the diagonal; these are
//!    resolved in at most two active-alphabet bitmask scans over the L2-hot `records: &[u16]`
//!    slice, and *only* on blocks where `I(aaaa)` is non-empty.

#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, Default)]
pub struct DiagRun {
    /// First L-row of this diagonal run (lies inside `[first[a], first[a+1])`).
    pub start: u32,
    /// Number of rows in this diagonal run.
    pub len: u32,
    /// Exact global `rank_a(L[0..start))` before this run.
    pub before: u32,
}

#[derive(Clone, Copy, Debug)]
struct ActiveQuartet {
    sym: u8,
    lo4: u32,
    hi4: u32,
}

#[derive(Clone, Copy, Debug)]
struct Target {
    rank: u32,
    idx: u32,
}

#[derive(Clone, Copy, Debug)]
struct Candidate {
    x: u32,
    r1: u32,
    r2: u32,
    r3: u32,
    r4: u32,
    count_val: u8,
    is_eof_truncated: bool,
}

/// Reusable scratch buffers across blocks (zero per-block heap growth in steady state).
pub struct DiagScratch {
    diag_runs: [Vec<DiagRun>; 256],
    base_rank: [u32; 256],
    active: Vec<ActiveQuartet>,
    targets: [Vec<Target>; 256],
    candidates: Vec<Candidate>,
    next_link: Vec<u32>,
    link_dist: Vec<u8>,
    incoming: Vec<bool>,
    accepted_r4: Vec<(u32, u8)>,
}

impl Default for DiagScratch {
    fn default() -> Self {
        Self {
            diag_runs: std::array::from_fn(|_| Vec::new()),
            base_rank: [0; 256],
            active: Vec::new(),
            targets: std::array::from_fn(|_| Vec::new()),
            candidates: Vec::new(),
            next_link: Vec::new(),
            link_dist: Vec::new(),
            incoming: Vec::new(),
            accepted_r4: Vec::new(),
        }
    }
}

/// Result of diagonal-run sparse-count acquisition on one block.
#[derive(Clone, Debug, Default)]
pub struct DiagAcquire {
    /// Total number of merged diagonal runs (`L == F`) recorded in Pass A.
    pub diag_runs_total: usize,
    /// Number of distinct bytes `a` with `I(aaaa) != empty`.
    pub active_quartet_bytes: usize,
    /// Total cyclic occurrences of `a^4` across all `a`.
    pub cyclic_quartets: usize,
    /// Physical candidates (not crossing `orig_ptr` in their 4-byte prefix).
    pub physical_candidates: usize,
    /// Overlap links (`aaaaa` / `aaaabbbb`) detected between candidates.
    pub overlap_links: usize,
    /// True if a short cyclic overlap or non-primitive self-loop was detected (caller falls back).
    pub periodic_fallback: bool,
    /// Exact post-RLE1 decoded length, or `None` if a valid accepted quartet lacks its count byte at EOF.
    pub exact_extent: Option<usize>,
    /// Accepted `(r5, count_val)` pairs sorted ascending by `r5` (`L`-row of count byte),
    /// populated when `need_r5 == true`.
    pub count_rows: Vec<(u32, u8)>,
    /// Number of accepted count sites.
    pub accepted_count_num: usize,
    /// Sum of accepted count values.
    pub accepted_count_sum: u64,
}

impl DiagScratch {
    #[inline]
    fn push_diag(&mut self, a: usize, start: u32, len: u32, before: u32) {
        let v = &mut self.diag_runs[a];
        if let Some(last) = v.last_mut() {
            if last.start + last.len == start {
                last.len += len;
                return;
            }
        }
        v.push(DiagRun { start, len, before });
    }

    #[inline]
    fn rank_diag(&self, a: usize, y: u32) -> u32 {
        let runs = &self.diag_runs[a];
        if runs.is_empty() {
            return self.base_rank[a];
        }
        let i = runs.partition_point(|r| r.start < y);
        if i == 0 {
            return self.base_rank[a];
        }
        let r = runs[i - 1];
        r.before + r.len.min(y - r.start)
    }

    #[inline]
    fn select_diag(&self, a: usize, rank: u32) -> u32 {
        let runs = &self.diag_runs[a];
        let i = runs.partition_point(|r| r.before <= rank) - 1;
        let r = runs[i];
        r.start + (rank - r.before)
    }

    /// Reset diagonal scratch before a Pass-1-fused scan.
    pub fn reset_for_fused(&mut self) {
        for a in 0..256 {
            self.diag_runs[a].clear();
        }
        self.base_rank.fill(0);
        self.active.clear();
        self.candidates.clear();
        self.accepted_r4.clear();
    }

    #[inline(always)]
    pub fn set_base_rank(&mut self, a: usize, rank: u32) {
        self.base_rank[a] = rank;
    }

    #[inline(always)]
    pub fn push_diag_run(&mut self, a: usize, start: u32, len: u32, before: u32) {
        self.push_diag(a, start, len, before);
    }

    /// Run diagonal-run quartet & sparse-count acquisition directly from MTF `Runs`.
    /// When `need_r5` is false, stops after Pass C1 + overlap resolution with exact output extent
    /// (and `accepted_count_num` / `accepted_count_sum`), skipping the Pass C2 `r5` scan.
    pub fn acquire_from_runs(
        &mut self,
        records: &[u16],
        counts: &[u32; 256],
        n: u32,
        orig_ptr: u32,
        need_r5: bool,
    ) -> DiagAcquire {
        if n < 4 {
            return DiagAcquire {
                exact_extent: Some(n as usize),
                ..DiagAcquire::default()
            };
        }

        // Compute F-bucket starts `first[0..257]`
        let mut first = [0u32; 257];
        for a in 0..256 {
            first[a + 1] = first[a] + counts[a];
        }
        debug_assert_eq!(first[256], n);

        self.reset_for_fused();

        // Pass A: single sequential scan over `records`, storing ONLY diagonal runs (L == F).
        let mut cur_f = 0usize;
        while cur_f < 256 && first[cur_f + 1] == 0 {
            cur_f += 1;
        }
        let mut f_end = first[cur_f + 1];
        let mut pos = 0u32;
        let mut seen = [0u32; 256];
        self.base_rank[cur_f] = 0;

        for &rec in records {
            let a = (rec >> 8) as usize;
            let w = u32::from(rec & 0xFF);
            if pos + w <= f_end {
                if a == cur_f {
                    self.push_diag(a, pos, w, seen[a]);
                }
                seen[a] += w;
                pos += w;
                if pos == f_end && pos < n {
                    cur_f += 1;
                    while cur_f < 256 && first[cur_f + 1] == f_end {
                        cur_f += 1;
                    }
                    f_end = first[cur_f + 1];
                    self.base_rank[cur_f] = seen[cur_f];
                }
            } else {
                let mut rem = w;
                while rem > 0 {
                    let take = rem.min(f_end - pos);
                    if a == cur_f {
                        self.push_diag(a, pos, take, seen[a]);
                    }
                    seen[a] += take;
                    pos += take;
                    rem -= take;
                    if pos == f_end && pos < n {
                        cur_f += 1;
                        while cur_f < 256 && first[cur_f + 1] == f_end {
                            cur_f += 1;
                        }
                        f_end = first[cur_f + 1];
                        self.base_rank[cur_f] = seen[cur_f];
                    }
                }
            }
        }
        debug_assert_eq!(pos, n);

        self.finish_from_diag(records, &first, n, orig_ptr, need_r5)
    }

    /// Finish Pass B + Pass C1 (+ Pass C2 when `need_r5 == true`) assuming `diag_runs` and
    /// `base_rank` were already populated (e.g., fused inside Open's Pass 1).
    pub fn finish_from_diag(
        &mut self,
        records: &[u16],
        first: &[u32; 257],
        n: u32,
        orig_ptr: u32,
        need_r5: bool,
    ) -> DiagAcquire {
        let mut out = DiagAcquire::default();
        if n < 4 {
            out.exact_extent = Some(n as usize);
            return out;
        }
        let mut pos;

        // Pass B: exact I(aaaa) using ONLY diagonal runs.
        let mut diag_total = 0usize;
        let mut active_mask = [0u64; 4];
        for a in 0..256 {
            let runs = &self.diag_runs[a];
            if runs.is_empty() {
                continue;
            }
            diag_total += runs.len();
            let last = runs[runs.len() - 1];
            let lo2 = first[a] + self.base_rank[a];
            let hi2 = first[a] + last.before + last.len;
            if lo2 >= hi2 {
                continue;
            }
            let lo3 = first[a] + self.rank_diag(a, lo2);
            let hi3 = first[a] + self.rank_diag(a, hi2);
            if lo3 >= hi3 {
                continue;
            }
            let lo4 = first[a] + self.rank_diag(a, lo3);
            let hi4 = first[a] + self.rank_diag(a, hi3);
            if lo4 < hi4 {
                self.active.push(ActiveQuartet {
                    sym: a as u8,
                    lo4,
                    hi4,
                });
                active_mask[a >> 6] |= 1u64 << (a & 63);
            }
        }
        out.diag_runs_total = diag_total;
        out.active_quartet_bytes = self.active.len();

        // Early exit: zero quartets on this block!
        if self.active.is_empty() {
            out.exact_extent = Some(n as usize);
            return out;
        }

        // Pass C1a: diagonal Ψ^1, Ψ^2, Ψ^3 for every q in I(aaaa).
        for aq in &self.active {
            self.targets[aq.sym as usize].clear();
        }
        let mut cyclic = 0usize;
        for ai in 0..self.active.len() {
            let aq = self.active[ai];
            let a = aq.sym as usize;
            let fa = first[a];
            cyclic += (aq.hi4 - aq.lo4) as usize;
            for x in aq.lo4..aq.hi4 {
                let r1 = self.select_diag(a, x - fa);
                if r1 == orig_ptr {
                    continue;
                }
                let r2 = self.select_diag(a, r1 - fa);
                if r2 == orig_ptr {
                    continue;
                }
                let r3 = self.select_diag(a, r2 - fa);
                if r3 == orig_ptr {
                    continue;
                }
                // Detect trivial short-period self-loops (non-primitive block, period <= 3).
                if r1 == x || r2 == x || r3 == x {
                    out.periodic_fallback = true;
                    return out;
                }
                let cand_idx = self.candidates.len() as u32;
                self.candidates.push(Candidate {
                    x,
                    r1,
                    r2,
                    r3,
                    r4: 0,
                    count_val: 0,
                    is_eof_truncated: false,
                });
                self.targets[a].push(Target {
                    rank: r3 - fa,
                    idx: cand_idx,
                });
            }
        }
        out.cyclic_quartets = cyclic;
        out.physical_candidates = self.candidates.len();
        if self.candidates.is_empty() {
            out.exact_extent = Some(n as usize);
            return out;
        }

        // Pass C1b: targeted active-alphabet bitmask scan over `records` for r4 = Ψ(r3) & y = F[r4].
        // Note: within each active `a`, `targets[a]` is already sorted ascending by `rank`!
        let mut t_seen = [0u32; 256];
        let mut t_cur = [0usize; 256];
        let mut remaining = self.candidates.len();
        pos = 0;
        for &rec in records {
            let a = (rec >> 8) as usize;
            let w = u32::from(rec & 0xFF);
            if (active_mask[a >> 6] >> (a & 63)) & 1 != 0 {
                let prev = t_seen[a];
                let next = prev + w;
                t_seen[a] = next;
                let cur = &mut t_cur[a];
                let list = &self.targets[a];
                while *cur < list.len() && list[*cur].rank < next {
                    let t = list[*cur];
                    let r4 = pos + (t.rank - prev);
                    let cand = &mut self.candidates[t.idx as usize];
                    cand.r4 = r4;
                    if r4 == orig_ptr {
                        cand.is_eof_truncated = true;
                    } else {
                        let y = first.partition_point(|&f| f <= r4) as u8 - 1;
                        cand.count_val = y;
                    }
                    *cur += 1;
                    remaining -= 1;
                }
                if remaining == 0 {
                    break;
                }
            }
            pos += w;
        }
        debug_assert_eq!(remaining, 0);

        // Pass C1.5: check for any overlap (`aaaaa` / `aaaabbbb`) or EOF-truncated quartet.
        // Fast check: test if any candidate has r1, r2, r3, or r4 inside any active I(bbbb),
        // or has is_eof_truncated.
        let mut has_hazard = false;
        for c in &self.candidates {
            if c.is_eof_truncated || c.r4 == c.x {
                has_hazard = true;
                break;
            }
            if Self::in_any_quartet(&self.active, c.r1)
                || Self::in_any_quartet(&self.active, c.r2)
                || Self::in_any_quartet(&self.active, c.r3)
                || Self::in_any_quartet(&self.active, c.r4)
            {
                has_hazard = true;
                break;
            }
        }

        if !has_hazard {
            // Fast path (100% of Wikidata blocks): every physical candidate is independent & accepted!
            let mut sum = 0u64;
            let mut count_num = 0usize;
            for c in &self.candidates {
                sum += u64::from(c.count_val);
                count_num += 1;
                if need_r5 {
                    self.accepted_r4.push((c.r4, c.count_val));
                }
            }
            out.accepted_count_num = count_num;
            out.accepted_count_sum = sum;
            let extent = (n as i64) - (count_num as i64) + (sum as i64);
            out.exact_extent = Some(extent as usize);
        } else {
            // General exact overlap-chain resolution (handles `aaaaa`, `aaaabbbb`, EOF-truncation).
            // Note: `self.candidates` is ALREADY sorted strictly ascending by `x`!
            let q = self.candidates.len();
            self.next_link.clear();
            self.next_link.resize(q, u32::MAX);
            self.link_dist.clear();
            self.link_dist.resize(q, 0);
            self.incoming.clear();
            self.incoming.resize(q, false);

            let mut links = 0usize;
            for i in 0..q {
                let c = self.candidates[i];
                if c.r4 == c.x {
                    out.periodic_fallback = true;
                    return out;
                }
                let steps = [c.r1, c.r2, c.r3, c.r4];
                for (k, &row) in steps.iter().enumerate() {
                    if row == orig_ptr {
                        break;
                    }
                    if let Ok(j) = self.candidates.binary_search_by_key(&row, |cand| cand.x) {
                        if self.incoming[j] {
                            out.periodic_fallback = true;
                            return out;
                        }
                        self.incoming[j] = true;
                        self.next_link[i] = j as u32;
                        self.link_dist[i] = (k + 1) as u8;
                        links += 1;
                        break;
                    }
                }
            }
            out.overlap_links = links;

            let mut processed = 0usize;
            let mut sum = 0u64;
            let mut count_num = 0usize;
            for start in 0..q {
                if self.incoming[start] {
                    continue;
                }
                let mut cooldown = 0u8;
                let mut cur = start as u32;
                while cur != u32::MAX {
                    let idx = cur as usize;
                    processed += 1;
                    let c = self.candidates[idx];
                    if cooldown == 0 {
                        if c.is_eof_truncated {
                            // Valid accepted quartet at n-4 with no count byte -> malformed EOF!
                            out.exact_extent = None;
                            return out;
                        }
                        sum += u64::from(c.count_val);
                        count_num += 1;
                        if need_r5 {
                            self.accepted_r4.push((c.r4, c.count_val));
                        }
                        cooldown = 5;
                    }
                    let d = self.link_dist[idx];
                    cooldown = cooldown.saturating_sub(d);
                    cur = self.next_link[idx];
                }
            }
            if processed != q {
                // Disjoint cycle among candidates (non-primitive periodic block).
                out.periodic_fallback = true;
                return out;
            }
            out.accepted_count_num = count_num;
            out.accepted_count_sum = sum;
            let extent = (n as i64) - (count_num as i64) + (sum as i64);
            out.exact_extent = Some(extent as usize);
        }

        if !need_r5 || self.accepted_r4.is_empty() {
            return out;
        }

        // Pass C2: targeted active-mask scan over `records` for r5 = Ψ(r4) of accepted counts ONLY.
        let mut y_mask = [0u64; 4];
        for &(_, y) in &self.accepted_r4 {
            let yi = y as usize;
            if (y_mask[yi >> 6] >> (yi & 63)) & 1 == 0 {
                self.targets[yi].clear();
                y_mask[yi >> 6] |= 1u64 << (yi & 63);
            }
        }
        for (idx, &(r4, y)) in self.accepted_r4.iter().enumerate() {
            let yi = y as usize;
            self.targets[yi].push(Target {
                rank: r4 - first[yi],
                idx: idx as u32,
            });
        }
        for yi in 0..256 {
            if (y_mask[yi >> 6] >> (yi & 63)) & 1 != 0 && self.targets[yi].len() > 1 {
                self.targets[yi].sort_unstable_by_key(|t| t.rank);
            }
        }

        let mut count_rows = Vec::with_capacity(self.accepted_r4.len());
        let mut y_seen = [0u32; 256];
        let mut y_cur = [0usize; 256];
        let mut rem_y = self.accepted_r4.len();
        pos = 0;
        for &rec in records {
            let a = (rec >> 8) as usize;
            let w = u32::from(rec & 0xFF);
            if (y_mask[a >> 6] >> (a & 63)) & 1 != 0 {
                let prev = y_seen[a];
                let next = prev + w;
                y_seen[a] = next;
                let cur = &mut y_cur[a];
                let list = &self.targets[a];
                while *cur < list.len() && list[*cur].rank < next {
                    let t = list[*cur];
                    let r5 = pos + (t.rank - prev);
                    count_rows.push((r5, a as u8));
                    *cur += 1;
                    rem_y -= 1;
                }
                if rem_y == 0 {
                    break;
                }
            }
            pos += w;
        }
        debug_assert_eq!(rem_y, 0);
        // Note: `count_rows` is ALREADY emitted in strictly increasing `r5` order because `pos` ascends
        // and within any run `t.rank` ascends! Verify/sort cheaply just in case.
        debug_assert!(count_rows.windows(2).all(|w| w[0].0 < w[1].0));
        out.count_rows = count_rows;
        out
    }

    #[inline]
    fn in_any_quartet(active: &[ActiveQuartet], row: u32) -> bool {
        // `active` typically has 1..5 entries; linear scan beats binary search.
        for aq in active {
            if row >= aq.lo4 && row < aq.hi4 {
                return true;
            }
        }
        false
    }
}

/// Convert a raw last column `L` into `Runs`-format `u16` records (`(byte << 8) | len`, capped at 127)
/// and byte counts. Used for exhaustive small-word and standalone verification.
pub fn records_from_column(last: &[u8]) -> (Vec<u16>, [u32; 256]) {
    let mut recs = Vec::new();
    let mut counts = [0u32; 256];
    let mut i = 0;
    while i < last.len() {
        let b = last[i];
        let mut w = 1u32;
        while i + (w as usize) < last.len() && last[i + (w as usize)] == b && w < 127 {
            w += 1;
        }
        recs.push((u16::from(b) << 8) | (w as u16));
        counts[b as usize] += w;
        i += w as usize;
    }
    (recs, counts)
}
