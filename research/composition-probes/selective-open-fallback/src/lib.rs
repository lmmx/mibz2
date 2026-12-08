//! Selective partial contraction with Open-run-skipping fallback (`OpenCells`).
//!
//! Standalone `#![forbid(unsafe_code)]` library for investigation
//! `decoder-composition--selective-open-fallback` (frozen contract in `registration.md`).

#![forbid(unsafe_code)]

pub mod open_core;

use open_core::{emit_fwd, long_slot, long_word, repeat, OpenCore, INLINE, LONG, PROD_LIMIT};
use std::collections::HashMap;

// ============================================================================
// Part 1: Barrier-Safe Open-Embedded Hybrid Product Contract (Stage 0 Proofs)
// ============================================================================

/// A single barrier-safe multi-step shortcut on a labelled permutation `pi`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenShortcut {
    pub steps: usize,
    pub target: usize,
    pub word: Vec<u8>,
}

/// Certified Barrier-Safe Open-Embedded Hybrid Product `H_open`.
#[derive(Clone, Debug)]
pub struct OpenHybridContract {
    pub m: usize,
    pub n_bytes: usize,
    pub mark: usize,
    /// Base bijection `pi(u)` on `0..m`.
    pub pi: Vec<usize>,
    /// Non-empty base word `w(u)` for each retained row `u`.
    pub words: Vec<Vec<u8>>,
    /// Barrier rows (must contain `mark` and all multi-lane anchors).
    pub barriers: Vec<usize>,
    /// Optional shortcut per row (`Some` iff `u in S`).
    pub shortcuts: Vec<Option<OpenShortcut>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenContractError {
    LengthMismatch,
    NotABijection,
    RowOutOfRange(usize),
    EmptyBaseWord(usize),
    MarkNotInBarriers,
    ShortcutStepsTooSmall {
        row: usize,
        steps: usize,
    },
    BarrierCrossed {
        row: usize,
        step: usize,
        barrier: usize,
    },
    TargetMismatch {
        row: usize,
        expected: usize,
        got: usize,
    },
    WordMismatch {
        row: usize,
    },
}

/// Validate every invariant of `OpenHybridContract`.
pub fn validate_open_hybrid(h: &OpenHybridContract) -> Result<(), OpenContractError> {
    if h.pi.len() != h.m || h.words.len() != h.m || h.shortcuts.len() != h.m || h.m == 0 {
        return Err(OpenContractError::LengthMismatch);
    }
    if h.mark >= h.m {
        return Err(OpenContractError::RowOutOfRange(h.mark));
    }
    let mut seen = vec![false; h.m];
    for (u, &v) in h.pi.iter().enumerate() {
        if v >= h.m {
            return Err(OpenContractError::RowOutOfRange(v));
        }
        if seen[v] {
            return Err(OpenContractError::NotABijection);
        }
        seen[v] = true;
        if h.words[u].is_empty() {
            return Err(OpenContractError::EmptyBaseWord(u));
        }
    }
    let mut is_barrier = vec![false; h.m];
    for &b in &h.barriers {
        if b >= h.m {
            return Err(OpenContractError::RowOutOfRange(b));
        }
        is_barrier[b] = true;
    }
    if !is_barrier[h.mark] {
        return Err(OpenContractError::MarkNotInBarriers);
    }
    for (u, sc_opt) in h.shortcuts.iter().enumerate() {
        if let Some(sc) = sc_opt {
            if sc.steps < 2 {
                return Err(OpenContractError::ShortcutStepsTooSmall {
                    row: u,
                    steps: sc.steps,
                });
            }
            let mut cur = u;
            let mut expected_word = Vec::new();
            for step in 0..sc.steps {
                if step > 0 && is_barrier[cur] {
                    return Err(OpenContractError::BarrierCrossed {
                        row: u,
                        step,
                        barrier: cur,
                    });
                }
                expected_word.extend_from_slice(&h.words[cur]);
                cur = h.pi[cur];
            }
            if cur != sc.target {
                return Err(OpenContractError::TargetMismatch {
                    row: u,
                    expected: cur,
                    got: sc.target,
                });
            }
            if expected_word != sc.word {
                return Err(OpenContractError::WordMismatch { row: u });
            }
        }
    }
    Ok(())
}

/// Reference single-cursor emission on the base bijection `pi` (with periodic repeat if short cycle).
pub fn emit_base_reference(
    pi: &[usize],
    words: &[Vec<u8>],
    mark: usize,
    n_bytes: usize,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(n_bytes);
    let mut u = mark;
    for _ in 0..pi.len() {
        let w = &words[u];
        let take = w.len().min(n_bytes - out.len());
        out.extend_from_slice(&w[..take]);
        u = pi[u];
        if u == mark || out.len() >= n_bytes {
            break;
        }
    }
    repeat(n_bytes, &mut out);
    out
}

/// Single-cursor emission on `OpenHybridContract` (unified lookup: shortcut if present, else base).
pub fn emit_hybrid_single(h: &OpenHybridContract) -> (Vec<u8>, usize) {
    let mut out = Vec::with_capacity(h.n_bytes);
    let mut u = h.mark;
    let mut visits = 0usize;
    for _ in 0..h.m {
        let (w, next_u): (&[u8], usize) = match &h.shortcuts[u] {
            Some(sc) => (&sc.word, sc.target),
            None => (&h.words[u], h.pi[u]),
        };
        let take = w.len().min(h.n_bytes - out.len());
        out.extend_from_slice(&w[..take]);
        visits += 1;
        u = next_u;
        if u == h.mark || out.len() >= h.n_bytes {
            break;
        }
    }
    repeat(h.n_bytes, &mut out);
    (out, visits)
}

/// Multi-lane anchor emission on `OpenHybridContract` using `h.barriers` as tagged anchors.
/// Falls back cleanly to single-cursor emission if any anchor lies off `mark`'s cycle or budgets trip.
pub fn emit_hybrid_multilane(h: &OpenHybridContract) -> (Vec<u8>, bool) {
    let mut is_anchor = vec![false; h.m];
    let mut anchors = Vec::new();
    for &b in &h.barriers {
        if !is_anchor[b] {
            is_anchor[b] = true;
            anchors.push(b);
        }
    }
    // Ensure mark is anchor 0.
    if let Some(pos) = anchors.iter().position(|&x| x == h.mark) {
        anchors.swap(0, pos);
    } else {
        return (emit_hybrid_single(h).0, false);
    }
    let k = anchors.len();
    let mut seg_bytes: Vec<Vec<u8>> = vec![Vec::new(); k];
    let mut seg_end: Vec<usize> = vec![usize::MAX; k];
    let mut total_steps = 0usize;
    let mut bad = false;

    for (si, &start) in anchors.iter().enumerate() {
        let mut u = start;
        loop {
            if total_steps >= h.m {
                bad = true;
                break;
            }
            let (w, next_u): (&[u8], usize) = match &h.shortcuts[u] {
                Some(sc) => (&sc.word, sc.target),
                None => (&h.words[u], h.pi[u]),
            };
            seg_bytes[si].extend_from_slice(w);
            total_steps += 1;
            u = next_u;
            if is_anchor[u] {
                seg_end[si] = u;
                break;
            }
        }
        if bad {
            break;
        }
    }

    if !bad {
        // Stitch segments in cycle order starting from anchor 0 (`mark`).
        let mut out = Vec::with_capacity(h.n_bytes);
        let mut cur_anchor = 0usize;
        let mut used = vec![false; k];
        while !used[cur_anchor] && out.len() < h.n_bytes {
            used[cur_anchor] = true;
            let seg = &seg_bytes[cur_anchor];
            let take = seg.len().min(h.n_bytes - out.len());
            out.extend_from_slice(&seg[..take]);
            let end_u = seg_end[cur_anchor];
            if end_u == h.mark {
                break;
            }
            if let Some(next_idx) = anchors.iter().position(|&x| x == end_u) {
                cur_anchor = next_idx;
            } else {
                bad = true;
                break;
            }
        }
        if !bad && !out.is_empty() {
            repeat(h.n_bytes, &mut out);
            return (out, true);
        }
    }
    (emit_hybrid_single(h).0, false)
}

/// Deterministic xorshift64 PRNG for Stage 0 verification.
struct Rng64(u64);
impl Rng64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn gen_range(&mut self, bound: usize) -> usize {
        (self.next() as usize) % bound
    }
}

fn next_permutation(a: &mut [usize]) -> bool {
    if a.len() < 2 {
        return false;
    }
    let mut i = a.len() - 2;
    while a[i] >= a[i + 1] {
        if i == 0 {
            return false;
        }
        i -= 1;
    }
    let mut j = a.len() - 1;
    while a[j] <= a[i] {
        j -= 1;
    }
    a.swap(i, j);
    a[i + 1..].reverse();
    true
}

#[derive(Debug, Default)]
pub struct Stage0Report {
    pub exhaustive_bijections: usize,
    pub exhaustive_checks: usize,
    pub random_bijections: usize,
    pub random_checks: usize,
    pub invalid_rejections: usize,
    pub failures: usize,
}

