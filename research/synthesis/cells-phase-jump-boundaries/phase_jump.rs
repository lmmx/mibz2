//! Exact transfer of the I–Köppl (arXiv:2612.07135v1, Lemmas 13/19/20/21; mus-staircase/#post-10)
//! accelerated Rauzy phase jump to Cells' marked right-end induction (`src/cells.rs`).
//!
//! Compares three exact BWT-inversion engines on identical initial band inputs:
//!   1. `ElementaryCells` — exact replay of `src/cells.rs` slot-list steps.
//!   2. `SplayPhaseJump`  — array-backed splay trees over Top (T) and Bottom (B) orders with
//!      subtree width sums, 1-bit mark tracking, Euclidean quotient/remainder complete rotations,
//!      binary descent for the partial rotation V, and lazy associative prefix/suffix DAG tags
//!      (both M1 mark-crossing and M2 mark-stopping modes).
//!   3. `FlatBoundaryJump` — flat backward-linked slots augmented with cumulative right boundaries
//!      R_T / R_B (invariant on elementary steps), which get S = |Z| and (kappa, R) in O(1) but
//!      still must scan V (and rewrite Z on kappa >= 1).
//!
//! All build costs, maintenance costs, width reads, slot/node writes, and recipe DAG nodes are
//! counted separately with zero uncharged work.
//!
//! Usage (copied to examples/cells_phase_jump.rs by run.sh):
//!   cargo run --release --example cells_phase_jump -- verify
//!   cargo run --release --example cells_phase_jump -- corpus <wikidata.bz2> [min_rows]

#![forbid(unsafe_code)]

use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::time::Instant;

const NONE: u32 = u32::MAX;
const EMPTY_WORD: u32 = u32::MAX;
const SMALL_W16: u32 = 16;

// ============================================================================
// 1. Output Recipe DAG (handles Literal, Concat, and O(1) Repeat(W, q))
// ============================================================================

#[derive(Clone, Copy, Debug)]
enum RecipeKind {
    Literal(u8),
    Concat(u32, u32),
    Repeat(u32, u32), // base word (guaranteed mark-free by Lemma 13), count >= 2
}

#[derive(Clone, Copy, Debug)]
struct RecipeNode {
    kind: RecipeKind,
    len: u32,
    has_mark: bool,
    mark_pos: u32, // offset of marked byte within this word if has_mark
}

#[derive(Default)]
struct RecipeDag {
    nodes: Vec<RecipeNode>,
    concat_nodes: u64,
    repeat_nodes: u64,
    w16_inline: u64, // nodes with !has_mark && len <= 16 (W16 arena-eligible)
    long_rules: u64, // nodes with has_mark || len > 16
}

impl RecipeDag {
    fn new(cap: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(cap),
            concat_nodes: 0,
            repeat_nodes: 0,
            w16_inline: 0,
            long_rules: 0,
        }
    }

    #[inline]
    fn literal(&mut self, byte: u8, marked: bool) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(RecipeNode {
            kind: RecipeKind::Literal(byte),
            len: 1,
            has_mark: marked,
            mark_pos: 0,
        });
        id
    }

    #[inline]
    fn concat(&mut self, a: u32, b: u32) -> u32 {
        if a == EMPTY_WORD {
            return b;
        }
        if b == EMPTY_WORD {
            return a;
        }
        let na = self.nodes[a as usize];
        let nb = self.nodes[b as usize];
        debug_assert!(!(na.has_mark && nb.has_mark), "two marks cannot merge");
        let len = na.len.checked_add(nb.len).expect("word length overflow");
        let (has_mark, mark_pos) = if na.has_mark {
            (true, na.mark_pos)
        } else if nb.has_mark {
            (true, na.len + nb.mark_pos)
        } else {
            (false, 0)
        };
        let id = self.nodes.len() as u32;
        self.nodes.push(RecipeNode {
            kind: RecipeKind::Concat(a, b),
            len,
            has_mark,
            mark_pos,
        });
        self.concat_nodes += 1;
        if !has_mark && len <= SMALL_W16 {
            self.w16_inline += 1;
        } else {
            self.long_rules += 1;
        }
        id
    }

    #[inline]
    fn repeat(&mut self, base: u32, count: u32) -> u32 {
        debug_assert!(count >= 1);
        if base == EMPTY_WORD || count == 1 {
            return base;
        }
        let nb = self.nodes[base as usize];
        debug_assert!(!nb.has_mark, "Lemma 13: repeated winner word must be mark-free");
        let len = nb.len.checked_mul(count).expect("repeat length overflow");
        let id = self.nodes.len() as u32;
        self.nodes.push(RecipeNode {
            kind: RecipeKind::Repeat(base, count),
            len,
            has_mark: false,
            mark_pos: 0,
        });
        self.repeat_nodes += 1;
        if len <= SMALL_W16 {
            self.w16_inline += 1;
        } else {
            self.long_rules += 1;
        }
        id
    }

    /// Expand a recipe node into its exact byte sequence (memoized first-occurrence copy for O(P)
    /// total output work even on exponentially compressed Repeat/Concat DAGs).
    fn expand_bytes(&self, root: u32) -> Vec<u8> {
        let len = self.nodes[root as usize].len as usize;
        let mut out = vec![0u8; len];
        let mut first_pos = vec![u32::MAX; self.nodes.len()];
        // Iterative explicit stack: (node_id, dst_offset, state: 0=enter, 1=after_first_repeat)
        let mut stack: Vec<(u32, usize, u8)> = Vec::with_capacity(64);
        stack.push((root, 0, 0));
        while let Some((u, dst, st)) = stack.pop() {
            let node = self.nodes[u as usize];
            let nlen = node.len as usize;
            let fp = first_pos[u as usize];
            if st == 0 && fp != u32::MAX {
                let src = fp as usize;
                out.copy_within(src..src + nlen, dst);
                continue;
            }
            match node.kind {
                RecipeKind::Literal(b) => {
                    out[dst] = b;
                    first_pos[u as usize] = dst as u32;
                }
                RecipeKind::Concat(a, b) => {
                    if st == 0 {
                        let alen = self.nodes[a as usize].len as usize;
                        stack.push((u, dst, 1));
                        stack.push((b, dst + alen, 0));
                        stack.push((a, dst, 0));
                    } else {
                        first_pos[u as usize] = dst as u32;
                    }
                }
                RecipeKind::Repeat(base, cnt) => {
                    let blen = self.nodes[base as usize].len as usize;
                    if st == 0 {
                        stack.push((u, dst, 1));
                        stack.push((base, dst, 0));
                    } else {
                        // First copy of `base` is now materialized at out[dst..dst + blen].
                        // Fill remaining (cnt - 1) copies by doubling.
                        let total = blen * (cnt as usize);
                        let mut filled = blen;
                        while filled < total {
                            let step = filled.min(total - filled);
                            out.copy_within(dst..dst + step, dst + filled);
                            filled += step;
                        }
                        first_pos[u as usize] = dst as u32;
                    }
                }
            }
        }
        out
    }

    /// Invert BWT output bytes (length `n`, rotated by SHIFT=1 past mark_pos, tiled if period < n).
    fn decode_block(&self, root: u32, n: usize) -> Vec<u8> {
        let node = self.nodes[root as usize];
        debug_assert!(node.has_mark, "final cycle word must carry MARK");
        let p = node.len as usize;
        let cycle = self.expand_bytes(root);
        debug_assert_eq!(cycle.len(), p);
        let start = (node.mark_pos as usize + 1) % p;
        let mut out = vec![0u8; n];
        // Copy cycle[start..p] then cycle[0..start], tiling to n if p < n.
        let mut pos = 0usize;
        while pos < n {
            let tail = (p - start).min(n - pos);
            out[pos..pos + tail].copy_from_slice(&cycle[start..start + tail]);
            pos += tail;
            if pos < n {
                let head = start.min(n - pos);
                out[pos..pos + head].copy_from_slice(&cycle[..head]);
                pos += head;
            }
        }
        out
    }
}

// ============================================================================
// 2. Initial Bands Extraction (exact match to src/cells.rs::slots)
// ============================================================================

#[derive(Clone, Debug)]
struct InitialBands {
    n: usize,
    d: usize,
    /// Width of each band in top (L-run) order `0..d`.
    widths: Vec<u32>,
    /// Byte value of each band `0..d`.
    bytes: Vec<u8>,
    /// Unique marked band ID (width 1, at row p).
    mark_band: u32,
    /// Bottom (F-bucket) order: permutation of `0..d`.
    bot_order: Vec<u32>,
    /// Number of raw BWT runs before primary-row split.
    raw_runs: usize,
}

fn build_initial_bands(ll: &[u8], p: usize) -> InitialBands {
    let n = ll.len();
    assert!(n > 0 && p < n);
    let mut widths = Vec::new();
    let mut bytes = Vec::new();
    let mut mark_band = NONE;
    let mut raw_runs = 0usize;
    let mut i = 0usize;
    while i < n {
        let c = ll[i];
        let mut j = i + 1;
        while j < n && ll[j] == c {
            j += 1;
        }
        raw_runs += 1;
        if i <= p && p < j {
            let off = p - i;
            let total = j - i;
            if off > 0 {
                widths.push(off as u32);
                bytes.push(c);
            }
            mark_band = widths.len() as u32;
            widths.push(1);
            bytes.push(c);
            if total - off > 1 {
                widths.push((total - off - 1) as u32);
                bytes.push(c);
            }
        } else {
            widths.push((j - i) as u32);
            bytes.push(c);
        }
        i = j;
    }
    let d = widths.len();
    debug_assert_ne!(mark_band, NONE);

    // Stable bucket sort by byte value -> bottom (F) order.
    let mut cnt = [0usize; 257];
    for &c in &bytes {
        cnt[c as usize + 1] += 1;
    }
    for c in 0..256 {
        cnt[c + 1] += cnt[c];
    }
    let mut bot_order = vec![0u32; d];
    let mut cursor = cnt;
    for (id, &c) in bytes.iter().enumerate() {
        let pos = cursor[c as usize];
        bot_order[pos] = id as u32;
        cursor[c as usize] = pos + 1;
    }

    InitialBands {
        n,
        d,
        widths,
        bytes,
        mark_band,
        bot_order,
        raw_runs,
    }
}

// ============================================================================
// 3. Detailed Accounting Counters (Build vs Maintenance; Width Reads vs Slot Writes)
// ============================================================================

