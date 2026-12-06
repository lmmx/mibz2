//! Stage 2 exact held-out operation-count census and floor dissection for
//! `permutation-constructor-golf--monochromatic-composed-jumps`.
//!
//! Usage:
//!   monochromatic-composed-jumps census WIKIDATA.bz2 OUT.tsv [--split heldout|train]
//!
//! Pure operation counts and exactness verification (no wall timing in Stage 2).
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod open_core;

use mibz2::bwt::{build, walk, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Write;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const NONE: u32 = u32::MAX;

// ---------------------------------------------------------------------------
// Corpus loading and Open admission (byte-identical to #2561 / #2578)
// ---------------------------------------------------------------------------

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

fn load_admitted(path: &str) -> (usize, Vec<(Vec<u8>, u32)>) {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        total += 1;
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            out.push((ll.clone(), p));
        }
        syms = b.syms;
    }
    (total, out)
}

// ---------------------------------------------------------------------------
// Core BWT structures (L-runs, F-bands, top_3gram, AnchorGeom)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct LRun {
    u: u32,
    len: u32,
    a: u32,
}

#[derive(Clone, Copy, Debug)]
struct FBand {
    a: u32,
    len: u32,
    u: u32,
}

struct BlockModel {
    n: u32,
    l_col: Vec<u8>,
    lf: Vec<u32>,
    l_runs: Vec<LRun>,
    l_run_of: Vec<u32>,
    f_bands: Vec<FBand>,
    f_band_of: Vec<u32>,
    l3: u32,
    r3: u32,
    orig_ptr: u32,
}

impl BlockModel {
    fn build(l: &[u8], orig_ptr: u32) -> Self {
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in l {
            counts[usize::from(b)] += 1;
        }
        let mut c_arr = [0u32; 257];
        for c in 0..256 {
            c_arr[c + 1] = c_arr[c] + counts[c];
        }
        let mut cur = [0u32; 256];
        cur.copy_from_slice(&c_arr[..256]);
        let mut lf = vec![0u32; n];
        for (i, &b) in l.iter().enumerate() {
            let j = cur[usize::from(b)];
            cur[usize::from(b)] = j + 1;
            lf[i] = j;
        }
        let mut fl = vec![0u32; n];
        let mut f_col = vec![0u8; n];
        for (i, &j) in lf.iter().enumerate() {
            fl[j as usize] = i as u32;
            f_col[j as usize] = l[i];
        }

        // Maximal equal-letter L-runs
        let mut l_runs = Vec::with_capacity(n / 8 + 16);
        let mut l_run_of = vec![0u32; n];
        let mut i = 0usize;
        while i < n {
            let c = l[i];
            let mut j = i + 1;
            while j < n && l[j] == c {
                j += 1;
            }
            let idx = l_runs.len() as u32;
            l_runs.push(LRun {
                u: i as u32,
                len: (j - i) as u32,
                a: lf[i],
            });
            for slot in &mut l_run_of[i..j] {
                *slot = idx;
            }
            i = j;
        }

        // F-bands sorted by a_m (stable bucket scatter matching w5)
        let mut f_bands: Vec<FBand> = l_runs
            .iter()
            .map(|r| FBand {
                a: r.a,
                len: r.len,
                u: r.u,
            })
            .collect();
        f_bands.sort_unstable_by_key(|b| b.a);
        let mut f_band_of = vec![0u32; n];
        for (m, b) in f_bands.iter().enumerate() {
            let m32 = m as u32;
            for slot in &mut f_band_of[b.a as usize..(b.a + b.len) as usize] {
                *slot = m32;
            }
        }

        // Exact top_3gram interval: longest I(c0 c1 c2), tie-broken by smallest lo
        let mut best_len = 0usize;
        let mut best_lo = 0usize;
        let mut pos = 0usize;
        while pos < n {
            let c0 = f_col[pos];
            let r1 = fl[pos] as usize;
            let c1 = f_col[r1];
            let r2 = fl[r1] as usize;
            let c2 = f_col[r2];
            let mut end = pos + 1;
            while end < n {
                if f_col[end] != c0 {
                    break;
                }
                let er1 = fl[end] as usize;
                if f_col[er1] != c1 {
                    break;
                }
                let er2 = fl[er1] as usize;
                if f_col[er2] != c2 {
                    break;
                }
                end += 1;
            }
            let len = end - pos;
            if len > best_len {
                best_len = len;
                best_lo = pos;
            }
            pos = end;
        }

        Self {
            n: n as u32,
            l_col: l.to_vec(),
            lf,
            l_runs,
            l_run_of,
            f_bands,
            f_band_of,
            l3: best_lo as u32,
            r3: (best_lo + best_len) as u32,
            orig_ptr,
        }
    }

    #[inline(always)]
    fn in_a(&self, row: u32) -> bool {
        (row >= self.l3 && row < self.r3) || row == self.orig_ptr
    }

    #[inline(always)]
    fn gap_in_a(&self, g: u32) -> bool {
        self.in_a(g) && self.in_a(g + 1)
    }

    #[inline(always)]
    fn gap_touch_a(&self, g: u32) -> bool {
        self.in_a(g) != self.in_a(g + 1)
    }

    /// True iff row interval [lo, hi) intersects A = [l3, r3) U {orig_ptr}.
    #[inline(always)]
    fn interval_hits_a(&self, lo: u32, hi: u32) -> bool {
        let hits_3 = lo < self.r3 && hi > self.l3;
        let hits_op = self.orig_ptr >= lo && self.orig_ptr < hi;
        hits_3 || hits_op
    }

    fn initial_seeds(&self) -> Vec<u32> {
        let mut seeds = Vec::with_capacity(self.l_runs.len() + 4);
        for run in &self.l_runs[1..] {
            seeds.push(run.u - 1);
        }
        // Add <= 4 touching cuts of A not already in seeds
        let mut cuts = [NONE; 4];
        let mut nc = 0usize;
        if self.l3 > 0 && self.gap_touch_a(self.l3 - 1) {
            cuts[nc] = self.l3 - 1;
            nc += 1;
        }
        if self.r3 < self.n && self.gap_touch_a(self.r3 - 1) {
            cuts[nc] = self.r3 - 1;
            nc += 1;
        }
        if self.orig_ptr > 0 && self.gap_touch_a(self.orig_ptr - 1) {
            cuts[nc] = self.orig_ptr - 1;
            nc += 1;
        }
        if self.orig_ptr + 1 < self.n && self.gap_touch_a(self.orig_ptr) {
            cuts[nc] = self.orig_ptr;
            nc += 1;
        }
        for &c in &cuts[..nc] {
            if seeds.binary_search(&c).is_err() {
                seeds.push(c);
            }
        }
        seeds.sort_unstable();
        seeds.dedup();
        seeds
    }
}

// ---------------------------------------------------------------------------
// Chase outcomes & exact comparison
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChaseStatus {
    Hit,
    Touch,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChaseOutcome {
    status: ChaseStatus,
    end_gap: u32,
    depth: u32,
}

// ---------------------------------------------------------------------------
// C1: Whole-band FL-unary contraction
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct FlJump {
    dest_band: u32, // NONE if not unary
    delta: i32,
    steps: u32,
    is_cycle: bool,
}

fn build_c1_fl_unary(bm: &BlockModel) -> (Vec<FlJump>, u64, u64) {
    let r = bm.f_bands.len();
    let mut fl_next = vec![NONE; r];
    let mut fl_unary_bands = 0u64;
    for (m, b) in bm.f_bands.iter().enumerate() {
        if b.len < 2 {
            continue;
        }
        if bm.interval_hits_a(b.u, b.u + b.len) {
            continue;
        }
        let m2 = bm.f_band_of[b.u as usize] as usize;
        let b2 = bm.f_bands[m2];
        if b.u >= b2.a && b.u + b.len <= b2.a + b2.len {
            debug_assert!(b.len <= b2.len);
            fl_next[m] = m2 as u32;
            fl_unary_bands += 1;
        }
    }

    let mut jumps = vec![
        FlJump {
            dest_band: NONE,
            delta: 0,
            steps: 0,
            is_cycle: false,
        };
        r
    ];
    let mut state = vec![0u8; r];
    let mut path = Vec::new();
    let mut max_chain = 0u64;

    for m0 in 0..r {
        if fl_next[m0] == NONE || state[m0] == 2 {
            continue;
        }
        path.clear();
        let mut cur = m0;
        while cur != NONE as usize && fl_next[cur] != NONE && state[cur] == 0 {
            state[cur] = 1;
            path.push(cur);
            cur = fl_next[cur] as usize;
        }
        if cur != NONE as usize && state[cur] == 1 {
            for &pm in &path {
                jumps[pm] = FlJump {
                    dest_band: NONE,
                    delta: 0,
                    steps: 0,
                    is_cycle: true,
                };
                state[pm] = 2;
            }
        } else {
            let (dest, mut d_acc, mut s_acc, is_cyc) =
                if cur != NONE as usize && state[cur] == 2 && jumps[cur].dest_band != NONE {
                    let jc = jumps[cur];
                    (jc.dest_band, jc.delta, jc.steps, jc.is_cycle)
                } else if cur != NONE as usize && state[cur] == 2 && jumps[cur].is_cycle {
                    (NONE, 0, 0, true)
                } else {
                    (cur as u32, 0i32, 0u32, false)
                };
            for &pm in path.iter().rev() {
                if is_cyc {
                    jumps[pm] = FlJump {
                        dest_band: NONE,
                        delta: 0,
                        steps: 0,
                        is_cycle: true,
                    };
                } else {
                    let b = bm.f_bands[pm];
                    d_acc += b.u as i32 - b.a as i32;
                    s_acc += 1;
                    if u64::from(s_acc) > max_chain {
                        max_chain = u64::from(s_acc);
                    }
                    jumps[pm] = FlJump {
                        dest_band: dest,
                        delta: d_acc,
                        steps: s_acc,
                        is_cycle: false,
                    };
                }
                state[pm] = 2;
            }
        }
    }

    (jumps, fl_unary_bands, max_chain)
}

// ---------------------------------------------------------------------------
// C3: Bounded-split K-piece FL contraction (K = 2, 4)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct GapPiece {
    /// Source gap interval [lo, hi) inside the original F-band
    lo: u32,
    hi: u32,
    /// Destination band when this piece stops (band index), or NONE if terminal/needs 1-step
    /// Here every piece represents `steps >= 1` pure FL translation `g -> g + delta` such that
    /// every intermediate gap was strictly inside a single F-band and disjoint from A, and the
    /// landing interval `[lo + delta, hi + delta)` lies strictly inside `dest_band` and disjoint from A.
    delta: i32,
    steps: u32,
    dest_band: u32,
}

