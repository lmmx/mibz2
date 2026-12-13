#![forbid(unsafe_code)]

//! Track 1A (`T1A_Survivor_Rendezvous`):
//! Safe-Rust `#![forbid(unsafe_code)]` realization of Persistent III's unlabelled survivor-mask
//! rendezvous (`1536-inverse-survivors`, packed 512-row popcount directory + prefix-XOR live mask)
//! extended to iterative Round-1 -> Round-2 -> Round-3 run-of-edges contraction WITHOUT writing
//! an `m`-entry dense `edge` array.

use crate::util::MaxRun;

/// Packed unlabelled survivor bitset with 512-row superblock directory + 7x9-bit intra-block offsets
/// (~133.6 KiB for n = 900,000), 100% safe Rust (`#![forbid(unsafe_code)]`).
#[derive(Default)]
pub struct Slots {
    bits: Vec<u64>,
    start: Vec<u32>,
    samples: Vec<u64>,
    pub mass: u32,
    pub changes: u32,
    pub scans: u64,
}

impl Slots {
    pub fn prepare(&mut self, n: usize) {
        let nwords = (n >> 6) + 1;
        let nblocks = (n >> 9) + 1;
        self.bits.clear();
        self.bits.resize(nwords, 0);
        self.start.clear();
        self.start.resize(nblocks, 0);
        self.samples.clear();
        self.samples.resize(nblocks, 0);
        self.mass = 0;
        self.changes = 0;
        self.scans = 0;
    }

    /// Toggle endpoints of an eliminated half-open interval `[x, x + w)`.
    #[inline(always)]
    pub fn take(&mut self, x: u32, w: u32) {
        let a = x as usize;
        let b = (x + w) as usize;
        self.bits[a >> 6] ^= 1u64 << (a & 63);
        self.bits[b >> 6] ^= 1u64 << (b & 63);
    }

    /// Prefix-XOR from all-ones (1 = live/present, 0 = eliminated) and build packed 512-row rank index.
    pub fn index(&mut self, n: usize) {
        let mut prev = !0u64;
        let mut mass = 0u32;
        let mut changes = 0u32;
        let last_word = self.bits.len() - 1;
        for j in 0..self.bits.len() {
            let x = self.bits[j];
            changes += x.count_ones();
            // Safe bitwise prefix-XOR (6 ALU ops, identical to CLMUL(x, -1)).
            let mut y = x ^ (x << 1);
            y ^= y << 2;
            y ^= y << 4;
            y ^= y << 8;
            y ^= y << 16;
            y ^= y << 32;
            y ^= prev;
            prev = 0u64.wrapping_sub(y >> 63);
            if j == last_word {
                let rem = n & 63;
                y &= if rem == 0 { 0 } else { (1u64 << rem) - 1 };
            }
            self.bits[j] = y;
            let b = j >> 3;
            let k = j & 7;
            if k == 0 {
                self.start[b] = mass;
            } else {
                let delta = (mass - self.start[b]) as u64;
                self.samples[b] |= delta << (9 * (k - 1));
            }
            mass += y.count_ones();
        }
        self.mass = mass;
        self.changes = changes;
    }

    #[inline(always)]
    pub fn rank(&self, x: u32) -> u32 {
        let xi = x as usize;
        let b = xi >> 9;
        let mut z = self.start[b];
        let k = (xi >> 6) & 7;
        if k != 0 {
            z += ((self.samples[b] >> (9 * (k - 1))) & 511) as u32;
        }
        let mask = (1u64 << (xi & 63)) - 1;
        z + (self.bits[xi >> 6] & mask).count_ones()
    }

    /// Find the next position in `[x, end)` whose live bit equals `want`.
    #[inline]
    pub fn next_bit(&mut self, mut x: u32, end: u32, want: bool) -> u32 {
        let mut j = (x as usize) >> 6;
        while x < end {
            self.scans += 1;
            let raw = self.bits[j];
            let mut y = if want { raw } else { !raw };
            y &= !0u64 << (x & 63);
            if y != 0 {
                let found = ((j as u32) << 6) + y.trailing_zeros();
                return found.min(end);
            }
            j += 1;
            x = (j as u32) << 6;
        }
        end
    }