/// Run Stage 0 exhaustive finite bijection & contract verification.
pub fn run_stage0_proof_verification() -> Stage0Report {
    let mut rep = Stage0Report::default();
    let mut rng = Rng64(0x2026_1202_CAFE_BABEu64);

    // 1. All 5,913 finite bijections for m = 1..=7 with multi-byte labels & barrier-safe shortcuts.
    for m in 1..=7usize {
        let mut pi: Vec<usize> = (0..m).collect();
        loop {
            rep.exhaustive_bijections += 1;
            let words: Vec<Vec<u8>> = (0..m)
                .map(|u| {
                    let len = 1 + (rng.gen_range(3));
                    (0..len)
                        .map(|j| b'a' + ((u * 7 + j * 3) % 26) as u8)
                        .collect()
                })
                .collect();
            let total_word_bytes: usize = words.iter().map(|w| w.len()).sum();

            // Check every mark in 0..m (and both full-block n = total_word_bytes and periodic wrap).
            for mark in 0..m {
                let mut barriers = vec![mark];
                if m >= 3 {
                    let b2 = (mark + m / 2) % m;
                    if b2 != mark {
                        barriers.push(b2);
                    }
                }
                let mut is_bar = vec![false; m];
                for &b in &barriers {
                    is_bar[b] = true;
                }
                // Build valid barrier-safe shortcuts on ~50% of rows where k>=2 doesn't cross a barrier.
                let mut shortcuts = vec![None; m];
                for (u, slot) in shortcuts.iter_mut().enumerate().take(m) {
                    if rng.gen_range(2) == 0 {
                        let max_k = 2 + rng.gen_range(3);
                        let mut cur = u;
                        let mut word = Vec::new();
                        let mut steps = 0usize;
                        for step in 0..max_k {
                            if step > 0 && is_bar[cur] {
                                break;
                            }
                            word.extend_from_slice(&words[cur]);
                            cur = pi[cur];
                            steps += 1;
                        }
                        if steps >= 2 {
                            *slot = Some(OpenShortcut {
                                steps,
                                target: cur,
                                word,
                            });
                        }
                    }
                }
                let h = OpenHybridContract {
                    m,
                    n_bytes: total_word_bytes,
                    mark,
                    pi: pi.clone(),
                    words: words.clone(),
                    barriers,
                    shortcuts,
                };
                if validate_open_hybrid(&h).is_err() {
                    rep.failures += 1;
                }
                let expected = emit_base_reference(&h.pi, &h.words, h.mark, h.n_bytes);
                let (got_single, _) = emit_hybrid_single(&h);
                let (got_multi, _) = emit_hybrid_multilane(&h);
                if got_single != expected || got_multi != expected {
                    rep.failures += 1;
                }
                rep.exhaustive_checks += 2;
            }
            if !next_permutation(&mut pi) {
                break;
            }
        }
    }

    // 2. 1,000 seeded random multi-cycle/periodic bijections (m in 8..=128) with 16 anchors.
    for _ in 0..1000 {
        let m = 8 + rng.gen_range(121);
        let mut pi: Vec<usize> = (0..m).collect();
        for i in (1..m).rev() {
            let j = rng.gen_range(i + 1);
            pi.swap(i, j);
        }
        let words: Vec<Vec<u8>> = (0..m)
            .map(|u| {
                let len = 1 + rng.gen_range(19);
                (0..len).map(|j| ((u * 31 + j * 17) & 0xFF) as u8).collect()
            })
            .collect();
        let n_bytes: usize = words.iter().map(|w| w.len()).sum();
        let mark = rng.gen_range(m);
        let mut barriers = vec![mark];
        let target_a = 16.min(m);
        while barriers.len() < target_a {
            let cand = rng.gen_range(m);
            if !barriers.contains(&cand) {
                barriers.push(cand);
            }
        }
        let mut is_bar = vec![false; m];
        for &b in &barriers {
            is_bar[b] = true;
        }
        let mut shortcuts = vec![None; m];
        for (u, slot) in shortcuts.iter_mut().enumerate().take(m) {
            if rng.gen_range(3) != 0 {
                let want = 2 + rng.gen_range(6);
                let mut cur = u;
                let mut word = Vec::new();
                let mut steps = 0usize;
                for step in 0..want {
                    if step > 0 && is_bar[cur] {
                        break;
                    }
                    word.extend_from_slice(&words[cur]);
                    cur = pi[cur];
                    steps += 1;
                }
                if steps >= 2 {
                    *slot = Some(OpenShortcut {
                        steps,
                        target: cur,
                        word,
                    });
                }
            }
        }
        let h = OpenHybridContract {
            m,
            n_bytes,
            mark,
            pi,
            words,
            barriers,
            shortcuts,
        };
        rep.random_bijections += 1;
        if validate_open_hybrid(&h).is_err() {
            rep.failures += 1;
        }
        let expected = emit_base_reference(&h.pi, &h.words, h.mark, h.n_bytes);
        let (got_single, _) = emit_hybrid_single(&h);
        let (got_multi, _) = emit_hybrid_multilane(&h);
        if got_single != expected || got_multi != expected {
            rep.failures += 1;
        }
        rep.random_checks += 2;
    }

    // 3. 5 explicit invalid-contract rejections.
    let base_ok = OpenHybridContract {
        m: 4,
        n_bytes: 4,
        mark: 0,
        pi: vec![1, 2, 3, 0],
        words: vec![vec![b'a'], vec![b'b'], vec![b'c'], vec![b'd']],
        barriers: vec![0, 2],
        shortcuts: vec![None; 4],
    };
    assert!(validate_open_hybrid(&base_ok).is_ok());
    // (a) Barrier crossed: shortcut from 1 of length 2 crosses barrier 2.
    let mut bad1 = base_ok.clone();
    bad1.shortcuts[1] = Some(OpenShortcut {
        steps: 2,
        target: 3,
        word: vec![b'b', b'c'],
    });
    if matches!(
        validate_open_hybrid(&bad1),
        Err(OpenContractError::BarrierCrossed { .. })
    ) {
        rep.invalid_rejections += 1;
    } else {
        rep.failures += 1;
    }
    // (b) Wrong target.
    let mut bad2 = base_ok.clone();
    bad2.shortcuts[0] = Some(OpenShortcut {
        steps: 2,
        target: 3,
        word: vec![b'a', b'b'],
    });
    if matches!(
        validate_open_hybrid(&bad2),
        Err(OpenContractError::TargetMismatch { .. })
    ) {
        rep.invalid_rejections += 1;
    } else {
        rep.failures += 1;
    }
    // (c) Wrong word.
    let mut bad3 = base_ok.clone();
    bad3.shortcuts[0] = Some(OpenShortcut {
        steps: 2,
        target: 2,
        word: vec![b'a', b'x'],
    });
    if matches!(
        validate_open_hybrid(&bad3),
        Err(OpenContractError::WordMismatch { .. })
    ) {
        rep.invalid_rejections += 1;
    } else {
        rep.failures += 1;
    }
    // (d) Steps < 2.
    let mut bad4 = base_ok.clone();
    bad4.shortcuts[0] = Some(OpenShortcut {
        steps: 1,
        target: 1,
        word: vec![b'a'],
    });
    if matches!(
        validate_open_hybrid(&bad4),
        Err(OpenContractError::ShortcutStepsTooSmall { .. })
    ) {
        rep.invalid_rejections += 1;
    } else {
        rep.failures += 1;
    }
    // (e) Non-bijection.
    let mut bad5 = base_ok;
    bad5.pi = vec![1, 1, 3, 0];
    if matches!(
        validate_open_hybrid(&bad5),
        Err(OpenContractError::NotABijection)
    ) {
        rep.invalid_rejections += 1;
    } else {
        rep.failures += 1;
    }

    rep
}

// ============================================================================
// Part 2: Exact OpenCore Builder + Barrier-Safe 4-Lane Bounded-Slab Walker
// ============================================================================

const SLAB: usize = 4 * 1024;
const ANCHORS: usize = 16;
const TAG: u32 = 1u32 << 31;
const MIN_LANES_ROWS: usize = 256;

/// Reusable 80 KiB bounded-slab 4-lane arena (exact architectural mirror of `src/open/lanes.rs`).
#[derive(Default)]
pub struct BoundedSlabArena {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl BoundedSlabArena {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }

    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }

    fn return_slab(&mut self, s: Box<[u8; SLAB]>) {
        self.slabs.push(s);
    }

    pub fn capacity_bytes(&self) -> usize {
        self.slabs.len() * SLAB
            + self.chunk_seg.capacity()
            + self.tails.capacity()
            + self.order.capacity() * 2
            + self.visited.capacity()
    }
}

/// Compute the deterministic 16 anchor rows matching `src/open/lanes.rs` (`mark + k*m/16 mod m`).
pub fn sample_anchors(m: usize, mark: u32) -> [u32; ANCHORS] {
    let mut anchors = [0u32; ANCHORS];
    let step = (m / ANCHORS).max(1);
    for (k, slot) in anchors.iter_mut().enumerate() {
        *slot = ((mark as usize + k * step) % m) as u32;
    }
    anchors
}

/// Check whether `OpenCore`'s current `edges`/`lens` can run the tagged 4-lane bounded-slab walk.
#[inline]
pub fn can_run_4lane(m: usize, words: usize, bits: u32, wide: bool) -> bool {
    !wide && m >= MIN_LANES_ROWS && words > 0 && (words - 1) <= ((u32::MAX >> 1) >> bits) as usize
}

struct SlabLane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