#[derive(Clone, Copy, Debug, Default)]
struct CostStats {
    // High-level event counts
    elementary_steps: u64,
    phases: u64,
    ties: u64,
    closures: u64,
    // Phase geometry decomposition (for jump engines)
    phases_with_full_rot: u64,   // kappa >= 1
    phases_partial_only: u64,    // kappa == 0 (all steps in V)
    total_kappa: u64,            // sum of kappa across phases
    steps_in_full_rot: u64,      // sum of kappa * |Z|
    steps_in_partial_rot: u64,   // sum of |V|
    max_kappa: u64,
    max_phase_steps: u64,
    max_v_count: u64,
    // Exact stopping reasons after strict phases
    stop_winner_change: u64,
    stop_tie: u64,
    stop_tie_on_mark: u64,
    stop_mark_before: u64,       // M2 only: stopped strictly before mark_band
    stop_mark_at_front: u64,     // M2 only: mark_band was already at front (1 elementary cut)
    mark_in_z_phases: u64,       // phases where mark_band was inside Z
    mark_crossed_rotations: u64, // M1 only: times mark_band was absorbed inside a jumped phase
    // Width reads (strictly separated)
    build_width_reads: u64,
    search_width_reads: u64,     // binary descent / loser width reads
    maintain_width_reads: u64,   // pull() reading child sums/widths during rotations/splay/join
    // Slot / node writes (strictly separated: logical slot writes AND 32-bit field writes)
    build_slot_writes: u64,
    jump_slot_writes: u64,       // direct splice / width shrink / lazy tag apply
    maintain_slot_writes: u64,   // rotations, splay pointer rewrites, pushdowns, pulls
    // Fine-grained maintenance counters
    rotations: u64,
    pushdowns: u64,
    // Tie vs strict-phase attribution (Splay)
    tie_rotations: u64,
    tie_maint_wr: u64,
    tie_maint_sw: u64,
    phase_rotations: u64,
    phase_search_wr: u64,
    phase_maint_wr: u64,
    phase_maint_sw: u64,
    // Partial rotation |V| length histogram: bins [0, 1, 2..3, 4..7, 8..15, 16..31, 32..63, 64..127, 128..255, >=256]
    v_hist_phases: [u64; 10],
    v_hist_steps: [u64; 10],
    // Recipe DAG accounting
    recipe_concat_nodes: u64,
    recipe_repeat_nodes: u64,
    recipe_w16_inline: u64,
    recipe_long_rules: u64,
    // Wall clock (prototype sanity check only)
    induce_ns: u64,
}

#[inline]
fn v_len_bin(v: u64) -> usize {
    if v == 0 {
        0
    } else if v == 1 {
        1
    } else {
        let b = (64 - v.leading_zeros()) as usize; // 2..3 -> 2, 4..7 -> 3, ..., 128..255 -> 8, >=256 -> >=9
        b.min(9)
    }
}

impl CostStats {
    fn total_width_reads(&self) -> u64 {
        self.build_width_reads + self.search_width_reads + self.maintain_width_reads
    }
    fn total_slot_writes(&self) -> u64 {
        self.build_slot_writes + self.jump_slot_writes + self.maintain_slot_writes
    }
    fn total_recipe_nodes(&self) -> u64 {
        self.recipe_concat_nodes + self.recipe_repeat_nodes
    }
}

// ============================================================================
// 4. Engine 0: Exact Elementary Cells Replay (`src/cells.rs` state machine)
// ============================================================================

/// Exact faithful model of `src/cells.rs` doubly/backward-linked order lists, preserving band IDs
/// for phase-by-phase differential state verification.
struct ElementaryState {
    top_prev: Vec<u32>,
    top_next: Vec<u32>,
    top_head: u32,
    top_tail: u32,
    bot_prev: Vec<u32>,
    bot_next: Vec<u32>,
    bot_head: u32,
    bot_tail: u32,
    width: Vec<u32>,
    word: Vec<u32>,
    mark_band: u32,
    dag: RecipeDag,
    stats: CostStats,
    done_word: Option<u32>,
}

impl ElementaryState {
    fn new(init: &InitialBands) -> Self {
        let d = init.d;
        let mut dag = RecipeDag::new(d + d * 2);
        let mut word = Vec::with_capacity(d);
        for i in 0..d {
            word.push(dag.literal(init.bytes[i], i as u32 == init.mark_band));
        }
        let mut top_prev = vec![NONE; d];
        let mut top_next = vec![NONE; d];
        for i in 0..d {
            if i > 0 {
                top_prev[i] = (i - 1) as u32;
            }
            if i + 1 < d {
                top_next[i] = (i + 1) as u32;
            }
        }
        let mut bot_prev = vec![NONE; d];
        let mut bot_next = vec![NONE; d];
        for pos in 0..d {
            let u = init.bot_order[pos] as usize;
            if pos > 0 {
                bot_prev[u] = init.bot_order[pos - 1];
            }
            if pos + 1 < d {
                bot_next[u] = init.bot_order[pos + 1];
            }
        }
        let mut stats = CostStats::default();
        // Exact `src/cells.rs::slots` build accounting: 1 top slot + 1 bottom slot per band.
        stats.build_width_reads = d as u64;
        stats.build_slot_writes = (2 * d) as u64;

        Self {
            top_prev,
            top_next,
            top_head: 0,
            top_tail: (d - 1) as u32,
            bot_prev,
            bot_next,
            bot_head: init.bot_order[0],
            bot_tail: init.bot_order[d - 1],
            width: init.widths.clone(),
            word,
            mark_band: init.mark_band,
            dag,
            stats,
            done_word: None,
        }
    }

    #[inline]
    fn remove_top(&mut self, u: u32) {
        let p = self.top_prev[u as usize];
        let n = self.top_next[u as usize];
        if p != NONE {
            self.top_next[p as usize] = n;
        } else {
            self.top_head = n;
        }
        if n != NONE {
            self.top_prev[n as usize] = p;
        } else {
            self.top_tail = p;
        }
        self.top_prev[u as usize] = NONE;
        self.top_next[u as usize] = NONE;
    }

    #[inline]
    fn insert_top_after(&mut self, u: u32, after: u32) {
        let n = self.top_next[after as usize];
        self.top_prev[u as usize] = after;
        self.top_next[u as usize] = n;
        self.top_next[after as usize] = u;
        if n != NONE {
            self.top_prev[n as usize] = u;
        } else {
            self.top_tail = u;
        }
    }

    #[inline]
    fn remove_bot(&mut self, u: u32) {
        let p = self.bot_prev[u as usize];
        let n = self.bot_next[u as usize];
        if p != NONE {
            self.bot_next[p as usize] = n;
        } else {
            self.bot_head = n;
        }
        if n != NONE {
            self.bot_prev[n as usize] = p;
        } else {
            self.bot_tail = p;
        }
        self.bot_prev[u as usize] = NONE;
        self.bot_next[u as usize] = NONE;
    }

    #[inline]
    fn insert_bot_after(&mut self, u: u32, after: u32) {
        let n = self.bot_next[after as usize];
        self.bot_prev[u as usize] = after;
        self.bot_next[u as usize] = n;
        self.bot_next[after as usize] = u;
        if n != NONE {
            self.bot_prev[n as usize] = u;
        } else {
            self.bot_tail = u;
        }
    }

    /// Replace `old` in `bot` by `new` (old is removed, new takes old's exact place).
    #[inline]
    fn replace_bot(&mut self, old: u32, new: u32) {
        let p = self.bot_prev[old as usize];
        let n = self.bot_next[old as usize];
        self.bot_prev[new as usize] = p;
        self.bot_next[new as usize] = n;
        if p != NONE {
            self.bot_next[p as usize] = new;
        } else {
            self.bot_head = new;
        }
        if n != NONE {
            self.bot_prev[n as usize] = new;
        } else {
            self.bot_tail = new;
        }
        self.bot_prev[old as usize] = NONE;
        self.bot_next[old as usize] = NONE;
    }

    /// Advance exactly one elementary event (closure, tie, or strict cut).
    /// Returns true if induction finished (marked closure reached).
    fn step_one(&mut self, fresh: &mut bool) -> bool {
        let a = self.top_tail;
        let b = self.bot_tail;
        if *fresh {
            // Fresh reload reads both front widths (matches `'fresh` in src/cells.rs lines 900-906).
            self.stats.search_width_reads += 2;
        }
        if a == b {
            self.stats.closures += 1;
            if a == self.mark_band {
                self.done_word = Some(self.word[a as usize]);
                return true;
            }
            self.remove_top(a);
            self.remove_bot(a);
            *fresh = true;
            return false;
        }
        let wa = self.width[a as usize];
        let wb = self.width[b as usize];
        let cw = self.dag.concat(self.word[a as usize], self.word[b as usize]);
        self.stats.elementary_steps += 1;
        if wa == wb {
            // Tie: exact src/cells.rs lines 971-980 (2 slot writes: top[ts] and bb[bs]).
            self.stats.ties += 1;
            self.stats.jump_slot_writes += 2;
            self.remove_top(a);
            self.remove_bot(b);
            self.replace_bot(a, b);
            self.word[b as usize] = cw;
            if a == self.mark_band {
                self.mark_band = b;
            }
            *fresh = true;
        } else if wa > wb {
            // Top wins: exact src/cells.rs lines 981-1002 (3 slot writes: top[ts], bb[fb], bb[bs];
            // 1 width read for next bottom front).
            self.stats.jump_slot_writes += 3;
            self.stats.search_width_reads += 1;
            self.width[a as usize] = wa - wb;
            self.word[b as usize] = cw;
            self.remove_bot(b);
            self.insert_bot_after(b, a);
            *fresh = false;
        } else {
            // Bottom wins: exact src/cells.rs lines 1003-1023 (3 slot writes: bb[bs], top[fa], top[ts];
            // 1 width read for next top front).
            self.stats.jump_slot_writes += 3;
            self.stats.search_width_reads += 1;
            self.width[b as usize] = wb - wa;
            self.word[a as usize] = cw;
            self.remove_top(a);
            self.insert_top_after(a, b);
            *fresh = false;
        }
        false
    }

    fn run_to_completion(&mut self) -> u32 {
        let t0 = Instant::now();
        let mut fresh = true;
        while !self.step_one(&mut fresh) {}
        self.stats.induce_ns = t0.elapsed().as_nanos() as u64;
        self.stats.recipe_concat_nodes = self.dag.concat_nodes;
        self.stats.recipe_repeat_nodes = self.dag.repeat_nodes;
        self.stats.recipe_w16_inline = self.dag.w16_inline;
        self.stats.recipe_long_rules = self.dag.long_rules;
        self.done_word.unwrap()
    }

    fn top_order_vec(&self) -> Vec<u32> {
        let mut out = Vec::new();
        let mut u = self.top_head;
        while u != NONE {
            out.push(u);
            u = self.top_next[u as usize];
        }
        out
    }

    fn bot_order_vec(&self) -> Vec<u32> {
        let mut out = Vec::new();
        let mut u = self.bot_head;
        while u != NONE {
            out.push(u);
            u = self.bot_next[u as usize];
        }
        out
    }
}