struct C3Table {
    /// Per F-band m: slice range in `pieces` (empty if no composed jump beyond 1 step, or if width < 2)
    band_range: Vec<(u32, u32)>,
    pieces: Vec<GapPiece>,
    build_ops: u64,
}

fn build_c3_bounded_split(bm: &BlockModel, k_max: usize) -> C3Table {
    let r = bm.f_bands.len();
    // Initialize each width->=2 F-band with its single 1-step piece IF its image is disjoint from A
    // and overlaps <= k_max width->=2 F-band interior intervals!
    let mut cur_pieces: Vec<Vec<GapPiece>> = vec![Vec::new(); r];
    let mut build_ops = 0u64;

    // Helper: intersect an image gap interval [img_lo, img_hi) (disjoint from A) with F-band
    // interior gap intervals [a_m, a_m + len_m - 1). Returns surviving sub-pieces (src_lo, src_hi, m2)
    // or None if it hits A or exceeds budget.
    let split_image = |src_lo: u32,
                       src_hi: u32,
                       delta: i32,
                       steps: u32,
                       out: &mut Vec<GapPiece>,
                       limit: usize|
     -> bool {
        let img_lo = (src_lo as i32 + delta) as u32;
        let img_hi = (src_hi as i32 + delta) as u32;
        // Gaps [img_lo, img_hi) cover rows [img_lo, img_hi + 1).
        // Stop before hitting/touching A (any row in [img_lo, img_hi + 1) in A).
        if bm.interval_hits_a(img_lo, img_hi + 1) {
            return false;
        }
        let mut p = img_lo;
        while p < img_hi {
            let m2 = bm.f_band_of[p as usize];
            let b2 = bm.f_bands[m2 as usize];
            let b2_gap_end = b2.a + b2.len - 1; // exclusive end of interior gaps of b2
            if p < b2_gap_end {
                let seg_end = img_hi.min(b2_gap_end);
                if out.len() >= limit {
                    return false;
                }
                out.push(GapPiece {
                    lo: (p as i32 - delta) as u32,
                    hi: (seg_end as i32 - delta) as u32,
                    delta,
                    steps,
                    dest_band: m2,
                });
                p = seg_end;
            }
            // If p == b2_gap_end, gap p is an F-band cut (dead!) so skip it!
            if p == b2_gap_end {
                p += 1;
            }
        }
        true
    };

    let mut tmp = Vec::new();
    for (m, b) in bm.f_bands.iter().enumerate() {
        if b.len < 2 {
            continue;
        }
        build_ops += 1;
        tmp.clear();
        let src_lo = b.a;
        let src_hi = b.a + b.len - 1;
        let delta = b.u as i32 - b.a as i32;
        if split_image(src_lo, src_hi, delta, 1, &mut tmp, k_max) {
            cur_pieces[m].extend_from_slice(&tmp);
            build_ops += tmp.len() as u64;
        }
    }

    // Iterative doubling / composition rounds (up to 10 rounds, matching M2 squaring horizon)
    // Compose each band m's pieces through dest_band's pieces while total pieces for m <= k_max!
    let mut next_pieces: Vec<Vec<GapPiece>> = vec![Vec::new(); r];
    for _round in 0..10 {
        let mut improved = 0usize;
        for m in 0..r {
            if cur_pieces[m].is_empty() {
                next_pieces[m].clear();
                continue;
            }
            let mut composed = Vec::new();
            let mut ok = true;
            let mut did_advance = false;
            for &pc in &cur_pieces[m] {
                let dst = pc.dest_band as usize;
                let dst_pcs = &cur_pieces[dst];
                if dst_pcs.is_empty() {
                    // Destination band hits A or wasn't contracted: keep pc as-is
                    if composed.len() >= k_max {
                        ok = false;
                        break;
                    }
                    composed.push(pc);
                    continue;
                }
                // Intersect [pc.lo + pc.delta, pc.hi + pc.delta) with dst_pcs
                let img_lo = (pc.lo as i32 + pc.delta) as u32;
                let img_hi = (pc.hi as i32 + pc.delta) as u32;
                let mut added_any = false;
                for &dpc in dst_pcs {
                    if dpc.hi <= img_lo {
                        continue;
                    }
                    if dpc.lo >= img_hi {
                        break;
                    }
                    let ov_lo = img_lo.max(dpc.lo);
                    let ov_hi = img_hi.min(dpc.hi);
                    if ov_lo < ov_hi {
                        if composed.len() >= k_max {
                            ok = false;
                            break;
                        }
                        composed.push(GapPiece {
                            lo: (ov_lo as i32 - pc.delta) as u32,
                            hi: (ov_hi as i32 - pc.delta) as u32,
                            delta: pc.delta + dpc.delta,
                            steps: pc.steps + dpc.steps,
                            dest_band: dpc.dest_band,
                        });
                        added_any = true;
                        did_advance = true;
                    }
                }
                if !ok {
                    break;
                }
                // If img interval fell completely into dead cuts of dst, added_any == false ->
                // those gaps are now dead (omitted from composed, killed in O(1) at lookup!).
                if !added_any {
                    did_advance = true;
                }
            }
            if ok && did_advance {
                // Guard against A-disjoint periodic cycle runaway (steps > n)
                if composed.iter().any(|p| p.steps > bm.n) {
                    next_pieces[m] = cur_pieces[m].clone();
                } else {
                    build_ops += composed.len().max(1) as u64;
                    next_pieces[m] = composed;
                    improved += 1;
                }
            } else {
                next_pieces[m] = cur_pieces[m].clone();
            }
        }
        std::mem::swap(&mut cur_pieces, &mut next_pieces);
        if improved == 0 {
            break;
        }
    }

    // Flatten into contiguous Vec
    let mut band_range = vec![(0u32, 0u32); r];
    let mut pieces = Vec::new();
    for m in 0..r {
        if !cur_pieces[m].is_empty() {
            let start = pieces.len() as u32;
            pieces.extend_from_slice(&cur_pieces[m]);
            let end = pieces.len() as u32;
            band_range[m] = (start, end);
        }
    }

    // Mark bands that had valid contraction even if all sub-intervals died (0 surviving pieces):
    // Note: if all sub-intervals died, we leave band_range = (0,0) and let 1-step handle it
    // (safe & exact, rare). Wait: what if `cur_pieces[m]` became empty because ALL gaps in B_m died?
    // That would only happen if a 2-step jump killed every gap in B_m, so leaving band_range=(0,0)
    // falls back to single-step (exact). Actually let's record a separate `contracted: Vec<bool>`
    // so we know whether a gap missing from `pieces[start..end]` is DEAD vs uncontracted!
    C3Table {
        band_range,
        pieces,
        build_ops,
    }
}

// Wait: in `C3Table`, if `band_range[m] != (0,0)`, then EVERY gap in `B_m` that does NOT fall
// into one of `pieces[start..end]` is GUARANTEED DEAD (because we only contracted bands whose
// image was disjoint from A, and only omitted gaps that hit an F-band cut!).
// Let's verify that! Yes: `split_image` returns false if `interval_hits_a` OR `out.len() >= limit`,
// and only skips `p == b2_gap_end` (an F-band cut = dead!). And composition only drops sub-intervals
// that fell into dead cuts of `dst`! So if `start < end`, missing gap => DEAD!

// ---------------------------------------------------------------------------
// S1 / S2: Dual LF-unary contraction (width >= 2 only, and all r runs)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct LfJump {
    dest_run: u32, // NONE if not unary
    delta: i32,
    steps: u32,
    is_cycle: bool,
}