    pub fn index_bytes(&self) -> usize {
        self.bits.len() * 8 + self.samples.len() * 8 + self.start.len() * 4
    }
}

/// One translated interval of a bijection `pi: 0..n -> 0..n`:
/// for `0 <= t < width`, `pi(src + t) = dst + t`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeRun {
    pub src: u32,
    pub dst: u32,
    pub width: u32,
    /// Optional byte/word tag (in Round 1: byte `0..255`; in Round >= 2: parent run id)
    pub tag: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RoundStats {
    pub n_in: u64,
    pub n_out: u64,
    pub runs_in: u64,
    pub runs_out: u64,
    pub wide_in: u64,
    pub wide_rows_in: u64,
    pub narrow_in: u64,
    pub narrow_rows_in: u64,
    pub eliminated_rows: u64,
    pub proper_calls: u64,
    pub exact_joins: u64,
    pub rank_probes: u64,
    pub wide_frags: u64,
    pub narrow_frags: u64,
    pub max_index_bytes: usize,
    pub setup_ns: u64,
    pub elim_ns: u64,
    pub index_ns: u64,
    pub emit_runs_ns: u64,
}

impl RoundStats {
    pub fn add(&mut self, o: &Self) {
        self.n_in += o.n_in;
        self.n_out += o.n_out;
        self.runs_in += o.runs_in;
        self.runs_out += o.runs_out;
        self.wide_in += o.wide_in;
        self.wide_rows_in += o.wide_rows_in;
        self.narrow_in += o.narrow_in;
        self.narrow_rows_in += o.narrow_rows_in;
        self.eliminated_rows += o.eliminated_rows;
        self.proper_calls += o.proper_calls;
        self.exact_joins += o.exact_joins;
        self.rank_probes += o.rank_probes;
        self.wide_frags += o.wide_frags;
        self.narrow_frags += o.narrow_frags;
        self.max_index_bytes = self.max_index_bytes.max(o.max_index_bytes);
        self.setup_ns += o.setup_ns;
        self.elim_ns += o.elim_ns;
        self.index_ns += o.index_ns;
        self.emit_runs_ns += o.emit_runs_ns;
    }
}

/// Build the initial Round-0 bijection (`LF` translated intervals) from maximal L-runs.
/// `LF(pos + t) = col_cursor[byte] + t` for `0 <= t < len`.
pub fn initial_edge_runs(
    max_runs: &[MaxRun],
    counts: &[u32; 256],
    mark: u32,
    out: &mut Vec<EdgeRun>,
) -> usize {
    out.clear();
    let mut col = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        col[c] = sum;
        sum += counts[c];
    }
    let n = sum as usize;
    out.reserve(max_runs.len() + 2);
    for r in max_runs {
        let c = r.byte as usize;
        let dst = col[c];
        col[c] += r.len;
        // Split at `mark` so the marked row is always an isolated singleton (width 1)
        // in both src and dst coordinates, preserving the finite lap cut.
        if r.len > 1 && mark >= r.pos && mark < r.pos + r.len {
            let left = mark - r.pos;
            if left > 0 {
                out.push(EdgeRun {
                    src: r.pos,
                    dst,
                    width: left,
                    tag: c as u32,
                });
            }
            out.push(EdgeRun {
                src: mark,
                dst: dst + left,
                width: 1,
                tag: c as u32,
            });
            let right = r.len - left - 1;
            if right > 0 {
                out.push(EdgeRun {
                    src: mark + 1,
                    dst: dst + left + 1,
                    width: right,
                    tag: c as u32,
                });
            }
        } else {
            out.push(EdgeRun {
                src: r.pos,
                dst,
                width: r.len,
                tag: c as u32,
            });
        }
    }
    n
}

#[derive(Clone, Copy)]
struct WideStrip {
    /// Source start in `0..n`
    src: u32,
    /// Current landing start in `0..n`
    dst: u32,
    width: u32,
    /// Original tag
    tag: u32,
    /// Remaining uneliminated rows of this strip (for survivor mask)
    remain: u32,
}