// ============================================================================
// 5. Engine 1: I–Köppl Boundary-Augmented Splay Tree Phase Jump (M1 & M2)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkMode {
    /// M1 (full I–Köppl Lemma 13/19/21 transfer): mark_band has width 1 and is never a winner;
    /// phases cross mark_band freely and stop only on tie or winner change.
    CrossMark,
    /// M2 (02:12Z strict unmarked-phase rule): if mark_band lies in Z, stop strictly before it
    /// (kappa = 0, V restricted to suffix right of mark_band; or 1 elementary cut if at front).
    StopBeforeMark,
}

/// Array-backed splay tree storing one linear band order (either Top or Bottom),
/// augmented with subtree width sums, subtree counts, 1-bit subtree mark flag,
/// and associative lazy prefix (Bottom) or suffix (Top) recipe handles.
struct BoundarySplay {
    is_prefix: bool,
    root: u32,
    parent: Vec<u32>,
    ch: Vec<[u32; 2]>,
    width: Vec<u32>,
    sum: Vec<u64>,
    size: Vec<u32>,
    own_mark: Vec<bool>,
    has_mark: Vec<bool>,
    lazy: Vec<u32>,
    own_acc: Vec<u32>,
}

impl BoundarySplay {
    /// Build a balanced binary tree from an ordered slice of band IDs in O(d) time,
    /// charging every build width read and node write explicitly.
    fn build(
        order: &[u32],
        widths: &[u32],
        mark_band: u32,
        is_prefix: bool,
        stats: &mut CostStats,
    ) -> Self {
        let d = widths.len();
        let mut tree = Self {
            is_prefix,
            root: NONE,
            parent: vec![NONE; d],
            ch: vec![[NONE; 2]; d],
            width: widths.to_vec(),
            sum: vec![0; d],
            size: vec![0; d],
            own_mark: vec![false; d],
            has_mark: vec![false; d],
            lazy: vec![EMPTY_WORD; d],
            own_acc: vec![EMPTY_WORD; d],
        };
        if mark_band != NONE {
            tree.own_mark[mark_band as usize] = true;
        }
        tree.root = tree.build_rec(order, NONE, stats);
        tree
    }

    fn build_rec(&mut self, slice: &[u32], par: u32, stats: &mut CostStats) -> u32 {
        if slice.is_empty() {
            return NONE;
        }
        let mid = slice.len() / 2;
        let u = slice[mid];
        let ui = u as usize;
        self.parent[ui] = par;
        let l = self.build_rec(&slice[..mid], u, stats);
        let r = self.build_rec(&slice[mid + 1..], u, stats);
        self.ch[ui] = [l, r];
        // Charge build: read u's width + children's sums, write node u.
        stats.build_width_reads += 1;
        let mut s = self.width[ui] as u64;
        let mut sz = 1u32;
        let mut hm = self.own_mark[ui];
        if l != NONE {
            stats.build_width_reads += 1;
            s += self.sum[l as usize];
            sz += self.size[l as usize];
            hm |= self.has_mark[l as usize];
        }
        if r != NONE {
            stats.build_width_reads += 1;
            s += self.sum[r as usize];
            sz += self.size[r as usize];
            hm |= self.has_mark[r as usize];
        }
        self.sum[ui] = s;
        self.size[ui] = sz;
        self.has_mark[ui] = hm;
        stats.build_slot_writes += 1;
        u
    }

    #[inline]
    fn compose(&self, dag: &mut RecipeDag, existing: u32, tag: u32) -> u32 {
        if self.is_prefix {
            // Prepend tag in front of existing
            dag.concat(tag, existing)
        } else {
            // Append tag after existing
            dag.concat(existing, tag)
        }
    }

    #[inline]
    fn apply(&mut self, u: u32, tag: u32, dag: &mut RecipeDag, stats: &mut CostStats, is_maintain: bool) {
        if u == NONE || tag == EMPTY_WORD {
            return;
        }
        let ui = u as usize;
        self.own_acc[ui] = self.compose(dag, self.own_acc[ui], tag);
        if self.ch[ui][0] != NONE || self.ch[ui][1] != NONE {
            self.lazy[ui] = self.compose(dag, self.lazy[ui], tag);
        }
        if is_maintain {
            stats.maintain_slot_writes += 1;
        } else {
            stats.jump_slot_writes += 1;
        }
    }

    #[inline]
    fn push(&mut self, u: u32, dag: &mut RecipeDag, stats: &mut CostStats) {
        let ui = u as usize;
        let tag = self.lazy[ui];
        if tag != EMPTY_WORD {
            self.lazy[ui] = EMPTY_WORD;
            stats.pushdowns += 1;
            stats.maintain_slot_writes += 1;
            let l = self.ch[ui][0];
            let r = self.ch[ui][1];
            self.apply(l, tag, dag, stats, true);
            self.apply(r, tag, dag, stats, true);
        }
    }

    #[inline]
    fn pull(&mut self, u: u32, stats: &mut CostStats) {
        let ui = u as usize;
        let l = self.ch[ui][0];
        let r = self.ch[ui][1];
        let mut s = self.width[ui] as u64;
        let mut sz = 1u32;
        let mut hm = self.own_mark[ui];
        stats.maintain_width_reads += 1;
        if l != NONE {
            stats.maintain_width_reads += 1;
            s += self.sum[l as usize];
            sz += self.size[l as usize];
            hm |= self.has_mark[l as usize];
        }
        if r != NONE {
            stats.maintain_width_reads += 1;
            s += self.sum[r as usize];
            sz += self.size[r as usize];
            hm |= self.has_mark[r as usize];
        }
        self.sum[ui] = s;
        self.size[ui] = sz;
        self.has_mark[ui] = hm;
        stats.maintain_slot_writes += 1;
    }

    #[inline]
    fn rotate(&mut self, x: u32, stats: &mut CostStats) {
        let xi = x as usize;
        let p = self.parent[xi];
        let pi = p as usize;
        let g = self.parent[pi];
        let dir = usize::from(self.ch[pi][1] == x);
        let b = self.ch[xi][dir ^ 1];
        self.ch[pi][dir] = b;
        if b != NONE {
            self.parent[b as usize] = p;
            stats.maintain_slot_writes += 1;
        }
        self.ch[xi][dir ^ 1] = p;
        self.parent[pi] = x;
        self.parent[xi] = g;
        if g != NONE {
            let gi = g as usize;
            let gdir = usize::from(self.ch[gi][1] == p);
            self.ch[gi][gdir] = x;
            stats.maintain_slot_writes += 1;
        }
        stats.rotations += 1;
        // 2 primary rotated nodes (p, x) updated + pull() below charges their summary writes.
        self.pull(p, stats);
        self.pull(x, stats);
    }

    /// Splay `x` up to become the root of its connected component (stops when `parent[x] == NONE`).
    /// Does NOT touch `self.root` unless `update_root` is true.
    fn splay_component(
        &mut self,
        x: u32,
        update_root: bool,
        dag: &mut RecipeDag,
        stats: &mut CostStats,
    ) {
        // Push lazy tags strictly top-down along the path from component root to x.
        let mut path = Vec::with_capacity(32);
        let mut cur = x;
        while cur != NONE {
            path.push(cur);
            cur = self.parent[cur as usize];
        }
        for &node in path.iter().rev() {
            self.push(node, dag, stats);
        }
        while self.parent[x as usize] != NONE {
            let p = self.parent[x as usize];
            let g = self.parent[p as usize];
            if g == NONE {
                self.rotate(x, stats);
            } else {
                let x_dir = self.ch[p as usize][1] == x;
                let p_dir = self.ch[g as usize][1] == p;
                if x_dir == p_dir {
                    self.rotate(p, stats);
                    self.rotate(x, stats);
                } else {
                    self.rotate(x, stats);
                    self.rotate(x, stats);
                }
            }
        }
        if update_root {
            self.root = x;
        }
    }

    fn splay(&mut self, x: u32, dag: &mut RecipeDag, stats: &mut CostStats) {
        self.splay_component(x, true, dag, stats);
    }

    /// Splay the rightmost node of the component rooted at `comp_root` and return its ID.
    fn splay_rightmost_in(
        &mut self,
        comp_root: u32,
        update_root: bool,
        dag: &mut RecipeDag,
        stats: &mut CostStats,
    ) -> u32 {
        debug_assert_ne!(comp_root, NONE);
        let mut cur = comp_root;
        loop {
            self.push(cur, dag, stats);
            let r = self.ch[cur as usize][1];
            if r == NONE {
                break;
            }
            cur = r;
        }
        self.splay_component(cur, update_root, dag, stats);
        cur
    }

    fn splay_rightmost(&mut self, dag: &mut RecipeDag, stats: &mut CostStats) -> u32 {
        let r = self.root;
        self.splay_rightmost_in(r, true, dag, stats)
    }

    /// Binary descent inside component `comp_root` (total sum > rem) to find the unique band
    /// zeta_j whose strict right suffix has width <= rem and inclusive suffix has width > rem.
    /// Does NOT scan unvisited losers.
    fn find_split_by_suffix_rem(
        &mut self,
        comp_root: u32,
        rem: u64,
        dag: &mut RecipeDag,
        stats: &mut CostStats,
    ) -> u32 {
        debug_assert!(self.sum[comp_root as usize] > rem);
        let mut cur = comp_root;
        let mut acc_right = 0u64;
        loop {
            self.push(cur, dag, stats);
            let r = self.ch[cur as usize][1];
            let r_sum = if r != NONE {
                stats.search_width_reads += 1;
                self.sum[r as usize]
            } else {
                0
            };
            if acc_right + r_sum > rem {
                cur = r;
            } else {
                stats.search_width_reads += 1;
                let w = self.width[cur as usize] as u64;
                if acc_right + r_sum + w > rem {
                    return cur;
                }
                acc_right += r_sum + w;
                cur = self.ch[cur as usize][0];
                debug_assert_ne!(cur, NONE);
            }
        }
    }

    fn inorder_vec(&self) -> Vec<u32> {
        let mut out = Vec::new();
        fn dfs(t: &BoundarySplay, u: u32, out: &mut Vec<u32>) {
            if u == NONE {
                return;
            }
            dfs(t, t.ch[u as usize][0], out);
            out.push(u);
            dfs(t, t.ch[u as usize][1], out);
        }
        dfs(self, self.root, &mut out);
        out
    }

    /// Push all lazy tags in the entire tree (verification helper only; never called in timed runs).
    fn flush_all_for_verify(&mut self, dag: &mut RecipeDag) {
        let mut dummy = CostStats::default();
        fn dfs(t: &mut BoundarySplay, u: u32, dag: &mut RecipeDag, dummy: &mut CostStats) {
            if u == NONE {
                return;
            }
            t.push(u, dag, dummy);
            let l = t.ch[u as usize][0];
            let r = t.ch[u as usize][1];
            dfs(t, l, dag, dummy);
            dfs(t, r, dag, dummy);
        }
        dfs(self, self.root, dag, &mut dummy);
    }
}

struct SplayPhaseJump {
    mode: MarkMode,
    top: BoundarySplay,
    bot: BoundarySplay,
    core_word: Vec<u32>,
    mark_band: u32,
    dag: RecipeDag,
    stats: CostStats,
    done_word: Option<u32>,
}