fn build_lf_unary(bm: &BlockModel, w2_only: bool) -> (Vec<LfJump>, u64, u64) {
    let r = bm.l_runs.len();
    let mut lf_next = vec![NONE; r];
    let mut unary_count = 0u64;
    let mut nonunary_count = 0u64;

    for (j, run) in bm.l_runs.iter().enumerate() {
        if w2_only && run.len < 2 {
            nonunary_count += 1;
            continue;
        }
        // B_j = [run.a, run.a + run.len)
        if bm.interval_hits_a(run.a, run.a + run.len) {
            nonunary_count += 1;
            continue;
        }
        let j2 = bm.l_run_of[run.a as usize] as usize;
        let r2 = bm.l_runs[j2];
        if run.a >= r2.u && run.a + run.len <= r2.u + r2.len {
            lf_next[j] = j2 as u32;
            unary_count += 1;
        } else {
            nonunary_count += 1;
        }
    }

    let mut jumps = vec![
        LfJump {
            dest_run: NONE,
            delta: 0,
            steps: 0,
            is_cycle: false,
        };
        r
    ];
    let mut state = vec![0u8; r];
    let mut path = Vec::new();

    for j0 in 0..r {
        if lf_next[j0] == NONE || state[j0] == 2 {
            continue;
        }
        path.clear();
        let mut cur = j0;
        while cur != NONE as usize && lf_next[cur] != NONE && state[cur] == 0 {
            state[cur] = 1;
            path.push(cur);
            cur = lf_next[cur] as usize;
        }
        if cur != NONE as usize && state[cur] == 1 {
            for &pj in &path {
                jumps[pj] = LfJump {
                    dest_run: NONE,
                    delta: 0,
                    steps: 0,
                    is_cycle: true,
                };
                state[pj] = 2;
            }
        } else {
            let (dest, mut d_acc, mut s_acc, is_cyc) =
                if cur != NONE as usize && state[cur] == 2 && jumps[cur].dest_run != NONE {
                    let jc = jumps[cur];
                    (jc.dest_run, jc.delta, jc.steps, jc.is_cycle)
                } else if cur != NONE as usize && state[cur] == 2 && jumps[cur].is_cycle {
                    (NONE, 0, 0, true)
                } else {
                    (cur as u32, 0i32, 0u32, false)
                };
            for &pj in path.iter().rev() {
                if is_cyc {
                    jumps[pj] = LfJump {
                        dest_run: NONE,
                        delta: 0,
                        steps: 0,
                        is_cycle: true,
                    };
                } else {
                    let run = bm.l_runs[pj];
                    d_acc += run.a as i32 - run.u as i32;
                    s_acc += 1;
                    jumps[pj] = LfJump {
                        dest_run: dest,
                        delta: d_acc,
                        steps: s_acc,
                        is_cycle: false,
                    };
                }
                state[pj] = 2;
            }
        }
    }

    (jumps, unary_count, nonunary_count)
}

// ---------------------------------------------------------------------------
// Trie size helper (exact uncompacted & compacted prefix/suffix trie of V)
// ---------------------------------------------------------------------------

fn trie_edge_counts(words: &[Vec<u8>], reverse: bool) -> (u64, u64) {
    // Simple hash-keyed trie: (parent_id, byte) -> child_id
    let mut children: HashMap<(u32, u8), u32> = HashMap::new();
    let mut child_count: Vec<u32> = vec![0];
    let mut is_terminal: Vec<bool> = vec![false];
    let mut next_id = 1u32;

    for w in words {
        let mut cur = 0u32;
        if reverse {
            for &b in w.iter().rev() {
                if let Some(&nxt) = children.get(&(cur, b)) {
                    cur = nxt;
                } else {
                    let id = next_id;
                    next_id += 1;
                    children.insert((cur, b), id);
                    child_count[cur as usize] += 1;
                    child_count.push(0);
                    is_terminal.push(false);
                    cur = id;
                }
            }
        } else {
            for &b in w {
                if let Some(&nxt) = children.get(&(cur, b)) {
                    cur = nxt;
                } else {
                    let id = next_id;
                    next_id += 1;
                    children.insert((cur, b), id);
                    child_count[cur as usize] += 1;
                    child_count.push(0);
                    is_terminal.push(false);
                    cur = id;
                }
            }
        }
        is_terminal[cur as usize] = true;
    }

    let uncompacted_edges = (next_id - 1) as u64;
    // Compacted trie edges = number of non-root nodes that are either terminal or branching (child_count != 1)
    let mut compacted_edges = 0u64;
    for id in 1..next_id as usize {
        if is_terminal[id] || child_count[id] != 1 {
            compacted_edges += 1;
        }
    }
    (uncompacted_edges, compacted_edges)
}

// ---------------------------------------------------------------------------
// Per-block Stage 2 census
// ---------------------------------------------------------------------------

#[derive(Default, Debug)]
struct BlockCensus {
    blk: usize,
    n: u64,
    r: u64,
    r_w2: u64,
    k_anchors: u64,
    seeds_s0: u64,
    step0_hits: u64,
    step0_dead: u64,
    surv_s1: u64,
    c0_moves: u64,
    later_hits: u64,
    touch_stops: u64,
    // C1: whole-band FL-unary
    fl_unary_bands: u64,
    c1_max_chain: u64,
    c1_jumps: u64,
    // C2: span-deferred wavefront group jumping (both pure and C1+C2)
    c2_pure_group_steps: u64,
    c2_pure_split_ops: u64,
    c2_with_c1_group_steps: u64,
    c2_with_c1_split_ops: u64,
    // 4-way exact move partition of c0_moves
    mv_fl_unary: u64,
    mv_span_multi: u64,
    mv_nonunary_singleton: u64,
    mv_multi_split_or_hit: u64,
    // C3: bounded-split K=2 and K=4
    c3_k2_pieces: u64,
    c3_k2_build_ops: u64,
    c3_k2_jumps: u64,
    c3_k4_pieces: u64,
    c3_k4_build_ops: u64,
    c3_k4_jumps: u64,
    // Derived runs & spelling
    r_d_bands: u64,
    r_d_merged: u64,
    distinct_words: u64,
    dict_bytes: u64,
    c_word_unshared: u64,
    s0_fused_lf: u64,
    // S1: width>=2 LF-unary
    s1_lf_w2_unary: u64,
    s1_jumps_plain: u64,
    s1_jumps_fused: u64,
    // S2: all-run LF-unary (eager & lazy)
    s2_lf_all_unary: u64,
    s2_lf_nonunary: u64,
    s2_jumps_plain: u64,
    s2_jumps_fused: u64,
    s2_lazy_visited_unary_plain: u64,
    s2_lazy_visited_unary_fused: u64,
    s2_repeated_unary_plain: u64,
    s2_repeated_unary_fused: u64,
    s2_nonunary_steps_plain: u64,
    s2_nonunary_steps_fused: u64,
    // S2_group: span-deferred grouped LF spelling (pure, +S2_all plain, +S2_all fused)
    s2g_pure_steps: u64,
    s2g_pure_splits: u64,
    s2g_c_plain_steps: u64,
    s2g_c_plain_splits: u64,
    s2g_c_fused_steps: u64,
    s2g_c_fused_splits: u64,
    // S3: forward FL-unary spelling & group forward spelling
    s3_fl_jumps: u64,
    s3_group_steps: u64,
    s3_group_split_ops: u64,
    // Combinatorial lower bounds
    distinct_l_runs_s0: u64,
    distinct_f_bands_s3: u64,
    suf_trie_edges: u64,
    suf_trie_compacted: u64,
    pre_trie_edges: u64,
    pre_trie_compacted: u64,
}