/// Bounded-slab 4-lane emitter matching `src/open/lanes.rs` (works identically on unmodified
/// `OpenCore` edges AND on barrier-safe patched `UnifiedOpenEdges` with zero dispatch branch!).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_bounded_4lane(
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    anchors: &[u32; ANCHORS],
    arena: &mut BoundedSlabArena,
    out: &mut Vec<u8>,
) -> u64 {
    let m = edges.len();
    if !can_run_4lane(m, lens.len(), bits, !extra.is_empty()) {
        emit_fwd(edges, extra, spelling, inline16, lens, n, mark, bits, out);
        return m as u64;
    }
    let mask = (1u32 << bits) - 1;
    let code_mask = (1u32 << (31 - bits)) - 1;

    // Verify all 16 anchors are distinct and in-range; tag bit 31.
    for (i, &a) in anchors.iter().enumerate() {
        if a as usize >= m || anchors[..i].contains(&a) {
            emit_fwd(edges, extra, spelling, inline16, lens, n, mark, bits, out);
            return m as u64;
        }
    }
    for &a in anchors {
        edges[a as usize] |= TAG;
    }

    arena.reset();
    out.clear();
    if out.capacity() < n + INLINE {
        out.reserve(n + INLINE - out.capacity());
    }

    let mut ends = [u32::MAX; ANCHORS];
    let mut tail_span = [(0u32, 0u16); ANCHORS];
    let mut next_seg = 0usize;
    let mut steps = 0usize;
    let mut bad = false;

    let mut active: Vec<SlabLane> = Vec::with_capacity(4);
    for _ in 0..4 {
        let slab = arena.take_slab();
        let mut lane = SlabLane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };
        if start_lane(
            &mut lane,
            &mut next_seg,
            &mut steps,
            &mut bad,
            m,
            n,
            bits,
            mask,
            code_mask,
            anchors,
            &mut ends,
            &mut tail_span,
            edges,
            spelling,
            inline16,
            lens,
            arena,
            out,
        ) {
            active.push(lane);
        } else {
            arena.return_slab(lane.slab);
        }
    }

    while !active.is_empty() && !bad {
        match active.len() {
            4 => run_k_lanes::<4>(
                &mut active,
                &mut steps,
                &mut bad,
                m,
                n,
                bits,
                mask,
                code_mask,
                edges,
                spelling,
                inline16,
                lens,
                arena,
                out,
            ),
            3 => run_k_lanes::<3>(
                &mut active,
                &mut steps,
                &mut bad,
                m,
                n,
                bits,
                mask,
                code_mask,
                edges,
                spelling,
                inline16,
                lens,
                arena,
                out,
            ),
            2 => run_k_lanes::<2>(
                &mut active,
                &mut steps,
                &mut bad,
                m,
                n,
                bits,
                mask,
                code_mask,
                edges,
                spelling,
                inline16,
                lens,
                arena,
                out,
            ),
            1 => run_k_lanes::<1>(
                &mut active,
                &mut steps,
                &mut bad,
                m,
                n,
                bits,
                mask,
                code_mask,
                edges,
                spelling,
                inline16,
                lens,
                arena,
                out,
            ),
            _ => unreachable!(),
        }
        if bad {
            break;
        }
        let mut idx = 0;
        while idx < active.len() {
            if edges[active[idx].j as usize] & TAG != 0 {
                let seg = active[idx].seg as usize;
                ends[seg] = active[idx].j;
                let off = active[idx].off as usize;
                if off == SLAB {
                    if out.len() + SLAB > n {
                        bad = true;
                        break;
                    }
                    out.extend_from_slice(&*active[idx].slab);
                    arena.chunk_seg.push(active[idx].seg);
                    active[idx].off = 0;
                } else if off > 0 {
                    let start = arena.tails.len() as u32;
                    arena.tails.extend_from_slice(&active[idx].slab[..off]);
                    tail_span[seg] = (start, off as u16);
                    active[idx].off = 0;
                }
                if !start_lane(
                    &mut active[idx],
                    &mut next_seg,
                    &mut steps,
                    &mut bad,
                    m,
                    n,
                    bits,
                    mask,
                    code_mask,
                    anchors,
                    &mut ends,
                    &mut tail_span,
                    edges,
                    spelling,
                    inline16,
                    lens,
                    arena,
                    out,
                ) {
                    let done = active.swap_remove(idx);
                    arena.return_slab(done.slab);
                    continue;
                }
            }
            idx += 1;
        }
    }

    for lane in active {
        arena.return_slab(lane.slab);
    }
    for &a in anchors {
        edges[a as usize] &= !TAG;
    }

    if !bad {
        // Order segments along the marked cycle starting at anchor 0 (`mark`).
        let mut seg_order = [0usize; ANCHORS];
        let mut seg_count = 0usize;
        let mut cur = 0usize;
        let mut seen = [false; ANCHORS];
        while !seen[cur] {
            seen[cur] = true;
            seg_order[seg_count] = cur;
            seg_count += 1;
            let end_u = ends[cur];
            if end_u == mark {
                break;
            }
            if let Some(pos) = anchors.iter().position(|&x| x == end_u) {
                cur = pos;
            } else {
                bad = true;
                break;
            }
        }

        if !bad {
            // Reorder chunks in-place into cycle order and splice segment tails backward.
            let mut rank = [u8::MAX; ANCHORS];
            for (r, &s) in seg_order[..seg_count].iter().enumerate() {
                rank[s] = r as u8;
            }
            let mut seg_chunks = [0usize; ANCHORS];
            for &cs in &arena.chunk_seg {
                if rank[cs as usize] != u8::MAX {
                    seg_chunks[cs as usize] += 1;
                }
            }
            let total_chunks: usize = seg_order[..seg_count].iter().map(|&s| seg_chunks[s]).sum();
            let total_tails: usize = seg_order[..seg_count]
                .iter()
                .map(|&s| tail_span[s].1 as usize)
                .sum();
            let cycle_bytes = total_chunks * SLAB + total_tails;

            if cycle_bytes > 0 && cycle_bytes <= n {
                // Only reorder if every emitted chunk belongs to the marked cycle; else fallback.
                if total_chunks == arena.chunk_seg.len() {
                    let mut seg_base = [0usize; ANCHORS];
                    let mut acc = 0usize;
                    for &s in &seg_order[..seg_count] {
                        seg_base[s] = acc;
                        acc += seg_chunks[s];
                    }
                    arena.order.resize(total_chunks, 0);
                    let mut cur_slot = seg_base;
                    for (ci, &cs) in arena.chunk_seg.iter().enumerate() {
                        let dst_slot = cur_slot[cs as usize];
                        cur_slot[cs as usize] += 1;
                        arena.order[dst_slot] = ci as u16;
                    }
                    // In-place permutation of `SLAB`-byte chunks in `out` using one recycled slab.
                    arena.visited.clear();
                    arena.visited.resize(total_chunks, false);
                    let mut tmp = arena.take_slab();
                    for start_i in 0..total_chunks {
                        if arena.visited[start_i] || arena.order[start_i] as usize == start_i {
                            arena.visited[start_i] = true;
                            continue;
                        }
                        tmp.copy_from_slice(&out[start_i * SLAB..(start_i + 1) * SLAB]);
                        let mut dst_i = start_i;
                        loop {
                            arena.visited[dst_i] = true;
                            let src_i = arena.order[dst_i] as usize;
                            if src_i == start_i {
                                out[dst_i * SLAB..(dst_i + 1) * SLAB].copy_from_slice(&*tmp);
                                break;
                            }
                            let (src_lo, dst_lo) = (src_i * SLAB, dst_i * SLAB);
                            out.copy_within(src_lo..src_lo + SLAB, dst_lo);
                            dst_i = src_i;
                        }
                    }
                    arena.return_slab(tmp);

                    // Backward shift to insert tails in-place.
                    out.resize(cycle_bytes, 0);
                    let mut write_end = cycle_bytes;
                    let mut chunk_end = total_chunks;
                    for &s in seg_order[..seg_count].iter().rev() {
                        let (t_off, t_len) = tail_span[s];
                        let t_len = t_len as usize;
                        if t_len > 0 {
                            write_end -= t_len;
                            let t_off = t_off as usize;
                            out[write_end..write_end + t_len]
                                .copy_from_slice(&arena.tails[t_off..t_off + t_len]);
                        }
                        let nc = seg_chunks[s];
                        if nc > 0 {
                            let bytes = nc * SLAB;
                            chunk_end -= nc;
                            let src_pos = chunk_end * SLAB;
                            write_end -= bytes;
                            if src_pos != write_end {
                                out.copy_within(src_pos..src_pos + bytes, write_end);
                            }
                        }
                    }
                    repeat(n, out);
                    return steps as u64;
                }
            }
        }
    }

    // Safe fallback to exact single-cursor emission (matching `src/open/lanes.rs`).
    emit_fwd(edges, extra, spelling, inline16, lens, n, mark, bits, out);
    steps as u64
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn write_word_to_slab(
    lane: &mut SlabLane,
    code: usize,
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    arena: &mut BoundedSlabArena,
    out: &mut Vec<u8>,
    bad: &mut bool,
) {
    let len = lens[code];
    let o = lane.off as usize;
    if len != LONG && o <= SLAB - INLINE {
        lane.slab[o..o + INLINE].copy_from_slice(&inline16[code]);
        lane.off = (o + len as usize) as u16;
    } else {
        spill_word_to_slab(lane, code, len, spelling, inline16, n, arena, out, bad);
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn spill_word_to_slab(
    lane: &mut SlabLane,
    code: usize,
    len: u8,
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    n: usize,
    arena: &mut BoundedSlabArena,
    out: &mut Vec<u8>,
    bad: &mut bool,
) {
    let mut word = if len == LONG {
        long_word(&inline16[code], spelling)
    } else {
        &inline16[code][..len as usize]
    };
    while !word.is_empty() {
        let o = lane.off as usize;
        let take = word.len().min(SLAB - o);
        lane.slab[o..o + take].copy_from_slice(&word[..take]);
        let next_o = o + take;
        lane.off = next_o as u16;
        word = &word[take..];
        if next_o == SLAB {
            if out.len() + SLAB > n {
                *bad = true;
                return;
            }
            out.extend_from_slice(&*lane.slab);
            arena.chunk_seg.push(lane.seg);
            lane.off = 0;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn start_lane(
    lane: &mut SlabLane,
    next_seg: &mut usize,
    steps: &mut usize,
    bad: &mut bool,
    m: usize,
    n: usize,
    bits: u32,
    mask: u32,
    code_mask: u32,
    anchors: &[u32; ANCHORS],
    ends: &mut [u32; ANCHORS],
    tail_span: &mut [(u32, u16); ANCHORS],
    edges: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    arena: &mut BoundedSlabArena,
    out: &mut Vec<u8>,
) -> bool {
    loop {
        if *next_seg == ANCHORS || *bad || *steps >= m {
            if *next_seg < ANCHORS && *steps >= m {
                *bad = true;
            }
            return false;
        }
        let seg = *next_seg;
        *next_seg += 1;
        lane.seg = seg as u8;
        lane.off = 0;
        let edge = edges[anchors[seg] as usize] & !TAG;
        lane.j = edge & mask;
        let code = ((edge >> bits) & code_mask) as usize;
        write_word_to_slab(lane, code, spelling, inline16, lens, n, arena, out, bad);
        *steps += 1;
        if *bad {
            return false;
        }
        if edges[lane.j as usize] & TAG != 0 {
            ends[seg] = lane.j;
            let off = lane.off as usize;
            if off == SLAB {
                if out.len() + SLAB > n {
                    *bad = true;
                    return false;
                }
                out.extend_from_slice(&*lane.slab);
                arena.chunk_seg.push(lane.seg);
                lane.off = 0;
            } else if off > 0 {
                let start = arena.tails.len() as u32;
                arena.tails.extend_from_slice(&lane.slab[..off]);
                tail_span[seg] = (start, off as u16);
                lane.off = 0;
            }
            continue;
        }
        return true;
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_k_lanes<const K: usize>(
    active: &mut [SlabLane],
    steps: &mut usize,
    bad: &mut bool,
    m: usize,
    n: usize,
    bits: u32,
    mask: u32,
    code_mask: u32,
    edges: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    arena: &mut BoundedSlabArena,
    out: &mut Vec<u8>,
) {
    let lanes = &mut active[..K];
    let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
    let mut off: [usize; K] = std::array::from_fn(|i| lanes[i].off as usize);
    let iters = (m.saturating_sub(*steps)) / K;
    let mut done = 0usize;

    while done < iters {
        let mut e = [0u32; K];
        let mut hit = 0u32;
        for i in 0..K {
            let v = edges[j[i] as usize];
            e[i] = v;
            hit |= v;
        }
        if hit & TAG != 0 {
            break;
        }
        done += 1;
        for i in 0..K {
            let edge = e[i];
            j[i] = edge & mask;
            let code = ((edge >> bits) & code_mask) as usize;
            let len = lens[code];
            let o = off[i];
            if len != LONG && o <= SLAB - INLINE {
                lanes[i].slab[o..o + INLINE].copy_from_slice(&inline16[code]);
                off[i] = o + len as usize;
            } else {
                lanes[i].off = o as u16;
                spill_word_to_slab(
                    &mut lanes[i],
                    code,
                    len,
                    spelling,
                    inline16,
                    n,
                    arena,
                    out,
                    bad,
                );
                off[i] = lanes[i].off as usize;
                if *bad {
                    break;
                }
            }
        }
        if *bad {
            break;
        }
    }

    *steps += done * K;
    for i in 0..K {
        lanes[i].j = j[i];
        lanes[i].off = off[i] as u16;
    }
    if done == iters && !*bad {
        // Check if any lane actually hit TAG on the boundary; otherwise budget exhausted.
        let mut any_hit = false;
        for i in 0..K {
            if edges[j[i] as usize] & TAG != 0 {
                any_hit = true;
                break;
            }
        }
        if !any_hit && *steps + K > m {
            *bad = true;
        }
    }
}

/// Helper: run `OpenCore`'s exact construction (matching `src/open.rs`) from `records: &[u16]`.
pub struct OpenBuilt {
    pub m: usize,
    pub mark: u32,
    pub bits: u32,
    pub wide: bool,
    pub bands: usize,
    pub words: usize,
    pub cursors: [usize; 256],
}

pub fn construct_open_core(
    core: &mut OpenCore,
    records: &[u16],
    n: u32,
    p: u32,
    out: &mut Vec<u8>,
) -> Option<OpenBuilt> {
    let cap = open_core::open_cap(records.len(), n as usize, p, false)?;
    let (_, _, f, heads, cursors) = core.run_a6a_a6b_outq(records, n, p, PROD_LIMIT, out);
    if f.m > cap.m {
        return None;
    }
    let (bits, wide) = core.wire_forward_outq(f.m as usize, &heads, &cursors, out);
    Some(OpenBuilt {
        m: f.m as usize,
        mark: f.mark,
        bits,
        wide,
        bands: core.bands.len(),
        words: core.lens.len(),
        cursors,
    })
}

/// Extract word slice for `code` from `OpenCore`'s `inline16`/`lens`/`spelling`.
#[inline(always)]
pub fn core_word<'a>(
    code: usize,
    inline16: &'a [[u8; INLINE]],
    lens: &[u8],
    spelling: &'a [u8],
) -> &'a [u8] {
    let len = lens[code];
    if len != LONG {
        &inline16[code][..len as usize]
    } else {
        long_word(&inline16[code], spelling)
    }
}

/// Append a new word to `OpenCore`'s dictionary (`inline16`, `lens`, `spelling`), returning its code.
#[inline]
pub fn push_core_word(
    word: &[u8],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let code = lens.len() as u32;
    if word.len() <= INLINE {
        let mut slot = [0u8; INLINE];
        slot[..word.len()].copy_from_slice(word);
        inline16.push(slot);
        lens.push(word.len() as u8);
    } else {
        let start = spelling.len() as u32;
        spelling.extend_from_slice(word);
        let end = spelling.len() as u32;
        inline16.push(long_slot(start, end));
        lens.push(LONG);
    }
    code
}

// ============================================================================
// Part 3: Stage 0 Structural Census of pi_open + Top-3gram Open-Fallback Oracle
// ============================================================================

#[derive(Default, Debug, Clone)]
pub struct OpenGraphCensus {
    pub blocks: usize,
    pub total_n: u64,
    pub total_m: u64,
    pub total_bands: u64,
    pub total_orig_words: u64,
    pub total_free_codes: u64,
    /// Rows inside exact affine runs (`same code && next[u+1] == next[u] + 1`) of width >= w.
    pub affine_rows_ge2: u64,
    pub affine_rows_ge4: u64,
    pub affine_rows_ge8: u64,
    /// Rows inside same-code bands (`OpenCore.bands`) of span >= w.
    pub band_rows_ge4: u64,
    pub band_rows_ge16: u64,
    pub band_rows_ge64: u64,
    /// 2-step `(code(u), code(next(u)))` pair contraction potential (barrier-safe, reuse >= tau).
    pub pair2_rows_t2: u64,
    pub pair2_rows_t4: u64,
    pub pair2_rows_t8: u64,
    pub pair2_rows_t16: u64,
    pub pair2_distinct_t4: u64,
    pub pair2_distinct_t8: u64,
    /// Short-word (`len <= 4`) 2-step pair rows with reuse >= 4 / 8.
    pub short_pair2_rows_t4: u64,
    pub short_pair2_rows_t8: u64,
    /// Monotone band-pair contractions (same band `b` -> same `code2`, width >= tau).
    pub band_pair_rows_t4: u64,
    pub band_pair_rows_t8: u64,
    pub band_pair_distinct_t4: u64,
    pub band_pair_distinct_t8: u64,
    /// Multi-step (up to 4-step) greedy barrier-safe reuse >= 4 contraction visits on pi_open.
    pub multistep_t4_visits: u64,
    pub multistep_t4_words_added: u64,
    pub multistep_t8_visits: u64,
    pub multistep_t8_words_added: u64,
}

/// Analyse `OpenCore`'s constructed retained-row graph `pi_open` on one block.
pub fn census_open_graph_block(
    core: &OpenCore,
    built: &OpenBuilt,
    n: usize,
    acc: &mut OpenGraphCensus,
) {
    let m = built.m;
    let mask = (1u32 << built.bits) - 1;
    let code_cap = if built.wide {
        0
    } else {
        (1usize << (31 - built.bits)).saturating_sub(built.words)
    };

    acc.blocks += 1;
    acc.total_n += n as u64;
    acc.total_m += m as u64;
    acc.total_bands += built.bands as u64;
    acc.total_orig_words += built.words as u64;
    acc.total_free_codes += code_cap as u64;

    if built.wide || m < 16 {
        return;
    }

    let edges = &core.edges[..m];
    let bits = built.bits;

    // 1. Exact affine runs: consecutive u with same code and next[u+1] == next[u] + 1.
    let mut u = 0usize;
    while u < m {
        let e0 = edges[u];
        let c0 = e0 >> bits;
        let mut nx = e0 & mask;
        let mut w = 1usize;
        while u + w < m {
            let ew = edges[u + w];
            if (ew >> bits) == c0 && (ew & mask) == nx + 1 {
                nx += 1;
                w += 1;
            } else {
                break;
            }
        }
        if w >= 2 {
            acc.affine_rows_ge2 += w as u64;
        }
        if w >= 4 {
            acc.affine_rows_ge4 += w as u64;
        }
        if w >= 8 {
            acc.affine_rows_ge8 += w as u64;
        }
        u += w;
    }

    // 2. Band spans in `core.bands`.
    let mut k = 0u32;
    for b in &core.bands {
        let span = (b.end() - k) as usize;
        k = b.end();
        if span >= 4 {
            acc.band_rows_ge4 += span as u64;
        }
        if span >= 16 {
            acc.band_rows_ge16 += span as u64;
        }
        if span >= 64 {
            acc.band_rows_ge64 += span as u64;
        }
    }

    // 3. 2-step `(code(u), code(next(u)))` pair frequency census (excluding barrier targets).
    let anchors = sample_anchors(m, built.mark);
    let mut is_bar = vec![false; m];
    for &a in &anchors {
        if (a as usize) < m {
            is_bar[a as usize] = true;
        }
    }
    let mut pair_counts: HashMap<u64, u32> = HashMap::with_capacity(m / 4);
    for row in 0..m {
        let e1 = edges[row];
        let c1 = e1 >> bits;
        let v = (e1 & mask) as usize;
        if is_bar[v] {
            continue;
        }
        let c2 = edges[v] >> bits;
        let key = (u64::from(c1) << 32) | u64::from(c2);
        *pair_counts.entry(key).or_insert(0) += 1;
    }
    for (&key, &cnt) in &pair_counts {
        let c1 = (key >> 32) as usize;
        let len1 = core.lens[c1];
        let short1 = len1 != LONG && len1 <= 4;
        if cnt >= 2 {
            acc.pair2_rows_t2 += u64::from(cnt);
        }
        if cnt >= 4 {
            acc.pair2_rows_t4 += u64::from(cnt);
            acc.pair2_distinct_t4 += 1;
            if short1 {
                acc.short_pair2_rows_t4 += u64::from(cnt);
            }
        }
        if cnt >= 8 {
            acc.pair2_rows_t8 += u64::from(cnt);
            acc.pair2_distinct_t8 += 1;
            if short1 {
                acc.short_pair2_rows_t8 += u64::from(cnt);
            }
        }
        if cnt >= 16 {
            acc.pair2_rows_t16 += u64::from(cnt);
        }
    }

    // 4. Band-local pair counts (grouping rows within each band `dst..dst+span` by `code(next(u))`).
    let mut k2 = 0u32;
    let mut local_map: HashMap<u32, u32> = HashMap::new();
    for b in &core.bands {
        let span = (b.end() - k2) as usize;
        k2 = b.end();
        if span < 4 {
            continue;
        }
        let dst = b.dst() as usize;
        local_map.clear();
        for &e1 in &edges[dst..dst + span] {
            let v = (e1 & mask) as usize;
            if is_bar[v] {
                continue;
            }
            let c2 = edges[v] >> bits;
            *local_map.entry(c2).or_insert(0) += 1;
        }
        for &cnt in local_map.values() {
            if cnt >= 4 {
                acc.band_pair_rows_t4 += u64::from(cnt);
                acc.band_pair_distinct_t4 += 1;
            }
            if cnt >= 8 {
                acc.band_pair_rows_t8 += u64::from(cnt);
                acc.band_pair_distinct_t8 += 1;
            }
        }
    }
}

// ============================================================================
// Part 4: Q1 Exact Top-3gram Selective Contraction + OpenCells Fallback Oracle
// ============================================================================

/// Exact block geometry (L, F, FL, LF, top-3gram interval A, Open retained mask) for Q1.
pub struct Q1BlockGeom {
    pub n: usize,
    pub orig_ptr: usize,
    pub l: Vec<u8>,
    pub f: Vec<u8>,
    pub fl: Vec<u32>,
    pub lf: Vec<u32>,
    pub c_start: [u32; 256],
    pub top3_lo: usize,
    pub top3_hi: usize,
    pub open_retained: Vec<bool>,
}

impl Q1BlockGeom {
    pub fn from_l(l: Vec<u8>, orig_ptr: usize) -> Self {
        let n = l.len();
        let mut counts = [0u32; 256];
        for &b in &l {
            counts[b as usize] += 1;
        }
        let mut c_start = [0u32; 256];
        let mut acc = 0u32;
        for c in 0..256 {
            c_start[c] = acc;
            acc += counts[c];
        }
        let mut f = vec![0u8; n];
        for c in 0..256 {
            let s = c_start[c] as usize;
            let e = s + counts[c] as usize;
            f[s..e].fill(c as u8);
        }
        let mut lf = vec![0u32; n];
        let mut fl = vec![0u32; n];
        let mut next = c_start;
        for (i, &b) in l.iter().enumerate() {
            let j = next[b as usize];
            next[b as usize] = j + 1;
            lf[i] = j;
            fl[j as usize] = i as u32;
        }

        // Open retained rows: thin L-runs of length <= 16 plus orig_ptr.
        let mut open_retained = vec![false; n];
        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            if j - i <= PROD_LIMIT as usize {
                open_retained[i..j].fill(true);
            }
            i = j;
        }
        open_retained[orig_ptr] = true;

        // Exact top-3gram F-interval A = [lo, hi) (maximal 3-byte prefix bucket in F).
        let (mut best_lo, mut best_hi) = (0usize, 0usize);
        let mut r = 0usize;
        while r < n {
            let b0 = f[r];
            let r1 = fl[r] as usize;
            let b1 = f[r1];
            let r2 = fl[r1] as usize;
            let b2 = f[r2];
            let mut e = r + 1;
            while e < n {
                if f[e] != b0 {
                    break;
                }
                let e1 = fl[e] as usize;
                if f[e1] != b1 {
                    break;
                }
                let e2 = fl[e1] as usize;
                if f[e2] != b2 {
                    break;
                }
                e += 1;
            }
            if e - r > best_hi - best_lo {
                best_lo = r;
                best_hi = e;
            }
            r = e;
        }

        Self {
            n,
            orig_ptr,
            l,
            f,
            fl,
            lf,
            c_start,
            top3_lo: best_lo,
            top3_hi: best_hi,
            open_retained,
        }
    }
}

pub type Top3ShortcutTable = Vec<Option<(u32, Vec<u8>)>>;

/// Theorem 2 exact reuse-gated pruned backward-LF trie from A = [lo, hi).
pub fn build_pruned_top3_shortcuts(geom: &Q1BlockGeom, tau: usize) -> (Top3ShortcutTable, u64) {
    let lo = geom.top3_lo;
    let hi = geom.top3_hi;
    let width = hi - lo;
    let mut result: Vec<Option<(u32, Vec<u8>)>> = vec![None; width];
    if width < tau || width == 0 {
        return (result, 0);
    }

    // Build exact L-run ranges for fast LF range splitting.
    // Simple exact DFS over `(row_lo, row_hi, target_lo, rev_word)` in F-space!
    // At root: we want rows `x in A` whose forward walk `FL^k(x)` first returns to `A`.
    // Equivalently, walking backward `LF` from `y in A`:
    //   Start from interval `[lo, hi)` (where each `y` is a target in `A`).
    //   Take 1 backward step `LF`: partition `[lo, hi)` by `L[y]` into sub-intervals `[a_c, b_c)`.
    //   For each sub-interval `[a_c, b_c)` with width `>= tau`:
    //     Rows inside `[a_c, b_c) ∩ [lo, hi)` are COMPLETE first-returns of length `depth`!
    //     Rows inside `[a_c, b_c) \ [lo, hi)` continue backward DFS!
    // Wait: to recover the exact `target_y in [lo, hi)` for each starting row `x in [a_c, b_c) ∩ [lo, hi)`:
    //   Notice `LF^d` is ORDER-PRESERVING on every equal-word sub-interval!
    //   So if a node has `(src_lo, src_hi)` and corresponding targets are NOT necessarily contiguous in `A`,
    //   Wait: `LF` maps a contiguous subset of rows with byte `c` to a contiguous subset,
    //   so the targets in `A` are tracked via an explicit target-list or simply `target = FL^depth(x)`
    //   at leaves (since we only emit leaves in `A` with width >= tau, and total emitted leaves <= |A|!).
    //   Even simpler: since `LF` preserves relative order, store `(node_lo, node_hi, depth)` and at
    //   any leaf `[s, e) ⊆ A` with `e - s >= tau` and `depth >= 2`, compute `target` in `O(e - s)`
    //   directly? Wait: we already know the exact `LF` inverse map `fl`!
    //   Actually, maintaining `targets: Vec<u32>` along the DFS is exact and O(1) per row? No, we don't
    //   want O(n) per depth — we only care about `trie_steps` and exact `target`!
    //   WAIT: if we track `(cur_lo, cur_hi, word_rev)` and at every intersection `[s, e) = [cur_lo, cur_hi) ∩ [lo, hi)`:
    //   if `e - s >= tau` and `depth >= 2`, then EVERY `x in s..e` has the EXACT SAME word `w = rev(word_rev)`
    //   of length `depth`, and its target is simply `FL^depth(x)` (computed once per hit row — total across
    //   ALL hits is `<= n` bytes)!
    let mut trie_steps = 0u64;
    let mut stack: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    stack.push((lo, hi, Vec::new()));

    // Precompute byte-bucket helpers using exact rank/count on `l[a..b]`:
    // Even faster: precompute L-runs or direct scan when `b - a` is small, or binary search on
    // per-byte position lists `byte_pos[c]`!
    let mut byte_pos: Vec<Vec<u32>> = vec![Vec::new(); 256];
    for (idx, &b) in geom.l.iter().enumerate() {
        byte_pos[b as usize].push(idx as u32);
    }

    while let Some((cur_lo, cur_hi, rev_word)) = stack.pop() {
        let len = cur_hi - cur_lo;
        if len < tau {
            continue;
        }
        trie_steps += 1;

        // Partition `[cur_lo, cur_hi)` by `L[row]`:
        // For small intervals (`<= 64`), scan directly; for larger intervals, binary-search `byte_pos`.
        let mut children: Vec<(u8, usize, usize)> = Vec::new();
        if len <= 64 {
            let mut seen_bytes = [0u8; 64];
            let mut n_seen = 0usize;
            let mut b_cnt = [0u32; 256];
            let mut b_first = [0u32; 256];
            for row in cur_lo..cur_hi {
                let b = geom.l[row];
                let bi = b as usize;
                if b_cnt[bi] == 0 {
                    seen_bytes[n_seen] = b;
                    n_seen += 1;
                    b_first[bi] = geom.lf[row];
                }
                b_cnt[bi] += 1;
            }
            for &b in &seen_bytes[..n_seen] {
                let bi = b as usize;
                let cnt = b_cnt[bi] as usize;
                if cnt >= tau {
                    let s = b_first[bi] as usize;
                    children.push((b, s, s + cnt));
                }
            }
        } else {
            for (b, pos) in byte_pos.iter().enumerate().take(256) {
                if pos.len() < tau {
                    continue;
                }
                let r_lo = pos.partition_point(|&x| (x as usize) < cur_lo);
                if r_lo >= pos.len() || (pos[r_lo] as usize) >= cur_hi {
                    continue;
                }
                let r_hi = pos.partition_point(|&x| (x as usize) < cur_hi);
                let cnt = r_hi - r_lo;
                if cnt >= tau {
                    let s = geom.c_start[b] as usize + r_lo;
                    children.push((b as u8, s, s + cnt));
                }
            }
        }

        for (b, child_lo, child_hi) in children {
            let mut next_rev = rev_word.clone();
            next_rev.push(b);
            let depth = next_rev.len();

            // Intersect `[child_lo, child_hi)` with `A = [lo, hi)`.
            let hit_lo = child_lo.max(lo);
            let hit_hi = child_hi.min(hi);
            if hit_lo < hit_hi {
                if hit_hi - hit_lo >= tau && depth >= 2 {
                    let mut word = next_rev.clone();
                    word.reverse();
                    for x in hit_lo..hit_hi {
                        let mut y = x;
                        for _ in 0..depth {
                            y = geom.fl[y] as usize;
                        }
                        debug_assert!(y >= lo && y < hi);
                        result[x - lo] = Some((y as u32, word.clone()));
                    }
                }
                // Continue non-A left and right sub-intervals (strictly outside A!).
                if child_lo < hit_lo && hit_lo - child_lo >= tau {
                    stack.push((child_lo, hit_lo, next_rev.clone()));
                }
                if hit_hi < child_hi && child_hi - hit_hi >= tau {
                    stack.push((hit_hi, child_hi, next_rev));
                }
            } else {
                stack.push((child_lo, child_hi, next_rev));
            }
        }
    }

    (result, trie_steps)
}

/// Prebuilt Q1 Formulation 1A / 1B: `OpenCells` retained-row graph `R_plus = R ∪ A`
/// embedded with zero-branch unified `edges[0..m']`!
///
/// Every row `u` in `R_plus` (either an Open retained row `x in R`, or a top-3gram entry row `x in A`)
/// has ONE unified edge `(code << bits) | next_u`:
/// - If `x in S_tau(A)` (reused `top_3gram` shortcut, `U_1 = 0`): jumps directly across `k >= 2` bytes
///   to `y = target(x) in A ⊆ R_plus` (skipping ALL intermediate Open & thick rows in 1 visit!)
/// - Else (`x in R_plus \ S_tau(A)`, including the skipped 17% singletons!): executes the exact
///   `OpenCells` run-skipping jump to the next row in `R_plus` (skipping ALL thick L-runs in 1 visit!)
///
/// Zero selector bitmap, zero separate fallback table, zero branch between shortcut & Open fallback!
pub struct UnifiedTop3OpenHybrid {
    pub n: usize,
    pub m_plus: usize,
    pub mark_u: u32,
    pub bits: u32,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub spelling: Vec<u8>,
    pub anchors: [u32; ANCHORS],
    // Census stats
    pub tau: usize,
    pub trie_steps: u64,
    pub short_hits: u64,
    pub short_bytes: u64,
    pub open_fb_visits: u64,
    pub open_fb_bytes: u64,
    pub total_visits: u64,
    pub shortcut_words: usize,
    pub u1_shortcut_bytes: u64,
}

impl UnifiedTop3OpenHybrid {
    pub fn build_prebuilt(geom: &Q1BlockGeom, tau: usize) -> Self {
        let n = geom.n;
        let lo = geom.top3_lo;
        let hi = geom.top3_hi;

        // 1. Pruned top-3gram shortcuts S_tau(A) via Theorem 2.
        let (top3_sc, trie_steps) = build_pruned_top3_shortcuts(geom, tau);

        // 2. Define retained set R_plus = Open retained rows R ∪ A (so every top_3gram start & target is in R_plus!).
        //    Wait: even tighter! Only rows in `S_tau(A)` and their targets need to be in `R_plus`,
        //    OR simply `R ∪ {x in A : top3_sc[x-lo].is_some()}` + targets of `S_tau(A)`!
        //    Check: if `x in A \ S_tau(A)` is inside a thick strip (not in R) and NOT a target of any shortcut,
        //    we don't even need `x` in `R_plus` — an Open edge skips right over it!
        //    Let's include `R ∪ {x in A : top3_sc[x-lo].is_some()} ∪ {target(x) : x in S_tau(A)}`!
        let mut keep = geom.open_retained.clone();
        for (off, sc_opt) in top3_sc.iter().enumerate() {
            if let Some((tgt, _)) = sc_opt {
                keep[lo + off] = true;
                keep[*tgt as usize] = true;
            }
        }
        keep[geom.orig_ptr] = true;

        let mut row_to_u = vec![u32::MAX; n];
        let mut u_to_row = Vec::new();
        for (x, &k) in keep.iter().enumerate() {
            if k {
                row_to_u[x] = u_to_row.len() as u32;
                u_to_row.push(x as u32);
            }
        }
        let m_plus = u_to_row.len();
        let mark_u = row_to_u[geom.orig_ptr];
        let bits = (u32::BITS - (m_plus.saturating_sub(1) as u32).leading_zeros()).max(1);

        // 3. Pick 16 barrier anchors BEFORE installing shortcuts so no shortcut ever crosses an anchor!
        let anchors = sample_anchors(m_plus, mark_u);
        let mut is_bar_row = vec![false; n];
        for &a in &anchors {
            if (a as usize) < m_plus {
                is_bar_row[u_to_row[a as usize] as usize] = true;
            }
        }

        // 4. Build unified dictionary (`inline16`, `lens`, `spelling`) and `raw_next`/`raw_code`.
        let mut inline16: Vec<[u8; INLINE]> = Vec::new();
        let mut lens: Vec<u8> = Vec::new();
        let mut spelling: Vec<u8> = Vec::new();
        let mut word_map: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut raw_next = vec![0u32; m_plus];
        let mut raw_code = vec![0u32; m_plus];
        let mut is_shortcut_u = vec![false; m_plus];
        let mut sc_word_use: HashMap<u32, u32> = HashMap::new();
        let mut tmp = Vec::new();

        for (u, &x_u32) in u_to_row.iter().enumerate() {
            let x = x_u32 as usize;
            let mut used_shortcut = false;
            if x >= lo && x < hi {
                if let Some((tgt, ref word)) = top3_sc[x - lo] {
                    // Check barrier safety along the skipped interior rows.
                    let mut crosses_bar = false;
                    let mut cur = geom.fl[x] as usize;
                    for _ in 1..word.len() {
                        if is_bar_row[cur] {
                            crosses_bar = true;
                            break;
                        }
                        cur = geom.fl[cur] as usize;
                    }
                    if !crosses_bar {
                        let code = if let Some(&id) = word_map.get(word) {
                            id
                        } else {
                            let id = push_core_word(word, &mut inline16, &mut lens, &mut spelling);
                            word_map.insert(word.clone(), id);
                            id
                        };
                        raw_next[u] = row_to_u[tgt as usize];
                        raw_code[u] = code;
                        is_shortcut_u[u] = true;
                        *sc_word_use.entry(code).or_insert(0) += 1;
                        used_shortcut = true;
                    }
                }
            }
            if !used_shortcut {
                // Exact Open-run-skipping fallback to next row in R_plus!
                tmp.clear();
                let mut cur = x;
                loop {
                    tmp.push(geom.f[cur]);
                    cur = geom.fl[cur] as usize;
                    if keep[cur] {
                        break;
                    }
                }
                let code = if let Some(&id) = word_map.get(&tmp) {
                    id
                } else {
                    let id = push_core_word(&tmp, &mut inline16, &mut lens, &mut spelling);
                    word_map.insert(tmp.clone(), id);
                    id
                };
                raw_next[u] = row_to_u[cur];
                raw_code[u] = code;
            }
        }

        // Pack into u32 `edges` if codes fit below bit 31 beside `bits`.
        let code_cap = 1usize << (31 - bits);
        let (edges, extra) = if lens.len() <= code_cap {
            let e = raw_next
                .iter()
                .zip(raw_code.iter())
                .map(|(&nx, &c)| (c << bits) | nx)
                .collect();
            (e, Vec::new())
        } else {
            (raw_next.clone(), raw_code.clone())
        };

        // Measure exact orbit visits & shortcut/fallback split.
        let mut short_hits = 0u64;
        let mut short_bytes = 0u64;
        let mut open_fb_visits = 0u64;
        let mut open_fb_bytes = 0u64;
        let mut cur = mark_u as usize;
        let mut at = 0usize;
        let mut sc_orbit_use: HashMap<u32, u32> = HashMap::new();
        while at < n {
            let code = raw_code[cur];
            let wlen = core_word(code as usize, &inline16, &lens, &spelling).len();
            let take = wlen.min(n - at) as u64;
            if is_shortcut_u[cur] {
                short_hits += 1;
                short_bytes += take;
                *sc_orbit_use.entry(code).or_insert(0) += 1;
            } else {
                open_fb_visits += 1;
                open_fb_bytes += take;
            }
            at += take as usize;
            cur = raw_next[cur] as usize;
            if cur == mark_u as usize && at < n {
                // Periodic short cycle; repeat accounts for rest.
                break;
            }
        }
        let mut u1_shortcut_bytes = 0u64;
        for (&code, &uses) in &sc_orbit_use {
            if uses == 1 {
                u1_shortcut_bytes +=
                    core_word(code as usize, &inline16, &lens, &spelling).len() as u64;
            }
        }

        Self {
            n,
            m_plus,
            mark_u,
            bits,
            edges,
            extra,
            inline16,
            lens,
            spelling,
            anchors,
            tau,
            trie_steps,
            short_hits,
            short_bytes,
            open_fb_visits,
            open_fb_bytes,
            total_visits: short_hits + open_fb_visits,
            shortcut_words: sc_word_use.len(),
            u1_shortcut_bytes,
        }
    }

    pub fn total_bytes(&self) -> usize {
        self.edges.len() * 4
            + self.extra.len() * 4
            + self.inline16.len() * INLINE
            + self.lens.len()
            + self.spelling.len()
    }

    pub fn consume_4lane(&mut self, arena: &mut BoundedSlabArena, out: &mut Vec<u8>) -> u64 {
        emit_bounded_4lane(
            &mut self.edges,
            &self.extra,
            &self.spelling,
            &self.inline16,
            &self.lens,
            self.n,
            self.mark_u,
            self.bits,
            &self.anchors,
            arena,
            out,
        )
    }
}

// ============================================================================
// Part 5: Paid Online Contraction Variants on OpenCore (Q2 Stage 2)
// ============================================================================

/// Scratch buffers for online selective contraction on `OpenCore` (reused across blocks).
#[derive(Default)]
pub struct OnlineContractScratch {
    /// Pair hash table / counting scratch for `v1` & `v2`.
    pub counts: Vec<u32>,
    pub new_code: Vec<u32>,
    pub word_buf: Vec<u8>,
    pub bar_flags: Vec<u8>,
    /// Reusable `code2 -> (epoch, count, new_code, first_u, first_ev)` scratch indexed by `code2` (zero HashMap!).
    pub seen_epoch: Vec<u32>,
    pub seen_cnt: Vec<u32>,
    pub seen_new: Vec<u32>,
    pub seen_first_u: Vec<u32>,
    pub seen_first_ev: Vec<u32>,
    pub touched_c2: Vec<u32>,
    pub epoch: u32,
}

impl OnlineContractScratch {
    pub fn capacity_bytes(&self) -> usize {
        self.counts.capacity() * 4
            + self.new_code.capacity() * 4
            + self.word_buf.capacity()
            + self.bar_flags.capacity()
            + self.seen_epoch.capacity() * 4
            + self.seen_cnt.capacity() * 4
            + self.seen_new.capacity() * 4
            + self.seen_first_u.capacity() * 4
            + self.seen_first_ev.capacity() * 4
            + self.touched_c2.capacity() * 4
    }
}

/// V1: Paid online band-local selective 2-step contraction on `OpenCore` (2-pass baseline).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn contract_v1_band_local(
    core: &mut OpenCore,
    built: &OpenBuilt,
    anchors: &[u32; ANCHORS],
    min_band: usize,
    tau: u32,
    max_len1: u8,
    max_joined_len: usize,
    scratch: &mut OnlineContractScratch,
) -> (usize, usize) {
    let m = built.m;
    if !can_run_4lane(m, built.words, built.bits, built.wide) {
        return (0, 0);
    }
    let bits = built.bits;
    let mask = (1u32 << bits) - 1;
    let max_codes = 1usize << (31 - bits);
    if core.lens.len() + 64 >= max_codes {
        return (0, 0);
    }

    let bar_words = (m + 7) >> 3;
    scratch.bar_flags.clear();
    scratch.bar_flags.resize(bar_words, 0);
    for &a in anchors {
        let idx = a as usize;
        if idx < m {
            scratch.bar_flags[idx >> 3] |= 1u8 << (idx & 7);
        }
    }

    let orig_words = core.lens.len();
    if scratch.seen_epoch.len() < orig_words {
        scratch.seen_epoch.resize(orig_words, 0);
        scratch.seen_cnt.resize(orig_words, 0);
        scratch.seen_new.resize(orig_words, 0);
    }

    let mut contracted = 0usize;
    let mut added_words = 0usize;
    let mut k = 0u32;
    let n_bands = core.bands.len();
    for bi in 0..n_bands {
        let b = core.bands[bi];
        let bend = b.end();
        let span = (bend - k) as usize;
        k = bend;
        if span < min_band {
            continue;
        }
        let c1 = b.code() as usize;
        let len1 = core.lens[c1];
        if len1 == LONG || len1 > max_len1 {
            continue;
        }
        let dst = b.dst() as usize;

        scratch.epoch = scratch.epoch.wrapping_add(1);
        if scratch.epoch == 0 {
            scratch.seen_epoch.fill(0);
            scratch.epoch = 1;
        }
        let ep = scratch.epoch;
        scratch.touched_c2.clear();

        // Pass 1 over band `dst..dst+span`: monotone forward scan of `v = edges[u] & mask`.
        for u in dst..dst + span {
            let v = (core.edges[u] & mask) as usize;
            if v == u || (scratch.bar_flags[v >> 3] & (1u8 << (v & 7))) != 0 {
                continue;
            }
            let c2 = (core.edges[v] >> bits) as usize;
            if c2 >= orig_words {
                continue;
            }
            if scratch.seen_epoch[c2] != ep {
                scratch.seen_epoch[c2] = ep;
                scratch.seen_cnt[c2] = 1;
                scratch.seen_new[c2] = u32::MAX;
                scratch.touched_c2.push(c2 as u32);
            } else {
                scratch.seen_cnt[c2] += 1;
            }
        }

        let mut any_promoted = false;
        for &c2_u32 in &scratch.touched_c2 {
            let c2 = c2_u32 as usize;
            if scratch.seen_cnt[c2] < tau {
                continue;
            }
            if core.lens.len() >= max_codes {
                break;
            }
            let w1 = core_word(c1, &core.inline16, &core.lens, &core.spelling);
            let w2 = core_word(c2, &core.inline16, &core.lens, &core.spelling);
            let joined_len = w1.len() + w2.len();
            if joined_len > max_joined_len {
                continue;
            }
            scratch.word_buf.clear();
            scratch.word_buf.extend_from_slice(w1);
            scratch.word_buf.extend_from_slice(w2);
            let nc = push_core_word(
                &scratch.word_buf,
                &mut core.inline16,
                &mut core.lens,
                &mut core.spelling,
            );
            scratch.seen_new[c2] = nc;
            added_words += 1;
            any_promoted = true;
        }

        if !any_promoted {
            continue;
        }

        // Pass 2 over band `dst..dst+span`: patch `edges[u]` in place!
        for u in dst..dst + span {
            let v = (core.edges[u] & mask) as usize;
            if v == u || (scratch.bar_flags[v >> 3] & (1u8 << (v & 7))) != 0 {
                continue;
            }
            let ev = core.edges[v];
            let c2 = (ev >> bits) as usize;
            if c2 >= orig_words || scratch.seen_epoch[c2] != ep {
                continue;
            }
            let nc = scratch.seen_new[c2];
            if nc != u32::MAX {
                let next_v = ev & mask;
                core.edges[u] = (nc << bits) | next_v;
                contracted += 1;
            }
        }
    }

    (contracted, added_words)
}

/// V2 / V2c: Single-pass zero-`U_1` band-local selective contraction on `OpenCore`.
///
/// Loads `edges[v]` **at most ONCE** per row `u` (no Pass 2!). Uses 1-slot delayed promotion
/// (`seen_first_u`, `seen_first_ev`) so every allocated dictionary word is strictly reused `>= 2`
/// times (`U_1 = 0%`) and stays strictly `<= INLINE` (`16 B`, zero `LONG` spill overhead!).
/// `max_added_words` bounds dictionary growth to protect the 32 KiB L1d working set.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn contract_v2_1pass<const CHAIN: bool>(
    core: &mut OpenCore,
    built: &OpenBuilt,
    anchors: &[u32; ANCHORS],
    min_band: usize,
    max_len1: u8,
    max_joined_len: usize,
    max_added_words: usize,
    scratch: &mut OnlineContractScratch,
) -> (usize, usize) {
    let m = built.m;
    if !can_run_4lane(m, built.words, built.bits, built.wide) {
        return (0, 0);
    }
    let bits = built.bits;
    let mask = (1u32 << bits) - 1;
    let max_codes = (1usize << (31 - bits)).min(core.lens.len() + max_added_words);
    if core.lens.len() + 16 >= (1usize << (31 - bits)) {
        return (0, 0);
    }

    let orig_words = core.lens.len();
    let table_cap = if CHAIN { max_codes } else { orig_words };
    if scratch.seen_epoch.len() < table_cap {
        scratch.seen_epoch.resize(table_cap, 0);
    }
    if scratch.seen_new.len() < table_cap {
        scratch.seen_new.resize(table_cap, 0);
    }
    if scratch.seen_first_u.len() < table_cap {
        scratch.seen_first_u.resize(table_cap, 0);
    }
    if scratch.seen_first_ev.len() < table_cap {
        scratch.seen_first_ev.resize(table_cap, 0);
    }

    let bar_words = (m + 7) >> 3;
    scratch.bar_flags.clear();
    scratch.bar_flags.resize(bar_words, 0);
    for &a in anchors {
        let idx = a as usize;
        if idx < m {
            scratch.bar_flags[idx >> 3] |= 1u8 << (idx & 7);
        }
    }

    let mut contracted = 0usize;
    let mut added_words = 0usize;
    let mut k = 0u32;
    let n_bands = core.bands.len();
    let cap_len = max_joined_len.min(INLINE);

    for bi in 0..n_bands {
        let b = core.bands[bi];
        let bend = b.end();
        let span = (bend - k) as usize;
        k = bend;
        if span < min_band {
            continue;
        }
        let c1 = b.code() as usize;
        let len1 = core.lens[c1] as usize;
        if len1 == LONG as usize || len1 > max_len1 as usize || len1 >= cap_len {
            continue;
        }
        let w1_slot = core.inline16[c1];
        let dst = b.dst() as usize;
        let max_len2 = cap_len - len1;

        scratch.epoch = scratch.epoch.wrapping_add(1);
        if scratch.epoch == 0 {
            scratch.seen_epoch.fill(0);
            scratch.epoch = 1;
        }
        let ep = scratch.epoch;

        for u in dst..dst + span {
            let v = (core.edges[u] & mask) as usize;
            if v == u || (scratch.bar_flags[v >> 3] & (1u8 << (v & 7))) != 0 {
                continue;
            }
            let ev = core.edges[v];
            let next_v = (ev & mask) as usize;
            if next_v == u {
                continue;
            }
            let c2 = (ev >> bits) as usize;
            if !CHAIN && c2 >= orig_words {
                continue;
            }
            if c2 >= table_cap {
                continue;
            }
            let len2 = core.lens[c2] as usize;
            if len2 == LONG as usize || len2 > max_len2 {
                continue;
            }

            if scratch.seen_epoch[c2] != ep {
                scratch.seen_epoch[c2] = ep;
                scratch.seen_new[c2] = u32::MAX;
                scratch.seen_first_u[c2] = u as u32;
                scratch.seen_first_ev[c2] = ev;
            } else {
                let mut nc = scratch.seen_new[c2];
                if nc == u32::MAX {
                    if core.lens.len() >= max_codes {
                        continue;
                    }
                    let mut joined = [0u8; INLINE];
                    joined[..len1].copy_from_slice(&w1_slot[..len1]);
                    joined[len1..len1 + len2].copy_from_slice(&core.inline16[c2][..len2]);
                    nc = core.lens.len() as u32;
                    core.inline16.push(joined);
                    core.lens.push((len1 + len2) as u8);
                    scratch.seen_new[c2] = nc;
                    added_words += 1;

                    let u0 = scratch.seen_first_u[c2] as usize;
                    let ev0 = scratch.seen_first_ev[c2];
                    core.edges[u0] = (nc << bits) | (ev0 & mask);
                    contracted += 1;
                }
                core.edges[u] = (nc << bits) | (next_v as u32);
                contracted += 1;
            }
        }
    }

    (contracted, added_words)
}

/// V3: Affine-run-only 1-pass contraction on `OpenCore` (targets only stride-+1 runs `next[u+1] == next[u] + 1`
/// of width >= `min_run`, where `edges[v0..v0+w]` sits contiguously on 1–2 cache lines!).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn contract_v3_affine<const CHAIN: bool>(
    core: &mut OpenCore,
    built: &OpenBuilt,
    anchors: &[u32; ANCHORS],
    min_run: usize,
    max_len1: u8,
    max_joined_len: usize,
    max_added_words: usize,
    scratch: &mut OnlineContractScratch,
) -> (usize, usize) {
    let m = built.m;
    if !can_run_4lane(m, built.words, built.bits, built.wide) {
        return (0, 0);
    }
    let bits = built.bits;
    let mask = (1u32 << bits) - 1;
    let max_codes = (1usize << (31 - bits)).min(core.lens.len() + max_added_words);
    if core.lens.len() + 16 >= (1usize << (31 - bits)) {
        return (0, 0);
    }

    let orig_words = core.lens.len();
    let table_cap = if CHAIN { max_codes } else { orig_words };
    if scratch.seen_epoch.len() < table_cap {
        scratch.seen_epoch.resize(table_cap, 0);
    }
    if scratch.seen_new.len() < table_cap {
        scratch.seen_new.resize(table_cap, 0);
    }
    if scratch.seen_first_u.len() < table_cap {
        scratch.seen_first_u.resize(table_cap, 0);
    }
    if scratch.seen_first_ev.len() < table_cap {
        scratch.seen_first_ev.resize(table_cap, 0);
    }

    let bar_words = (m + 7) >> 3;
    scratch.bar_flags.clear();
    scratch.bar_flags.resize(bar_words, 0);
    for &a in anchors {
        let idx = a as usize;
        if idx < m {
            scratch.bar_flags[idx >> 3] |= 1u8 << (idx & 7);
        }
    }

    let mut contracted = 0usize;
    let mut added_words = 0usize;
    let mut k = 0u32;
    let n_bands = core.bands.len();
    let cap_len = max_joined_len.min(INLINE);

    for bi in 0..n_bands {
        let b = core.bands[bi];
        let bend = b.end();
        let span = (bend - k) as usize;
        k = bend;
        if span < min_run {
            continue;
        }
        let c1 = b.code() as usize;
        let len1 = core.lens[c1] as usize;
        if len1 == LONG as usize || len1 > max_len1 as usize || len1 >= cap_len {
            continue;
        }
        let w1_slot = core.inline16[c1];
        let dst = b.dst() as usize;
        let end = dst + span;
        let max_len2 = cap_len - len1;

        scratch.epoch = scratch.epoch.wrapping_add(1);
        if scratch.epoch == 0 {
            scratch.seen_epoch.fill(0);
            scratch.epoch = 1;
        }
        let ep = scratch.epoch;

        let mut u = dst;
        while u < end {
            let v0 = (core.edges[u] & mask) as usize;
            let mut w = 1usize;
            while u + w < end && ((core.edges[u + w] & mask) as usize) == v0 + w {
                w += 1;
            }
            if w >= min_run {
                for off in 0..w {
                    let row = u + off;
                    let v = v0 + off;
                    if v == row || (scratch.bar_flags[v >> 3] & (1u8 << (v & 7))) != 0 {
                        continue;
                    }
                    let ev = core.edges[v];
                    let next_v = (ev & mask) as usize;
                    if next_v == row {
                        continue;
                    }
                    let c2 = (ev >> bits) as usize;
                    if !CHAIN && c2 >= orig_words {
                        continue;
                    }
                    if c2 >= table_cap {
                        continue;
                    }
                    let len2 = core.lens[c2] as usize;
                    if len2 == LONG as usize || len2 > max_len2 {
                        continue;
                    }
                    if scratch.seen_epoch[c2] != ep {
                        scratch.seen_epoch[c2] = ep;
                        scratch.seen_new[c2] = u32::MAX;
                        scratch.seen_first_u[c2] = row as u32;
                        scratch.seen_first_ev[c2] = ev;
                    } else {
                        let mut nc = scratch.seen_new[c2];
                        if nc == u32::MAX {
                            if core.lens.len() >= max_codes {
                                continue;
                            }
                            let mut joined = [0u8; INLINE];
                            joined[..len1].copy_from_slice(&w1_slot[..len1]);
                            joined[len1..len1 + len2].copy_from_slice(&core.inline16[c2][..len2]);
                            nc = core.lens.len() as u32;
                            core.inline16.push(joined);
                            core.lens.push((len1 + len2) as u8);
                            scratch.seen_new[c2] = nc;
                            added_words += 1;

                            let u0 = scratch.seen_first_u[c2] as usize;
                            let ev0 = scratch.seen_first_ev[c2];
                            core.edges[u0] = (nc << bits) | (ev0 & mask);
                            contracted += 1;
                        }
                        core.edges[row] = (nc << bits) | (next_v as u32);
                        contracted += 1;
                    }
                }
            }
            u += w;
        }
    }

    (contracted, added_words)
}

/// V5: L1d-resident compact 1-pass zero-`U_1` contractor with 4-way unrolled MLP loads and
/// zero `bar_flags` memory traffic (reuses bit 31 `TAG` on the 16 anchors directly!).
///
/// Hot lookup table `seen_epoch` packs `(epoch: u16 << 16) | new_code: u16` into ONE `u32`
/// indexed by `c2 < orig_words` (~`1,104 * 4 B = 4.4 KiB`, 100% L1d-resident!), keeping
/// `seen_first_u`/`seen_first_ev` out of the hot path (touched only on 1st/2nd hit of a pair).
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn contract_v5_compact(
    core: &mut OpenCore,
    built: &OpenBuilt,
    anchors: &[u32; ANCHORS],
    min_band: usize,
    max_len1: u8,
    max_joined_len: usize,
    max_added_words: usize,
    scratch: &mut OnlineContractScratch,
) -> (usize, usize) {
    let m = built.m;
    if !can_run_4lane(m, built.words, built.bits, built.wide) {
        return (0, 0);
    }
    let bits = built.bits;
    let mask = (1u32 << bits) - 1;
    let max_codes = (1usize << (31 - bits))
        .min(core.lens.len() + max_added_words)
        .min(0xFFFE);
    if core.lens.len() + 16 >= (1usize << (31 - bits)) || core.lens.len() >= 0xFFFE {
        return (0, 0);
    }

    let orig_words = core.lens.len();
    if scratch.seen_epoch.len() < orig_words {
        scratch.seen_epoch.resize(orig_words, 0);
    }
    if scratch.seen_first_u.len() < orig_words {
        scratch.seen_first_u.resize(orig_words, 0);
    }
    if scratch.seen_first_ev.len() < orig_words {
        scratch.seen_first_ev.resize(orig_words, 0);
    }

    // Tag the 16 anchors directly on `core.edges` bit 31 — ZERO `bar_flags` array!
    for &a in anchors {
        if (a as usize) < m {
            core.edges[a as usize] |= TAG;
        }
    }

    let mut contracted = 0usize;
    let mut added_words = 0usize;
    let mut k = 0u32;
    let n_bands = core.bands.len();
    let cap_len = max_joined_len.min(INLINE);

    for bi in 0..n_bands {
        let b = core.bands[bi];
        let bend = b.end();
        let span = (bend - k) as usize;
        k = bend;
        if span < min_band {
            continue;
        }
        let c1 = b.code() as usize;
        let len1 = core.lens[c1] as usize;
        if len1 == LONG as usize || len1 > max_len1 as usize || len1 >= cap_len {
            continue;
        }
        let w1_slot = core.inline16[c1];
        let dst = b.dst() as usize;
        let end = dst + span;
        let max_len2 = cap_len - len1;

        // 16-bit epoch in high half of `seen_epoch[c2]`.
        let next_ep = (scratch.epoch & 0xFFFF).wrapping_add(1);
        let ep16 = if next_ep == 0 {
            scratch.seen_epoch[..orig_words].fill(0);
            1u32
        } else {
            next_ep
        };
        scratch.epoch = ep16;
        let ep_hi = ep16 << 16;

        let mut u = dst;
        // 4-way unrolled batch: issue 4 independent `edges[v]` loads before processing!
        while u + 4 <= end {
            let e0 = core.edges[u];
            let e1 = core.edges[u + 1];
            let e2 = core.edges[u + 2];
            let e3 = core.edges[u + 3];
            let v0 = (e0 & mask) as usize;
            let v1 = (e1 & mask) as usize;
            let v2 = (e2 & mask) as usize;
            let v3 = (e3 & mask) as usize;
            let evs = [
                core.edges[v0],
                core.edges[v1],
                core.edges[v2],
                core.edges[v3],
            ];
            let vs = [v0, v1, v2, v3];
            let es = [e0, e1, e2, e3];
            for idx in 0..4 {
                let row = u + idx;
                let v = vs[idx];
                let ev = evs[idx];
                if (ev & TAG) != 0 || v == row {
                    continue;
                }
                let next_v = (ev & mask) as usize;
                if next_v == row {
                    continue;
                }
                let c2 = (ev >> bits) as usize;
                if c2 >= orig_words {
                    continue;
                }
                let len2 = core.lens[c2] as usize;
                if len2 == LONG as usize || len2 > max_len2 {
                    continue;
                }
                let row_tag = es[idx] & TAG;
                let packed = scratch.seen_epoch[c2];
                if (packed & 0xFFFF_0000) != ep_hi {
                    scratch.seen_epoch[c2] = ep_hi | 0xFFFF;
                    scratch.seen_first_u[c2] = row as u32;
                    scratch.seen_first_ev[c2] = ev;
                } else {
                    let mut nc = packed & 0xFFFF;
                    if nc == 0xFFFF {
                        if core.lens.len() >= max_codes {
                            continue;
                        }
                        let mut joined = [0u8; INLINE];
                        joined[..len1].copy_from_slice(&w1_slot[..len1]);
                        joined[len1..len1 + len2].copy_from_slice(&core.inline16[c2][..len2]);
                        nc = core.lens.len() as u32;
                        core.inline16.push(joined);
                        core.lens.push((len1 + len2) as u8);
                        scratch.seen_epoch[c2] = ep_hi | nc;
                        added_words += 1;

                        let u0 = scratch.seen_first_u[c2] as usize;
                        let ev0 = scratch.seen_first_ev[c2];
                        let u0_tag = core.edges[u0] & TAG;
                        core.edges[u0] = u0_tag | (nc << bits) | (ev0 & mask);
                        contracted += 1;
                    }
                    core.edges[row] = row_tag | (nc << bits) | (next_v as u32);
                    contracted += 1;
                }
            }
            u += 4;
        }
        // Tail < 4 rows
        while u < end {
            let eu = core.edges[u];
            let v = (eu & mask) as usize;
            if v != u {
                let ev = core.edges[v];
                if (ev & TAG) == 0 {
                    let next_v = (ev & mask) as usize;
                    if next_v != u {
                        let c2 = (ev >> bits) as usize;
                        if c2 < orig_words {
                            let len2 = core.lens[c2] as usize;
                            if len2 != LONG as usize && len2 <= max_len2 {
                                let row_tag = eu & TAG;
                                let packed = scratch.seen_epoch[c2];
                                if (packed & 0xFFFF_0000) != ep_hi {
                                    scratch.seen_epoch[c2] = ep_hi | 0xFFFF;
                                    scratch.seen_first_u[c2] = u as u32;
                                    scratch.seen_first_ev[c2] = ev;
                                } else {
                                    let mut nc = packed & 0xFFFF;
                                    if nc == 0xFFFF {
                                        if core.lens.len() >= max_codes {
                                            u += 1;
                                            continue;
                                        }
                                        let mut joined = [0u8; INLINE];
                                        joined[..len1].copy_from_slice(&w1_slot[..len1]);
                                        joined[len1..len1 + len2]
                                            .copy_from_slice(&core.inline16[c2][..len2]);
                                        nc = core.lens.len() as u32;
                                        core.inline16.push(joined);
                                        core.lens.push((len1 + len2) as u8);
                                        scratch.seen_epoch[c2] = ep_hi | nc;
                                        added_words += 1;

                                        let u0 = scratch.seen_first_u[c2] as usize;
                                        let ev0 = scratch.seen_first_ev[c2];
                                        let u0_tag = core.edges[u0] & TAG;
                                        core.edges[u0] = u0_tag | (nc << bits) | (ev0 & mask);
                                        contracted += 1;
                                    }
                                    core.edges[u] = row_tag | (nc << bits) | (next_v as u32);
                                    contracted += 1;
                                }
                            }
                        }
                    }
                }
            }
            u += 1;
        }
    }

    // Clear temporary anchor tags (emit_bounded_4lane sets and clears them cleanly).
    for &a in anchors {
        if (a as usize) < m {
            core.edges[a as usize] &= !TAG;
        }
    }

    (contracted, added_words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage0_barrier_safe_open_hybrid_proofs_exhaustive() {
        let rep = run_stage0_proof_verification();
        assert_eq!(rep.exhaustive_bijections, 5_913);
        assert_eq!(rep.random_bijections, 1_000);
        assert_eq!(rep.invalid_rejections, 5);
        assert_eq!(rep.failures, 0);
    }
}