impl SplayPhaseJump {
    fn new(init: &InitialBands, mode: MarkMode) -> Self {
        let d = init.d;
        let mut dag = RecipeDag::new(d + d * 2);
        let mut core_word = Vec::with_capacity(d);
        for i in 0..d {
            core_word.push(dag.literal(init.bytes[i], i as u32 == init.mark_band));
        }
        let mut stats = CostStats::default();
        let top_order: Vec<u32> = (0..d as u32).collect();
        let top = BoundarySplay::build(&top_order, &init.widths, init.mark_band, false, &mut stats);
        let bot = BoundarySplay::build(
            &init.bot_order,
            &init.widths,
            init.mark_band,
            true,
            &mut stats,
        );
        Self {
            mode,
            top,
            bot,
            core_word,
            mark_band: init.mark_band,
            dag,
            stats,
            done_word: None,
        }
    }

    /// Materialize the exact current word of band `u` after `u` has been splayed (or flushed)
    /// in BOTH `top` and `bot`.
    #[inline]
    fn materialize_word(&mut self, u: u32) -> u32 {
        let ui = u as usize;
        let pre = self.bot.own_acc[ui];
        let suf = self.top.own_acc[ui];
        let w1 = self.dag.concat(pre, self.core_word[ui]);
        let w2 = self.dag.concat(w1, suf);
        self.core_word[ui] = w2;
        self.bot.own_acc[ui] = EMPTY_WORD;
        self.top.own_acc[ui] = EMPTY_WORD;
        w2
    }

    /// Execute ONE phase (or one closure, or one tie), attributing maintenance to ties vs phases.
    /// Returns `(finished, elementary_steps_executed)`.
    fn step_phase(&mut self) -> (bool, u64) {
        let r0 = self.stats.rotations;
        let swr0 = self.stats.search_width_reads;
        let mwr0 = self.stats.maintain_width_reads;
        let msw0 = self.stats.maintain_slot_writes;
        let ties0 = self.stats.ties;
        let ph0 = self.stats.phases;
        let res = self.step_phase_inner();
        if self.stats.ties > ties0 {
            self.stats.tie_rotations += self.stats.rotations - r0;
            self.stats.tie_maint_wr += self.stats.maintain_width_reads - mwr0;
            self.stats.tie_maint_sw += self.stats.maintain_slot_writes - msw0;
        } else if self.stats.phases > ph0 {
            self.stats.phase_rotations += self.stats.rotations - r0;
            self.stats.phase_search_wr += self.stats.search_width_reads - swr0;
            self.stats.phase_maint_wr += self.stats.maintain_width_reads - mwr0;
            self.stats.phase_maint_sw += self.stats.maintain_slot_writes - msw0;
        }
        res
    }

    fn step_phase_inner(&mut self) -> (bool, u64) {
        let a = self.top.splay_rightmost(&mut self.dag, &mut self.stats);
        let b = self.bot.splay_rightmost(&mut self.dag, &mut self.stats);

        // 1. Closure check: a == b
        if a == b {
            self.stats.closures += 1;
            let w = self.materialize_word(a);
            if a == self.mark_band {
                self.done_word = Some(w);
                return (true, 0);
            }
            // Drop unmarked closed band from right ends of both trees.
            let tl = self.top.ch[a as usize][0];
            if tl != NONE {
                self.top.parent[tl as usize] = NONE;
            }
            self.top.root = tl;
            self.top.ch[a as usize] = [NONE, NONE];
            let bl = self.bot.ch[a as usize][0];
            if bl != NONE {
                self.bot.parent[bl as usize] = NONE;
            }
            self.bot.root = bl;
            self.bot.ch[a as usize] = [NONE, NONE];
            self.stats.jump_slot_writes += 2;
            return (false, 0);
        }

        // Read front widths (1 read each)
        self.stats.search_width_reads += 2;
        let wa = self.top.width[a as usize];
        let wb = self.bot.width[b as usize];

        // 2. Tie check: wa == wb
        if wa == wb {
            self.stats.ties += 1;
            self.stats.elementary_steps += 1;
            // Detach a from right end of top, b from right end of bot.
            let tl = self.top.ch[a as usize][0];
            if tl != NONE {
                self.top.parent[tl as usize] = NONE;
            }
            self.top.root = tl;
            self.top.ch[a as usize] = [NONE, NONE];

            let bl = self.bot.ch[b as usize][0];
            if bl != NONE {
                self.bot.parent[bl as usize] = NONE;
            }
            self.bot.root = bl;
            self.bot.ch[b as usize] = [NONE, NONE];

            // Splay a in bot and b in top to flush all lazy tags before merging.
            self.bot.splay(a, &mut self.dag, &mut self.stats);
            self.top.splay(b, &mut self.dag, &mut self.stats);

            let word_a = self.materialize_word(a);
            let word_b = self.materialize_word(b);
            let merged = self.dag.concat(word_a, word_b);
            self.core_word[b as usize] = merged;

            // Replace root `a` of `bot` by `b` (inheriting a's exact position in bot).
            let al = self.bot.ch[a as usize][0];
            let ar = self.bot.ch[a as usize][1];
            self.bot.ch[b as usize] = [al, ar];
            self.bot.parent[b as usize] = NONE;
            if al != NONE {
                self.bot.parent[al as usize] = b;
            }
            if ar != NONE {
                self.bot.parent[ar as usize] = b;
            }
            self.bot.ch[a as usize] = [NONE, NONE];
            self.bot.width[b as usize] = wb;
            self.bot.root = b;

            if a == self.mark_band {
                self.mark_band = b;
                self.top.own_mark[b as usize] = true;
                self.bot.own_mark[b as usize] = true;
                self.top.own_mark[a as usize] = false;
                self.bot.own_mark[a as usize] = false;
            }
            self.top.pull(b, &mut self.stats);
            self.bot.pull(b, &mut self.stats);
            self.stats.jump_slot_writes += 4;
            return (false, 1);
        }

        // 3. Strict Phase Jump (Top-win if wa > wb, Bottom-win if wb > wa)
        let top_wins = wa > wb;
        let gamma = if top_wins { a } else { b };
        let w_gamma_init = if top_wins { wa } else { wb } as u64;

        // Splay gamma in the opposite tree so its right subtree IS the loser suffix Z!
        if top_wins {
            self.bot.splay(gamma, &mut self.dag, &mut self.stats);
        } else {
            self.top.splay(gamma, &mut self.dag, &mut self.stats);
        }
        // Materialize winner's word once for the whole phase.
        let w_word = self.materialize_word(gamma);

        // Execute the symmetric phase jump on the loser tree (`opp`) and shrink gamma on `win`.
        let (opp, win) = if top_wins {
            (&mut self.bot, &mut self.top)
        } else {
            (&mut self.top, &mut self.bot)
        };

        let z_root = opp.ch[gamma as usize][1];
        debug_assert_ne!(z_root, NONE, "non-closure guarantees non-empty Z");
        // Detach Z cleanly so splays inside Z never disturb gamma or its left subtree.
        opp.ch[gamma as usize][1] = NONE;
        opp.parent[z_root as usize] = NONE;

        // O(1) read of S = |Z| and k = |Z|_count and whether mark_band lies in Z!
        self.stats.search_width_reads += 1;
        let z_sum = opp.sum[z_root as usize];
        let z_cnt = opp.size[z_root as usize] as u64;
        let mark_in_z = opp.has_mark[z_root as usize];
        if mark_in_z {
            self.stats.mark_in_z_phases += 1;
        }

        // Handle M2 (StopBeforeMark) when mark_band is in Z
        if self.mode == MarkMode::StopBeforeMark && mark_in_z {
            let m = self.mark_band;
            opp.splay_component(m, false, &mut self.dag, &mut self.stats);
            let after_m = opp.ch[m as usize][1];
            if after_m == NONE {
                // mark_band is ALREADY at the front of Z! Execute 1 elementary marked cut.
                self.stats.phases += 1;
                self.stats.phases_partial_only += 1;
                self.stats.steps_in_partial_rot += 1;
                self.stats.elementary_steps += 1;
                self.stats.stop_mark_at_front += 1;
                self.stats.max_phase_steps = self.stats.max_phase_steps.max(1);
                self.stats.max_v_count = self.stats.max_v_count.max(1);

                // Detach m's left subtree `u_left`; move m to front of Z -> [m, u_left].
                let u_left = opp.ch[m as usize][0];
                opp.ch[m as usize][0] = NONE;
                if u_left != NONE {
                    opp.parent[u_left as usize] = NONE;
                }
                opp.pull(m, &mut self.stats);
                opp.apply(m, w_word, &mut self.dag, &mut self.stats, false);
                let new_z = if u_left != NONE {
                    opp.ch[m as usize][1] = u_left;
                    opp.parent[u_left as usize] = m;
                    opp.pull(m, &mut self.stats);
                    m
                } else {
                    m
                };
                let new_w = (w_gamma_init - 1) as u32;
                opp.ch[gamma as usize][1] = new_z;
                opp.parent[new_z as usize] = gamma;
                opp.width[gamma as usize] = new_w;
                opp.pull(gamma, &mut self.stats);
                win.width[gamma as usize] = new_w;
                win.pull(gamma, &mut self.stats);
                self.stats.jump_slot_writes += 3;
                return (false, 1);
            }

            // There is a non-empty unmarked suffix `after_m` strictly right of mark_band.
            self.stats.search_width_reads += 1;
            let s_after = opp.sum[after_m as usize];
            let rem_budget = w_gamma_init - 1;
            if rem_budget >= s_after {
                // Consume ALL of `after_m` and stop right BEFORE `mark_band`!
                let v_cnt = opp.size[after_m as usize] as u64;
                opp.ch[m as usize][1] = NONE;
                opp.parent[after_m as usize] = NONE;
                opp.pull(m, &mut self.stats);

                opp.apply(after_m, w_word, &mut self.dag, &mut self.stats, false);
                let v_max = opp.splay_rightmost_in(after_m, false, &mut self.dag, &mut self.stats);
                opp.ch[v_max as usize][1] = m;
                opp.parent[m as usize] = v_max;
                opp.pull(v_max, &mut self.stats);

                let new_w = (w_gamma_init - s_after) as u32;
                opp.ch[gamma as usize][1] = v_max;
                opp.parent[v_max as usize] = gamma;
                opp.width[gamma as usize] = new_w;
                opp.pull(gamma, &mut self.stats);
                win.width[gamma as usize] = new_w;
                win.pull(gamma, &mut self.stats);
                self.stats.jump_slot_writes += 3;

                self.stats.phases += 1;
                self.stats.phases_partial_only += 1;
                self.stats.steps_in_partial_rot += v_cnt;
                self.stats.elementary_steps += v_cnt;
                self.stats.max_phase_steps = self.stats.max_phase_steps.max(v_cnt);
                self.stats.max_v_count = self.stats.max_v_count.max(v_cnt);
                if new_w == 1 {
                    self.stats.stop_tie_on_mark += 1;
                    self.stats.stop_tie += 1;
                } else {
                    self.stats.stop_mark_before += 1;
                }
                return (false, v_cnt);
            }
            // Otherwise rem_budget < s_after: the phase stops BEFORE mark_band on a tie or
            // winner change inside `after_m`! Fall through with kappa = 0 on `z_root = m`!
            // Re-root search at `m` (already valid component root of Z).
            let zeta_j = opp.find_split_by_suffix_rem(m, rem_budget, &mut self.dag, &mut self.stats);
            opp.splay_component(zeta_j, false, &mut self.dag, &mut self.stats);
            let v_root = opp.ch[zeta_j as usize][1];
            debug_assert_ne!(v_root, NONE);
            opp.ch[zeta_j as usize][1] = NONE;
            opp.parent[v_root as usize] = NONE;
            opp.pull(zeta_j, &mut self.stats);

            let v_width = opp.sum[v_root as usize];
            let v_cnt = opp.size[v_root as usize] as u64;
            opp.apply(v_root, w_word, &mut self.dag, &mut self.stats, false);

            let v_max = opp.splay_rightmost_in(v_root, false, &mut self.dag, &mut self.stats);
            opp.ch[v_max as usize][1] = zeta_j;
            opp.parent[zeta_j as usize] = v_max;
            opp.pull(v_max, &mut self.stats);

            let new_w = (w_gamma_init - v_width) as u32;
            opp.ch[gamma as usize][1] = v_max;
            opp.parent[v_max as usize] = gamma;
            opp.width[gamma as usize] = new_w;
            opp.pull(gamma, &mut self.stats);
            win.width[gamma as usize] = new_w;
            win.pull(gamma, &mut self.stats);
            self.stats.jump_slot_writes += 3;

            self.stats.phases += 1;
            self.stats.phases_partial_only += 1;
            self.stats.steps_in_partial_rot += v_cnt;
            self.stats.elementary_steps += v_cnt;
            self.stats.max_phase_steps = self.stats.max_phase_steps.max(v_cnt);
            self.stats.max_v_count = self.stats.max_v_count.max(v_cnt);
            if new_w == opp.width[zeta_j as usize] {
                self.stats.stop_tie += 1;
                if zeta_j == self.mark_band {
                    self.stats.stop_tie_on_mark += 1;
                }
            } else {
                self.stats.stop_winner_change += 1;
            }
            return (false, v_cnt);
        }

        // Standard I–Köppl Lemma 19 Euclidean division!
        let kappa = (w_gamma_init - 1) / z_sum;
        let rem = (w_gamma_init - 1) % z_sum;

        // Find last legal partial rotation V via O(log d) boundary descent (NO scan of Z!).
        let zeta_j = opp.find_split_by_suffix_rem(z_root, rem, &mut self.dag, &mut self.stats);
        opp.splay_component(zeta_j, false, &mut self.dag, &mut self.stats);
        let v_root = opp.ch[zeta_j as usize][1];
        if v_root != NONE {
            opp.ch[zeta_j as usize][1] = NONE;
            opp.parent[v_root as usize] = NONE;
            opp.pull(zeta_j, &mut self.stats);
        }
        let u_root = zeta_j;
        let v_width = if v_root != NONE {
            opp.sum[v_root as usize]
        } else {
            0
        };
        let v_cnt = if v_root != NONE {
            opp.size[v_root as usize] as u64
        } else {
            0
        };

        if mark_in_z {
            // Check how many times mark_band was absorbed inside this phase (M1 only).
            let mark_in_v = v_root != NONE && opp.has_mark[v_root as usize];
            self.stats.mark_crossed_rotations += kappa + u64::from(mark_in_v);
        }

        // O(1) lazy recipe application: U gets W_gamma^kappa, V gets W_gamma^(kappa+1)!
        let p_k = if kappa > 0 {
            self.dag.repeat(w_word, kappa as u32)
        } else {
            EMPTY_WORD
        };
        if kappa > 0 {
            opp.apply(u_root, p_k, &mut self.dag, &mut self.stats, false);
        }
        if v_root != NONE {
            let p_k1 = if kappa > 0 {
                self.dag.repeat(w_word, (kappa + 1) as u32)
            } else {
                w_word
            };
            opp.apply(v_root, p_k1, &mut self.dag, &mut self.stats, false);
        }

        // Rotate Z = U · V -> V · U in 1 join!
        let new_z = if v_root != NONE {
            let v_max = opp.splay_rightmost_in(v_root, false, &mut self.dag, &mut self.stats);
            opp.ch[v_max as usize][1] = u_root;
            opp.parent[u_root as usize] = v_max;
            opp.pull(v_max, &mut self.stats);
            v_max
        } else {
            u_root
        };

        // Reattach Z and shrink gamma's width in both trees.
        let new_w = (w_gamma_init - kappa * z_sum - v_width) as u32;
        debug_assert!(new_w >= 1);
        opp.ch[gamma as usize][1] = new_z;
        opp.parent[new_z as usize] = gamma;
        opp.width[gamma as usize] = new_w;
        opp.pull(gamma, &mut self.stats);
        win.width[gamma as usize] = new_w;
        win.pull(gamma, &mut self.stats);
        self.stats.jump_slot_writes += 3;

        // Exact accounting
        let full_steps = kappa * z_cnt;
        let total_steps = full_steps + v_cnt;
        debug_assert!(total_steps >= 1);
        self.stats.phases += 1;
        if kappa > 0 {
            self.stats.phases_with_full_rot += 1;
            self.stats.total_kappa += kappa;
            self.stats.max_kappa = self.stats.max_kappa.max(kappa);
            self.stats.steps_in_full_rot += full_steps;
        } else {
            self.stats.phases_partial_only += 1;
        }
        self.stats.steps_in_partial_rot += v_cnt;
        self.stats.elementary_steps += total_steps;
        self.stats.max_phase_steps = self.stats.max_phase_steps.max(total_steps);
        self.stats.max_v_count = self.stats.max_v_count.max(v_cnt);
        let vb = v_len_bin(v_cnt);
        self.stats.v_hist_phases[vb] += 1;
        self.stats.v_hist_steps[vb] += v_cnt;

        if new_w == opp.width[zeta_j as usize] {
            self.stats.stop_tie += 1;
            if zeta_j == self.mark_band {
                self.stats.stop_tie_on_mark += 1;
            }
        } else {
            debug_assert!(new_w < opp.width[zeta_j as usize]);
            self.stats.stop_winner_change += 1;
        }

        (false, total_steps)
    }