fn analyze_block(blk: usize, l: &[u8], orig_ptr: u32) -> BlockCensus {
    let bm = BlockModel::build(l, orig_ptr);
    let n = bm.n as usize;
    let r = bm.l_runs.len();
    let r_w2 = bm.f_bands.iter().filter(|b| b.len >= 2).count();
    let k_anchors = (bm.r3 - bm.l3) + u32::from(!(orig_ptr >= bm.l3 && orig_ptr < bm.r3));

    let seeds = bm.initial_seeds();
    let mut bc = BlockCensus {
        blk,
        n: n as u64,
        r: r as u64,
        r_w2: r_w2 as u64,
        k_anchors: u64::from(k_anchors),
        seeds_s0: seeds.len() as u64,
        ..Default::default()
    };

    // ---- C0: Single-step Lambda^-1 baseline (matches w5 exactly) ----
    let mut ref_outcomes: Vec<ChaseOutcome> = Vec::with_capacity(seeds.len());
    let mut hit_map: HashMap<u32, (u32, u32)> = HashMap::new(); // hit_gap -> (seed_g0, depth)
    let mut surv_seeds: Vec<u32> = Vec::new();

    for &s in &seeds {
        if bm.gap_in_a(s) {
            bc.step0_hits += 1;
            hit_map.insert(s, (s, 0));
            ref_outcomes.push(ChaseOutcome {
                status: ChaseStatus::Hit,
                end_gap: s,
                depth: 0,
            });
            continue;
        }
        let m = bm.f_band_of[s as usize] as usize;
        let b = bm.f_bands[m];
        if s + 1 >= b.a + b.len {
            bc.step0_dead += 1;
            ref_outcomes.push(ChaseOutcome {
                status: ChaseStatus::Dead,
                end_gap: s,
                depth: 0,
            });
            continue;
        }
        bc.surv_s1 += 1;
        surv_seeds.push(s);
        let mut g = s;
        let mut depth = 0u32;
        loop {
            let m = bm.f_band_of[g as usize] as usize;
            let b = bm.f_bands[m];
            if g + 1 >= b.a + b.len {
                ref_outcomes.push(ChaseOutcome {
                    status: ChaseStatus::Dead,
                    end_gap: g,
                    depth,
                });
                break;
            }
            g = (g as i32 + (b.u as i32 - b.a as i32)) as u32;
            depth += 1;
            bc.c0_moves += 1;
            if bm.gap_in_a(g) {
                bc.later_hits += 1;
                hit_map.insert(g, (s, depth));
                ref_outcomes.push(ChaseOutcome {
                    status: ChaseStatus::Hit,
                    end_gap: g,
                    depth,
                });
                break;
            }
            if bm.gap_touch_a(g) {
                bc.touch_stops += 1;
                ref_outcomes.push(ChaseOutcome {
                    status: ChaseStatus::Touch,
                    end_gap: g,
                    depth,
                });
                break;
            }
        }
    }

    // ---- C1: Whole-band FL-unary contraction ----
    let (fl_jumps, fl_unary_bands, c1_max_chain) = build_c1_fl_unary(&bm);
    bc.fl_unary_bands = fl_unary_bands;
    bc.c1_max_chain = c1_max_chain;

    for (idx, &s) in seeds.iter().enumerate() {
        let ref_out = ref_outcomes[idx];
        if ref_out.depth == 0 {
            continue;
        }
        let mut g = s;
        let mut depth = 0u32;
        let got = loop {
            let m = bm.f_band_of[g as usize] as usize;
            let b = bm.f_bands[m];
            if g + 1 >= b.a + b.len {
                break ChaseOutcome {
                    status: ChaseStatus::Dead,
                    end_gap: g,
                    depth,
                };
            }
            let jf = fl_jumps[m];
            if jf.dest_band != NONE {
                g = (g as i32 + jf.delta) as u32;
                depth += jf.steps;
                bc.c1_jumps += 1;
                debug_assert_eq!(bm.f_band_of[g as usize], jf.dest_band);
            } else {
                g = (g as i32 + (b.u as i32 - b.a as i32)) as u32;
                depth += 1;
                bc.c1_jumps += 1;
                if bm.gap_in_a(g) {
                    break ChaseOutcome {
                        status: ChaseStatus::Hit,
                        end_gap: g,
                        depth,
                    };
                }
                if bm.gap_touch_a(g) {
                    break ChaseOutcome {
                        status: ChaseStatus::Touch,
                        end_gap: g,
                        depth,
                    };
                }
            }
        };
        assert_eq!(got, ref_out, "C1 mismatch on blk={blk}, seed={s}");
    }

    // ---- C2: Span-deferred wavefront group jumping (pure + with C1) & exact 4-way move partition ----
    // Run synchronously in step-order rounds (pure C2) to get exact 4-way partition of c0_moves,
    // AND run with C1 enabled to get C1+C2 ops!
    let run_c2 = |use_c1: bool, record_partition: bool, bc: &mut BlockCensus| -> (u64, u64) {
        // Group surviving seeds by initial F-band
        let mut by_band: HashMap<u32, Vec<(u32, usize)>> = HashMap::new();
        for (idx, &s) in seeds.iter().enumerate() {
            if ref_outcomes[idx].depth == 0 {
                continue;
            }
            let m = bm.f_band_of[s as usize];
            by_band.entry(m).or_default().push((s, idx));
        }
        // Each group: (band_m, base_g, depth, Vec<(rel_delta, seed_idx)>)
        type SeedGroup = (u32, u32, u32, Vec<(u32, usize)>);
        let mut stack: Vec<SeedGroup> = Vec::with_capacity(by_band.len());
        for (m, mut v) in by_band {
            v.sort_unstable_by_key(|x| x.0);
            let b0 = v[0].0;
            let rel = v.into_iter().map(|(g, idx)| (g - b0, idx)).collect();
            stack.push((m, b0, 0, rel));
        }

        let mut group_steps = 0u64;
        let mut split_ops = 0u64;
        let mut checked = 0usize;

        while let Some((m, base, depth, elems)) = stack.pop() {
            let s_len = elems.len() as u64;
            let b = bm.f_bands[m as usize];
            let is_fl_unary = fl_jumps[m as usize].dest_band != NONE;

            if use_c1 && is_fl_unary {
                let jf = fl_jumps[m as usize];
                group_steps += 1;
                stack.push((
                    jf.dest_band,
                    (base as i32 + jf.delta) as u32,
                    depth + jf.steps,
                    elems,
                ));
                continue;
            }

            let max_delta = elems.last().unwrap().0;
            let nb = (base as i32 + (b.u as i32 - b.a as i32)) as u32;
            let span_lo = nb;
            let span_hi = nb + max_delta + 2; // exclusive row upper bound covering last gap
            let new_depth = depth + 1;
            let m2 = bm.f_band_of[span_lo as usize];
            let b2 = bm.f_bands[m2 as usize];
            let span_in_band = span_lo >= b2.a && span_hi <= b2.a + b2.len;
            let span_hits_a = bm.interval_hits_a(span_lo, span_hi);

            if record_partition {
                if is_fl_unary {
                    bc.mv_fl_unary += s_len;
                } else if span_in_band && !span_hits_a {
                    if s_len >= 2 {
                        bc.mv_span_multi += s_len;
                    } else {
                        bc.mv_nonunary_singleton += 1;
                    }
                } else if s_len == 1 {
                    bc.mv_nonunary_singleton += 1;
                } else {
                    bc.mv_multi_split_or_hit += s_len;
                }
            }

            if span_in_band && !span_hits_a {
                group_steps += 1;
                stack.push((m2, nb, new_depth, elems));
            } else {
                // Split / retire
                group_steps += 1;
                split_ops += s_len;
                let mut sub: HashMap<u32, Vec<(u32, usize)>> = HashMap::new();
                for (delta, idx) in elems {
                    let g = nb + delta;
                    if bm.gap_in_a(g) {
                        assert_eq!(
                            ref_outcomes[idx],
                            ChaseOutcome {
                                status: ChaseStatus::Hit,
                                end_gap: g,
                                depth: new_depth,
                            },
                            "C2 hit mismatch on blk={blk}"
                        );
                        checked += 1;
                    } else if bm.gap_touch_a(g) {
                        assert_eq!(
                            ref_outcomes[idx],
                            ChaseOutcome {
                                status: ChaseStatus::Touch,
                                end_gap: g,
                                depth: new_depth,
                            },
                            "C2 touch mismatch on blk={blk}"
                        );
                        checked += 1;
                    } else {
                        let mg = bm.f_band_of[g as usize];
                        let bg = bm.f_bands[mg as usize];
                        if g + 1 >= bg.a + bg.len {
                            assert_eq!(
                                ref_outcomes[idx],
                                ChaseOutcome {
                                    status: ChaseStatus::Dead,
                                    end_gap: g,
                                    depth: new_depth,
                                },
                                "C2 dead mismatch on blk={blk}"
                            );
                            checked += 1;
                        } else {
                            sub.entry(mg).or_default().push((g, idx));
                        }
                    }
                }
                for (mg, mut glist) in sub {
                    glist.sort_unstable_by_key(|x| x.0);
                    let b1 = glist[0].0;
                    let rel = glist.into_iter().map(|(g, idx)| (g - b1, idx)).collect();
                    stack.push((mg, b1, new_depth, rel));
                }
            }
        }
        assert_eq!(checked as u64, bc.surv_s1, "C2 checked count mismatch");
        (group_steps, split_ops)
    };

    let (p_gs, p_so) = run_c2(false, true, &mut bc);
    bc.c2_pure_group_steps = p_gs;
    bc.c2_pure_split_ops = p_so;
    assert_eq!(
        bc.mv_fl_unary + bc.mv_span_multi + bc.mv_nonunary_singleton + bc.mv_multi_split_or_hit,
        bc.c0_moves,
        "4-way move partition sum mismatch on blk={blk}"
    );
    let (c12_gs, c12_so) = run_c2(true, false, &mut bc);
    bc.c2_with_c1_group_steps = c12_gs;
    bc.c2_with_c1_split_ops = c12_so;

    // ---- C3: Bounded-split K=2 and K=4 FL contraction ----
    for &k_max in &[2usize, 4usize] {
        let tbl = build_c3_bounded_split(&bm, k_max);
        let mut jumps_k = 0u64;
        for (idx, &s) in seeds.iter().enumerate() {
            let ref_out = ref_outcomes[idx];
            if ref_out.depth == 0 {
                continue;
            }
            let mut g = s;
            let mut depth = 0u32;
            let got = loop {
                let m = bm.f_band_of[g as usize] as usize;
                let b = bm.f_bands[m];
                if g + 1 >= b.a + b.len {
                    break ChaseOutcome {
                        status: ChaseStatus::Dead,
                        end_gap: g,
                        depth,
                    };
                }
                let (ps, pe) = tbl.band_range[m];
                if ps < pe {
                    jumps_k += 1;
                    let slice = &tbl.pieces[ps as usize..pe as usize];
                    let mut found = None;
                    for pc in slice {
                        if g >= pc.lo && g < pc.hi {
                            found = Some(*pc);
                            break;
                        }
                    }
                    if let Some(pc) = found {
                        g = (g as i32 + pc.delta) as u32;
                        depth += pc.steps;
                        debug_assert_eq!(bm.f_band_of[g as usize], pc.dest_band);
                    } else {
                        // Omitted gap inside contracted band is guaranteed dead!
                        break ChaseOutcome {
                            status: ChaseStatus::Dead,
                            end_gap: g,
                            depth,
                        };
                    }
                } else {
                    g = (g as i32 + (b.u as i32 - b.a as i32)) as u32;
                    depth += 1;
                    jumps_k += 1;
                    if bm.gap_in_a(g) {
                        break ChaseOutcome {
                            status: ChaseStatus::Hit,
                            end_gap: g,
                            depth,
                        };
                    }
                    if bm.gap_touch_a(g) {
                        break ChaseOutcome {
                            status: ChaseStatus::Touch,
                            end_gap: g,
                            depth,
                        };
                    }
                }
            };
            if got.status == ChaseStatus::Dead {
                assert_eq!(
                    ref_out.status,
                    ChaseStatus::Dead,
                    "C3_k{k_max} false death on blk={blk}, seed={s}"
                );
            } else {
                assert_eq!(got, ref_out, "C3_k{k_max} mismatch on blk={blk}, seed={s}");
            }
        }
        if k_max == 2 {
            bc.c3_k2_pieces = tbl.pieces.len() as u64;
            bc.c3_k2_build_ops = tbl.build_ops;
            bc.c3_k2_jumps = jumps_k;
        } else {
            bc.c3_k4_pieces = tbl.pieces.len() as u64;
            bc.c3_k4_build_ops = tbl.build_ops;
            bc.c3_k4_jumps = jumps_k;
        }
    }

    // ---- Build derived bands in A-order (matching w5) ----
    // Sorted anchors of A:
    let mut anchors: Vec<u32> = Vec::with_capacity(k_anchors as usize);
    if orig_ptr < bm.l3 {
        anchors.push(orig_ptr);
        anchors.extend(bm.l3..bm.r3);
    } else if orig_ptr >= bm.r3 {
        anchors.extend(bm.l3..bm.r3);
        anchors.push(orig_ptr);
    } else {
        anchors.extend(bm.l3..bm.r3);
    }
    assert_eq!(anchors.len(), k_anchors as usize);

    // Split anchors into bands: cut after anchors[i] if anchors[i+1] != anchors[i]+1 OR hit_map contains anchors[i]
    struct DerivedBand {
        dest_lo: u32,
        width: u32,
        left_hit: Option<(u32, u32)>, // (seed_g0, depth) at gap dest_lo - 1
        right_hit: Option<(u32, u32)>, // (seed_g0, depth) at gap dest_lo + width - 1
        src_lo: u32,
        word: Vec<u8>,
    }

    let mut bands: Vec<DerivedBand> = Vec::new();
    let mut start = 0usize;
    for i in 0..anchors.len() {
        let is_last = i + 1 == anchors.len();
        let discontig = !is_last && anchors[i + 1] != anchors[i] + 1;
        let has_hit = !is_last && !discontig && hit_map.contains_key(&anchors[i]);
        if is_last || discontig || has_hit {
            let dest_lo = anchors[start];
            let width = (i - start + 1) as u32;
            let left_hit = if start > 0 && anchors[start] == anchors[start - 1] + 1 {
                hit_map.get(&anchors[start - 1]).copied()
            } else {
                None
            };
            let right_hit = if has_hit {
                hit_map.get(&anchors[i]).copied()
            } else {
                None
            };
            bands.push(DerivedBand {
                dest_lo,
                width,
                left_hit,
                right_hit,
                src_lo: 0,
                word: Vec::new(),
            });
            start = i + 1;
        }
    }
    bc.r_d_bands = bands.len() as u64;

    // ---- S0: Reference LF spelling + two-ended chase reuse + distinct L-runs visited ----
    let mut distinct_l_runs_s0: HashSet<u32> = HashSet::new();
    let mut dict_set: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut distinct_words_vec: Vec<Vec<u8>> = Vec::new();

    for band in &mut bands {
        let mut y = band.dest_lo;
        let mut rev = Vec::new();
        loop {
            distinct_l_runs_s0.insert(bm.l_run_of[y as usize]);
            rev.push(bm.l_col[y as usize]);
            y = bm.lf[y as usize];
            if bm.in_a(y) {
                break;
            }
        }
        rev.reverse();
        band.src_lo = y;
        band.word = rev;
        let wlen = band.word.len() as u64;
        bc.c_word_unshared += wlen;

        // Two-ended chase reuse matching w5: pick deeper of left_hit and right_hit
        let h_left = band.left_hit.map(|x| x.1).unwrap_or(0);
        let h_right = band.right_hit.map(|x| x.1).unwrap_or(0);
        let h_reuse = u64::from(h_left.max(h_right));
        debug_assert!(h_reuse <= wlen);
        bc.s0_fused_lf += wlen - h_reuse;

        if !dict_set.contains_key(&band.word) {
            let id = distinct_words_vec.len() as u32;
            bc.dict_bytes += wlen;
            dict_set.insert(band.word.clone(), id);
            distinct_words_vec.push(band.word.clone());
        }
    }
    bc.distinct_l_runs_s0 = distinct_l_runs_s0.len() as u64;
    bc.distinct_words = distinct_words_vec.len() as u64;

    // Exact replay verification against mibz2::bwt::walk AND merged r_D count!
    // Map src_lo -> (dest_lo, width, word_id) sorted by src_lo
    let mut fwd_bands: Vec<(u32, u32, u32, usize)> = bands
        .iter()
        .enumerate()
        .map(|(bi, b)| (b.src_lo, b.width, b.dest_lo, bi))
        .collect();
    fwd_bands.sort_unstable_by_key(|x| x.0);

    // Count merged r_D on I(top_3gram) (excluding orig_ptr when OutsideMeeting, merging split)
    let mut r_d_merged = 0u64;
    let mut prev_dest_end = NONE;
    let mut prev_word_id = NONE;
    for &(src_lo, width, dest_lo, bi) in &fwd_bands {
        if src_lo == orig_ptr && !(orig_ptr >= bm.l3 && orig_ptr < bm.r3) {
            continue;
        }
        let wid = dict_set[&bands[bi].word];
        if dest_lo == prev_dest_end && wid == prev_word_id {
            // merges with previous band
        } else {
            r_d_merged += 1;
        }
        prev_dest_end = dest_lo + width;
        prev_word_id = wid;
    }
    // Wait: check block 108 split-excursion merge! In derived-column-rle-constructor,
    // r_D is counted on the *unsplit* derived column I(top_3gram) without orig_ptr!
    // Let's also verify full byte-exact decode via fwd_bands against mibz2::bwt::walk!
    let mut decoded = Vec::with_capacity(n);
    let mut cur_row = orig_ptr;
    while decoded.len() < n {
        let pos = fwd_bands.partition_point(|x| x.0 <= cur_row) - 1;
        let (s_lo, w, d_lo, bi) = fwd_bands[pos];
        assert!(cur_row >= s_lo && cur_row < s_lo + w);
        let offset = cur_row - s_lo;
        decoded.extend_from_slice(&bands[bi].word);
        cur_row = d_lo + offset;
    }
    assert_eq!(decoded.len(), n, "decoded len mismatch on blk={blk}");
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut tt = TVector::default();
    build(l, &counts, &mut tt);
    let mut expected = vec![0u8; n];
    walk(&tt, orig_ptr, &mut expected);
    assert_eq!(decoded, expected, "byte-exact walk mismatch on blk={blk}");
    bc.r_d_merged = r_d_merged;

    // ---- S1 (width>=2 LF-unary) and S2 (all-run LF-unary, eager & lazy, plain & fused) ----
    let (lf_w2_jumps, s1_unary, _) = build_lf_unary(&bm, true);
    bc.s1_lf_w2_unary = s1_unary;
    let (lf_all_jumps, s2_unary, s2_nonunary) = build_lf_unary(&bm, false);
    bc.s2_lf_all_unary = s2_unary;
    bc.s2_lf_nonunary = s2_nonunary;

    let mut lazy_seen_plain = vec![false; r];
    let mut lazy_seen_fused = vec![false; r];

    // Helper: trace a contracted LF walk from start_y until hitting A, counting jumps,
    // non-unary steps, lazily visited unary L-runs, and repeated unary jumps (on already-seen runs).
    let trace_lf = |start_y: u32,
                    jumps: &[LfJump],
                    mut lazy_seen: Option<&mut Vec<bool>>,
                    expected_src: u32,
                    expected_len: usize|
     -> (u64, u64, u64, u64) {
        if expected_len == 0 {
            assert_eq!(
                start_y, expected_src,
                "LF-unary 0-len src mismatch on blk={blk}"
            );
            assert!(bm.in_a(start_y), "LF-unary 0-len not in A on blk={blk}");
            return (0, 0, 0, 0);
        }
        let mut y = start_y;
        let mut j_ops = 0u64;
        let mut nonu_ops = 0u64;
        let mut lazy_new = 0u64;
        let mut rep_unary = 0u64;
        let mut walked = 0usize;
        loop {
            let lj = bm.l_run_of[y as usize] as usize;
            let jl = jumps[lj];
            if jl.dest_run != NONE {
                j_ops += 1;
                if let Some(ref mut seen) = lazy_seen {
                    if !seen[lj] {
                        // Charge every unvisited unary run along this chain once!
                        let mut cy = y;
                        let mut clj = lj;
                        while jumps[clj].dest_run != NONE && !seen[clj] {
                            seen[clj] = true;
                            lazy_new += 1;
                            let run = bm.l_runs[clj];
                            cy = (cy as i32 + (run.a as i32 - run.u as i32)) as u32;
                            clj = bm.l_run_of[cy as usize] as usize;
                        }
                    } else {
                        rep_unary += 1;
                    }
                }
                y = (y as i32 + jl.delta) as u32;
                walked += jl.steps as usize;
                debug_assert_eq!(bm.l_run_of[y as usize], jl.dest_run);
                debug_assert!(!bm.in_a(y));
            } else {
                j_ops += 1;
                nonu_ops += 1;
                let run = bm.l_runs[lj];
                y = (y as i32 + (run.a as i32 - run.u as i32)) as u32;
                walked += 1;
                if bm.in_a(y) {
                    break;
                }
            }
        }
        assert_eq!(y, expected_src, "LF-unary src mismatch on blk={blk}");
        assert_eq!(walked, expected_len, "LF-unary len mismatch on blk={blk}");
        (j_ops, nonu_ops, lazy_new, rep_unary)
    };

    let mut fused_starts: Vec<(u32, u32, usize)> = Vec::with_capacity(bands.len());

    for band in &bands {
        let wlen = band.word.len();
        // Plain S1 & S2 from dest_lo
        let (s1p, _, _, _) = trace_lf(band.dest_lo, &lf_w2_jumps, None, band.src_lo, wlen);
        bc.s1_jumps_plain += s1p;
        let (s2p, s2np, lnp, rnp) = trace_lf(
            band.dest_lo,
            &lf_all_jumps,
            Some(&mut lazy_seen_plain),
            band.src_lo,
            wlen,
        );
        bc.s2_jumps_plain += s2p;
        bc.s2_nonunary_steps_plain += s2np;
        bc.s2_lazy_visited_unary_plain += lnp;
        bc.s2_repeated_unary_plain += rnp;

        // Two-ended fused start row
        let (f_start, f_target, f_len) = match (band.left_hit, band.right_hit) {
            (Some((tau_l, hl)), Some((tau_r, hr))) if hl > 0 || hr > 0 => {
                if hl >= hr {
                    (tau_l + 1, band.src_lo, wlen - hl as usize)
                } else {
                    (tau_r, band.src_lo + band.width - 1, wlen - hr as usize)
                }
            }
            (Some((tau_l, hl)), _) if hl > 0 => (tau_l + 1, band.src_lo, wlen - hl as usize),
            (_, Some((tau_r, hr))) if hr > 0 => {
                (tau_r, band.src_lo + band.width - 1, wlen - hr as usize)
            }
            _ => (band.dest_lo, band.src_lo, wlen),
        };
        fused_starts.push((f_start, f_target, f_len));
        let (s1f, _, _, _) = trace_lf(f_start, &lf_w2_jumps, None, f_target, f_len);
        bc.s1_jumps_fused += s1f;
        let (s2f, s2nf, lnf, rnf) = trace_lf(
            f_start,
            &lf_all_jumps,
            Some(&mut lazy_seen_fused),
            f_target,
            f_len,
        );
        bc.s2_jumps_fused += s2f;
        bc.s2_nonunary_steps_fused += s2nf;
        bc.s2_lazy_visited_unary_fused += lnf;
        bc.s2_repeated_unary_fused += rnf;
    }

    // ---- S2_group: span-deferred grouped LF spelling (pure, +S2_all plain, +S2_all fused) ----
    let run_s2_group = |starts: &[(u32, u32, usize)], use_lf_unary: bool| -> (u64, u64) {
        let mut init_g: HashMap<u32, Vec<(u32, usize)>> = HashMap::new();
        let mut done_cnt = 0usize;
        for (bi, &(sy, exp_src, exp_len)) in starts.iter().enumerate() {
            if exp_len == 0 {
                assert_eq!(sy, exp_src);
                done_cnt += 1;
                continue;
            }
            let lj = bm.l_run_of[sy as usize];
            init_g.entry(lj).or_default().push((sy, bi));
        }
        type LfGroup = (u32, u32, usize, Vec<(u32, usize)>);
        let mut stack: Vec<LfGroup> = Vec::with_capacity(init_g.len());
        for (lj, mut v) in init_g {
            v.sort_unstable_by_key(|x| x.0);
            let b0 = v[0].0;
            let rel = v.into_iter().map(|(y, bi)| (y - b0, bi)).collect();
            stack.push((lj, b0, 0, rel));
        }
        let mut g_steps = 0u64;
        let mut g_splits = 0u64;
        while let Some((lj, base, steps, elems)) = stack.pop() {
            if use_lf_unary {
                let jl = lf_all_jumps[lj as usize];
                if jl.dest_run != NONE {
                    g_steps += 1;
                    stack.push((
                        jl.dest_run,
                        (base as i32 + jl.delta) as u32,
                        steps + jl.steps as usize,
                        elems,
                    ));
                    continue;
                }
            }
            let run = bm.l_runs[lj as usize];
            let max_d = elems.last().unwrap().0;
            let nb = (base as i32 + (run.a as i32 - run.u as i32)) as u32;
            let span_lo = nb;
            let span_hi = nb + max_d + 1;
            let new_steps = steps + 1;
            let lj2 = bm.l_run_of[span_lo as usize];
            let r2 = bm.l_runs[lj2 as usize];
            if span_lo >= r2.u && span_hi <= r2.u + r2.len && !bm.interval_hits_a(span_lo, span_hi)
            {
                g_steps += 1;
                stack.push((lj2, nb, new_steps, elems));
            } else {
                g_steps += 1;
                g_splits += elems.len() as u64;
                let mut sub: HashMap<u32, Vec<(u32, usize)>> = HashMap::new();
                for (delta, bi) in elems {
                    let y = nb + delta;
                    if bm.in_a(y) {
                        assert_eq!(y, starts[bi].1, "S2_group src mismatch on blk={blk}");
                        assert_eq!(
                            new_steps, starts[bi].2,
                            "S2_group len mismatch on blk={blk}"
                        );
                        done_cnt += 1;
                    } else {
                        let ly = bm.l_run_of[y as usize];
                        sub.entry(ly).or_default().push((y, bi));
                    }
                }
                for (ly, mut v) in sub {
                    v.sort_unstable_by_key(|x| x.0);
                    let b1 = v[0].0;
                    let rel = v.into_iter().map(|(y, bi)| (y - b1, bi)).collect();
                    stack.push((ly, b1, new_steps, rel));
                }
            }
        }
        assert_eq!(done_cnt, starts.len(), "S2_group done count mismatch");
        (g_steps, g_splits)
    };

    let plain_starts: Vec<(u32, u32, usize)> = bands
        .iter()
        .map(|b| (b.dest_lo, b.src_lo, b.word.len()))
        .collect();
    let (s2gp_st, s2gp_sp) = run_s2_group(&plain_starts, false);
    bc.s2g_pure_steps = s2gp_st;
    bc.s2g_pure_splits = s2gp_sp;
    let (s2gc_st, s2gc_sp) = run_s2_group(&plain_starts, true);
    bc.s2g_c_plain_steps = s2gc_st;
    bc.s2g_c_plain_splits = s2gc_sp;
    let (s2gf_st, s2gf_sp) = run_s2_group(&fused_starts, true);
    bc.s2g_c_fused_steps = s2gf_st;
    bc.s2g_c_fused_splits = s2gf_sp;

    // ---- S3: Forward FL-unary spelling of the derived bands + S3_group span-deferred forward batching ----
    let mut distinct_f_bands_s3: HashSet<u32> = HashSet::new();
    for &(src_lo, _width, dest_lo, bi) in &fwd_bands {
        let mut x = src_lo;
        let mut steps = 0usize;
        loop {
            let m = bm.f_band_of[x as usize] as usize;
            distinct_f_bands_s3.insert(m as u32);
            let jf = fl_jumps[m];
            if jf.dest_band != NONE {
                x = (x as i32 + jf.delta) as u32;
                steps += jf.steps as usize;
                bc.s3_fl_jumps += 1;
            } else {
                let b = bm.f_bands[m];
                x = (x as i32 + (b.u as i32 - b.a as i32)) as u32;
                steps += 1;
                bc.s3_fl_jumps += 1;
                if bm.in_a(x) {
                    break;
                }
            }
        }
        assert_eq!(x, dest_lo, "S3 dest mismatch on blk={blk}");
        assert_eq!(steps, bands[bi].word.len(), "S3 len mismatch on blk={blk}");
    }
    bc.distinct_f_bands_s3 = distinct_f_bands_s3.len() as u64;

    // S3_group: group all `fwd_bands` representatives (one row `src_lo` per derived band) by initial F-band,
    // propagate as span-deferred groups `(band_m, base, rel_deltas)` with C1 FL-unary jumps!
    {
        let mut init_g: HashMap<u32, Vec<(u32, usize)>> = HashMap::new();
        for (fi, &(src_lo, _, _, _)) in fwd_bands.iter().enumerate() {
            let m = bm.f_band_of[src_lo as usize];
            init_g.entry(m).or_default().push((src_lo, fi));
        }
        type FwdGroup = (u32, u32, usize, Vec<(u32, usize)>);
        let mut stack: Vec<FwdGroup> = Vec::with_capacity(init_g.len());
        for (m, mut v) in init_g {
            v.sort_unstable_by_key(|x| x.0);
            let b0 = v[0].0;
            let rel = v.into_iter().map(|(x, fi)| (x - b0, fi)).collect();
            stack.push((m, b0, 0, rel));
        }
        let mut done_cnt = 0usize;
        while let Some((m, base, steps, elems)) = stack.pop() {
            let jf = fl_jumps[m as usize];
            if jf.dest_band != NONE {
                bc.s3_group_steps += 1;
                stack.push((
                    jf.dest_band,
                    (base as i32 + jf.delta) as u32,
                    steps + jf.steps as usize,
                    elems,
                ));
                continue;
            }
            let b = bm.f_bands[m as usize];
            let max_d = elems.last().unwrap().0;
            let nb = (base as i32 + (b.u as i32 - b.a as i32)) as u32;
            let span_lo = nb;
            let span_hi = nb + max_d + 1; // exclusive row upper bound
            let new_steps = steps + 1;
            let m2 = bm.f_band_of[span_lo as usize];
            let b2 = bm.f_bands[m2 as usize];
            if span_lo >= b2.a && span_hi <= b2.a + b2.len && !bm.interval_hits_a(span_lo, span_hi)
            {
                bc.s3_group_steps += 1;
                stack.push((m2, nb, new_steps, elems));
            } else {
                bc.s3_group_steps += 1;
                bc.s3_group_split_ops += elems.len() as u64;
                let mut sub: HashMap<u32, Vec<(u32, usize)>> = HashMap::new();
                for (delta, fi) in elems {
                    let x = nb + delta;
                    if bm.in_a(x) {
                        assert_eq!(x, fwd_bands[fi].2, "S3_group dest mismatch");
                        assert_eq!(new_steps, bands[fwd_bands[fi].3].word.len(), "S3_group len");
                        done_cnt += 1;
                    } else {
                        let mx = bm.f_band_of[x as usize];
                        sub.entry(mx).or_default().push((x, fi));
                    }
                }
                for (mx, mut v) in sub {
                    v.sort_unstable_by_key(|x| x.0);
                    let b1 = v[0].0;
                    let rel = v.into_iter().map(|(x, fi)| (x - b1, fi)).collect();
                    stack.push((mx, b1, new_steps, rel));
                }
            }
        }
        assert_eq!(done_cnt, fwd_bands.len(), "S3_group count mismatch");
    }

    // ---- Combinatorial lower bounds on distinct return words V ----
    let (se, sce) = trie_edge_counts(&distinct_words_vec, true);
    let (pe, pce) = trie_edge_counts(&distinct_words_vec, false);
    bc.suf_trie_edges = se;
    bc.suf_trie_compacted = sce;
    bc.pre_trie_edges = pe;
    bc.pre_trie_compacted = pce;

    bc
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || args[1] != "census" {
        eprintln!(
            "Usage: {} census WIKIDATA.bz2 OUT.tsv [--split heldout|train]",
            args[0]
        );
        std::process::exit(2);
    }
    let bz2_path = &args[2];
    let out_path = &args[3];
    let split = if args.len() >= 6 && args[4] == "--split" {
        args[5].as_str()
    } else {
        "heldout"
    };

    let (total_blks, admitted) = load_admitted(bz2_path);
    eprintln!(
        "Loaded {total_blks} total blocks, {} Open-admitted blocks",
        admitted.len()
    );
    let slice = match split {
        "train" => &admitted[..TRAIN_SPLIT_BLOCKS],
        "heldout" => &admitted[TRAIN_SPLIT_BLOCKS..],
        other => panic!("unknown split {other}"),
    };
    eprintln!(
        "Running Stage 2 census on split={split} ({} blocks)...",
        slice.len()
    );

    let mut out = File::create(out_path).expect("create out tsv");
    writeln!(
        out,
        "blk\tn\tr\tr_w2\tk\tseeds_s0\tstep0_hits\tstep0_dead\tsurv_s1\tc0_moves\tlater_hits\ttouch_stops\t\
         fl_unary_bands\tc1_max_chain\tc1_jumps\tc2_pure_gs\tc2_pure_so\tc2_c1_gs\tc2_c1_so\t\
         mv_fl_unary\tmv_span_multi\tmv_nonunary_singleton\tmv_multi_split_or_hit\t\
         c3_k2_pieces\tc3_k2_build\tc3_k2_jumps\tc3_k4_pieces\tc3_k4_build\tc3_k4_jumps\t\
         r_d_bands\tr_d_merged\tdistinct_words\tdict_bytes\tc_word_unshared\ts0_fused_lf\t\
         s1_lf_w2_unary\ts1_jumps_plain\ts1_jumps_fused\t\
         s2_lf_all_unary\ts2_lf_nonunary\ts2_jumps_plain\ts2_jumps_fused\t\
         s2_lazy_unary_plain\ts2_lazy_unary_fused\ts2_rep_unary_plain\ts2_rep_unary_fused\ts2_nonu_plain\ts2_nonu_fused\t\
         s2g_pure_steps\ts2g_pure_splits\ts2g_c_plain_steps\ts2g_c_plain_splits\ts2g_c_fused_steps\ts2g_c_fused_splits\t\
         s3_fl_jumps\ts3_group_steps\ts3_group_split_ops\t\
         distinct_l_runs_s0\tdistinct_f_bands_s3\tsuf_trie_edges\tsuf_trie_compacted\tpre_trie_edges\tpre_trie_compacted"
    )
    .unwrap();

    let mut tot = BlockCensus::default();
    let mut max_chain_all = 0u64;

    for (idx, (l_col, orig_ptr)) in slice.iter().enumerate() {
        let bc = analyze_block(idx, l_col, *orig_ptr);
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t\
             {}\t{}\t{}\t\
             {}\t{}\t{}\t{}\t{}\t{}",
            bc.blk,
            bc.n,
            bc.r,
            bc.r_w2,
            bc.k_anchors,
            bc.seeds_s0,
            bc.step0_hits,
            bc.step0_dead,
            bc.surv_s1,
            bc.c0_moves,
            bc.later_hits,
            bc.touch_stops,
            bc.fl_unary_bands,
            bc.c1_max_chain,
            bc.c1_jumps,
            bc.c2_pure_group_steps,
            bc.c2_pure_split_ops,
            bc.c2_with_c1_group_steps,
            bc.c2_with_c1_split_ops,
            bc.mv_fl_unary,
            bc.mv_span_multi,
            bc.mv_nonunary_singleton,
            bc.mv_multi_split_or_hit,
            bc.c3_k2_pieces,
            bc.c3_k2_build_ops,
            bc.c3_k2_jumps,
            bc.c3_k4_pieces,
            bc.c3_k4_build_ops,
            bc.c3_k4_jumps,
            bc.r_d_bands,
            bc.r_d_merged,
            bc.distinct_words,
            bc.dict_bytes,
            bc.c_word_unshared,
            bc.s0_fused_lf,
            bc.s1_lf_w2_unary,
            bc.s1_jumps_plain,
            bc.s1_jumps_fused,
            bc.s2_lf_all_unary,
            bc.s2_lf_nonunary,
            bc.s2_jumps_plain,
            bc.s2_jumps_fused,
            bc.s2_lazy_visited_unary_plain,
            bc.s2_lazy_visited_unary_fused,
            bc.s2_repeated_unary_plain,
            bc.s2_repeated_unary_fused,
            bc.s2_nonunary_steps_plain,
            bc.s2_nonunary_steps_fused,
            bc.s2g_pure_steps,
            bc.s2g_pure_splits,
            bc.s2g_c_plain_steps,
            bc.s2g_c_plain_splits,
            bc.s2g_c_fused_steps,
            bc.s2g_c_fused_splits,
            bc.s3_fl_jumps,
            bc.s3_group_steps,
            bc.s3_group_split_ops,
            bc.distinct_l_runs_s0,
            bc.distinct_f_bands_s3,
            bc.suf_trie_edges,
            bc.suf_trie_compacted,
            bc.pre_trie_edges,
            bc.pre_trie_compacted
        )
        .unwrap();

        tot.n += bc.n;
        tot.r += bc.r;
        tot.r_w2 += bc.r_w2;
        tot.k_anchors += bc.k_anchors;
        tot.seeds_s0 += bc.seeds_s0;
        tot.step0_hits += bc.step0_hits;
        tot.step0_dead += bc.step0_dead;
        tot.surv_s1 += bc.surv_s1;
        tot.c0_moves += bc.c0_moves;
        tot.later_hits += bc.later_hits;
        tot.touch_stops += bc.touch_stops;
        tot.fl_unary_bands += bc.fl_unary_bands;
        max_chain_all = max_chain_all.max(bc.c1_max_chain);
        tot.c1_jumps += bc.c1_jumps;
        tot.c2_pure_group_steps += bc.c2_pure_group_steps;
        tot.c2_pure_split_ops += bc.c2_pure_split_ops;
        tot.c2_with_c1_group_steps += bc.c2_with_c1_group_steps;
        tot.c2_with_c1_split_ops += bc.c2_with_c1_split_ops;
        tot.mv_fl_unary += bc.mv_fl_unary;
        tot.mv_span_multi += bc.mv_span_multi;
        tot.mv_nonunary_singleton += bc.mv_nonunary_singleton;
        tot.mv_multi_split_or_hit += bc.mv_multi_split_or_hit;
        tot.c3_k2_pieces += bc.c3_k2_pieces;
        tot.c3_k2_build_ops += bc.c3_k2_build_ops;
        tot.c3_k2_jumps += bc.c3_k2_jumps;
        tot.c3_k4_pieces += bc.c3_k4_pieces;
        tot.c3_k4_build_ops += bc.c3_k4_build_ops;
        tot.c3_k4_jumps += bc.c3_k4_jumps;
        tot.r_d_bands += bc.r_d_bands;
        tot.r_d_merged += bc.r_d_merged;
        tot.distinct_words += bc.distinct_words;
        tot.dict_bytes += bc.dict_bytes;
        tot.c_word_unshared += bc.c_word_unshared;
        tot.s0_fused_lf += bc.s0_fused_lf;
        tot.s1_lf_w2_unary += bc.s1_lf_w2_unary;
        tot.s1_jumps_plain += bc.s1_jumps_plain;
        tot.s1_jumps_fused += bc.s1_jumps_fused;
        tot.s2_lf_all_unary += bc.s2_lf_all_unary;
        tot.s2_lf_nonunary += bc.s2_lf_nonunary;
        tot.s2_jumps_plain += bc.s2_jumps_plain;
        tot.s2_jumps_fused += bc.s2_jumps_fused;
        tot.s2_lazy_visited_unary_plain += bc.s2_lazy_visited_unary_plain;
        tot.s2_lazy_visited_unary_fused += bc.s2_lazy_visited_unary_fused;
        tot.s2_repeated_unary_plain += bc.s2_repeated_unary_plain;
        tot.s2_repeated_unary_fused += bc.s2_repeated_unary_fused;
        tot.s2_nonunary_steps_plain += bc.s2_nonunary_steps_plain;
        tot.s2_nonunary_steps_fused += bc.s2_nonunary_steps_fused;
        tot.s2g_pure_steps += bc.s2g_pure_steps;
        tot.s2g_pure_splits += bc.s2g_pure_splits;
        tot.s2g_c_plain_steps += bc.s2g_c_plain_steps;
        tot.s2g_c_plain_splits += bc.s2g_c_plain_splits;
        tot.s2g_c_fused_steps += bc.s2g_c_fused_steps;
        tot.s2g_c_fused_splits += bc.s2g_c_fused_splits;
        tot.s3_fl_jumps += bc.s3_fl_jumps;
        tot.s3_group_steps += bc.s3_group_steps;
        tot.s3_group_split_ops += bc.s3_group_split_ops;
        tot.distinct_l_runs_s0 += bc.distinct_l_runs_s0;
        tot.distinct_f_bands_s3 += bc.distinct_f_bands_s3;
        tot.suf_trie_edges += bc.suf_trie_edges;
        tot.suf_trie_compacted += bc.suf_trie_compacted;
        tot.pre_trie_edges += bc.pre_trie_edges;
        tot.pre_trie_compacted += bc.pre_trie_compacted;
    }

    let nf = tot.n as f64;
    let c0f = tot.c0_moves as f64;
    println!(
        "=== Stage 2 Census Summary (split={split}, {} blocks, N={}) ===",
        slice.len(),
        tot.n
    );
    println!(
        "Exactness: PASS ({}/{} blocks byte-identical to walk; all jump arms exact)",
        slice.len(),
        slice.len()
    );
    println!(
        "Basics: r={} r_w2={} ({:.2}% r) k={} r_d_bands={} distinct_words={} dict_bytes={}",
        tot.r,
        tot.r_w2,
        100.0 * tot.r_w2 as f64 / tot.r as f64,
        tot.k_anchors,
        tot.r_d_bands,
        tot.distinct_words,
        tot.dict_bytes
    );
    println!(
        "Seeds: S0={} step0_hits={} step0_dead={} surv_S1={} later_hits={} touch_stops={}",
        tot.seeds_s0, tot.step0_hits, tot.step0_dead, tot.surv_s1, tot.later_hits, tot.touch_stops
    );
    println!(
        "--- CHASE ARMS (baseline C0 = {}, {:.4}n) ---",
        tot.c0_moves,
        c0f / nf
    );
    println!("  4-way move partition of C0 ({}):", tot.c0_moves);
    println!(
        "    (a) whole-band FL-unary:      {:>10} ({:5.2}%)",
        tot.mv_fl_unary,
        100.0 * tot.mv_fl_unary as f64 / c0f
    );
    println!(
        "    (b) non-unary span multi>=2:  {:>10} ({:5.2}%)",
        tot.mv_span_multi,
        100.0 * tot.mv_span_multi as f64 / c0f
    );
    println!(
        "    (c) non-unary singleton s=1:  {:>10} ({:5.2}%)",
        tot.mv_nonunary_singleton,
        100.0 * tot.mv_nonunary_singleton as f64 / c0f
    );
    println!(
        "    (d) multi split or hit/touch: {:>10} ({:5.2}%)",
        tot.mv_multi_split_or_hit,
        100.0 * tot.mv_multi_split_or_hit as f64 / c0f
    );
    println!("  C1 Whole-band FL-unary: fl_unary_bands={} ({:.2}% r_w2) max_chain={} jumps={} ({:.4}x C0) build<=r_w2={} total={}",
        tot.fl_unary_bands, 100.0 * tot.fl_unary_bands as f64 / tot.r_w2 as f64,
        max_chain_all, tot.c1_jumps, tot.c1_jumps as f64 / c0f, tot.r_w2, tot.r_w2 + tot.c1_jumps);
    println!(
        "  C2 Pure span-deferred: group_steps={} split_ops={} total={} ({:.4}x C0)",
        tot.c2_pure_group_steps,
        tot.c2_pure_split_ops,
        tot.c2_pure_group_steps + tot.c2_pure_split_ops,
        (tot.c2_pure_group_steps + tot.c2_pure_split_ops) as f64 / c0f
    );
    println!(
        "  C1+C2 Combined: group_steps={} split_ops={} total_no_build={} ({:.4}x C0) +build={}",
        tot.c2_with_c1_group_steps,
        tot.c2_with_c1_split_ops,
        tot.c2_with_c1_group_steps + tot.c2_with_c1_split_ops,
        (tot.c2_with_c1_group_steps + tot.c2_with_c1_split_ops) as f64 / c0f,
        tot.r_w2 + tot.c2_with_c1_group_steps + tot.c2_with_c1_split_ops
    );
    println!(
        "  C3 K=2 bounded-split: pieces={} build={} jumps={} ({:.4}x C0) total={}",
        tot.c3_k2_pieces,
        tot.c3_k2_build_ops,
        tot.c3_k2_jumps,
        tot.c3_k2_jumps as f64 / c0f,
        tot.c3_k2_build_ops + tot.c3_k2_jumps
    );
    println!(
        "  C3 K=4 bounded-split: pieces={} build={} jumps={} ({:.4}x C0) total={}",
        tot.c3_k4_pieces,
        tot.c3_k4_build_ops,
        tot.c3_k4_jumps,
        tot.c3_k4_jumps as f64 / c0f,
        tot.c3_k4_build_ops + tot.c3_k4_jumps
    );
    println!(
        "--- SPELLING ARMS (unshared={}, S0 two-ended fused={}) ---",
        tot.c_word_unshared, tot.s0_fused_lf
    );
    println!(
        "  S1 width>=2 LF-unary: unary_runs={} ({:.2}% r_w2) plain_jumps={} fused_jumps={}",
        tot.s1_lf_w2_unary,
        100.0 * tot.s1_lf_w2_unary as f64 / tot.r_w2 as f64,
        tot.s1_jumps_plain,
        tot.s1_jumps_fused
    );
    println!(
        "  S2 all-run LF-unary: unary_runs={} ({:.2}% r) nonunary_runs={} ({:.2}% r)",
        tot.s2_lf_all_unary,
        100.0 * tot.s2_lf_all_unary as f64 / tot.r as f64,
        tot.s2_lf_nonunary,
        100.0 * tot.s2_lf_nonunary as f64 / tot.r as f64
    );
    println!(
        "    S2 plain: jumps={} (nonu={}) lazy_unary={} rep_unary={} dedup_total={}",
        tot.s2_jumps_plain,
        tot.s2_nonunary_steps_plain,
        tot.s2_lazy_visited_unary_plain,
        tot.s2_repeated_unary_plain,
        tot.s2_nonunary_steps_plain + tot.s2_lazy_visited_unary_plain + tot.s2_repeated_unary_plain
    );
    println!(
        "    S2 fused: jumps={} (nonu={}) lazy_unary={} rep_unary={} dedup_total={}",
        tot.s2_jumps_fused,
        tot.s2_nonunary_steps_fused,
        tot.s2_lazy_visited_unary_fused,
        tot.s2_repeated_unary_fused,
        tot.s2_nonunary_steps_fused + tot.s2_lazy_visited_unary_fused + tot.s2_repeated_unary_fused
    );
    println!(
        "  S2_group pure (0 build): steps={} splits={} total={}",
        tot.s2g_pure_steps,
        tot.s2g_pure_splits,
        tot.s2g_pure_steps + tot.s2g_pure_splits
    );
    println!(
        "  S2_group + S2_all plain: steps={} splits={} ops_no_build={} (+r_build={})",
        tot.s2g_c_plain_steps,
        tot.s2g_c_plain_splits,
        tot.s2g_c_plain_steps + tot.s2g_c_plain_splits,
        tot.r + tot.s2g_c_plain_steps + tot.s2g_c_plain_splits
    );
    println!(
        "  S2_group + S2_all fused: steps={} splits={} ops_no_build={} (+r_build={})",
        tot.s2g_c_fused_steps,
        tot.s2g_c_fused_splits,
        tot.s2g_c_fused_steps + tot.s2g_c_fused_splits,
        tot.r + tot.s2g_c_fused_steps + tot.s2g_c_fused_splits
    );
    println!(
        "  S3 forward FL-unary: jumps={} | S3_group: steps={} split_ops={} total={}",
        tot.s3_fl_jumps,
        tot.s3_group_steps,
        tot.s3_group_split_ops,
        tot.s3_group_steps + tot.s3_group_split_ops
    );
    println!("--- COMBINATORIAL LOWER BOUNDS ---");
    println!(
        "  distinct L-runs visited in S0: {} ({:.2}% of r)",
        tot.distinct_l_runs_s0,
        100.0 * tot.distinct_l_runs_s0 as f64 / tot.r as f64
    );
    println!(
        "  distinct F-bands visited in S3: {} ({:.2}% of r)",
        tot.distinct_f_bands_s3,
        100.0 * tot.distinct_f_bands_s3 as f64 / tot.r as f64
    );
    println!(
        "  Suffix trie T_suf(V): uncompacted={} ({:.4}n) compacted={} ({:.2}x |V|)",
        tot.suf_trie_edges,
        tot.suf_trie_edges as f64 / nf,
        tot.suf_trie_compacted,
        tot.suf_trie_compacted as f64 / tot.distinct_words as f64
    );
    println!(
        "  Prefix trie T_pre(V): uncompacted={} ({:.4}n) compacted={} ({:.2}x |V|)",
        tot.pre_trie_edges,
        tot.pre_trie_edges as f64 / nf,
        tot.pre_trie_compacted,
        tot.pre_trie_compacted as f64 / tot.distinct_words as f64
    );
}