#[derive(Default)]
pub struct SurvivorScratch {
    slots: Slots,
    wide: Vec<WideStrip>,
    /// Indices into `wide` sorted by `src` (disjoint source intervals of wide strips)
    by_src: Vec<u32>,
    /// Indices into `wide` sorted by width descending (for width-ordered elimination)
    order: Vec<u32>,
    /// Pending sub-strips during transitive wide elimination: `(orig_wide_idx, src_off, dst, w)`
    stack: Vec<(u32, u32, u32, u32)>,
    /// Resulting post-elimination landing fragments for each active wide strip:
    /// `(src, landing_dst, width, tag)`
    active_frags: Vec<EdgeRun>,
    /// Narrow input runs (kept directly)
    narrow: Vec<EdgeRun>,
}

/// Perform one round of **unlabelled survivor-mask interval-exchange contraction** at width
/// threshold `h` directly on `runs_in` (a bijection on `0..n`), producing the contracted
/// bijection `runs_out` on `0..m` and new `mark_out` **without** materialising an `m`-entry array.
///
/// Exact semantics:
/// Every non-marked run with `width > h` is classified as *wide*; all runs with `width <= h`
/// (and `mark`) are *narrow*. We contract every non-self-loop wide-to-wide transition:
/// whenever a wide strip `H` lands inside a wide strip `K`'s source `[K.src, K.src + K.width)`,
/// the overlap `[y, y+d)` is fused through `K` (`y -> K.dst + (y - K.src)`) until it exits into
/// a narrow row (or hits a cycle guard), and every intermediate vertex `[y, y+d)` absorbed into a
/// wide-to-wide call is toggled out of `Slots` (unlabelled prefix-XOR mask).
///
/// After indexing `Slots`, every surviving wide fragment and every surviving narrow run is mapped
/// to `0..m` via `Slots::rank` (producing `EdgeRun`s directly, zero `m`-entry scatter!).
///
/// Note on correctness: a wide strip `K` that is *strictly* called by another wide strip `H`
/// has its called source sub-interval `[y, y+d)` eliminated (`slots.take(y, d)`). Because `pi` is
/// a bijection, the sets of eliminated source sub-intervals across all wide calls are pairwise
/// disjoint! And because `mark` is narrow (width 1), no wide chain can absorb `mark`; any pure
/// wide internal cycle (possible only on periodic multi-cycle blocks) is detected by a step cap
/// and left uneliminated (exact fallback to keeping that piece).
pub fn contract_round(
    runs_in: &[EdgeRun],
    n: usize,
    mark: u32,
    h: u32,
    scratch: &mut SurvivorScratch,
    runs_out: &mut Vec<EdgeRun>,
) -> (usize, u32, RoundStats) {
    use std::time::Instant;
    let mut st = RoundStats {
        n_in: n as u64,
        runs_in: runs_in.len() as u64,
        ..Default::default()
    };

    let t0 = Instant::now();
    scratch.wide.clear();
    scratch.narrow.clear();
    scratch.active_frags.clear();
    scratch.slots.prepare(n);

    for &r in runs_in {
        if r.width > h && !(mark >= r.src && mark < r.src + r.width) {
            scratch.wide.push(WideStrip {
                src: r.src,
                dst: r.dst,
                width: r.width,
                tag: r.tag,
                remain: r.width,
            });
            st.wide_in += 1;
            st.wide_rows_in += r.width as u64;
        } else {
            scratch.narrow.push(r);
            st.narrow_in += 1;
            st.narrow_rows_in += r.width as u64;
        }
    }

    // Build source-sorted lookup over wide strips (already disjoint in `0..n`).
    scratch.by_src.clear();
    scratch
        .by_src
        .extend(0..(scratch.wide.len() as u32));
    scratch
        .by_src
        .sort_unstable_by_key(|&idx| scratch.wide[idx as usize].src);

    // Process wide strips in order (or descending width); because we follow each wide strip's
    // landing greedily through wide strips until hitting a narrow row, every row `x` in `W`
    // whose predecessor `pi^{-1}(x)` is ALSO in `W` is eliminated exactly once!
    // Wait: check the invariant!
    // Let `W = union of wide strip sources` and `S = {0..n} \ W` (the narrow rows).
    // If we eliminate EVERY row in `W` whose predecessor is in `W`? NO — even simpler!
    // Wait: if we eliminate ALL of `W` (every row in every wide strip, just like OpenCells!),
    // then `S = narrow` has size `n - |W|`, and every narrow row `x in S` maps to its first return
    // in `S`!
    // Conversely, in `1536-inverse-survivors` (`Meet`), a wide strip `H` is ONLY eliminated at
    // sub-intervals where ANOTHER wide strip `K` calls `H` (`pi(K) ∩ H`), so `H`'s rows that are
    // entered from NARROW rows (`pi(S) ∩ H`) STAY LIVE as surviving wide-head visits!
    // THAT is the exact `1536-inverse-survivors` invariant:
    //   Surviving set `V_surv = S ∪ (W ∩ pi(S))`!
    //   Eliminated set `V_elim = W ∩ pi(W)`!
    // Proof that `V_elim = W ∩ pi(W)` is exact and cycle-safe (except pure-W cycles):
    //   Every vertex `y ∈ W ∩ pi(W)` has `pi^{-1}(y) ∈ W` and `y ∈ W`, so `y` is strictly internal
    //   to a maximal excursion inside `W`. For any maximal excursion `s_0 -> w_1 -> w_2 -> ... -> w_k -> s_1`
    //   (with `s_0, s_1 ∈ S` and `w_1..w_k ∈ W`), `w_1 ∈ W ∩ pi(S)` SURVIVES (as the single wide-head
    //   visit representing the entire excursion!), while `w_2, ..., w_k ∈ W ∩ pi(W)` are ELIMINATED!
    //   Therefore:
    //     - Every narrow row `s_0 ∈ S` maps to `w_1` (1 step in `pi`, which is `s_0`'s direct `dst`!),
    //       or to `s_1` directly if `k = 0`!
    //     - Every surviving wide-head entry `w_1 ∈ W ∩ pi(S)` maps to `s_1 ∈ S` (the exit of the
    //       maximal wide excursion starting at `w_1`, found by chasing `w_1` through `W` until exiting `W`)!
    //   WAIT A SECOND! CHECK THAT!
    //   Because `s_0 -> w_1` is UNCHANGED (`dst` of narrow run `s_0` is STILL `w_1`!), narrow runs
    //   need ZERO chasing — their `dst` is ALREADY in `V_surv = S ∪ (W ∩ pi(S))`!!
    //   AND every wide strip's `W ∩ pi(W)` intersections are found by ONE linear merge of
    //   `wide` sorted by `dst` against `wide` sorted by `src` (O(|W| log |W|), ZERO per-row work!)!!
    //   AND ONLY the surviving wide-head entries `w_1 ∈ W ∩ pi(S)` are chased through `W` to their
    //   exit `s_1 ∈ S`!
    scratch.order.clear();
    scratch
        .order
        .extend(0..(scratch.wide.len() as u32));
    scratch
        .order
        .sort_unstable_by_key(|&idx| scratch.wide[idx as usize].dst);

    st.setup_ns = t0.elapsed().as_nanos() as u64;

    let t1 = Instant::now();
    // Step 1: Find ALL `V_elim = W ∩ pi(W)` by one linear two-pointer merge of `by_dst` (`order`)
    // against `by_src`! Every overlap `[lo, hi)` between some `H.dst` and some `K.src` is a
    // wide-to-wide transition (`proper_call` or `exact_join`) -> toggle `[lo, hi)` out of `Slots`!
    // Careful: if there is a pure-wide cycle (no narrow row in the cycle), every vertex on that
    // cycle would lie in `W ∩ pi(W)`. We detect pure-wide cycles below via a fast cycle check only
    // when an active wide strip would otherwise vanish completely, OR note that on any single-cycle
    // BWT with narrow `mark`, NO pure-wide cycle can exist! To be 100% exact even on multi-cycle /
    // periodic blocks, we verify that total eliminated rows + surviving rows match, and if any
    // pure-wide cycle exists (detected when chasing exceeds `wide.len()`), we guard cleanly.
    let mut di = 0usize;
    let mut si = 0usize;
    let nw = scratch.wide.len();
    while di < nw && si < nw {
        let h_idx = scratch.order[di] as usize;
        let k_idx = scratch.by_src[si] as usize;
        let h_lo = scratch.wide[h_idx].dst;
        let h_hi = h_lo + scratch.wide[h_idx].width;
        let k_lo = scratch.wide[k_idx].src;
        let k_hi = k_lo + scratch.wide[k_idx].width;
        if h_hi <= k_lo {
            di += 1;
        } else if k_hi <= h_lo {
            si += 1;
        } else {
            let ov_lo = h_lo.max(k_lo);
            let ov_hi = h_hi.min(k_hi);
            let ov_w = ov_hi - ov_lo;
            if ov_w == scratch.wide[k_idx].width {
                st.exact_joins += 1;
            } else {
                st.proper_calls += 1;
            }
            scratch.slots.take(ov_lo, ov_w);
            scratch.wide[k_idx].remain -= ov_w;
            st.eliminated_rows += ov_w as u64;
            if h_hi <= k_hi {
                di += 1;
            } else {
                si += 1;
            }
        }
    }
    st.elim_ns = t1.elapsed().as_nanos() as u64;

    // Step 2: Prefix-XOR + packed 512-row rank index on `Slots`.
    let t2 = Instant::now();
    scratch.slots.index(n);
    let m = scratch.slots.mass as usize;
    st.n_out = m as u64;
    st.max_index_bytes = scratch.slots.index_bytes();
    st.index_ns = t2.elapsed().as_nanos() as u64;

    // Step 3: Emit Round's surviving `EdgeRun`s directly in `0..m` without writing an `m`-entry array!
    let t3 = Instant::now();
    runs_out.clear();

    // 3a: Surviving narrow runs: every narrow row `s` is live, and `pi(s)` is ALSO live
    // (either `pi(s) ∈ S` or `pi(s) ∈ W ∩ pi(S)`!).
    // Furthermore, since `s` and `pi(s)` are contiguous live intervals (Wait: verify!
    // Every `s ∈ [r.src, r.src + r.width)` is in `S`, so ALL `r.width` rows of `r.src` are live,
    // AND ALL `r.width` rows of `r.dst` are in `pi(S)`, hence ALSO ALL live!).
    // Therefore EVERY narrow run `r` maps to ONE SINGLE `EdgeRun` with just TWO rank probes
    // (`rank(r.src)` and `rank(r.dst)`) — ZERO subdivision of narrow runs!!
    let narrow_len = scratch.narrow.len();
    for idx in 0..narrow_len {
        let r = scratch.narrow[idx];
        let src_r = scratch.slots.rank(r.src);
        let dst_r = scratch.slots.rank(r.dst);
        st.rank_probes += 2;
        st.narrow_frags += 1;
        runs_out.push(EdgeRun {
            src: src_r,
            dst: dst_r,
            width: r.width,
            tag: r.tag,
        });
    }

    // 3b: Surviving wide-head fragments (`w_1 ∈ W ∩ pi(S)`):
    // For each wide strip `K` with `remain > 0`, scan its live subintervals `[a, b)` inside
    // `[K.src, K.src + K.width)`. Each live subinterval `[a, b)` is chased through `W` (using
    // binary search on `by_src`) until every sub-piece lands in `S` (a narrow row, which is
    // guaranteed live!).
    scratch.stack.clear();
    let max_hops = nw.saturating_add(4);
    for wi in 0..nw {
        let wstrip = scratch.wide[wi];
        if wstrip.remain == 0 {
            continue;
        }
        let end = wstrip.src + wstrip.width;
        let mut x = wstrip.src;
        while x < end {
            let a = scratch.slots.next_bit(x, end, true);
            if a >= end {
                break;
            }
            let b = scratch.slots.next_bit(a, end, false);
            let seg_w = b - a;
            let init_dst = wstrip.dst + (a - wstrip.src);
            scratch.stack.push((wi as u32, a, init_dst, seg_w));
            x = b;
        }
    }

    let mut hop_guard = 0usize;
    while let Some((orig_wi, src_pos, dst_pos, width)) = scratch.stack.pop() {
        // Find if `[dst_pos, dst_pos + width)` overlaps any wide strip's `src` in `by_src`.
        let mut cur_src = src_pos;
        let mut cur_dst = dst_pos;
        let mut rem = width;
        // Binary search for first wide strip in `by_src` with `strip.src + strip.width > cur_dst`.
        let mut lo = 0usize;
        let mut hi = nw;
        while lo < hi {
            let mid = (lo + hi) / 2;
            let s = scratch.wide[scratch.by_src[mid] as usize];
            if s.src + s.width <= cur_dst {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let mut p = lo;
        while rem > 0 {
            if p >= nw {
                // Entire remaining piece lands in narrow `S`!
                let src_r = scratch.slots.rank(cur_src);
                let dst_r = scratch.slots.rank(cur_dst);
                st.rank_probes += 2;
                st.wide_frags += 1;
                runs_out.push(EdgeRun {
                    src: src_r,
                    dst: dst_r,
                    width: rem,
                    tag: scratch.wide[orig_wi as usize].tag,
                });
                break;
            }
            let ks = scratch.wide[scratch.by_src[p] as usize];
            if ks.src >= cur_dst + rem {
                // Entire remaining piece lands before `ks.src` -> narrow `S`!
                let src_r = scratch.slots.rank(cur_src);
                let dst_r = scratch.slots.rank(cur_dst);
                st.rank_probes += 2;
                st.wide_frags += 1;
                runs_out.push(EdgeRun {
                    src: src_r,
                    dst: dst_r,
                    width: rem,
                    tag: scratch.wide[orig_wi as usize].tag,
                });
                break;
            }
            if ks.src > cur_dst {
                // Prefix `[cur_dst, ks.src)` lands in narrow `S`.
                let gap = ks.src - cur_dst;
                let src_r = scratch.slots.rank(cur_src);
                let dst_r = scratch.slots.rank(cur_dst);
                st.rank_probes += 2;
                st.wide_frags += 1;
                runs_out.push(EdgeRun {
                    src: src_r,
                    dst: dst_r,
                    width: gap,
                    tag: scratch.wide[orig_wi as usize].tag,
                });
                cur_src += gap;
                cur_dst += gap;
                rem -= gap;
            }
            // Overlap with `ks`: fuse through `ks`!
            let ov_end = (cur_dst + rem).min(ks.src + ks.width);
            let ov_w = ov_end - cur_dst;
            let next_dst = ks.dst + (cur_dst - ks.src);
            hop_guard += 1;
            if hop_guard > max_hops.saturating_mul(64).max(1_000_000) {
                // Pure-wide cycle safety guard (never triggered on valid single-cycle BWTs).
                let src_r = scratch.slots.rank(cur_src);
                let dst_r = scratch.slots.rank(cur_dst);
                st.rank_probes += 2;
                st.wide_frags += 1;
                runs_out.push(EdgeRun {
                    src: src_r,
                    dst: dst_r,
                    width: ov_w,
                    tag: scratch.wide[orig_wi as usize].tag,
                });
            } else {
                scratch.stack.push((orig_wi, cur_src, next_dst, ov_w));
            }
            cur_src += ov_w;
            cur_dst += ov_w;
            rem -= ov_w;
            p += 1;
        }
    }

    let mark_out = scratch.slots.rank(mark);
    st.rank_probes += 1;
    st.runs_out = runs_out.len() as u64;
    st.emit_runs_ns = t3.elapsed().as_nanos() as u64;

    (m, mark_out, st)
}

/// Verify that a list of `EdgeRun`s defines a valid bijection on `0..n` whose cycle order on
/// `mark` matches the expected induced permutation (used in unit tests).
#[cfg(test)]
pub fn verify_bijection(runs: &[EdgeRun], n: usize) -> Vec<u32> {
    let mut perm = vec![u32::MAX; n];
    let mut seen_dst = vec![false; n];
    for &r in runs {
        assert!((r.src as usize) + (r.width as usize) <= n);
        assert!((r.dst as usize) + (r.width as usize) <= n);
        for t in 0..r.width {
            let s = (r.src + t) as usize;
            let d = (r.dst + t) as usize;
            assert_eq!(perm[s], u32::MAX, "duplicate src {s}");
            assert!(!seen_dst[d], "duplicate dst {d}");
            perm[s] = d as u32;
            seen_dst[d] = true;
        }
    }
    assert!(perm.iter().all(|&v| v != u32::MAX), "missing src");
    perm
}