    fn run_to_completion(&mut self) -> u32 {
        let t0 = Instant::now();
        loop {
            let (done, _) = self.step_phase();
            if done {
                break;
            }
        }
        self.stats.induce_ns = t0.elapsed().as_nanos() as u64;
        self.stats.recipe_concat_nodes = self.dag.concat_nodes;
        self.stats.recipe_repeat_nodes = self.dag.repeat_nodes;
        self.stats.recipe_w16_inline = self.dag.w16_inline;
        self.stats.recipe_long_rules = self.dag.long_rules;
        self.done_word.unwrap()
    }
}

// ============================================================================
// 6. Engine 2: Flat-List Coordinate-Augmented Jump (No Tree; isolates kappa vs scan)
// ============================================================================

/// Flat doubly-linked slots augmented with cumulative right boundaries `r_top[u]`, `r_bot[u]`.
/// Proves our Coordinate Invariance Lemma empirically:
///   - `S = m - r_opp[gamma]` and `(kappa, rem)` are O(1) WITHOUT any tree!
///   - Finding V STILL scans |V| + 1 backward links from the front (and updates |V| boundaries).
///   - Any kappa >= 1 jump MUST shift R_opp of ALL |Z| bands in Z (O(|Z|) slot writes) and
///     attach W_gamma^kappa / W_gamma^(kappa+1) to all |Z| bands (O(|Z|) recipe writes).
struct FlatBoundaryJump {
    top_prev: Vec<u32>,
    top_next: Vec<u32>,
    top_tail: u32,
    bot_prev: Vec<u32>,
    bot_next: Vec<u32>,
    bot_head: u32,
    bot_tail: u32,
    width: Vec<u32>,
    r_top: Vec<u64>,
    r_bot: Vec<u64>,
    domain_m: u64,
    word: Vec<u32>,
    mark_band: u32,
    dag: RecipeDag,
    stats: CostStats,
    done_word: Option<u32>,
}

impl FlatBoundaryJump {
    fn new(init: &InitialBands) -> Self {
        let d = init.d;
        let mut dag = RecipeDag::new(d + d * 2);
        let mut word = Vec::with_capacity(d);
        for i in 0..d {
            word.push(dag.literal(init.bytes[i], i as u32 == init.mark_band));
        }
        let mut top_prev = vec![NONE; d];
        let mut top_next = vec![NONE; d];
        let mut r_top = vec![0u64; d];
        let mut acc = 0u64;
        for i in 0..d {
            acc += init.widths[i] as u64;
            r_top[i] = acc;
            if i > 0 {
                top_prev[i] = (i - 1) as u32;
            }
            if i + 1 < d {
                top_next[i] = (i + 1) as u32;
            }
        }
        let mut bot_prev = vec![NONE; d];
        let mut bot_next = vec![NONE; d];
        let mut r_bot = vec![0u64; d];
        let mut acc_b = 0u64;
        for pos in 0..d {
            let u = init.bot_order[pos] as usize;
            acc_b += init.widths[u] as u64;
            r_bot[u] = acc_b;
            if pos > 0 {
                bot_prev[u] = init.bot_order[pos - 1];
            }
            if pos + 1 < d {
                bot_next[u] = init.bot_order[pos + 1];
            }
        }
        debug_assert_eq!(acc, init.n as u64);
        debug_assert_eq!(acc_b, init.n as u64);
        let mut stats = CostStats::default();
        // Build: read widths once in each order, write 2d slots (including r_top / r_bot).
        stats.build_width_reads = (2 * d) as u64;
        stats.build_slot_writes = (2 * d) as u64;
        Self {
            top_prev,
            top_next,
            top_tail: (d - 1) as u32,
            bot_prev,
            bot_next,
            bot_head: init.bot_order[0],
            bot_tail: init.bot_order[d - 1],
            width: init.widths.clone(),
            r_top,
            r_bot,
            domain_m: init.n as u64,
            word,
            mark_band: init.mark_band,
            dag,
            stats,
            done_word: None,
        }
    }

    fn run_to_completion(&mut self) -> u32 {
        let t0 = Instant::now();
        loop {
            let a = self.top_tail;
            let b = self.bot_tail;
            self.stats.search_width_reads += 2;
            if a == b {
                self.stats.closures += 1;
                if a == self.mark_band {
                    self.done_word = Some(self.word[a as usize]);
                    break;
                }
                self.domain_m -= self.width[a as usize] as u64;
                // Remove from both tails
                let tp = self.top_prev[a as usize];
                self.top_tail = tp;
                if tp != NONE {
                    self.top_next[tp as usize] = NONE;
                }
                let bp = self.bot_prev[a as usize];
                self.bot_tail = bp;
                if bp != NONE {
                    self.bot_next[bp as usize] = NONE;
                }
                continue;
            }
            let wa = self.width[a as usize] as u64;
            let wb = self.width[b as usize] as u64;
            if wa == wb {
                self.stats.ties += 1;
                self.stats.elementary_steps += 1;
                self.stats.jump_slot_writes += 2;
                let cw = self.dag.concat(self.word[a as usize], self.word[b as usize]);
                self.word[b as usize] = cw;
                self.domain_m -= wa;
                // Remove a from top tail
                let tp = self.top_prev[a as usize];
                self.top_tail = tp;
                if tp != NONE {
                    self.top_next[tp as usize] = NONE;
                }
                // Remove b from bot tail
                let bp = self.bot_prev[b as usize];
                self.bot_tail = bp;
                if bp != NONE {
                    self.bot_next[bp as usize] = NONE;
                }
                // Replace a in bot with b (b inherits r_bot[a]!)
                let ap = self.bot_prev[a as usize];
                let an = self.bot_next[a as usize];
                self.bot_prev[b as usize] = ap;
                self.bot_next[b as usize] = an;
                self.r_bot[b as usize] = self.r_bot[a as usize];
                if ap != NONE {
                    self.bot_next[ap as usize] = b;
                } else {
                    self.bot_head = b;
                }
                if an != NONE {
                    self.bot_prev[an as usize] = b;
                } else {
                    self.bot_tail = b;
                }
                if a == self.mark_band {
                    self.mark_band = b;
                }
                continue;
            }

            // Strict phase jump using O(1) S = domain_m - r_opp[gamma], scanning V (and Z if kappa >= 1).
            let top_wins = wa > wb;
            let gamma = if top_wins { a } else { b };
            let w_g = if top_wins { wa } else { wb };
            let r_g = if top_wins {
                self.r_bot[gamma as usize]
            } else {
                self.r_top[gamma as usize]
            };
            let s = self.domain_m - r_g; // O(1) exact |Z|!
            debug_assert!(s >= 1);
            let kappa = (w_g - 1) / s;
            let rem = (w_g - 1) % s;
            let target = self.domain_m - rem; // split band zeta_j satisfies L < target <= R

            let w_word = self.word[gamma as usize];
            let p_k = if kappa > 0 {
                self.dag.repeat(w_word, kappa as u32)
            } else {
                EMPTY_WORD
            };
            let p_k1 = if kappa > 0 {
                self.dag.repeat(w_word, (kappa + 1) as u32)
            } else {
                w_word
            };

            let (opp_prev, opp_next, opp_tail, opp_r) = if top_wins {
                (
                    &mut self.bot_prev,
                    &mut self.bot_next,
                    &mut self.bot_tail,
                    &mut self.r_bot,
                )
            } else {
                (
                    &mut self.top_prev,
                    &mut self.top_next,
                    &mut self.top_tail,
                    &mut self.r_top,
                )
            };

            // Scan backwards from opp_tail to find zeta_j and update V!
            let mut cur = *opp_tail;
            let mut v_first = NONE;
            let mut v_last = NONE;
            let mut v_cnt = 0u64;
            let mut v_width = 0u64;
            let delta_v = (kappa + 1) * s;
            let delta_u = kappa * s;

            loop {
                self.stats.search_width_reads += 1;
                let rc = opp_r[cur as usize];
                let wc = self.width[cur as usize] as u64;
                let lc = rc - wc;
                if lc < target {
                    // cur IS zeta_j!
                    break;
                }
                // cur belongs to V!
                if v_last == NONE {
                    v_last = cur;
                }
                v_first = cur;
                v_cnt += 1;
                v_width += wc;
                opp_r[cur as usize] = rc - delta_v;
                self.word[cur as usize] = if top_wins {
                    self.dag.concat(p_k1, self.word[cur as usize])
                } else {
                    self.dag.concat(self.word[cur as usize], p_k1)
                };
                self.stats.maintain_slot_writes += 1;
                cur = opp_prev[cur as usize];
                debug_assert_ne!(cur, NONE);
            }
            let zeta_j = cur;

            // If kappa >= 1, MUST also walk U (from zeta_j back to gamma) to update R_opp and words!
            let mut u_cnt = 0u64;
            if kappa > 0 {
                let mut u = zeta_j;
                while u != gamma {
                    self.stats.search_width_reads += 1;
                    opp_r[u as usize] -= delta_u;
                    self.word[u as usize] = if top_wins {
                        self.dag.concat(p_k, self.word[u as usize])
                    } else {
                        self.dag.concat(self.word[u as usize], p_k)
                    };
                    self.stats.maintain_slot_writes += 1;
                    u_cnt += 1;
                    u = opp_prev[u as usize];
                }
            }

            // Range-splice V = [v_first .. v_last] immediately after gamma in O(1) pointer writes!
            if v_first != NONE {
                let after_g = opp_next[gamma as usize];
                // Detach V from tail (new tail is zeta_j)
                opp_next[zeta_j as usize] = NONE;
                *opp_tail = zeta_j;
                // Insert [v_first..v_last] between gamma and after_g
                opp_next[gamma as usize] = v_first;
                opp_prev[v_first as usize] = gamma;
                opp_next[v_last as usize] = after_g;
                opp_prev[after_g as usize] = v_last;
                self.stats.jump_slot_writes += 4;
            }

            let consumed = kappa * s + v_width;
            let new_w = (w_g - consumed) as u32;
            self.width[gamma as usize] = new_w;
            self.domain_m -= consumed;
            if top_wins {
                self.r_top[gamma as usize] = self.domain_m;
                self.r_bot[gamma as usize] -= consumed;
            } else {
                self.r_bot[gamma as usize] = self.domain_m;
                self.r_top[gamma as usize] -= consumed;
            }
            self.stats.jump_slot_writes += 2;

            let z_cnt = u_cnt + v_cnt; // exact when kappa > 0
            let phase_steps = if kappa > 0 {
                kappa * z_cnt + v_cnt
            } else {
                v_cnt
            };
            self.stats.phases += 1;
            if kappa > 0 {
                self.stats.phases_with_full_rot += 1;
                self.stats.total_kappa += kappa;
                self.stats.steps_in_full_rot += kappa * z_cnt;
            } else {
                self.stats.phases_partial_only += 1;
            }
            self.stats.steps_in_partial_rot += v_cnt;
            self.stats.elementary_steps += phase_steps;
        }
        self.stats.induce_ns = t0.elapsed().as_nanos() as u64;
        self.stats.recipe_concat_nodes = self.dag.concat_nodes;
        self.stats.recipe_repeat_nodes = self.dag.repeat_nodes;
        self.stats.recipe_w16_inline = self.dag.w16_inline;
        self.stats.recipe_long_rules = self.dag.long_rules;
        self.done_word.unwrap()
    }
}

// ============================================================================
// 7. Phase-by-Phase Lockstep Differential Verifier
// ============================================================================

/// Verifies that `SplayPhaseJump` (mode) matches `ElementaryState` AFTER EVERY SINGLE PHASE JUMP
/// on: (1) top band order, (2) bottom band order, (3) every band width, (4) every band's expanded
/// return word and mark offset, and (5) final decoded output against `Segmented::invert`.
fn verify_lockstep(ll: &[u8], p: usize, mode: MarkMode, label: &str) {
    let init = build_initial_bands(ll, p);
    let mut elem = ElementaryState::new(&init);
    let mut jump = SplayPhaseJump::new(&init, mode);
    let mut elem_fresh = true;

    let mut phase_idx = 0usize;
    loop {
        let (j_done, steps) = jump.step_phase();
        phase_idx += 1;
        if j_done {
            // Advance elementary until it also hits the marked closure (must take 0 cuts!)
            let e_done = elem.step_one(&mut elem_fresh);
            assert!(
                e_done,
                "{label} phase {phase_idx}: jump finished but elementary did not"
            );
            break;
        }
        if steps == 0 {
            // Unmarked closure: elementary must hit unmarked closure on next step!
            let e_done = elem.step_one(&mut elem_fresh);
            assert!(
                !e_done,
                "{label} phase {phase_idx}: unexpected elementary done on unmarked closure"
            );
        } else {
            for s in 0..steps {
                let e_done = elem.step_one(&mut elem_fresh);
                assert!(
                    !e_done,
                    "{label} phase {phase_idx} sub-step {s}/{steps}: elementary finished early"
                );
            }
        }

        // Compare exact top order, bottom order, widths, mark_band, and EVERY band's word!
        let j_top = jump.top.inorder_vec();
        let e_top = elem.top_order_vec();
        assert_eq!(
            j_top, e_top,
            "{label} phase {phase_idx} ({mode:?}): top band order mismatch"
        );
        let j_bot = jump.bot.inorder_vec();
        let e_bot = elem.bot_order_vec();
        assert_eq!(
            j_bot, e_bot,
            "{label} phase {phase_idx} ({mode:?}): bottom band order mismatch"
        );
        assert_eq!(
            jump.mark_band, elem.mark_band,
            "{label} phase {phase_idx} ({mode:?}): mark_band mismatch"
        );

        // Flush lazy tags on a cloned/live pass to check EVERY band's exact expanded word & mark!
        jump.top.flush_all_for_verify(&mut jump.dag);
        jump.bot.flush_all_for_verify(&mut jump.dag);
        for &u in &j_top {
            assert_eq!(
                jump.top.width[u as usize], elem.width[u as usize],
                "{label} phase {phase_idx}: top width mismatch on band {u}"
            );
            assert_eq!(
                jump.bot.width[u as usize], elem.width[u as usize],
                "{label} phase {phase_idx}: bot width mismatch on band {u}"
            );
            let jw = jump.materialize_word(u);
            let ew = elem.word[u as usize];
            let j_bytes = jump.dag.expand_bytes(jw);
            let e_bytes = elem.dag.expand_bytes(ew);
            assert_eq!(
                j_bytes, e_bytes,
                "{label} phase {phase_idx} ({mode:?}): word bytes mismatch on band {u}"
            );
            let jn = jump.dag.nodes[jw as usize];
            let en = elem.dag.nodes[ew as usize];
            assert_eq!(
                (jn.has_mark, jn.mark_pos),
                (en.has_mark, en.mark_pos),
                "{label} phase {phase_idx} ({mode:?}): mark info mismatch on band {u}"
            );
        }
    }

    // Also verify FlatBoundaryJump + Segmented reference byte-for-byte!
    let mut flat = FlatBoundaryJump::new(&init);
    let fw = flat.run_to_completion();

    let j_out = jump.dag.decode_block(jump.done_word.unwrap(), ll.len());
    let e_out = elem.dag.decode_block(elem.done_word.unwrap(), ll.len());
    let f_out = flat.dag.decode_block(fw, ll.len());
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut seg = Segmented::default();
    let mut ref_out = Vec::new();
    seg.invert(ll, &counts, p as u32, &mut ref_out);

    assert_eq!(e_out, ref_out, "{label}: elementary output != Segmented");
    assert_eq!(j_out, ref_out, "{label} ({mode:?}): splay jump output != Segmented");
    assert_eq!(f_out, ref_out, "{label}: flat jump output != Segmented");
}

/// Compute exact BWT (L, orig_ptr) of a cyclic text T (for constructing valid single-cycle BWT witnesses).
fn bwt_of_text(t: &[u8]) -> (Vec<u8>, usize) {
    let n = t.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for k in 0..n {
            let ca = t[(a + k) % n];
            let cb = t[(b + k) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut ll = Vec::with_capacity(n);
    let mut orig = 0usize;
    for (row, &start) in rots.iter().enumerate() {
        if start == 0 {
            orig = row;
        }
        ll.push(t[(start + n - 1) % n]);
    }
    (ll, orig)
}

// ============================================================================
// 8. Exhaustive + Adversarial Witness Suite
// ============================================================================

fn run_verify_suite() {
    let t0 = Instant::now();
    // 1. Exhaustive binary columns n = 2..=10, every primary row p in 0..n
    let mut bin_cases = 0usize;
    for n in 2..=10usize {
        for mask in 0..(1usize << n) {
            let mut ll = vec![0u8; n];
            for i in 0..n {
                ll[i] = ((mask >> i) & 1) as u8;
            }
            for p in 0..n {
                verify_lockstep(&ll, p, MarkMode::CrossMark, &format!("bin(n={n},m={mask},p={p})"));
                verify_lockstep(
                    &ll,
                    p,
                    MarkMode::StopBeforeMark,
                    &format!("bin(n={n},m={mask},p={p})"),
                );
                bin_cases += 1;
            }
        }
    }

    // 2. Exhaustive ternary columns n = 2..=7, every primary row p in 0..n
    let mut ter_cases = 0usize;
    for n in 2..=7usize {
        let total = 3usize.pow(n as u32);
        for mut code in 0..total {
            let mut ll = vec![0u8; n];
            let orig_code = code;
            for i in 0..n {
                ll[i] = (code % 3) as u8;
                code /= 3;
            }
            for p in 0..n {
                verify_lockstep(
                    &ll,
                    p,
                    MarkMode::CrossMark,
                    &format!("ter(n={n},c={orig_code},p={p})"),
                );
                verify_lockstep(
                    &ll,
                    p,
                    MarkMode::StopBeforeMark,
                    &format!("ter(n={n},c={orig_code},p={p})"),
                );
                ter_cases += 1;
            }
        }
    }

    println!(
        "EXHAUSTIVE_PASS binary_cases={bin_cases} ternary_cases={ter_cases} total={} elapsed_ms={}",
        bin_cases + ter_cases,
        t0.elapsed().as_millis()
    );

    // 3. Adversarial real-BWT witnesses
    // Witness A: Large kappa (complete rotations) — single-cycle BWT of `a^K b a c` / `a^2000 b a^2 b c`
    let mut w_kappa_text = Vec::new();
    w_kappa_text.extend(std::iter::repeat(b'a').take(2000));
    w_kappa_text.extend_from_slice(b"babac");
    let (ll_a, p_a) = bwt_of_text(&w_kappa_text);
    verify_lockstep(&ll_a, p_a, MarkMode::CrossMark, "witness_large_kappa");
    verify_lockstep(&ll_a, p_a, MarkMode::StopBeforeMark, "witness_large_kappa");
    let init_a = build_initial_bands(&ll_a, p_a);
    let mut elem_a = ElementaryState::new(&init_a);
    elem_a.run_to_completion();
    let mut m1_a = SplayPhaseJump::new(&init_a, MarkMode::CrossMark);
    m1_a.run_to_completion();
    let mut m2_a = SplayPhaseJump::new(&init_a, MarkMode::StopBeforeMark);
    m2_a.run_to_completion();
    let mut fl_a = FlatBoundaryJump::new(&init_a);
    fl_a.run_to_completion();
    println!(
        "WITNESS_A_LARGE_KAPPA n={} d={} elem_steps={} elem_wreads={} elem_swrites={} m1_phases={} m1_max_kappa={} m1_wreads={} m1_swrites={} m1_recipe={} m2_phases={} m2_stop_mark={} flat_wreads={} flat_swrites={}",
        init_a.n,
        init_a.d,
        elem_a.stats.elementary_steps,
        elem_a.stats.total_width_reads(),
        elem_a.stats.total_slot_writes(),
        m1_a.stats.phases,
        m1_a.stats.max_kappa,
        m1_a.stats.total_width_reads(),
        m1_a.stats.total_slot_writes(),
        m1_a.stats.total_recipe_nodes(),
        m2_a.stats.phases,
        m2_a.stats.stop_mark_before + m2_a.stats.stop_mark_at_front,
        fl_a.stats.total_width_reads(),
        fl_a.stats.total_slot_writes(),
    );

    // Witness B: Scan-necessity family (wide winner sweeping M distinct small losers in V with kappa=0)
    // Construct valid single-cycle BWT of `z^W` followed by many distinct short contexts `b c_i`
    // using bytes in 1..255 so the rightmost top run `z` (width W) beats k distinct losers in B!
    for &k in &[64usize, 256, 1024] {
        // Text: `a` repeated (k/2 + 3) times? Even better: construct a text whose L-column ends
        // with a huge run of byte `0` (so top front = 0, bottom position = leftmost!), and all
        // remaining runs have bytes > 0 (so Z = ALL other runs in B!).
        // Wait: to get L ending with a huge run of `0` of width W:
        // The last W suffixes in lexicographic order are `z^W $`, `z^(W-1) $`, ..., `z $` -> their L is `z`!
        // Wait: we want the LAST run of L (preceding the largest suffixes) to have a SMALL byte `a`!
        // That happens when the largest suffixes start with `z` and are preceded by `a`!
        // E.g. text = (a z c_1) (a z c_2) ... (a z c_k) where c_i are 2-byte tags, PLUS a big `a z^W`?
        // Simpler: text = `z` + (b_1 b_2)^k + `a`^W? Let's construct directly:
        // `T = (a z)^1` etc. Actually: for any W >= 1, in `T = (0, 255)` repeated W times, wait:
        // `T = [255, 1, 255, 2, ..., 255, 200, ...]` followed by `0, 255, 0, 255, ...`:
        // Every `255` preceded by `0` gives a large suffix starting with `255` whose L-byte is `0`!
        // Let's build `T` with `k` distinct `254, u, v` triples (giving >= k small bands in B after `0`)
        // and `W = k/2` occurrences of `0, 255, 255, ...,` -> check directly!
        let mut text = Vec::new();
        // Distinct small bands with bytes in 2..200
        for idx in 0..k {
            let b1 = 2 + (idx % 120) as u8;
            let b2 = 2 + ((idx / 120) % 120) as u8;
            text.push(b1);
            text.push(b2);
            text.push(201);
        }
        // Large run of byte 1 preceding suffixes starting with 255 (the largest suffixes!)
        // Take `1, 255` repeated `k/2` times? Wait: each `255` is followed by `1`, so `255 1 255 ...`
        // all sort at the very end of SA, and ALL of their L-bytes are `1` (except the first `255`!).
        let w_target = k / 2;
        for _ in 0..w_target {
            text.push(1);
            text.push(255);
        }
        text.push(0); // unique sentinel
        let (ll_b, p_b) = bwt_of_text(&text);
        if k == 64 {
            verify_lockstep(&ll_b, p_b, MarkMode::CrossMark, "witness_scan_k64");
            verify_lockstep(&ll_b, p_b, MarkMode::StopBeforeMark, "witness_scan_k64");
        }
        let init_b = build_initial_bands(&ll_b, p_b);
        let mut elem_b = ElementaryState::new(&init_b);
        let ew = elem_b.run_to_completion();
        let mut m1_b = SplayPhaseJump::new(&init_b, MarkMode::CrossMark);
        let mw = m1_b.run_to_completion();
        let mut fl_b = FlatBoundaryJump::new(&init_b);
        let fw = fl_b.run_to_completion();
        assert_eq!(elem_b.dag.decode_block(ew, init_b.n), m1_b.dag.decode_block(mw, init_b.n));
        assert_eq!(elem_b.dag.decode_block(ew, init_b.n), fl_b.dag.decode_block(fw, init_b.n));
        println!(
            "WITNESS_B_PARTIAL_SCAN k={k} n={} d={} elem_steps={} m1_phases={} m1_max_v={} elem_wreads={} m1_search_wreads={} m1_total_wreads={} flat_wreads={} elem_swrites={} m1_swrites={} flat_swrites={}",
            init_b.n,
            init_b.d,
            elem_b.stats.elementary_steps,
            m1_b.stats.phases,
            m1_b.stats.max_v_count,
            elem_b.stats.total_width_reads(),
            m1_b.stats.search_width_reads,
            m1_b.stats.total_width_reads(),
            fl_b.stats.total_width_reads(),
            elem_b.stats.total_slot_writes(),
            m1_b.stats.total_slot_writes(),
            fl_b.stats.total_slot_writes(),
        );
    }

    // Witness C: Explicit twin-column adversary proving src/cells.rs CANNOT decide kappa=0 vs kappa=1
    // without reading an interior loser band width!
    // Build two valid BWT columns L1, L2 with identical front widths (ra, rb) where one interior
    // loser band width changes by +1, flipping kappa from 1 to 0.
    // Exact BWT columns (all-valid single cycles checked by Segmented):
    // Take L1 = [1, 2, 1, 2, ..., 1, 2, 0, 0, ..., 0] (k alternating (1,2) + (2k+1) zeros)
    // Wait: let's verify single-cycle property and exact first-phase kappa!
    let k_tw = 50usize;
    let mut l1 = Vec::new();
    for _ in 0..k_tw {
        l1.push(1u8);
        l1.push(2u8);
    }
    // Rightmost top band: byte 0, width 2*k_tw + 1. Bottom order: [0 (width 2k+1), 1^k (k bands of 1), 2^k (k bands of 1)].
    // So Z has 2*k_tw bands of width 1 -> S = 2*k_tw, w(gamma) = 2*k_tw + 1 -> kappa = floor(2k/2k) = 1, R = 0!
    l1.extend(std::iter::repeat(0u8).take(2 * k_tw + 1));
    let mut l2 = l1.clone();
    // Increase ONE interior band (index k_tw, far from both ends!) from width 1 to width 2:
    l2.insert(k_tw, l1[k_tw]);
    // Verify BOTH L1 and L2 lockstep!
    verify_lockstep(&l1, 0, MarkMode::CrossMark, "witness_twin_L1");
    verify_lockstep(&l2, 0, MarkMode::CrossMark, "witness_twin_L2");
    let init1 = build_initial_bands(&l1, 0);
    let init2 = build_initial_bands(&l2, 0);
    let mut j1 = SplayPhaseJump::new(&init1, MarkMode::CrossMark);
    let (_, steps1) = j1.step_phase();
    let mut j2 = SplayPhaseJump::new(&init2, MarkMode::CrossMark);
    let (_, steps2) = j2.step_phase();
    println!(
        "WITNESS_C_TWIN_ADVERSARY k_bands={} L1_first_phase_steps={} L1_kappa={} L2_first_phase_steps={} L2_kappa={} front_ra_eq={} front_rb_eq={}",
        2 * k_tw,
        steps1,
        j1.stats.total_kappa,
        steps2,
        j2.stats.total_kappa,
        init1.widths[init1.d - 1] == init2.widths[init2.d - 1],
        init1.widths[init1.bot_order[init1.d - 1] as usize] == init2.widths[init2.bot_order[init2.d - 1] as usize],
    );
}

// ============================================================================
// 9. Real Wikidata 233-Block Corpus Runner
// ============================================================================

fn run_corpus(path: &str, min_rows: usize) {
    let data = std::fs::read(path).expect("read corpus");
    let kernels = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts) = (Vec::new(), [0u32; 256]);
    let mut syms = Vec::new();
    let mut seg = Segmented::default();
    let mut ref_out = Vec::new();
    let mut blk_idx = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let orig_ptr = b.orig_ptr as usize;
        mtf::mtf(&b, &mut ll, &mut counts, kernels).unwrap();
        if ll.len() >= min_rows {
            let n = ll.len();
            // Ground-truth BWT inversion via shipped Segmented
            seg.invert(&ll, &counts, orig_ptr as u32, &mut ref_out);

            let init = build_initial_bands(&ll, orig_ptr);
            // Compute Cells eager/lazy admission flags (matches src/cells.rs & src/cells_lazy.rs)
            // Note: raw_runs <= recs.len() (runs > 127 split into multiple records); exact recs check:
            let mut nrecs = 0usize;
            {
                let mut i = 0;
                while i < n {
                    let c = ll[i];
                    let mut j = i + 1;
                    while j < n && ll[j] == c {
                        j += 1;
                    }
                    nrecs += ((j - i) + 126) / 127;
                    i = j;
                }
            }
            let eager_budget = n / 25 * 4 + n % 25 * 4 / 25;
            let lazy_budget = n / 4; // src/cells_lazy.rs lazy_budget(n)

            let mut elem = ElementaryState::new(&init);
            let ew = elem.run_to_completion();
            let e_out = elem.dag.decode_block(ew, n);
            assert_eq!(e_out, ref_out, "block {blk_idx}: elementary != Segmented");

            let mut m1 = SplayPhaseJump::new(&init, MarkMode::CrossMark);
            let m1w = m1.run_to_completion();
            let m1_out = m1.dag.decode_block(m1w, n);
            assert_eq!(m1_out, ref_out, "block {blk_idx}: M1 splay != Segmented");

            let mut m2 = SplayPhaseJump::new(&init, MarkMode::StopBeforeMark);
            let m2w = m2.run_to_completion();
            let m2_out = m2.dag.decode_block(m2w, n);
            assert_eq!(m2_out, ref_out, "block {blk_idx}: M2 splay != Segmented");

            let mut flat = FlatBoundaryJump::new(&init);
            let fw = flat.run_to_completion();
            let f_out = flat.dag.decode_block(fw, n);
            assert_eq!(f_out, ref_out, "block {blk_idx}: flat != Segmented");

            // Exact step conservation assertion!
            assert_eq!(
                m1.stats.elementary_steps, elem.stats.elementary_steps,
                "block {blk_idx}: M1 step conservation mismatch"
            );
            assert_eq!(
                m2.stats.elementary_steps, elem.stats.elementary_steps,
                "block {blk_idx}: M2 step conservation mismatch"
            );
            assert_eq!(
                flat.stats.elementary_steps, elem.stats.elementary_steps,
                "block {blk_idx}: flat step conservation mismatch"
            );
            assert_eq!(m1.stats.ties, elem.stats.ties, "block {blk_idx}: ties mismatch");
            assert_eq!(
                m1.stats.closures, elem.stats.closures,
                "block {blk_idx}: closures mismatch"
            );

            let eager_admitted = nrecs * 10 < n
                && nrecs * 64 >= n
                && (elem.stats.elementary_steps as usize) <= eager_budget;
            let lazy_admitted = nrecs * 5 < n
                && nrecs * 64 >= n
                && (elem.stats.elementary_steps as usize) <= lazy_budget;

            println!(
                "{{\"block\":{blk_idx},\"n\":{n},\"raw_runs\":{},\"d\":{},\"nrecs\":{nrecs},\"eager_admitted\":{eager_admitted},\"lazy_admitted\":{lazy_admitted},\
\"elem\":{{\"steps\":{},\"ties\":{},\"closures\":{},\"build_wr\":{},\"search_wr\":{},\"maint_wr\":{},\"build_sw\":{},\"jump_sw\":{},\"maint_sw\":{},\"recipe_concat\":{},\"w16\":{},\"long\":{},\"ns\":{}}},\
\"m1\":{{\"phases\":{},\"full_rot_phases\":{},\"partial_only_phases\":{},\"total_kappa\":{},\"steps_full_rot\":{},\"steps_partial\":{},\"max_kappa\":{},\"max_phase\":{},\"max_v\":{},\"stop_wc\":{},\"stop_tie\":{},\"stop_tie_mark\":{},\"mark_in_z\":{},\"mark_crossed\":{},\"build_wr\":{},\"search_wr\":{},\"maint_wr\":{},\"build_sw\":{},\"jump_sw\":{},\"maint_sw\":{},\"rotations\":{},\"pushdowns\":{},\"tie_rot\":{},\"tie_mwr\":{},\"tie_msw\":{},\"ph_rot\":{},\"ph_swr\":{},\"ph_mwr\":{},\"ph_msw\":{},\"v_hist_ph\":{:?},\"v_hist_st\":{:?},\"recipe_concat\":{},\"recipe_repeat\":{},\"w16\":{},\"long\":{},\"ns\":{}}},\
\"m2\":{{\"phases\":{},\"full_rot_phases\":{},\"partial_only_phases\":{},\"steps_full_rot\":{},\"steps_partial\":{},\"stop_wc\":{},\"stop_tie\":{},\"stop_tie_mark\":{},\"stop_mark_before\":{},\"stop_mark_front\":{},\"build_wr\":{},\"search_wr\":{},\"maint_wr\":{},\"build_sw\":{},\"jump_sw\":{},\"maint_sw\":{},\"rotations\":{},\"pushdowns\":{},\"recipe_concat\":{},\"recipe_repeat\":{},\"ns\":{}}},\
\"flat\":{{\"phases\":{},\"full_rot_phases\":{},\"steps_full_rot\":{},\"steps_partial\":{},\"build_wr\":{},\"search_wr\":{},\"build_sw\":{},\"jump_sw\":{},\"maint_sw\":{},\"recipe_concat\":{},\"recipe_repeat\":{},\"ns\":{}}}}}",
                init.raw_runs, init.d,
                // elem
                elem.stats.elementary_steps, elem.stats.ties, elem.stats.closures,
                elem.stats.build_width_reads, elem.stats.search_width_reads, elem.stats.maintain_width_reads,
                elem.stats.build_slot_writes, elem.stats.jump_slot_writes, elem.stats.maintain_slot_writes,
                elem.stats.recipe_concat_nodes, elem.stats.recipe_w16_inline, elem.stats.recipe_long_rules, elem.stats.induce_ns,
                // m1
                m1.stats.phases, m1.stats.phases_with_full_rot, m1.stats.phases_partial_only,
                m1.stats.total_kappa, m1.stats.steps_in_full_rot, m1.stats.steps_in_partial_rot,
                m1.stats.max_kappa, m1.stats.max_phase_steps, m1.stats.max_v_count,
                m1.stats.stop_winner_change, m1.stats.stop_tie, m1.stats.stop_tie_on_mark,
                m1.stats.mark_in_z_phases, m1.stats.mark_crossed_rotations,
                m1.stats.build_width_reads, m1.stats.search_width_reads, m1.stats.maintain_width_reads,
                m1.stats.build_slot_writes, m1.stats.jump_slot_writes, m1.stats.maintain_slot_writes,
                m1.stats.rotations, m1.stats.pushdowns,
                m1.stats.tie_rotations, m1.stats.tie_maint_wr, m1.stats.tie_maint_sw,
                m1.stats.phase_rotations, m1.stats.phase_search_wr, m1.stats.phase_maint_wr, m1.stats.phase_maint_sw,
                m1.stats.v_hist_phases, m1.stats.v_hist_steps,
                m1.stats.recipe_concat_nodes, m1.stats.recipe_repeat_nodes, m1.stats.recipe_w16_inline, m1.stats.recipe_long_rules, m1.stats.induce_ns,
                // m2
                m2.stats.phases, m2.stats.phases_with_full_rot, m2.stats.phases_partial_only,
                m2.stats.steps_in_full_rot, m2.stats.steps_in_partial_rot,
                m2.stats.stop_winner_change, m2.stats.stop_tie, m2.stats.stop_tie_on_mark,
                m2.stats.stop_mark_before, m2.stats.stop_mark_at_front,
                m2.stats.build_width_reads, m2.stats.search_width_reads, m2.stats.maintain_width_reads,
                m2.stats.build_slot_writes, m2.stats.jump_slot_writes, m2.stats.maintain_slot_writes,
                m2.stats.rotations, m2.stats.pushdowns,
                m2.stats.recipe_concat_nodes, m2.stats.recipe_repeat_nodes, m2.stats.induce_ns,
                // flat
                flat.stats.phases, flat.stats.phases_with_full_rot,
                flat.stats.steps_in_full_rot, flat.stats.steps_in_partial_rot,
                flat.stats.build_width_reads, flat.stats.search_width_reads,
                flat.stats.build_slot_writes, flat.stats.jump_slot_writes, flat.stats.maintain_slot_writes,
                flat.stats.recipe_concat_nodes, flat.stats.recipe_repeat_nodes, flat.stats.induce_ns,
            );
            blk_idx += 1;
        }
        syms = b.syms;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("verify") => run_verify_suite(),
        Some("corpus") => {
            let path = args.get(2).expect("corpus path");
            let min_rows: usize = args.get(3).map_or(65536, |s| s.parse().unwrap());
            run_corpus(path, min_rows);
        }
        _ => {
            eprintln!("Usage: cells_phase_jump verify | corpus <wikidata.bz2> [min_rows]");
            std::process::exit(2);
        }
    }
}
