#![forbid(unsafe_code)]
//! Standalone exact prototype and verifier for transferring the I–Köppl
//! (arXiv:2612.07135v1, Lemmas 13/19/20/21; mus-staircase/#post-10)
//! quotient/remainder + ordered-boundary phase jump to Cells via:
//!   - Elementary Cells slot-list replay (reference oracle matching src/cells.rs),
//!   - Flat fanout-B chunked B+tree (B in {4, 8, 16, 32, 64}) with two-sided
//!     non-commutative power-word tags (L, R) and Repeat(W, kappa) Power-SLP,
//!   - Binary split-join Treap (B=2 pointer-tree baseline),
//! under both mark-transparent (Lemma 13) and mark-stopping policies.

use std::env;
use std::fs;
use std::path::Path;
use std::time::Instant;

const NONE: u32 = u32::MAX;
const SHIFT: usize = 1; // matches src/cells.rs line 271

// ============================================================================
// Direct Inverse BWT Oracle (ground truth byte sequence)
// ============================================================================

fn direct_inv_bwt(l: &[u8], primary: usize) -> Vec<u8> {
    let n = l.len();
    assert!(n > 0 && primary < n);
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    // Build FL = inverse of LF so walking FL from `primary` emits F[r] = T[i]
    let mut lf = vec![0usize; n];
    let mut occ = starts;
    for (i, &b) in l.iter().enumerate() {
        let dst = occ[b as usize];
        occ[b as usize] += 1;
        lf[i] = dst;
    }
    let mut fl = vec![0usize; n];
    for (i, &dst) in lf.iter().enumerate() {
        fl[dst] = i;
    }
    let mut out = Vec::with_capacity(n);
    let mut r = primary;
    for _ in 0..n {
        r = fl[r];
        out.push(l[r]);
    }
    out
}

// ============================================================================
// Initial Bands (matching src/cells.rs `slots` splitting at primary)
// ============================================================================

#[derive(Clone, Debug)]
struct InitBands {
    bytes: Vec<u8>,
    widths: Vec<u32>,
    top_order: Vec<u32>,
    bot_order: Vec<u32>,
    mark_band: u32,
}

fn build_init_bands(l: &[u8], primary: usize) -> InitBands {
    let n = l.len();
    assert!(n > 0 && primary < n);
    let mut bytes = Vec::new();
    let mut widths = Vec::new();
    let mut mark_band = NONE;
    let mut i = 0usize;
    while i < n {
        if i == primary {
            mark_band = bytes.len() as u32;
            bytes.push(l[i]);
            widths.push(1);
            i += 1;
            continue;
        }
        let c = l[i];
        let start = i;
        i += 1;
        while i < n && i != primary && l[i] == c {
            i += 1;
        }
        bytes.push(c);
        widths.push((i - start) as u32);
    }
    let r = bytes.len();
    let top_order: Vec<u32> = (0..r as u32).collect();
    // Stable counting sort by byte for bottom (image / F) order
    let mut cnt = [0usize; 256];
    for &c in &bytes {
        cnt[c as usize] += 1;
    }
    let mut pos = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        pos[c] = acc;
        acc += cnt[c];
    }
    let mut bot_order = vec![0u32; r];
    for (id, &c) in bytes.iter().enumerate() {
        bot_order[pos[c as usize]] = id as u32;
        pos[c as usize] += 1;
    }
    InitBands {
        bytes,
        widths,
        top_order,
        bot_order,
        mark_band,
    }
}

// ============================================================================
// Power-SLP Grammar & Memoized Doubling-Copy Writer
// ============================================================================

#[derive(Clone, Copy, Debug)]
enum SlpNode {
    Lit(u8),
    Concat { l: u32, r: u32, len: u64 },
    Repeat { base: u32, count: u64, len: u64 },
}

#[derive(Clone, Copy, Debug, Default)]
struct WriterStats {
    node_visits: u64,
    literal_writes: u64,
    dag_reuse_copies: u64,
    repeat_doubling_copies: u64,
    bytes_copied: u64,
}

struct PowerSlp {
    nodes: Vec<SlpNode>,
    concat_created: u64,
    repeat_created: u64,
}

impl PowerSlp {
    fn new(cap: usize) -> Self {
        let mut nodes = Vec::with_capacity(257 + cap);
        nodes.push(SlpNode::Lit(0)); // 0 = EMPTY tag sentinel
        for b in 0..=255u8 {
            nodes.push(SlpNode::Lit(b)); // 1..=256 = literal bytes
        }
        Self {
            nodes,
            concat_created: 0,
            repeat_created: 0,
        }
    }

    #[inline]
    fn lit(b: u8) -> u32 {
        (b as u32) + 1
    }

    #[inline]
    fn len(&self, id: u32) -> u64 {
        if id == 0 {
            return 0;
        }
        match self.nodes[id as usize] {
            SlpNode::Lit(_) => 1,
            SlpNode::Concat { len, .. } | SlpNode::Repeat { len, .. } => len,
        }
    }

    #[inline]
    fn concat(&mut self, l: u32, r: u32) -> u32 {
        if l == 0 {
            return r;
        }
        if r == 0 {
            return l;
        }
        let len = self.len(l) + self.len(r);
        let id = self.nodes.len() as u32;
        self.nodes.push(SlpNode::Concat { l, r, len });
        self.concat_created += 1;
        id
    }

    #[inline]
    fn repeat(&mut self, base: u32, count: u64) -> u32 {
        if count == 0 || base == 0 {
            return 0;
        }
        if count == 1 {
            return base;
        }
        let len = self.len(base) * count;
        let id = self.nodes.len() as u32;
        self.nodes.push(SlpNode::Repeat { base, count, len });
        self.repeat_created += 1;
        id
    }

    /// Expand `root` (length `p`) into an `n`-byte output rotated by `(mark_offset + SHIFT) % p`.
    /// Uses memoized DAG reuse (each non-literal node expanded at most once; subsequent occurrences
    /// copy from `first_pos`) and power-of-2 doubling copy for `Repeat` nodes.
    fn expand_rotated(&self, root: u32, mark_offset: u64, n: usize) -> (Vec<u8>, WriterStats) {
        let p = self.len(root) as usize;
        assert!(p > 0 && p <= n, "invalid cycle period {p} vs n={n}");
        let mut cyc = vec![0u8; p];
        let mut first_pos = vec![NONE; self.nodes.len()];
        let mut stats = WriterStats::default();

        // Iterative DFS stack: (node_id, dst_pos, record_repeat_after)
        enum Task {
            Expand(u32, usize),
            FinishRepeat {
                id: u32,
                pos: usize,
                base_len: usize,
                count: usize,
            },
            FinishConcat {
                id: u32,
                pos: usize,
            },
        }
        let mut stack = Vec::with_capacity(64);
        stack.push(Task::Expand(root, 0));

        while let Some(task) = stack.pop() {
            match task {
                Task::Expand(id, pos) => {
                    stats.node_visits += 1;
                    match self.nodes[id as usize] {
                        SlpNode::Lit(b) => {
                            cyc[pos] = b;
                            stats.literal_writes += 1;
                        }
                        SlpNode::Concat { l, r, len } => {
                            let fp = first_pos[id as usize];
                            if fp != NONE {
                                let src = fp as usize;
                                let lsz = len as usize;
                                cyc.copy_within(src..src + lsz, pos);
                                stats.dag_reuse_copies += 1;
                                stats.bytes_copied += lsz as u64;
                            } else {
                                let ll = self.len(l) as usize;
                                stack.push(Task::FinishConcat { id, pos });
                                stack.push(Task::Expand(r, pos + ll));
                                stack.push(Task::Expand(l, pos));
                            }
                        }
                        SlpNode::Repeat { base, count, len } => {
                            let fp = first_pos[id as usize];
                            if fp != NONE {
                                let src = fp as usize;
                                let lsz = len as usize;
                                cyc.copy_within(src..src + lsz, pos);
                                stats.dag_reuse_copies += 1;
                                stats.bytes_copied += lsz as u64;
                            } else {
                                let bl = self.len(base) as usize;
                                stack.push(Task::FinishRepeat {
                                    id,
                                    pos,
                                    base_len: bl,
                                    count: count as usize,
                                });
                                stack.push(Task::Expand(base, pos));
                            }
                        }
                    }
                }
                Task::FinishConcat { id, pos } => {
                    if first_pos[id as usize] == NONE {
                        first_pos[id as usize] = pos as u32;
                    }
                }
                Task::FinishRepeat {
                    id,
                    pos,
                    base_len,
                    count,
                } => {
                    let total = base_len * count;
                    let mut filled = base_len;
                    while filled < total {
                        let chunk = filled.min(total - filled);
                        cyc.copy_within(pos..pos + chunk, pos + filled);
                        filled += chunk;
                        stats.repeat_doubling_copies += 1;
                        stats.bytes_copied += chunk as u64;
                    }
                    if first_pos[id as usize] == NONE {
                        first_pos[id as usize] = pos as u32;
                    }
                }
            }
        }

        let start = ((mark_offset as usize) + SHIFT) % p;
        let mut out = vec![0u8; n];
        // First period rotated
        let tail = p - start;
        out[0..tail].copy_from_slice(&cyc[start..p]);
        out[tail..p].copy_from_slice(&cyc[0..start]);
        stats.bytes_copied += p as u64;
        // Multi-cycle repetition if p < n (matching src/cells.rs write_cells)
        let mut written = p;
        while written < n {
            let chunk = written.min(n - written);
            out.copy_within(0..chunk, written);
            written += chunk;
            stats.bytes_copied += chunk as u64;
        }
        (out, stats)
    }
}

// ============================================================================
// Engine 0: Elementary Cells Replay (Exact Reference Oracle)
// ============================================================================

#[derive(Clone, Debug, Default)]
struct ElementaryStats {
    cuts: u64,
    ties: u64,
    top_wins: u64,
    bot_wins: u64,
    closed_unmarked: u64,
    width_reads: u64,
    slot_writes: u64,
    rule_writes: u64,
    period: u64,
    mark_offset: u64,
    induce_ns: u64,
    write_ns: u64,
    writer: WriterStats,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PhaseSnapshot {
    top_bands: Vec<u32>,
    bot_bands: Vec<u32>,
    widths: Vec<(u32, u32)>, // (band_id, width) sorted by top order
    mark_offset: u64,
}

struct ElementaryResult {
    stats: ElementaryStats,
    output: Vec<u8>,
    snapshots: Vec<PhaseSnapshot>, // optional, only populated when record_snapshots=true
}

/// Doubly-linked list matching Cells' exact step semantics (top & bottom orders).
fn run_elementary(
    init: &InitBands,
    n: usize,
    record_snapshots: bool,
    step_limit: Option<u64>,
) -> Option<ElementaryResult> {
    let t0 = Instant::now();
    let r = init.bytes.len();
    let mut slp = PowerSlp::new(r * 2);

    // Linked-list arrays over band IDs 0..r
    let mut top_prev = vec![NONE; r];
    let mut top_next = vec![NONE; r];
    let mut bot_prev = vec![NONE; r];
    let mut bot_next = vec![NONE; r];
    let mut widths = init.widths.clone();
    let mut words: Vec<u32> = init.bytes.iter().map(|&b| PowerSlp::lit(b)).collect();
    let mut marked = vec![false; r];
    marked[init.mark_band as usize] = true;
    let mut mark_offset = 0u64;

    for i in 0..r {
        let u = init.top_order[i] as usize;
        top_prev[u] = if i > 0 { init.top_order[i - 1] } else { NONE };
        top_next[u] = if i + 1 < r { init.top_order[i + 1] } else { NONE };
        let v = init.bot_order[i] as usize;
        bot_prev[v] = if i > 0 { init.bot_order[i - 1] } else { NONE };
        bot_next[v] = if i + 1 < r { init.bot_order[i + 1] } else { NONE };
    }
    let mut top_last = init.top_order[r - 1];
    let mut bot_last = init.bot_order[r - 1];

    let mut stats = ElementaryStats::default();
    let mut snapshots = Vec::new();

    let take_snap = |top_last: u32,
                     bot_last: u32,
                     top_prev: &[u32],
                     bot_prev: &[u32],
                     widths: &[u32],
                     mark_offset: u64|
     -> PhaseSnapshot {
        let mut tb = Vec::new();
        let mut cur = top_last;
        while cur != NONE {
            tb.push(cur);
            cur = top_prev[cur as usize];
        }
        tb.reverse();
        let mut bb = Vec::new();
        let mut cur = bot_last;
        while cur != NONE {
            bb.push(cur);
            cur = bot_prev[cur as usize];
        }
        bb.reverse();
        let ws = tb.iter().map(|&id| (id, widths[id as usize])).collect();
        PhaseSnapshot {
            top_bands: tb,
            bot_bands: bb,
            widths: ws,
            mark_offset,
        }
    };

    if record_snapshots {
        snapshots.push(take_snap(
            top_last,
            bot_last,
            &top_prev,
            &bot_prev,
            &widths,
            mark_offset,
        ));
    }

    // Track whether A and B are loaded in registers (matches src/cells.rs 'fresh vs inner loop)
    let mut loaded = false;
    let mut prev_dir: u8 = 0; // 0=none, 1=top_win, 2=bot_win
    let mut prev_winner = NONE;

    loop {
        if let Some(lim) = step_limit {
            if stats.cuts >= lim {
                return None;
            }
        }
        let a = top_last;
        let b = bot_last;
        if !loaded {
            stats.width_reads += 2; // fresh load of ra and rb (src/cells.rs lines 901, 905)
            loaded = true;
        }
        if a == b {
            if marked[a as usize] {
                let induce_ns = t0.elapsed().as_nanos() as u64;
                let t1 = Instant::now();
                let root = words[a as usize];
                let (output, wstats) = slp.expand_rotated(root, mark_offset, n);
                let write_ns = t1.elapsed().as_nanos() as u64;
                stats.period = slp.len(root);
                stats.mark_offset = mark_offset;
                stats.induce_ns = induce_ns;
                stats.write_ns = write_ns;
                stats.writer = wstats;
                if record_snapshots {
                    snapshots.push(take_snap(
                        top_last,
                        bot_last,
                        &top_prev,
                        &bot_prev,
                        &widths,
                        mark_offset,
                    ));
                }
                return Some(ElementaryResult {
                    stats,
                    output,
                    snapshots,
                });
            }
            // Drop closed unmarked cycle
            stats.closed_unmarked += 1;
            top_last = top_prev[a as usize];
            if top_last != NONE {
                top_next[top_last as usize] = NONE;
            }
            bot_last = bot_prev[b as usize];
            if bot_last != NONE {
                bot_next[bot_last as usize] = NONE;
            }
            loaded = false;
            prev_dir = 0;
            prev_winner = NONE;
            if record_snapshots {
                snapshots.push(take_snap(
                    top_last,
                    bot_last,
                    &top_prev,
                    &bot_prev,
                    &widths,
                    mark_offset,
                ));
            }
            continue;
        }

        let ra = widths[a as usize];
        let rb = widths[b as usize];
        let wa = words[a as usize];
        let wb = words[b as usize];
        let ma = marked[a as usize];
        let mb = marked[b as usize];

        let cur_dir = if ra > rb {
            1
        } else if rb > ra {
            2
        } else {
            0
        };
        let cur_winner = if cur_dir == 1 {
            a
        } else if cur_dir == 2 {
            b
        } else {
            NONE
        };
        if record_snapshots && prev_dir != 0 && (cur_dir != prev_dir || cur_winner != prev_winner) {
            snapshots.push(take_snap(
                top_last,
                bot_last,
                &top_prev,
                &bot_prev,
                &widths,
                mark_offset,
            ));
        }

        stats.cuts += 1;
        stats.rule_writes += 1;
        let cw = slp.concat(wa, wb);
        if mb {
            mark_offset += slp.len(wa);
        }

        if ra == rb {
            // Tie: matches src/cells.rs lines 971-980 (4 slot writes)
            stats.ties += 1;
            stats.slot_writes += 4;
            // Remove A from end of top; replace B in top with new cell (keep id = b? No:
            // let's keep id = b so top slot stays at B's position, and replace A in bottom with b!)
            // Wait: verify whether band ID choice matters: in top order B is replaced by C, A is popped.
            // In bottom order A is replaced by C, B is popped.
            // Using id = a or b is identical as a bijection; to match phase-jump tie canonical id,
            // let's always keep id = b (or min(a,b)) — wait: phase-jump will use the SAME rule: keep `b`!
            let na = top_prev[a as usize];
            let nb = bot_prev[b as usize];
            // Pop A from top
            top_last = na;
            if na != NONE {
                top_next[na as usize] = NONE;
            }
            // Pop B from bottom
            bot_last = nb;
            if nb != NONE {
                bot_next[nb as usize] = NONE;
            }
            // Now replace A in bottom with B (so B sits where A was in bottom, and B stays where B was in top!)
            let ap = bot_prev[a as usize];
            let an = bot_next[a as usize];
            bot_prev[b as usize] = ap;
            bot_next[b as usize] = an;
            if ap != NONE {
                bot_next[ap as usize] = b;
            }
            if an != NONE {
                bot_prev[an as usize] = b;
            } else {
                bot_last = b;
            }
            widths[b as usize] = ra;
            words[b as usize] = cw;
            marked[b as usize] = ma || mb;
            marked[a as usize] = false;
            loaded = false;
            prev_dir = 0;
            prev_winner = NONE;
            if record_snapshots {
                snapshots.push(take_snap(
                    top_last,
                    bot_last,
                    &top_prev,
                    &bot_prev,
                    &widths,
                    mark_offset,
                ));
            }
        } else if ra > rb {
            // Top wins: matches src/cells.rs lines 981-1002 (5 slot writes + 1 next-loser width read)
            stats.top_wins += 1;
            stats.slot_writes += 5;
            stats.width_reads += 1; // next loser rb loaded at line 1001
            widths[a as usize] = ra - rb;
            words[b as usize] = cw;
            marked[b as usize] = ma || mb;
            // Remove B from end of bottom, insert immediately AFTER A in bottom
            let nb = bot_prev[b as usize];
            bot_last = nb;
            if nb != NONE {
                bot_next[nb as usize] = NONE;
            }
            let an = bot_next[a as usize];
            bot_prev[b as usize] = a;
            bot_next[b as usize] = an;
            bot_next[a as usize] = b;
            if an != NONE {
                bot_prev[an as usize] = b;
            } else {
                bot_last = b;
            }
            prev_dir = 1;
            prev_winner = a;
        } else {
            // Bottom wins: matches src/cells.rs lines 1003-1023 (6 slot writes + 1 next-loser width read)
            stats.bot_wins += 1;
            stats.slot_writes += 6;
            stats.width_reads += 1; // next loser ra loaded at line 1020
            widths[b as usize] = rb - ra;
            words[a as usize] = cw;
            marked[a as usize] = ma || mb;
            // Remove A from end of top, insert immediately AFTER B in top
            let na = top_prev[a as usize];
            top_last = na;
            if na != NONE {
                top_next[na as usize] = NONE;
            }
            let bn = top_next[b as usize];
            top_prev[a as usize] = b;
            top_next[a as usize] = bn;
            top_next[b as usize] = a;
            if bn != NONE {
                top_prev[bn as usize] = a;
            } else {
                top_last = a;
            }
            prev_dir = 2;
            prev_winner = b;
        }
    }
}

// ============================================================================
// Common Phase-Jump Accounting Structure
// ============================================================================

#[derive(Clone, Debug, Default)]
struct JumpStats {
    // Phase / step counts
    phases: u64,
    phases_k1: u64,
    phases_multi_rot: u64, // kappa >= 1
    total_kappa: u64,
    max_kappa: u64,
    cuts_jumped: u64,      // sum(kappa * |Z|_bands + |V|_bands)
    ties: u64,
    closed_unmarked: u64,
    mark_stops: u64,       // phases truncated or halted by mark-stopping policy
    // Separated width reads
    front_width_reads: u64,    // mandatory top/bot front peek reads
    leaf_width_reads: u64,     // boundary-search leaf width reads
    internal_width_reads: u64, // boundary-search internal child_sum reads
    // Separated build & maintenance costs
    build_slot_writes: u64,
    build_summary_writes: u64,
    maint_node_ops: u64,       // split/join/rebalance node touches
    maint_slot_moves: u64,     // leaf/internal array shifts & copies
    maint_handle_writes: u64,  // band_leaf / band_pos updates
    maint_summary_writes: u64,
    tie_maint_writes: u64,     // maintenance writes attributable to mandatory ties
    phase_maint_writes: u64,   // maintenance writes attributable to phase jumps
    tag_pushdowns: u64,
    // Separated recipe / slot writes
    slot_writes_tag_apply: u64, // O(1) lazy tag applications on Z / V roots
    slot_writes_tag_push: u64,  // child/leaf tag propagations during pushdown
    eager_slot_writes_equiv: u64, // what eager materialisation would still have to write
    slp_concats: u64,
    slp_repeats: u64,
    max_height: u32,
    // Timing & writer
    period: u64,
    mark_offset: u64,
    build_ns: u64,
    induce_ns: u64,
    write_ns: u64,
    writer: WriterStats,
}

impl JumpStats {
    fn total_width_reads(&self) -> u64 {
        self.front_width_reads + self.leaf_width_reads + self.internal_width_reads
    }
    fn cur_maint_writes(&self) -> u64 {
        self.maint_slot_moves + self.maint_handle_writes + self.maint_summary_writes
    }
    fn total_maint_writes(&self) -> u64 {
        self.build_slot_writes + self.build_summary_writes + self.cur_maint_writes()
    }
    fn total_tag_writes(&self) -> u64 {
        self.slot_writes_tag_apply + self.slot_writes_tag_push
    }
}

// ============================================================================
// Engine 1: Flat Fanout-B Chunked Split-Join B+Tree
// ============================================================================

#[derive(Clone)]
struct LeafNode<const B: usize> {
    parent: u32,
    len: u16,
    bands: [u32; B],
    widths: [u32; B],
    sum: u64,
    mark_mask: u64,
    tag: u32,
}

#[derive(Clone)]
struct InternalNode<const B: usize> {
    parent: u32,
    height: u8,
    len: u16,
    children: [u32; B],
    child_sums: [u64; B],
    child_counts: [u32; B],
    child_marks: u64,
    sum: u64,
    count: u32,
    tag: u32,
}

#[derive(Clone)]
enum BNode<const B: usize> {
    Leaf(LeafNode<B>),
    Internal(InternalNode<B>),
}

struct ChunkedBTree<const B: usize> {
    is_bottom: bool, // true => LEFT prepend tags; false => RIGHT append tags
    nodes: Vec<BNode<B>>,
    root: u32,
    band_leaf: Vec<u32>,
    band_pos: Vec<u8>,
}

impl<const B: usize> ChunkedBTree<B> {
    #[inline]
    fn min_len() -> usize {
        (B / 2).max(2)
    }

    fn new_from_order(
        is_bottom: bool,
        order: &[u32],
        widths: &[u32],
        mark_band: u32,
        total_bands: usize,
        stats: &mut JumpStats,
    ) -> Self {
        let mut tree = Self {
            is_bottom,
            nodes: Vec::with_capacity((order.len() / (B / 2).max(1) + 4) * 2),
            root: NONE,
            band_leaf: vec![NONE; total_bands],
            band_pos: vec![0; total_bands],
        };
        if order.is_empty() {
            return tree;
        }
        // Pack leaves with balanced last two leaves if needed
        let mut cur_level = Vec::new();
        let mut idx = 0usize;
        let n = order.len();
        while idx < n {
            let rem = n - idx;
            let take = if rem > B && rem < B + Self::min_len() {
                rem / 2
            } else {
                rem.min(B)
            };
            let mut leaf = LeafNode {
                parent: NONE,
                len: take as u16,
                bands: [0; B],
                widths: [0; B],
                sum: 0,
                mark_mask: 0,
                tag: 0,
            };
            let nid = tree.nodes.len() as u32;
            for j in 0..take {
                let b = order[idx + j];
                let w = widths[b as usize];
                leaf.bands[j] = b;
                leaf.widths[j] = w;
                leaf.sum += w as u64;
                if b == mark_band {
                    leaf.mark_mask |= 1u64 << j;
                }
                tree.band_leaf[b as usize] = nid;
                tree.band_pos[b as usize] = j as u8;
                stats.build_slot_writes += 2; // band + width
                stats.maint_handle_writes += 2; // leaf + pos
            }
            stats.build_summary_writes += 1;
            tree.nodes.push(BNode::Leaf(leaf));
            cur_level.push(nid);
            idx += take;
        }

        let mut height = 1u8;
        while cur_level.len() > 1 {
            let mut next_level = Vec::new();
            let mut i = 0usize;
            let m = cur_level.len();
            while i < m {
                let rem = m - i;
                let take = if rem > B && rem < B + Self::min_len() {
                    rem / 2
                } else {
                    rem.min(B)
                };
                let mut inode = InternalNode {
                    parent: NONE,
                    height,
                    len: take as u16,
                    children: [NONE; B],
                    child_sums: [0; B],
                    child_counts: [0; B],
                    child_marks: 0,
                    sum: 0,
                    count: 0,
                    tag: 0,
                };
                let nid = tree.nodes.len() as u32;
                for j in 0..take {
                    let c = cur_level[i + j];
                    let (cs, cc, cm) = tree.node_summary(c);
                    inode.children[j] = c;
                    inode.child_sums[j] = cs;
                    inode.child_counts[j] = cc;
                    if cm {
                        inode.child_marks |= 1u64 << j;
                    }
                    inode.sum += cs;
                    inode.count += cc;
                    tree.set_parent(c, nid);
                    stats.build_summary_writes += 2;
                }
                tree.nodes.push(BNode::Internal(inode));
                next_level.push(nid);
                i += take;
            }
            cur_level = next_level;
            height += 1;
        }
        tree.root = cur_level[0];
        let h = tree.height(tree.root) as u32;
        if h > stats.max_height {
            stats.max_height = h;
        }
        tree
    }

    #[inline]
    fn height(&self, nid: u32) -> u8 {
        if nid == NONE {
            return 0;
        }
        match &self.nodes[nid as usize] {
            BNode::Leaf(_) => 0,
            BNode::Internal(x) => x.height,
        }
    }

    #[inline]
    fn len(&self, nid: u32) -> usize {
        match &self.nodes[nid as usize] {
            BNode::Leaf(x) => x.len as usize,
            BNode::Internal(x) => x.len as usize,
        }
    }

    #[inline]
    fn parent(&self, nid: u32) -> u32 {
        match &self.nodes[nid as usize] {
            BNode::Leaf(x) => x.parent,
            BNode::Internal(x) => x.parent,
        }
    }

    #[inline]
    fn set_parent(&mut self, nid: u32, p: u32) {
        if nid == NONE {
            return;
        }
        match &mut self.nodes[nid as usize] {
            BNode::Leaf(x) => x.parent = p,
            BNode::Internal(x) => x.parent = p,
        }
    }

    #[inline]
    fn node_summary(&self, nid: u32) -> (u64, u32, bool) {
        if nid == NONE {
            return (0, 0, false);
        }
        match &self.nodes[nid as usize] {
            BNode::Leaf(x) => (x.sum, x.len as u32, x.mark_mask != 0),
            BNode::Internal(x) => (x.sum, x.count, x.child_marks != 0),
        }
    }

    #[inline]
    fn node_tag(&self, nid: u32) -> u32 {
        match &self.nodes[nid as usize] {
            BNode::Leaf(x) => x.tag,
            BNode::Internal(x) => x.tag,
        }
    }

    #[inline]
    fn compose_tag(&self, slp: &mut PowerSlp, existing: u32, incoming: u32) -> u32 {
        if incoming == 0 {
            return existing;
        }
        if existing == 0 {
            return incoming;
        }
        if self.is_bottom {
            // LEFT prepend: incoming sits on the LEFT of existing
            slp.concat(incoming, existing)
        } else {
            // RIGHT append: incoming sits on the RIGHT of existing
            slp.concat(existing, incoming)
        }
    }

    #[inline]
    fn apply_tag_to_node(
        &mut self,
        nid: u32,
        tag: u32,
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
        is_push: bool,
    ) {
        if nid == NONE || tag == 0 {
            return;
        }
        let old = self.node_tag(nid);
        let new_tag = self.compose_tag(slp, old, tag);
        match &mut self.nodes[nid as usize] {
            BNode::Leaf(x) => x.tag = new_tag,
            BNode::Internal(x) => x.tag = new_tag,
        }
        if is_push {
            stats.slot_writes_tag_push += 1;
        } else {
            stats.slot_writes_tag_apply += 1;
        }
    }

    fn push_node(
        &mut self,
        nid: u32,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) {
        if nid == NONE {
            return;
        }
        let tag = self.node_tag(nid);
        if tag == 0 {
            return;
        }
        stats.tag_pushdowns += 1;
        match &mut self.nodes[nid as usize] {
            BNode::Leaf(l) => {
                l.tag = 0;
                let len = l.len as usize;
                let bands = l.bands;
                for i in 0..len {
                    let b = bands[i] as usize;
                    words[b] = if self.is_bottom {
                        slp.concat(tag, words[b])
                    } else {
                        slp.concat(words[b], tag)
                    };
                    stats.slot_writes_tag_push += 1;
                }
            }
            BNode::Internal(u) => {
                u.tag = 0;
                let len = u.len as usize;
                let children = u.children;
                for i in 0..len {
                    self.apply_tag_to_node(children[i], tag, slp, stats, true);
                }
            }
        }
    }

    fn push_path_to(
        &mut self,
        nid: u32,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) {
        let mut path = [0u32; 16];
        let mut plen = 0usize;
        let mut cur = nid;
        while cur != NONE {
            path[plen] = cur;
            plen += 1;
            cur = self.parent(cur);
        }
        for i in (0..plen).rev() {
            self.push_node(path[i], words, slp, stats);
        }
    }

    fn alloc_internal(&mut self, node: InternalNode<B>) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(BNode::Internal(node));
        id
    }

    fn recompute_internal(&mut self, nid: u32, stats: &mut JumpStats) {
        let (len, children) = match &self.nodes[nid as usize] {
            BNode::Internal(u) => (u.len as usize, u.children),
            _ => unreachable!(),
        };
        let mut sum = 0u64;
        let mut count = 0u32;
        let mut marks = 0u64;
        let mut csums = [0u64; B];
        let mut ccnts = [0u32; B];
        for i in 0..len {
            let c = children[i];
            let (cs, cc, cm) = self.node_summary(c);
            csums[i] = cs;
            ccnts[i] = cc;
            sum += cs;
            count += cc;
            if cm {
                marks |= 1u64 << i;
            }
            self.set_parent(c, nid);
        }
        if let BNode::Internal(u) = &mut self.nodes[nid as usize] {
            u.child_sums = csums;
            u.child_counts = ccnts;
            u.child_marks = marks;
            u.sum = sum;
            u.count = count;
        }
        stats.maint_summary_writes += 1;
    }

    fn update_ancestors(&mut self, mut child: u32, stats: &mut JumpStats) {
        loop {
            let p = self.parent(child);
            if p == NONE {
                break;
            }
            let (cs, cc, cm) = self.node_summary(child);
            if let BNode::Internal(u) = &mut self.nodes[p as usize] {
                let len = u.len as usize;
                let mut idx = len;
                for i in 0..len {
                    if u.children[i] == child {
                        idx = i;
                        break;
                    }
                }
                debug_assert!(idx < len);
                u.sum = u.sum - u.child_sums[idx] + cs;
                u.count = u.count - u.child_counts[idx] + cc;
                u.child_sums[idx] = cs;
                u.child_counts[idx] = cc;
                if cm {
                    u.child_marks |= 1u64 << idx;
                } else {
                    u.child_marks &= !(1u64 << idx);
                }
            }
            stats.maint_summary_writes += 1;
            child = p;
        }
    }

    fn collapse_root(&mut self, mut r: u32) -> u32 {
        while r != NONE {
            match &self.nodes[r as usize] {
                BNode::Internal(u) if u.len == 1 && u.tag == 0 => {
                    r = u.children[0];
                    self.set_parent(r, NONE);
                }
                BNode::Leaf(l) if l.len == 0 => return NONE,
                BNode::Internal(u) if u.len == 0 => return NONE,
                _ => break,
            }
        }
        self.set_parent(r, NONE);
        r
    }

    /// Merge two same-height nodes `a` and `b` if combined len <= B, or redistribute so both >= B/2.
    /// Returns `(a_id, optional_b_id)`.
    fn merge_or_redistribute(
        &mut self,
        a: u32,
        b: u32,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> (u32, Option<u32>) {
        stats.maint_node_ops += 1;
        let la = self.len(a);
        let lb = self.len(b);
        let ta = self.node_tag(a);
        let tb = self.node_tag(b);
        if la + lb <= B {
            // Merge b into a
            if ta != tb {
                self.push_node(a, words, slp, stats);
                self.push_node(b, words, slp, stats);
            }
            let is_leaf = matches!(self.nodes[a as usize], BNode::Leaf(_));
            if is_leaf {
                let (bb, bw, bsum, bmask) = match &self.nodes[b as usize] {
                    BNode::Leaf(x) => (x.bands, x.widths, x.sum, x.mark_mask),
                    _ => unreachable!(),
                };
                if let BNode::Leaf(al) = &mut self.nodes[a as usize] {
                    for j in 0..lb {
                        al.bands[la + j] = bb[j];
                        al.widths[la + j] = bw[j];
                        self.band_leaf[bb[j] as usize] = a;
                        self.band_pos[bb[j] as usize] = (la + j) as u8;
                    }
                    al.len = (la + lb) as u16;
                    al.sum += bsum;
                    al.mark_mask |= bmask << la;
                }
                stats.maint_slot_moves += (lb as u64) * 2;
                stats.maint_handle_writes += (lb as u64) * 2;
                stats.maint_summary_writes += 1;
            } else {
                let (bc, bcs, bcc, bsum, bcnt, bmask) = match &self.nodes[b as usize] {
                    BNode::Internal(x) => (
                        x.children,
                        x.child_sums,
                        x.child_counts,
                        x.sum,
                        x.count,
                        x.child_marks,
                    ),
                    _ => unreachable!(),
                };
                if let BNode::Internal(au) = &mut self.nodes[a as usize] {
                    for j in 0..lb {
                        au.children[la + j] = bc[j];
                        au.child_sums[la + j] = bcs[j];
                        au.child_counts[la + j] = bcc[j];
                    }
                    au.len = (la + lb) as u16;
                    au.sum += bsum;
                    au.count += bcnt;
                    au.child_marks |= bmask << la;
                }
                for j in 0..lb {
                    self.set_parent(bc[j], a);
                }
                stats.maint_slot_moves += (lb as u64) * 3;
                stats.maint_summary_writes += 1;
            }
            return (a, None);
        }

        // Combined len > B: if either is below min_len, redistribute evenly
        let minl = Self::min_len();
        if la < minl || lb < minl {
            if ta != tb {
                self.push_node(a, words, slp, stats);
                self.push_node(b, words, slp, stats);
            }
            let total = la + lb;
            let left_target = total / 2;
            let right_target = total - left_target;
            let is_leaf = matches!(self.nodes[a as usize], BNode::Leaf(_));
            if is_leaf {
                let mut all_b = [0u32; 128];
                let mut all_w = [0u32; 128];
                let mut all_m = [false; 128];
                let mut k = 0usize;
                if let BNode::Leaf(al) = &self.nodes[a as usize] {
                    for i in 0..la {
                        all_b[k] = al.bands[i];
                        all_w[k] = al.widths[i];
                        all_m[k] = (al.mark_mask >> i) & 1 != 0;
                        k += 1;
                    }
                }
                if let BNode::Leaf(bl) = &self.nodes[b as usize] {
                    for i in 0..lb {
                        all_b[k] = bl.bands[i];
                        all_w[k] = bl.widths[i];
                        all_m[k] = (bl.mark_mask >> i) & 1 != 0;
                        k += 1;
                    }
                }
                // Fill a
                if let BNode::Leaf(al) = &mut self.nodes[a as usize] {
                    al.len = left_target as u16;
                    al.sum = 0;
                    al.mark_mask = 0;
                    for i in 0..left_target {
                        al.bands[i] = all_b[i];
                        al.widths[i] = all_w[i];
                        al.sum += all_w[i] as u64;
                        if all_m[i] {
                            al.mark_mask |= 1u64 << i;
                        }
                        self.band_leaf[all_b[i] as usize] = a;
                        self.band_pos[all_b[i] as usize] = i as u8;
                    }
                }
                // Fill b
                if let BNode::Leaf(bl) = &mut self.nodes[b as usize] {
                    bl.len = right_target as u16;
                    bl.sum = 0;
                    bl.mark_mask = 0;
                    for i in 0..right_target {
                        let src = left_target + i;
                        bl.bands[i] = all_b[src];
                        bl.widths[i] = all_w[src];
                        bl.sum += all_w[src] as u64;
                        if all_m[src] {
                            bl.mark_mask |= 1u64 << i;
                        }
                        self.band_leaf[all_b[src] as usize] = b;
                        self.band_pos[all_b[src] as usize] = i as u8;
                    }
                }
                stats.maint_slot_moves += (total as u64) * 2;
                stats.maint_handle_writes += (total as u64) * 2;
                stats.maint_summary_writes += 2;
            } else {
                let mut all_c = [0u32; 128];
                let mut all_s = [0u64; 128];
                let mut all_n = [0u32; 128];
                let mut all_m = [false; 128];
                let mut k = 0usize;
                if let BNode::Internal(au) = &self.nodes[a as usize] {
                    for i in 0..la {
                        all_c[k] = au.children[i];
                        all_s[k] = au.child_sums[i];
                        all_n[k] = au.child_counts[i];
                        all_m[k] = (au.child_marks >> i) & 1 != 0;
                        k += 1;
                    }
                }
                if let BNode::Internal(bu) = &self.nodes[b as usize] {
                    for i in 0..lb {
                        all_c[k] = bu.children[i];
                        all_s[k] = bu.child_sums[i];
                        all_n[k] = bu.child_counts[i];
                        all_m[k] = (bu.child_marks >> i) & 1 != 0;
                        k += 1;
                    }
                }
                if let BNode::Internal(au) = &mut self.nodes[a as usize] {
                    au.len = left_target as u16;
                    au.sum = 0;
                    au.count = 0;
                    au.child_marks = 0;
                    for i in 0..left_target {
                        au.children[i] = all_c[i];
                        au.child_sums[i] = all_s[i];
                        au.child_counts[i] = all_n[i];
                        au.sum += all_s[i];
                        au.count += all_n[i];
                        if all_m[i] {
                            au.child_marks |= 1u64 << i;
                        }
                    }
                }
                if let BNode::Internal(bu) = &mut self.nodes[b as usize] {
                    bu.len = right_target as u16;
                    bu.sum = 0;
                    bu.count = 0;
                    bu.child_marks = 0;
                    for i in 0..right_target {
                        let src = left_target + i;
                        bu.children[i] = all_c[src];
                        bu.child_sums[i] = all_s[src];
                        bu.child_counts[i] = all_n[src];
                        bu.sum += all_s[src];
                        bu.count += all_n[src];
                        if all_m[src] {
                            bu.child_marks |= 1u64 << i;
                        }
                    }
                }
                for i in 0..left_target {
                    self.set_parent(all_c[i], a);
                }
                for i in 0..right_target {
                    self.set_parent(all_c[left_target + i], b);
                }
                stats.maint_slot_moves += (total as u64) * 3;
                stats.maint_summary_writes += 2;
            }
        }
        (a, Some(b))
    }

    /// Insert `extra` immediately to the right (if `at_right`) or left (if `!at_right`)
    /// inside internal node `p`, splitting upward if `p` overflows past B.
    /// Returns the new root of the tree containing `p`.
    fn insert_child_and_fix(
        &mut self,
        mut p: u32,
        mut extra: u32,
        at_right: bool,
        stats: &mut JumpStats,
    ) -> u32 {
        loop {
            let (plen, h, mut ch) = match &self.nodes[p as usize] {
                BNode::Internal(u) => (u.len as usize, u.height, u.children),
                _ => unreachable!(),
            };
            let parent_of_p = self.parent(p);
            if plen < B {
                if at_right {
                    ch[plen] = extra;
                } else {
                    for i in (0..plen).rev() {
                        ch[i + 1] = ch[i];
                    }
                    ch[0] = extra;
                    stats.maint_slot_moves += plen as u64;
                }
                if let BNode::Internal(u) = &mut self.nodes[p as usize] {
                    u.children = ch;
                    u.len = (plen + 1) as u16;
                }
                self.recompute_internal(p, stats);
                self.update_ancestors(p, stats);
                let mut r = p;
                while self.parent(r) != NONE {
                    r = self.parent(r);
                }
                return r;
            }
            // Overflow: B + 1 children -> split into two nodes
            stats.maint_node_ops += 1;
            let mut all = [0u32; 65];
            if at_right {
                all[..B].copy_from_slice(&ch);
                all[B] = extra;
            } else {
                all[0] = extra;
                all[1..B + 1].copy_from_slice(&ch);
            }
            let total = B + 1;
            let left_n = total / 2;
            let right_n = total - left_n;

            let mut rnode = InternalNode {
                parent: NONE,
                height: h,
                len: right_n as u16,
                children: [NONE; B],
                child_sums: [0; B],
                child_counts: [0; B],
                child_marks: 0,
                sum: 0,
                count: 0,
                tag: 0,
            };
            if at_right {
                // p keeps left_n, new right node gets right_n
                if let BNode::Internal(u) = &mut self.nodes[p as usize] {
                    u.len = left_n as u16;
                    u.children[..left_n].copy_from_slice(&all[..left_n]);
                }
                rnode.children[..right_n].copy_from_slice(&all[left_n..total]);
                let rid = self.alloc_internal(rnode);
                self.recompute_internal(p, stats);
                self.recompute_internal(rid, stats);
                stats.maint_slot_moves += (total as u64) * 2;
                if parent_of_p == NONE {
                    let mut root = InternalNode {
                        parent: NONE,
                        height: h + 1,
                        len: 2,
                        children: [NONE; B],
                        child_sums: [0; B],
                        child_counts: [0; B],
                        child_marks: 0,
                        sum: 0,
                        count: 0,
                        tag: 0,
                    };
                    root.children[0] = p;
                    root.children[1] = rid;
                    let root_id = self.alloc_internal(root);
                    self.recompute_internal(root_id, stats);
                    return root_id;
                }
                p = parent_of_p;
                extra = rid;
            } else {
                // Mirror: p keeps right_n (since p is on the left spine), new left node gets left_n
                let mut lnode = rnode;
                lnode.len = left_n as u16;
                lnode.children[..left_n].copy_from_slice(&all[..left_n]);
                if let BNode::Internal(u) = &mut self.nodes[p as usize] {
                    u.len = right_n as u16;
                    u.children[..right_n].copy_from_slice(&all[left_n..total]);
                }
                let lid = self.alloc_internal(lnode);
                self.recompute_internal(lid, stats);
                self.recompute_internal(p, stats);
                stats.maint_slot_moves += (total as u64) * 2;
                if parent_of_p == NONE {
                    let mut root = InternalNode {
                        parent: NONE,
                        height: h + 1,
                        len: 2,
                        children: [NONE; B],
                        child_sums: [0; B],
                        child_counts: [0; B],
                        child_marks: 0,
                        sum: 0,
                        count: 0,
                        tag: 0,
                    };
                    root.children[0] = lid;
                    root.children[1] = p;
                    let root_id = self.alloc_internal(root);
                    self.recompute_internal(root_id, stats);
                    return root_id;
                }
                p = parent_of_p;
                extra = lid;
            }
        }
    }

    fn join(
        &mut self,
        mut a: u32,
        mut b: u32,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> u32 {
        a = self.collapse_root(a);
        b = self.collapse_root(b);
        if a == NONE {
            return b;
        }
        if b == NONE {
            return a;
        }
        let ha = self.height(a);
        let hb = self.height(b);
        let res = if ha == hb {
            match self.merge_or_redistribute(a, b, words, slp, stats) {
                (m, None) => {
                    self.set_parent(m, NONE);
                    m
                }
                (x, Some(y)) => {
                    let mut root = InternalNode {
                        parent: NONE,
                        height: ha + 1,
                        len: 2,
                        children: [NONE; B],
                        child_sums: [0; B],
                        child_counts: [0; B],
                        child_marks: 0,
                        sum: 0,
                        count: 0,
                        tag: 0,
                    };
                    root.children[0] = x;
                    root.children[1] = y;
                    let rid = self.alloc_internal(root);
                    self.recompute_internal(rid, stats);
                    rid
                }
            }
        } else if ha > hb {
            // Walk rightmost spine of a down to height hb + 1
            let mut cur = a;
            while self.height(cur) > hb + 1 {
                self.push_node(cur, words, slp, stats);
                cur = match &self.nodes[cur as usize] {
                    BNode::Internal(u) => u.children[u.len as usize - 1],
                    _ => unreachable!(),
                };
            }
            self.push_node(cur, words, slp, stats);
            let last_child = match &self.nodes[cur as usize] {
                BNode::Internal(u) => u.children[u.len as usize - 1],
                _ => unreachable!(),
            };
            match self.merge_or_redistribute(last_child, b, words, slp, stats) {
                (m, None) => {
                    self.set_parent(m, cur);
                    self.update_ancestors(m, stats);
                    a
                }
                (m, Some(extra)) => {
                    self.set_parent(m, cur);
                    self.update_ancestors(m, stats);
                    self.insert_child_and_fix(cur, extra, true, stats)
                }
            }
        } else {
            // ha < hb: mirror along leftmost spine of b down to height ha + 1
            let mut cur = b;
            while self.height(cur) > ha + 1 {
                self.push_node(cur, words, slp, stats);
                cur = match &self.nodes[cur as usize] {
                    BNode::Internal(u) => u.children[0],
                    _ => unreachable!(),
                };
            }
            self.push_node(cur, words, slp, stats);
            let first_child = match &self.nodes[cur as usize] {
                BNode::Internal(u) => u.children[0],
                _ => unreachable!(),
            };
            match self.merge_or_redistribute(a, first_child, words, slp, stats) {
                (m, None) => {
                    // merged into `a`, replace first_child in `cur` with `m`
                    if let BNode::Internal(u) = &mut self.nodes[cur as usize] {
                        u.children[0] = m;
                    }
                    self.set_parent(m, cur);
                    self.update_ancestors(m, stats);
                    b
                }
                (extra, Some(m)) => {
                    self.set_parent(m, cur);
                    self.update_ancestors(m, stats);
                    self.insert_child_and_fix(cur, extra, false, stats)
                }
            }
        };
        let res = self.collapse_root(res);
        let h = self.height(res) as u32;
        if h > stats.max_height {
            stats.max_height = h;
        }
        res
    }

    /// Build a subtree from a non-empty slice of same-height sibling children.
    fn node_from_siblings(
        &mut self,
        siblings: &[u32],
        h: u8,
        stats: &mut JumpStats,
    ) -> u32 {
        if siblings.is_empty() {
            return NONE;
        }
        if siblings.len() == 1 {
            self.set_parent(siblings[0], NONE);
            return siblings[0];
        }
        let mut node = InternalNode {
            parent: NONE,
            height: h,
            len: siblings.len() as u16,
            children: [NONE; B],
            child_sums: [0; B],
            child_counts: [0; B],
            child_marks: 0,
            sum: 0,
            count: 0,
            tag: 0,
        };
        node.children[..siblings.len()].copy_from_slice(siblings);
        let id = self.alloc_internal(node);
        self.recompute_internal(id, stats);
        id
    }

    /// Split a leaf at `cut` (`0..cut` goes left, `cut..len` goes right),
    /// then walk up `ancestors` (from leaf's parent up to root) joining left & right pieces.
    fn split_leaf_and_ascend(
        &mut self,
        leaf_id: u32,
        cut: usize,
        ancestors: &[(u32, usize)],
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> (u32, u32) {
        stats.maint_node_ops += 1;
        let (llen, lbands, lwidths, lmask) = match &self.nodes[leaf_id as usize] {
            BNode::Leaf(l) => {
                debug_assert_eq!(l.tag, 0);
                (l.len as usize, l.bands, l.widths, l.mark_mask)
            }
            _ => unreachable!(),
        };
        let mut left_cur = if cut == 0 {
            NONE
        } else if cut == llen {
            self.set_parent(leaf_id, NONE);
            leaf_id
        } else {
            let mut sum = 0u64;
            let mut mask = 0u64;
            for i in 0..cut {
                sum += lwidths[i] as u64;
                if (lmask >> i) & 1 != 0 {
                    mask |= 1u64 << i;
                }
            }
            if let BNode::Leaf(l) = &mut self.nodes[leaf_id as usize] {
                l.parent = NONE;
                l.len = cut as u16;
                l.sum = sum;
                l.mark_mask = mask;
            }
            stats.maint_summary_writes += 1;
            leaf_id
        };

        let mut right_cur = if cut == llen {
            NONE
        } else if cut == 0 {
            self.set_parent(leaf_id, NONE);
            leaf_id
        } else {
            let rlen = llen - cut;
            let mut rleaf = LeafNode {
                parent: NONE,
                len: rlen as u16,
                bands: [0; B],
                widths: [0; B],
                sum: 0,
                mark_mask: 0,
                tag: 0,
            };
            let rid = self.nodes.len() as u32;
            for i in 0..rlen {
                let b = lbands[cut + i];
                let w = lwidths[cut + i];
                rleaf.bands[i] = b;
                rleaf.widths[i] = w;
                rleaf.sum += w as u64;
                if (lmask >> (cut + i)) & 1 != 0 {
                    rleaf.mark_mask |= 1u64 << i;
                }
                self.band_leaf[b as usize] = rid;
                self.band_pos[b as usize] = i as u8;
            }
            stats.maint_slot_moves += (rlen as u64) * 2;
            stats.maint_handle_writes += (rlen as u64) * 2;
            stats.maint_summary_writes += 1;
            self.nodes.push(BNode::Leaf(rleaf));
            rid
        };

        for &(u, slot) in ancestors {
            let (ulen, uh, uch) = match &self.nodes[u as usize] {
                BNode::Internal(x) => {
                    debug_assert_eq!(x.tag, 0);
                    (x.len as usize, x.height, x.children)
                }
                _ => unreachable!(),
            };
            let lpiece = self.node_from_siblings(&uch[..slot], uh, stats);
            let rpiece = self.node_from_siblings(&uch[slot + 1..ulen], uh, stats);
            left_cur = self.join(lpiece, left_cur, words, slp, stats);
            right_cur = self.join(right_cur, rpiece, words, slp, stats);
        }
        (self.collapse_root(left_cur), self.collapse_root(right_cur))
    }

    /// Split the entire tree immediately AFTER `band_id`: returns `(le_band, gt_band)`.
    fn split_after_band(
        &mut self,
        band_id: u32,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> (u32, u32) {
        let leaf_id = self.band_leaf[band_id as usize];
        self.push_path_to(leaf_id, words, slp, stats);
        let pos = self.band_pos[band_id as usize] as usize;
        // Collect ancestors bottom-up
        let mut ancestors = Vec::with_capacity(12);
        let mut child = leaf_id;
        loop {
            let p = self.parent(child);
            if p == NONE {
                break;
            }
            let slot = match &self.nodes[p as usize] {
                BNode::Internal(u) => {
                    let mut s = 0usize;
                    for i in 0..u.len as usize {
                        if u.children[i] == child {
                            s = i;
                            break;
                        }
                    }
                    s
                }
                _ => unreachable!(),
            };
            ancestors.push((p, slot));
            child = p;
        }
        let (l, r) = self.split_leaf_and_ascend(leaf_id, pos + 1, &ancestors, words, slp, stats);
        (l, r)
    }

    /// Split `subroot` into `(U, V)` where `V` is the longest suffix with `width(V) <= budget`
    /// (and containing no marked band if `stop_before_mark`).
    /// Returns `(U, V, width_V, stopped_by_mark)` where `stopped_by_mark` is true iff the mark
    /// strictly truncated the suffix earlier than `budget` alone would have.
    fn split_suffix_by_width(
        &mut self,
        subroot: u32,
        budget: u64,
        stop_before_mark: bool,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> (u32, u32, u64, bool) {
        if subroot == NONE {
            return (NONE, NONE, 0, false);
        }
        let (tsum, _, tmark) = self.node_summary(subroot);
        if (!stop_before_mark || !tmark) && tsum <= budget {
            return (NONE, subroot, tsum, false);
        }
        let mut cur = subroot;
        let mut rem = budget;
        let mut ancestors = Vec::with_capacity(12);
        loop {
            self.push_node(cur, words, slp, stats);
            match &self.nodes[cur as usize] {
                BNode::Internal(u) => {
                    let len = u.len as usize;
                    let csums = u.child_sums;
                    let cmarks = u.child_marks;
                    let children = u.children;
                    let mut chosen = None;
                    for i in (0..len).rev() {
                        stats.internal_width_reads += 1;
                        let cm = (cmarks >> i) & 1 != 0;
                        if stop_before_mark && cm {
                            chosen = Some(i);
                            break;
                        }
                        if csums[i] <= rem {
                            rem -= csums[i];
                        } else {
                            chosen = Some(i);
                            break;
                        }
                    }
                    match chosen {
                        Some(slot) => {
                            ancestors.push((cur, slot));
                            cur = children[slot];
                        }
                        None => {
                            return (NONE, subroot, budget - rem, false);
                        }
                    }
                }
                BNode::Leaf(l) => {
                    let len = l.len as usize;
                    let widths = l.widths;
                    let mask = l.mark_mask;
                    let mut cut = 0usize;
                    let mut stopped_by_mark = false;
                    for i in (0..len).rev() {
                        stats.leaf_width_reads += 1;
                        let is_m = (mask >> i) & 1 != 0;
                        let w = widths[i] as u64;
                        if stop_before_mark && is_m {
                            stopped_by_mark = w <= rem;
                            cut = i + 1;
                            break;
                        }
                        if w > rem {
                            cut = i + 1;
                            break;
                        }
                        rem -= w;
                    }
                    ancestors.reverse();
                    let (u_tree, v_tree) =
                        self.split_leaf_and_ascend(cur, cut, &ancestors, words, slp, stats);
                    return (u_tree, v_tree, budget - rem, stopped_by_mark);
                }
            }
        }
    }

    /// Peek the rightmost band `(band_id, width, is_marked)` without modifying tree structure.
    fn peek_rightmost(&self, stats: &mut JumpStats) -> (u32, u32, bool) {
        let mut cur = self.root;
        loop {
            match &self.nodes[cur as usize] {
                BNode::Internal(u) => cur = u.children[u.len as usize - 1],
                BNode::Leaf(l) => {
                    let idx = l.len as usize - 1;
                    stats.front_width_reads += 1;
                    return (l.bands[idx], l.widths[idx], (l.mark_mask >> idx) & 1 != 0);
                }
            }
        }
    }

    /// Pop the rightmost band from the tree.
    fn pop_rightmost(
        &mut self,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> u32 {
        let mut cur = self.root;
        let mut ancestors = Vec::with_capacity(12);
        loop {
            self.push_node(cur, words, slp, stats);
            match &self.nodes[cur as usize] {
                BNode::Internal(u) => {
                    let slot = u.len as usize - 1;
                    ancestors.push((cur, slot));
                    cur = u.children[slot];
                }
                BNode::Leaf(l) => {
                    let len = l.len as usize;
                    let b = l.bands[len - 1];
                    let w = l.widths[len - 1];
                    if len > Self::min_len() || (cur == self.root && len > 1) {
                        if let BNode::Leaf(lm) = &mut self.nodes[cur as usize] {
                            lm.len = (len - 1) as u16;
                            lm.sum -= w as u64;
                            lm.mark_mask &= !(1u64 << (len - 1));
                        }
                        self.band_leaf[b as usize] = NONE;
                        stats.maint_summary_writes += 1;
                        self.update_ancestors(cur, stats);
                        return b;
                    }
                    ancestors.reverse();
                    let (left, _right) =
                        self.split_leaf_and_ascend(cur, len - 1, &ancestors, words, slp, stats);
                    self.root = left;
                    self.band_leaf[b as usize] = NONE;
                    return b;
                }
            }
        }
    }

    /// Update width (and optional band_id/mark) of a band in place in its leaf, propagating sums.
    fn update_band_in_place(
        &mut self,
        old_band: u32,
        new_band: u32,
        new_width: u32,
        new_mark: bool,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) {
        let leaf_id = self.band_leaf[old_band as usize];
        self.push_path_to(leaf_id, words, slp, stats);
        let pos = self.band_pos[old_band as usize] as usize;
        if let BNode::Leaf(l) = &mut self.nodes[leaf_id as usize] {
            let old_w = l.widths[pos] as u64;
            l.bands[pos] = new_band;
            l.widths[pos] = new_width;
            l.sum = l.sum - old_w + new_width as u64;
            if new_mark {
                l.mark_mask |= 1u64 << pos;
            } else {
                l.mark_mask &= !(1u64 << pos);
            }
        }
        if new_band != old_band {
            self.band_leaf[old_band as usize] = NONE;
            self.band_leaf[new_band as usize] = leaf_id;
            self.band_pos[new_band as usize] = pos as u8;
            stats.maint_handle_writes += 2;
        }
        stats.maint_summary_writes += 1;
        self.update_ancestors(leaf_id, stats);
    }

    fn collect_bands(&self, nid: u32, out: &mut Vec<(u32, u32)>) {
        if nid == NONE {
            return;
        }
        match &self.nodes[nid as usize] {
            BNode::Leaf(l) => {
                for i in 0..l.len as usize {
                    out.push((l.bands[i], l.widths[i]));
                }
            }
            BNode::Internal(u) => {
                for i in 0..u.len as usize {
                    self.collect_bands(u.children[i], out);
                }
            }
        }
    }

    #[cfg(debug_assertions)]
    fn verify_invariants(&self, nid: u32, expected_parent: u32, is_root: bool) -> (u64, u32, bool, u8) {
        assert_eq!(self.parent(nid), expected_parent);
        match &self.nodes[nid as usize] {
            BNode::Leaf(l) => {
                let len = l.len as usize;
                assert!(len > 0 && len <= B);
                if !is_root {
                    assert!(len >= Self::min_len(), "underfull leaf {len} < {}", Self::min_len());
                }
                let mut s = 0u64;
                for i in 0..len {
                    s += l.widths[i] as u64;
                    assert_eq!(self.band_leaf[l.bands[i] as usize], nid);
                    assert_eq!(self.band_pos[l.bands[i] as usize] as usize, i);
                }
                assert_eq!(s, l.sum);
                (s, len as u32, l.mark_mask != 0, 0)
            }
            BNode::Internal(u) => {
                let len = u.len as usize;
                assert!(len > 0 && len <= B);
                if !is_root {
                    assert!(len >= Self::min_len(), "underfull internal {len} < {}", Self::min_len());
                }
                let mut s = 0u64;
                let mut c = 0u32;
                let mut m = 0u64;
                for i in 0..len {
                    let (cs, cc, cm, ch) = self.verify_invariants(u.children[i], nid, false);
                    assert_eq!(ch + 1, u.height);
                    assert_eq!(cs, u.child_sums[i]);
                    assert_eq!(cc, u.child_counts[i]);
                    s += cs;
                    c += cc;
                    if cm {
                        m |= 1u64 << i;
                    }
                }
                assert_eq!(s, u.sum);
                assert_eq!(c, u.count);
                assert_eq!(m, u.child_marks);
                (s, c, m != 0, u.height)
            }
        }
    }
}

fn run_chunked_btree<const B: usize>(
    init: &InitBands,
    n: usize,
    stop_before_mark: bool,
    record_snapshots: bool,
) -> (JumpStats, Vec<u8>, Vec<PhaseSnapshot>) {
    let t_build = Instant::now();
    let r = init.bytes.len();
    let mut stats = JumpStats::default();
    let mut slp = PowerSlp::new(r * 2);
    let mut words: Vec<u32> = init.bytes.iter().map(|&b| PowerSlp::lit(b)).collect();
    let mut marked = vec![false; r];
    marked[init.mark_band as usize] = true;
    let mut mark_offset = 0u64;

    let mut top = ChunkedBTree::<B>::new_from_order(
        false,
        &init.top_order,
        &init.widths,
        init.mark_band,
        r,
        &mut stats,
    );
    let mut bot = ChunkedBTree::<B>::new_from_order(
        true,
        &init.bot_order,
        &init.widths,
        init.mark_band,
        r,
        &mut stats,
    );
    stats.build_ns = t_build.elapsed().as_nanos() as u64;

    let t_induce = Instant::now();
    let mut snapshots = Vec::new();
    let take_snap = |top: &ChunkedBTree<B>, bot: &ChunkedBTree<B>, mark_offset: u64| -> PhaseSnapshot {
        let mut tv = Vec::new();
        top.collect_bands(top.root, &mut tv);
        let mut bv = Vec::new();
        bot.collect_bands(bot.root, &mut bv);
        PhaseSnapshot {
            top_bands: tv.iter().map(|&(id, _)| id).collect(),
            bot_bands: bv.iter().map(|&(id, _)| id).collect(),
            widths: tv,
            mark_offset,
        }
    };
    if record_snapshots {
        snapshots.push(take_snap(&top, &bot, mark_offset));
    }

    loop {
        let (a, ra, ma) = top.peek_rightmost(&mut stats);
        let (b, rb, mb) = bot.peek_rightmost(&mut stats);

        if a == b {
            // Closed cycle (|Z| == 0): must check BEFORE division!
            if ma {
                // Materialize A's full word by pushing both paths
                let la = top.band_leaf[a as usize];
                top.push_path_to(la, &mut words, &mut slp, &mut stats);
                let lb = bot.band_leaf[a as usize];
                bot.push_path_to(lb, &mut words, &mut slp, &mut stats);
                let root_word = words[a as usize];
                stats.induce_ns = t_induce.elapsed().as_nanos() as u64;
                stats.slp_concats = slp.concat_created;
                stats.slp_repeats = slp.repeat_created;
                stats.period = slp.len(root_word);
                stats.mark_offset = mark_offset;

                let t_write = Instant::now();
                let (out, wstats) = slp.expand_rotated(root_word, mark_offset, n);
                stats.write_ns = t_write.elapsed().as_nanos() as u64;
                stats.writer = wstats;
                if record_snapshots {
                    snapshots.push(take_snap(&top, &bot, mark_offset));
                }
                return (stats, out, snapshots);
            }
            // Drop unmarked closed cycle from both orders
            stats.closed_unmarked += 1;
            top.pop_rightmost(&mut words, &mut slp, &mut stats);
            bot.pop_rightmost(&mut words, &mut slp, &mut stats);
            if record_snapshots {
                snapshots.push(take_snap(&top, &bot, mark_offset));
            }
            continue;
        }

        if ra == rb {
            // Tie: materialize both words, pop A from top, pop B from bottom,
            // replace A in bottom with B, update B in top with new word & mark.
            let m0 = stats.cur_maint_writes();
            stats.ties += 1;
            stats.eager_slot_writes_equiv += 4;
            let la = top.band_leaf[a as usize];
            top.push_path_to(la, &mut words, &mut slp, &mut stats);
            let lba = bot.band_leaf[a as usize];
            bot.push_path_to(lba, &mut words, &mut slp, &mut stats);
            let ltb = top.band_leaf[b as usize];
            top.push_path_to(ltb, &mut words, &mut slp, &mut stats);
            let lb = bot.band_leaf[b as usize];
            bot.push_path_to(lb, &mut words, &mut slp, &mut stats);

            let wa = words[a as usize];
            let wb = words[b as usize];
            let cw = slp.concat(wa, wb);
            if mb {
                mark_offset += slp.len(wa);
            }
            let new_mark = ma || mb;
            words[b as usize] = cw;
            marked[b as usize] = new_mark;
            marked[a as usize] = false;

            top.pop_rightmost(&mut words, &mut slp, &mut stats);
            bot.pop_rightmost(&mut words, &mut slp, &mut stats);
            top.update_band_in_place(b, b, ra, new_mark, &mut words, &mut slp, &mut stats);
            bot.update_band_in_place(a, b, ra, new_mark, &mut words, &mut slp, &mut stats);
            stats.tie_maint_writes += stats.cur_maint_writes() - m0;

            #[cfg(debug_assertions)]
            if record_snapshots {
                top.verify_invariants(top.root, NONE, true);
                bot.verify_invariants(bot.root, NONE, true);
            }
            if record_snapshots {
                snapshots.push(take_snap(&top, &bot, mark_offset));
            }
            continue;
        }

        let m0 = stats.cur_maint_writes();
        if ra > rb {
            // Top winner A over bottom loser range Z = strictly right of A in bot.
            let la = top.band_leaf[a as usize];
            top.push_path_to(la, &mut words, &mut slp, &mut stats);
            let (bot_le_a, z_tree) = bot.split_after_band(a, &mut words, &mut slp, &mut stats);
            let wa = words[a as usize];
            let wa_len = slp.len(wa);

            let (z_sum, z_cnt, z_has_mark) = bot.node_summary(z_tree);
            debug_assert!(z_sum > 0);
            let avail = (ra as u64) - 1;

            if stop_before_mark && mb {
                stats.mark_stops += 1;
                stats.phases += 1;
                stats.phases_k1 += 1;
                stats.cuts_jumped += 1;
                stats.eager_slot_writes_equiv += 5;
                let (u_tree, v_tree, v_w, _) =
                    bot.split_suffix_by_width(z_tree, rb as u64, false, &mut words, &mut slp, &mut stats);
                debug_assert_eq!(v_w, rb as u64);
                bot.apply_tag_to_node(v_tree, wa, &mut slp, &mut stats, false);
                mark_offset += wa_len;
                let new_z = bot.join(v_tree, u_tree, &mut words, &mut slp, &mut stats);
                bot.root = bot.join(bot_le_a, new_z, &mut words, &mut slp, &mut stats);
                let new_ra = ra - rb;
                top.update_band_in_place(a, a, new_ra, ma, &mut words, &mut slp, &mut stats);
                bot.update_band_in_place(a, a, new_ra, ma, &mut words, &mut slp, &mut stats);
                stats.phase_maint_writes += stats.cur_maint_writes() - m0;
                #[cfg(debug_assertions)]
                if record_snapshots {
                    top.verify_invariants(top.root, NONE, true);
                    bot.verify_invariants(bot.root, NONE, true);
                }
                if record_snapshots {
                    snapshots.push(take_snap(&top, &bot, mark_offset));
                }
                continue;
            }

            let mut stopped_m = false;
            let (kappa, rem) = if stop_before_mark && z_has_mark {
                if avail >= z_sum {
                    stopped_m = true;
                }
                (0u64, avail)
            } else {
                (avail / z_sum, avail % z_sum)
            };

            if kappa > 0 {
                let p_kappa = slp.repeat(wa, kappa);
                bot.apply_tag_to_node(z_tree, p_kappa, &mut slp, &mut stats, false);
                if z_has_mark {
                    mark_offset += kappa * wa_len;
                }
                stats.phases_multi_rot += 1;
                stats.total_kappa += kappa;
                if kappa > stats.max_kappa {
                    stats.max_kappa = kappa;
                }
            }

            let (u_tree, v_tree, v_w, mark_trunc) = bot.split_suffix_by_width(
                z_tree,
                rem,
                stop_before_mark,
                &mut words,
                &mut slp,
                &mut stats,
            );
            let (_, v_cnt, v_has_mark) = bot.node_summary(v_tree);
            if stopped_m || mark_trunc {
                stats.mark_stops += 1;
            }
            if v_tree != NONE {
                bot.apply_tag_to_node(v_tree, wa, &mut slp, &mut stats, false);
                if v_has_mark {
                    mark_offset += wa_len;
                }
            }

            let new_z = bot.join(v_tree, u_tree, &mut words, &mut slp, &mut stats);
            bot.root = bot.join(bot_le_a, new_z, &mut words, &mut slp, &mut stats);

            let consumed = kappa * z_sum + v_w;
            let cuts_here = kappa * (z_cnt as u64) + (v_cnt as u64);
            debug_assert!(consumed > 0 && consumed < ra as u64);
            let new_ra = ((ra as u64) - consumed) as u32;
            top.update_band_in_place(a, a, new_ra, ma, &mut words, &mut slp, &mut stats);
            bot.update_band_in_place(a, a, new_ra, ma, &mut words, &mut slp, &mut stats);

            stats.phases += 1;
            if cuts_here == 1 {
                stats.phases_k1 += 1;
            }
            stats.cuts_jumped += cuts_here;
            stats.eager_slot_writes_equiv += cuts_here * 5;
        } else {
            // Bottom winner B over top loser range Z = strictly right of B in top.
            let lb = bot.band_leaf[b as usize];
            bot.push_path_to(lb, &mut words, &mut slp, &mut stats);
            let (top_le_b, z_tree) = top.split_after_band(b, &mut words, &mut slp, &mut stats);
            let wb = words[b as usize];

            let (z_sum, z_cnt, z_has_mark) = top.node_summary(z_tree);
            debug_assert!(z_sum > 0);
            let avail = (rb as u64) - 1;

            if stop_before_mark && ma {
                stats.mark_stops += 1;
                stats.phases += 1;
                stats.phases_k1 += 1;
                stats.cuts_jumped += 1;
                stats.eager_slot_writes_equiv += 6;
                let (u_tree, v_tree, v_w, _) =
                    top.split_suffix_by_width(z_tree, ra as u64, false, &mut words, &mut slp, &mut stats);
                debug_assert_eq!(v_w, ra as u64);
                top.apply_tag_to_node(v_tree, wb, &mut slp, &mut stats, false);
                let new_z = top.join(v_tree, u_tree, &mut words, &mut slp, &mut stats);
                top.root = top.join(top_le_b, new_z, &mut words, &mut slp, &mut stats);
                let new_rb = rb - ra;
                top.update_band_in_place(b, b, new_rb, mb, &mut words, &mut slp, &mut stats);
                bot.update_band_in_place(b, b, new_rb, mb, &mut words, &mut slp, &mut stats);
                stats.phase_maint_writes += stats.cur_maint_writes() - m0;
                #[cfg(debug_assertions)]
                if record_snapshots {
                    top.verify_invariants(top.root, NONE, true);
                    bot.verify_invariants(bot.root, NONE, true);
                }
                if record_snapshots {
                    snapshots.push(take_snap(&top, &bot, mark_offset));
                }
                continue;
            }

            let mut stopped_m = false;
            let (kappa, rem) = if stop_before_mark && z_has_mark {
                if avail >= z_sum {
                    stopped_m = true;
                }
                (0u64, avail)
            } else {
                (avail / z_sum, avail % z_sum)
            };

            if kappa > 0 {
                let p_kappa = slp.repeat(wb, kappa);
                top.apply_tag_to_node(z_tree, p_kappa, &mut slp, &mut stats, false);
                stats.phases_multi_rot += 1;
                stats.total_kappa += kappa;
                if kappa > stats.max_kappa {
                    stats.max_kappa = kappa;
                }
            }

            let (u_tree, v_tree, v_w, mark_trunc) = top.split_suffix_by_width(
                z_tree,
                rem,
                stop_before_mark,
                &mut words,
                &mut slp,
                &mut stats,
            );
            let (_, v_cnt, _) = top.node_summary(v_tree);
            if stopped_m || mark_trunc {
                stats.mark_stops += 1;
            }
            if v_tree != NONE {
                top.apply_tag_to_node(v_tree, wb, &mut slp, &mut stats, false);
            }

            let new_z = top.join(v_tree, u_tree, &mut words, &mut slp, &mut stats);
            top.root = top.join(top_le_b, new_z, &mut words, &mut slp, &mut stats);

            let consumed = kappa * z_sum + v_w;
            let cuts_here = kappa * (z_cnt as u64) + (v_cnt as u64);
            debug_assert!(consumed > 0 && consumed < rb as u64);
            let new_rb = ((rb as u64) - consumed) as u32;
            top.update_band_in_place(b, b, new_rb, mb, &mut words, &mut slp, &mut stats);
            bot.update_band_in_place(b, b, new_rb, mb, &mut words, &mut slp, &mut stats);

            stats.phases += 1;
            if cuts_here == 1 {
                stats.phases_k1 += 1;
            }
            stats.cuts_jumped += cuts_here;
            stats.eager_slot_writes_equiv += cuts_here * 6;
        }
        stats.phase_maint_writes += stats.cur_maint_writes() - m0;

        #[cfg(debug_assertions)]
        if record_snapshots {
            top.verify_invariants(top.root, NONE, true);
            bot.verify_invariants(bot.root, NONE, true);
        }
        if record_snapshots {
            snapshots.push(take_snap(&top, &bot, mark_offset));
        }
    }
}

// ============================================================================
// Engine 2: Binary Split-Join Treap (B=2 Pointer-Tree Baseline)
// ============================================================================

#[derive(Clone, Copy)]
struct TNode {
    prio: u64,
    left: u32,
    right: u32,
    parent: u32,
    band: u32,
    width: u32,
    sum: u64,
    count: u32,
    is_mark: bool,
    has_mark: bool,
    tag: u32,
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

struct BinaryTreap {
    is_bottom: bool,
    nodes: Vec<TNode>,
    root: u32,
    band_node: Vec<u32>,
}

impl BinaryTreap {
    fn new_from_order(
        is_bottom: bool,
        order: &[u32],
        widths: &[u32],
        mark_band: u32,
        total_bands: usize,
        stats: &mut JumpStats,
    ) -> Self {
        let mut t = Self {
            is_bottom,
            nodes: Vec::with_capacity(order.len()),
            root: NONE,
            band_node: vec![NONE; total_bands],
        };
        // O(r) Cartesian tree build from order!
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        let seed_off = if is_bottom { 0x12345678u64 } else { 0x87654321u64 };
        for (idx, &b) in order.iter().enumerate() {
            let w = widths[b as usize];
            let m = b == mark_band;
            let nid = t.nodes.len() as u32;
            let prio = splitmix64((idx as u64) ^ seed_off);
            t.nodes.push(TNode {
                prio,
                left: NONE,
                right: NONE,
                parent: NONE,
                band: b,
                width: w,
                sum: w as u64,
                count: 1,
                is_mark: m,
                has_mark: m,
                tag: 0,
            });
            t.band_node[b as usize] = nid;
            stats.build_slot_writes += 2;
            stats.maint_handle_writes += 1;

            let mut last = NONE;
            while let Some(&top) = stack.last() {
                if t.nodes[top as usize].prio < prio {
                    last = stack.pop().unwrap();
                } else {
                    break;
                }
            }
            if last != NONE {
                t.nodes[nid as usize].left = last;
                t.nodes[last as usize].parent = nid;
            }
            if let Some(&top) = stack.last() {
                t.nodes[top as usize].right = nid;
                t.nodes[nid as usize].parent = top;
            }
            stack.push(nid);
        }
        if !stack.is_empty() {
            t.root = stack[0];
            // Post-order pull summaries
            let mut post = Vec::with_capacity(order.len());
            let mut st = vec![t.root];
            while let Some(u) = st.pop() {
                post.push(u);
                let l = t.nodes[u as usize].left;
                let r = t.nodes[u as usize].right;
                if l != NONE {
                    st.push(l);
                }
                if r != NONE {
                    st.push(r);
                }
            }
            for &u in post.iter().rev() {
                t.pull(u, stats);
                stats.build_summary_writes += 1;
            }
        }
        t
    }

    #[inline]
    fn pull(&mut self, u: u32, stats: &mut JumpStats) {
        let (l, r, w, im) = {
            let n = &self.nodes[u as usize];
            (n.left, n.right, n.width as u64, n.is_mark)
        };
        let mut s = w;
        let mut c = 1u32;
        let mut hm = im;
        if l != NONE {
            let ln = &self.nodes[l as usize];
            s += ln.sum;
            c += ln.count;
            hm |= ln.has_mark;
            self.nodes[l as usize].parent = u;
        }
        if r != NONE {
            let rn = &self.nodes[r as usize];
            s += rn.sum;
            c += rn.count;
            hm |= rn.has_mark;
            self.nodes[r as usize].parent = u;
        }
        let n = &mut self.nodes[u as usize];
        n.sum = s;
        n.count = c;
        n.has_mark = hm;
        stats.maint_summary_writes += 1;
    }

    #[inline]
    fn apply_tag(
        &mut self,
        u: u32,
        tag: u32,
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
        is_push: bool,
    ) {
        if u == NONE || tag == 0 {
            return;
        }
        let old = self.nodes[u as usize].tag;
        let nt = if old == 0 {
            tag
        } else if self.is_bottom {
            slp.concat(tag, old)
        } else {
            slp.concat(old, tag)
        };
        self.nodes[u as usize].tag = nt;
        if is_push {
            stats.slot_writes_tag_push += 1;
        } else {
            stats.slot_writes_tag_apply += 1;
        }
    }

    fn push(&mut self, u: u32, words: &mut [u32], slp: &mut PowerSlp, stats: &mut JumpStats) {
        if u == NONE {
            return;
        }
        let tag = self.nodes[u as usize].tag;
        if tag == 0 {
            return;
        }
        stats.tag_pushdowns += 1;
        self.nodes[u as usize].tag = 0;
        let b = self.nodes[u as usize].band as usize;
        words[b] = if self.is_bottom {
            slp.concat(tag, words[b])
        } else {
            slp.concat(words[b], tag)
        };
        stats.slot_writes_tag_push += 1;
        let l = self.nodes[u as usize].left;
        let r = self.nodes[u as usize].right;
        self.apply_tag(l, tag, slp, stats, true);
        self.apply_tag(r, tag, slp, stats, true);
    }

    fn push_path_to(
        &mut self,
        u: u32,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) {
        let mut path = Vec::with_capacity(64);
        let mut cur = u;
        while cur != NONE {
            path.push(cur);
            cur = self.nodes[cur as usize].parent;
        }
        if path.len() as u32 > stats.max_height {
            stats.max_height = path.len() as u32;
        }
        for &v in path.iter().rev() {
            self.push(v, words, slp, stats);
        }
    }

    fn merge(
        &mut self,
        a: u32,
        b: u32,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> u32 {
        if a == NONE {
            if b != NONE {
                self.nodes[b as usize].parent = NONE;
            }
            return b;
        }
        if b == NONE {
            self.nodes[a as usize].parent = NONE;
            return a;
        }
        stats.maint_node_ops += 1;
        if self.nodes[a as usize].prio >= self.nodes[b as usize].prio {
            self.push(a, words, slp, stats);
            let ar = self.nodes[a as usize].right;
            let nr = self.merge(ar, b, words, slp, stats);
            self.nodes[a as usize].right = nr;
            stats.maint_slot_moves += 1;
            self.pull(a, stats);
            self.nodes[a as usize].parent = NONE;
            a
        } else {
            self.push(b, words, slp, stats);
            let bl = self.nodes[b as usize].left;
            let nl = self.merge(a, bl, words, slp, stats);
            self.nodes[b as usize].left = nl;
            stats.maint_slot_moves += 1;
            self.pull(b, stats);
            self.nodes[b as usize].parent = NONE;
            b
        }
    }

    /// Split tree into `(le_u, gt_u)` by walking up from `u`!
    fn split_after_node(
        &mut self,
        u: u32,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> (u32, u32) {
        self.push_path_to(u, words, slp, stats);
        // Walk up collecting (parent, came_from_right)
        let mut chain = Vec::with_capacity(64);
        let mut cur = u;
        while self.nodes[cur as usize].parent != NONE {
            let p = self.nodes[cur as usize].parent;
            let from_right = self.nodes[p as usize].right == cur;
            chain.push((p, from_right));
            cur = p;
        }
        // Detach u's right subtree as initial right_cur; u (with its left subtree) is left_cur
        let mut right_cur = self.nodes[u as usize].right;
        if right_cur != NONE {
            self.nodes[right_cur as usize].parent = NONE;
        }
        self.nodes[u as usize].right = NONE;
        self.nodes[u as usize].parent = NONE;
        self.pull(u, stats);
        let mut left_cur = u;

        for (p, from_right) in chain {
            stats.maint_node_ops += 1;
            self.nodes[p as usize].parent = NONE;
            if from_right {
                // p and p.left belong to left_cur!
                self.nodes[p as usize].right = left_cur;
                stats.maint_slot_moves += 1;
                self.pull(p, stats);
                left_cur = p;
            } else {
                // p and p.right belong to right_cur!
                self.nodes[p as usize].left = right_cur;
                stats.maint_slot_moves += 1;
                self.pull(p, stats);
                right_cur = p;
            }
        }
        if left_cur != NONE {
            self.nodes[left_cur as usize].parent = NONE;
        }
        if right_cur != NONE {
            self.nodes[right_cur as usize].parent = NONE;
        }
        (left_cur, right_cur)
    }

    fn split_suffix_by_width(
        &mut self,
        u: u32,
        budget: u64,
        stop_before_mark: bool,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> (u32, u32, u64) {
        if u == NONE {
            return (NONE, NONE, 0);
        }
        self.push(u, words, slp, stats);
        let n = self.nodes[u as usize];
        stats.internal_width_reads += 1;
        if (!stop_before_mark || !n.has_mark) && n.sum <= budget {
            self.nodes[u as usize].parent = NONE;
            return (NONE, u, n.sum);
        }
        let r_sum = if n.right != NONE {
            stats.internal_width_reads += 1;
            self.nodes[n.right as usize].sum
        } else {
            0
        };
        let r_mark = n.right != NONE && self.nodes[n.right as usize].has_mark;
        if (stop_before_mark && r_mark) || r_sum > budget {
            // Split lies strictly inside right subtree
            let (ru, rv, vw) = self.split_suffix_by_width(
                n.right,
                budget,
                stop_before_mark,
                words,
                slp,
                stats,
            );
            self.nodes[u as usize].right = ru;
            stats.maint_slot_moves += 1;
            self.pull(u, stats);
            self.nodes[u as usize].parent = NONE;
            if rv != NONE {
                self.nodes[rv as usize].parent = NONE;
            }
            return (u, rv, vw);
        }
        // Entire right subtree fits in V! Now check node u itself.
        let rem_after_r = budget - r_sum;
        stats.leaf_width_reads += 1;
        if (stop_before_mark && n.is_mark) || (n.width as u64 > rem_after_r) {
            // u stays in U; right subtree goes to V
            let rv = n.right;
            self.nodes[u as usize].right = NONE;
            stats.maint_slot_moves += 1;
            self.pull(u, stats);
            self.nodes[u as usize].parent = NONE;
            if rv != NONE {
                self.nodes[rv as usize].parent = NONE;
            }
            return (u, rv, r_sum);
        }
        // u ALSO fits in V! Recurse into left subtree.
        let rem_after_u = rem_after_r - (n.width as u64);
        let (lu, lv, lvw) = self.split_suffix_by_width(
            n.left,
            rem_after_u,
            stop_before_mark,
            words,
            slp,
            stats,
        );
        self.nodes[u as usize].left = lv;
        stats.maint_slot_moves += 1;
        self.pull(u, stats);
        self.nodes[u as usize].parent = NONE;
        if lu != NONE {
            self.nodes[lu as usize].parent = NONE;
        }
        (lu, u, r_sum + (n.width as u64) + lvw)
    }

    fn peek_rightmost(&self, stats: &mut JumpStats) -> (u32, u32, bool) {
        let mut cur = self.root;
        while self.nodes[cur as usize].right != NONE {
            cur = self.nodes[cur as usize].right;
        }
        let n = &self.nodes[cur as usize];
        stats.front_width_reads += 1;
        (n.band, n.width, n.is_mark)
    }

    fn pop_rightmost(
        &mut self,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) -> u32 {
        let mut cur = self.root;
        while self.nodes[cur as usize].right != NONE {
            self.push(cur, words, slp, stats);
            cur = self.nodes[cur as usize].right;
        }
        self.push(cur, words, slp, stats);
        let b = self.nodes[cur as usize].band;
        let l = self.nodes[cur as usize].left;
        let p = self.nodes[cur as usize].parent;
        if p == NONE {
            self.root = l;
            if l != NONE {
                self.nodes[l as usize].parent = NONE;
            }
        } else {
            self.nodes[p as usize].right = l;
            if l != NONE {
                self.nodes[l as usize].parent = p;
            }
            let mut a = p;
            while a != NONE {
                self.pull(a, stats);
                a = self.nodes[a as usize].parent;
            }
        }
        self.band_node[b as usize] = NONE;
        b
    }

    fn update_band_in_place(
        &mut self,
        old_band: u32,
        new_band: u32,
        new_width: u32,
        new_mark: bool,
        words: &mut [u32],
        slp: &mut PowerSlp,
        stats: &mut JumpStats,
    ) {
        let u = self.band_node[old_band as usize];
        self.push_path_to(u, words, slp, stats);
        {
            let n = &mut self.nodes[u as usize];
            n.band = new_band;
            n.width = new_width;
            n.is_mark = new_mark;
        }
        if new_band != old_band {
            self.band_node[old_band as usize] = NONE;
            self.band_node[new_band as usize] = u;
            stats.maint_handle_writes += 2;
        }
        let mut cur = u;
        while cur != NONE {
            self.pull(cur, stats);
            cur = self.nodes[cur as usize].parent;
        }
    }
}

fn run_treap(init: &InitBands, n: usize, stop_before_mark: bool) -> (JumpStats, Vec<u8>) {
    let t_build = Instant::now();
    let r = init.bytes.len();
    let mut stats = JumpStats::default();
    let mut slp = PowerSlp::new(r * 2);
    let mut words: Vec<u32> = init.bytes.iter().map(|&b| PowerSlp::lit(b)).collect();
    let mut marked = vec![false; r];
    marked[init.mark_band as usize] = true;
    let mut mark_offset = 0u64;

    let mut top =
        BinaryTreap::new_from_order(false, &init.top_order, &init.widths, init.mark_band, r, &mut stats);
    let mut bot =
        BinaryTreap::new_from_order(true, &init.bot_order, &init.widths, init.mark_band, r, &mut stats);
    stats.build_ns = t_build.elapsed().as_nanos() as u64;

    let t_induce = Instant::now();
    loop {
        let (a, ra, ma) = top.peek_rightmost(&mut stats);
        let (b, rb, mb) = bot.peek_rightmost(&mut stats);

        if a == b {
            if ma {
                let ut = top.band_node[a as usize];
                top.push_path_to(ut, &mut words, &mut slp, &mut stats);
                let ub = bot.band_node[a as usize];
                bot.push_path_to(ub, &mut words, &mut slp, &mut stats);
                let root_word = words[a as usize];
                stats.induce_ns = t_induce.elapsed().as_nanos() as u64;
                stats.slp_concats = slp.concat_created;
                stats.slp_repeats = slp.repeat_created;
                stats.period = slp.len(root_word);
                stats.mark_offset = mark_offset;
                let t_write = Instant::now();
                let (out, wstats) = slp.expand_rotated(root_word, mark_offset, n);
                stats.write_ns = t_write.elapsed().as_nanos() as u64;
                stats.writer = wstats;
                return (stats, out);
            }
            stats.closed_unmarked += 1;
            top.pop_rightmost(&mut words, &mut slp, &mut stats);
            bot.pop_rightmost(&mut words, &mut slp, &mut stats);
            continue;
        }

        if ra == rb {
            let m0 = stats.cur_maint_writes();
            stats.ties += 1;
            stats.eager_slot_writes_equiv += 4;
            let uta = top.band_node[a as usize];
            top.push_path_to(uta, &mut words, &mut slp, &mut stats);
            let uba = bot.band_node[a as usize];
            bot.push_path_to(uba, &mut words, &mut slp, &mut stats);
            let utb = top.band_node[b as usize];
            top.push_path_to(utb, &mut words, &mut slp, &mut stats);
            let ubb = bot.band_node[b as usize];
            bot.push_path_to(ubb, &mut words, &mut slp, &mut stats);

            let wa = words[a as usize];
            let wb = words[b as usize];
            let cw = slp.concat(wa, wb);
            if mb {
                mark_offset += slp.len(wa);
            }
            let nm = ma || mb;
            words[b as usize] = cw;
            marked[b as usize] = nm;
            marked[a as usize] = false;

            top.pop_rightmost(&mut words, &mut slp, &mut stats);
            bot.pop_rightmost(&mut words, &mut slp, &mut stats);
            top.update_band_in_place(b, b, ra, nm, &mut words, &mut slp, &mut stats);
            bot.update_band_in_place(a, b, ra, nm, &mut words, &mut slp, &mut stats);
            stats.tie_maint_writes += stats.cur_maint_writes() - m0;
            continue;
        }

        let m0 = stats.cur_maint_writes();
        if ra > rb {
            let uta = top.band_node[a as usize];
            top.push_path_to(uta, &mut words, &mut slp, &mut stats);
            let uba = bot.band_node[a as usize];
            let (bot_le_a, z_tree) = bot.split_after_node(uba, &mut words, &mut slp, &mut stats);
            let wa = words[a as usize];
            let wa_len = slp.len(wa);
            let (z_sum, z_cnt, z_has_mark) = (
                bot.nodes[z_tree as usize].sum,
                bot.nodes[z_tree as usize].count,
                bot.nodes[z_tree as usize].has_mark,
            );
            let avail = (ra as u64) - 1;

            if stop_before_mark && mb {
                stats.mark_stops += 1;
                stats.phases += 1;
                stats.phases_k1 += 1;
                stats.cuts_jumped += 1;
                stats.eager_slot_writes_equiv += 5;
                let (u_tree, v_tree, _) =
                    bot.split_suffix_by_width(z_tree, rb as u64, false, &mut words, &mut slp, &mut stats);
                bot.apply_tag(v_tree, wa, &mut slp, &mut stats, false);
                mark_offset += wa_len;
                let nz = bot.merge(v_tree, u_tree, &mut words, &mut slp, &mut stats);
                bot.root = bot.merge(bot_le_a, nz, &mut words, &mut slp, &mut stats);
                let new_ra = ra - rb;
                top.update_band_in_place(a, a, new_ra, ma, &mut words, &mut slp, &mut stats);
                bot.update_band_in_place(a, a, new_ra, ma, &mut words, &mut slp, &mut stats);
                stats.phase_maint_writes += stats.cur_maint_writes() - m0;
                continue;
            }

            let (kappa, rem) = if stop_before_mark && z_has_mark {
                if avail >= z_sum {
                    stats.mark_stops += 1;
                }
                (0u64, avail)
            } else {
                (avail / z_sum, avail % z_sum)
            };

            if kappa > 0 {
                let pk = slp.repeat(wa, kappa);
                bot.apply_tag(z_tree, pk, &mut slp, &mut stats, false);
                if z_has_mark {
                    mark_offset += kappa * wa_len;
                }
                stats.phases_multi_rot += 1;
                stats.total_kappa += kappa;
                if kappa > stats.max_kappa {
                    stats.max_kappa = kappa;
                }
            }
            let (u_tree, v_tree, v_w) = bot.split_suffix_by_width(
                z_tree,
                rem,
                stop_before_mark,
                &mut words,
                &mut slp,
                &mut stats,
            );
            let (v_cnt, v_has_mark) = if v_tree != NONE {
                (
                    bot.nodes[v_tree as usize].count,
                    bot.nodes[v_tree as usize].has_mark,
                )
            } else {
                (0, false)
            };
            if v_tree != NONE {
                bot.apply_tag(v_tree, wa, &mut slp, &mut stats, false);
                if v_has_mark {
                    mark_offset += wa_len;
                }
            }
            let nz = bot.merge(v_tree, u_tree, &mut words, &mut slp, &mut stats);
            bot.root = bot.merge(bot_le_a, nz, &mut words, &mut slp, &mut stats);

            let consumed = kappa * z_sum + v_w;
            let cuts_here = kappa * (z_cnt as u64) + (v_cnt as u64);
            let new_ra = ((ra as u64) - consumed) as u32;
            top.update_band_in_place(a, a, new_ra, ma, &mut words, &mut slp, &mut stats);
            bot.update_band_in_place(a, a, new_ra, ma, &mut words, &mut slp, &mut stats);
            stats.phases += 1;
            if cuts_here == 1 {
                stats.phases_k1 += 1;
            }
            stats.cuts_jumped += cuts_here;
            stats.eager_slot_writes_equiv += cuts_here * 5;
        } else {
            let ubb = bot.band_node[b as usize];
            bot.push_path_to(ubb, &mut words, &mut slp, &mut stats);
            let utb = top.band_node[b as usize];
            let (top_le_b, z_tree) = top.split_after_node(utb, &mut words, &mut slp, &mut stats);
            let wb = words[b as usize];
            let (z_sum, z_cnt, z_has_mark) = (
                top.nodes[z_tree as usize].sum,
                top.nodes[z_tree as usize].count,
                top.nodes[z_tree as usize].has_mark,
            );
            let avail = (rb as u64) - 1;

            if stop_before_mark && ma {
                stats.mark_stops += 1;
                stats.phases += 1;
                stats.phases_k1 += 1;
                stats.cuts_jumped += 1;
                stats.eager_slot_writes_equiv += 6;
                let (u_tree, v_tree, _) =
                    top.split_suffix_by_width(z_tree, ra as u64, false, &mut words, &mut slp, &mut stats);
                top.apply_tag(v_tree, wb, &mut slp, &mut stats, false);
                let nz = top.merge(v_tree, u_tree, &mut words, &mut slp, &mut stats);
                top.root = top.merge(top_le_b, nz, &mut words, &mut slp, &mut stats);
                let new_rb = rb - ra;
                top.update_band_in_place(b, b, new_rb, mb, &mut words, &mut slp, &mut stats);
                bot.update_band_in_place(b, b, new_rb, mb, &mut words, &mut slp, &mut stats);
                stats.phase_maint_writes += stats.cur_maint_writes() - m0;
                continue;
            }

            let (kappa, rem) = if stop_before_mark && z_has_mark {
                if avail >= z_sum {
                    stats.mark_stops += 1;
                }
                (0u64, avail)
            } else {
                (avail / z_sum, avail % z_sum)
            };

            if kappa > 0 {
                let pk = slp.repeat(wb, kappa);
                top.apply_tag(z_tree, pk, &mut slp, &mut stats, false);
                stats.phases_multi_rot += 1;
                stats.total_kappa += kappa;
                if kappa > stats.max_kappa {
                    stats.max_kappa = kappa;
                }
            }
            let (u_tree, v_tree, v_w) = top.split_suffix_by_width(
                z_tree,
                rem,
                stop_before_mark,
                &mut words,
                &mut slp,
                &mut stats,
            );
            let v_cnt = if v_tree != NONE {
                top.nodes[v_tree as usize].count
            } else {
                0
            };
            if v_tree != NONE {
                top.apply_tag(v_tree, wb, &mut slp, &mut stats, false);
            }
            let nz = top.merge(v_tree, u_tree, &mut words, &mut slp, &mut stats);
            top.root = top.merge(top_le_b, nz, &mut words, &mut slp, &mut stats);

            let consumed = kappa * z_sum + v_w;
            let cuts_here = kappa * (z_cnt as u64) + (v_cnt as u64);
            let new_rb = ((rb as u64) - consumed) as u32;
            top.update_band_in_place(b, b, new_rb, mb, &mut words, &mut slp, &mut stats);
            bot.update_band_in_place(b, b, new_rb, mb, &mut words, &mut slp, &mut stats);
            stats.phases += 1;
            if cuts_here == 1 {
                stats.phases_k1 += 1;
            }
            stats.cuts_jumped += cuts_here;
            stats.eager_slot_writes_equiv += cuts_here * 6;
        }
        stats.phase_maint_writes += stats.cur_maint_writes() - m0;
    }
}

// ============================================================================
// Subcommand 1: Exhaustive Self-Test
// ============================================================================

fn verify_column_all_engines(l: &[u8], primary: usize, check_phase_snaps: bool) {
    let n = l.len();
    let truth = direct_inv_bwt(l, primary);
    let init = build_init_bands(l, primary);
    let elem = run_elementary(&init, n, check_phase_snaps, None).unwrap();
    assert_eq!(elem.output, truth, "elementary mismatch on L={l:?} p={primary}");

    macro_rules! check_b {
        ($B:expr) => {{
            // Mark-transparent
            let (st_mt, out_mt, snaps_mt) = run_chunked_btree::<$B>(&init, n, false, check_phase_snaps);
            assert_eq!(out_mt, truth, "B={} mark-transparent output mismatch L={:?} p={}", $B, l, primary);
            assert_eq!(st_mt.period, elem.stats.period, "B={} period mismatch", $B);
            assert_eq!(st_mt.mark_offset, elem.stats.mark_offset, "B={} mark_offset mismatch", $B);
            assert_eq!(st_mt.cuts_jumped + st_mt.ties, elem.stats.cuts, "B={} cut conservation", $B);
            assert_eq!(st_mt.ties, elem.stats.ties, "B={} tie conservation", $B);
            assert_eq!(st_mt.closed_unmarked, elem.stats.closed_unmarked, "B={} closed_unmarked", $B);
            if check_phase_snaps {
                assert_eq!(snaps_mt, elem.snapshots, "B={} per-phase snapshot mismatch L={:?} p={}", $B, l, primary);
            }
            // Mark-stopping
            let (st_ms, out_ms, _) = run_chunked_btree::<$B>(&init, n, true, false);
            assert_eq!(out_ms, truth, "B={} mark-stopping output mismatch L={:?} p={}", $B, l, primary);
            assert_eq!(st_ms.period, elem.stats.period);
            assert_eq!(st_ms.mark_offset, elem.stats.mark_offset);
            assert_eq!(st_ms.cuts_jumped + st_ms.ties, elem.stats.cuts);
            assert_eq!(st_ms.ties, elem.stats.ties);
            assert_eq!(st_ms.closed_unmarked, elem.stats.closed_unmarked);
        }};
    }
    check_b!(4);
    check_b!(8);
    check_b!(16);
    check_b!(32);
    check_b!(64);

    let (st_tr, out_tr) = run_treap(&init, n, false);
    assert_eq!(out_tr, truth, "treap mark-transparent mismatch L={l:?} p={primary}");
    assert_eq!(st_tr.cuts_jumped + st_tr.ties, elem.stats.cuts);
    assert_eq!(st_tr.mark_offset, elem.stats.mark_offset);
    let (st_tr_ms, out_tr_ms) = run_treap(&init, n, true);
    assert_eq!(out_tr_ms, truth, "treap mark-stopping mismatch L={l:?} p={primary}");
    assert_eq!(st_tr_ms.cuts_jumped + st_tr_ms.ties, elem.stats.cuts);
}

fn cmd_selftest() {
    let mut bin_cols = 0u64;
    let mut bin_instances = 0u64;
    let mut multi_cycle_instances = 0u64;
    let mut multi_rot_instances = 0u64;
    let mut mark_in_z_multi_rot = 0u64;

    // Exhaustive binary columns n = 1..=10 (all 2^n columns x all n primary rows)
    for n in 1..=10usize {
        for mask in 0..(1u32 << n) {
            let mut l = vec![0u8; n];
            for i in 0..n {
                l[i] = if (mask >> i) & 1 != 0 { b'b' } else { b'a' };
            }
            bin_cols += 1;
            for p in 0..n {
                verify_column_all_engines(&l, p, true);
                bin_instances += 1;
                let init = build_init_bands(&l, p);
                let (st, _, _) = run_chunked_btree::<4>(&init, n, false, false);
                if st.period < n as u64 {
                    multi_cycle_instances += 1;
                }
                if st.phases_multi_rot > 0 {
                    multi_rot_instances += 1;
                }
                let (st_ms, _, _) = run_chunked_btree::<4>(&init, n, true, false);
                if st.phases_multi_rot > 0 && st_ms.mark_stops > 0 {
                    mark_in_z_multi_rot += 1;
                }
            }
        }
    }

    // Exhaustive ternary columns n = 1..=7 (all 3^n columns x primary in {0, n/2, n-1}, and all p for n <= 6)
    let mut tern_instances = 0u64;
    for n in 1..=7usize {
        let total = 3u32.pow(n as u32);
        for mut code in 0..total {
            let mut l = vec![0u8; n];
            for i in 0..n {
                l[i] = b'a' + (code % 3) as u8;
                code /= 3;
            }
            if n <= 6 {
                for p in 0..n {
                    verify_column_all_engines(&l, p, true);
                    tern_instances += 1;
                }
            } else {
                for &p in &[0, n / 2, n - 1] {
                    verify_column_all_engines(&l, p, true);
                    tern_instances += 1;
                }
            }
        }
    }

    println!("SELFTEST PASS");
    println!("binary_columns_n1_to_10\t{bin_cols}");
    println!("binary_instances_verified\t{bin_instances}");
    println!("ternary_instances_verified_n1_to_7\t{tern_instances}");
    println!("multi_cycle_instances\t{multi_cycle_instances}");
    println!("multi_rotation_instances\t{multi_rot_instances}");
    println!("mark_in_z_multi_rot_instances\t{mark_in_z_multi_rot}");
}

// ============================================================================
// Subcommand 2: Adversarial & Structural Witnesses
// ============================================================================

fn bwt_of_string(s: &[u8]) -> (Vec<u8>, usize) {
    let n = s.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&i, &j| {
        for off in 0..n {
            let a = s[(i + off) % n];
            let b = s[(j + off) % n];
            if a != b {
                return a.cmp(&b);
            }
        }
        i.cmp(&j)
    });
    let mut l = Vec::with_capacity(n);
    let mut primary = 0usize;
    for (rank, &start) in rots.iter().enumerate() {
        if start == 0 {
            primary = rank;
        }
        l.push(s[(start + n - 1) % n]);
    }
    (l, primary)
}

fn cmd_adversarial() {
    println!("family\tn\tr\telem_cuts\telem_wreads\telem_swrites\tbtree16_mt_phases\tbtree16_mt_max_kappa\tbtree16_mt_wreads\tbtree16_mt_tag_writes\tbtree16_mt_maint_writes\tbtree16_mt_slp_nodes\tbtree16_ms_phases\tbtree16_ms_mark_stops\ttreap_mt_wreads\ttreap_mt_maint_writes\telem_us\tbtree16_mt_us\tverified");

    // Family 1: High-kappa periodic + sentinel (ab)^k c -> massive kappa multi-rotation!
    for &k in &[10usize, 100, 1000, 10000] {
        let mut s = Vec::with_capacity(2 * k + 1);
        for _ in 0..k {
            s.push(b'a');
            s.push(b'b');
        }
        s.push(b'c');
        let (l, p) = bwt_of_string(&s);
        report_adv(&format!("periodic_ab_k{k}_c"), &l, p);
    }

    // Family 2: Skewed 3-letter run with huge kappa AND mark inside loser range Z!
    // Construct BWT column directly: L = b^1 c^1 a^(2*M) b^1 c^1 with primary=0 (marked b at index 0)
    // Wait: let's build a valid single-cycle column where winner has width M and mark sits in Z!
    for &m in &[20usize, 200, 2000, 20000] {
        // String: 'c' + 'a'^m + 'b' + 'a' + 'b' -> let's test and check kappa & mark_stops!
        let mut s = Vec::with_capacity(m + 4);
        s.push(b'c');
        s.resize(m + 1, b'a');
        s.push(b'b');
        s.push(b'a');
        s.push(b'b');
        let (l, p) = bwt_of_string(&s);
        report_adv(&format!("skewed_run_m{m}"), &l, p);
    }

    // Family 3: Mark-inside-Z multi-rotation witness (direct valid BWT column:
    // L = [b, c, b, a^(m)] with primary=1 ('c' is marked, sits in Z after rightmost winner 'a'!)
    for &m in &[10usize, 100, 1000, 10000] {
        let mut l = vec![b'b', b'c', b'b'];
        l.resize(3 + m, b'a');
        let p = 1; // marked band is 'c' (width 1), strictly after 'a' in bottom order!
        report_adv(&format!("mark_in_z_kappa_m{m}"), &l, p);
    }

    // Family 4: Multi-cycle column with unmarked closed cycles (|Z|=0) + marked cycle!
    // L = "b" repeated m times + "a" repeated m times (m disjoint 2-cycles!) -> actually L = "bb...aa..."
    // Better: 3 bands where rightmost cycle closes unmarked first:
    for &m in &[10usize, 100, 1000] {
        let mut s = Vec::new();
        for _ in 0..m {
            s.extend_from_slice(b"ab");
        }
        // Duplicate pattern -> period = 2, n = 2m, multi-cycle!
        let (l, p) = bwt_of_string(&s);
        report_adv(&format!("multicycle_ab_m{m}"), &l, p);
    }

    // Family 5: Long partial rotation (kappa = 0, many distinct losers in Z, k = 64, 256, 1024)
    // Winner has width W > sum of k losers, each loser has width 1..3
    for &k in &[64usize, 256, 1024] {
        // Build L with k alternating small runs before a huge 'a' run at the end!
        // Specifically: L = (b c)^{k/2} a^{3*k} with primary = 0
        let mut l = Vec::with_capacity(k + 3 * k);
        for i in 0..k {
            l.push(if i % 2 == 0 { b'b' } else { b'c' });
        }
        l.resize(k + 3 * k, b'a');
        report_adv(&format!("long_phase_losers_k{k}"), &l, 0);
    }

    // Family 6: Slot-list scan-necessity witness pair C1(k) vs C2(k)
    // Two columns with IDENTICAL front state and IDENTICAL first (k-1) loser widths,
    // differing ONLY at the k-th loser width -> proves prev-only slot list MUST read >= k widths!
    println!("\n# SLOT-LIST SCAN-NECESSITY WITNESSES (C1(k) vs C2(k))");
    println!("k\tfront_identical\tfirst_km1_losers_identical\tc1_phase1_cuts\tc2_phase1_cuts\tc1_stop_reason\tc2_stop_reason\tboth_verified");
    for &k in &[4usize, 16, 64, 256] {
        // Construct L1: (b c)^{k} (d) a^{k + 2} -> loser widths from right of bottom are 1, 1, ..., 1 (k times), then 'd' width 1 vs 5!
        // In bottom order: 'a' is FIRST (leftmost), then all 'b's, then all 'c's, then 'd' (rightmost)!
        // Wait: losers are consumed from the RIGHT of bottom order!
        // Put k-1 singletons of 'd' (Wait: consecutive 'd' merge unless separated, so alternate 'c','d' -> bottom order groups 'c's then 'd's!).
        // Better: alternate 'b','c' (k-1 times) + 'd' (width 1 in C1, width 3 in C2) at the boundary!
        // Actually in bottom order sorted by byte: 'a' < 'b' < 'c' < 'd'.
        // Wait: to make the k-th loser from the RIGHT differ while the rightmost k-1 losers are identical:
        // Put k-1 alternating ('c','d')? No, all 'd' are rightmost in bottom!
        // If L has (k-1) runs of 'd' (each width 1, separated by 'a's) -> in bottom order, the rightmost k-1 bands are ALL width-1 'd' bands!
        // And the k-th band from the right is the rightmost 'c' band (width 1 in C1, width 5 in C2)!
        // Top rightmost band is a huge 'a' band of width W = k + 1 (so after k-1 wins of width 1, remaining width is 2!).
        // In C1: k-th loser ('c') has width 1 < 2 -> winner 'a' WINS step k (phase length >= k)!
        // In C2: k-th loser ('c') has width 5 > 2 -> winner CHANGE at step k (phase length = k - 1)!
        let mut l1 = Vec::new();
        let mut l2 = Vec::new();
        // Put 'c' run first (width 1 in C1, width 5 in C2)
        l1.push(b'c');
        l2.extend_from_slice(b"ccccc");
        // Put (k-1) width-1 'd' bands separated by width-1 'a' bands
        for _ in 0..(k - 1) {
            l1.push(b'a');
            l1.push(b'd');
            l2.push(b'a');
            l2.push(b'd');
        }
        // Final top-rightmost winner 'a' band of width k + 1 (identical in both C1 and C2!)
        l1.resize(l1.len() + k + 1, b'a');
        l2.resize(l2.len() + k + 1, b'a');

        let init1 = build_init_bands(&l1, 0);
        let init2 = build_init_bands(&l2, 0);
        // Check front state identical (winner ra, first loser rb, and first k-1 loser widths from right of bottom!)
        let a1 = *init1.top_order.last().unwrap();
        let a2 = *init2.top_order.last().unwrap();
        let b1 = *init1.bot_order.last().unwrap();
        let b2 = *init2.bot_order.last().unwrap();
        let front_eq = init1.widths[a1 as usize] == init2.widths[a2 as usize]
            && init1.widths[b1 as usize] == init2.widths[b2 as usize];
        let km1_eq = (0..(k - 1)).all(|j| {
            let id1 = init1.bot_order[init1.bot_order.len() - 1 - j];
            let id2 = init2.bot_order[init2.bot_order.len() - 1 - j];
            init1.widths[id1 as usize] == init2.widths[id2 as usize]
                && init1.bytes[id1 as usize] == init2.bytes[id2 as usize]
        });
        // Check first phase length on both!
        let (st1, out1, _) = run_chunked_btree::<16>(&init1, l1.len(), false, false);
        let (st2, out2, _) = run_chunked_btree::<16>(&init2, l2.len(), false, false);
        let ok = out1 == direct_inv_bwt(&l1, 0) && out2 == direct_inv_bwt(&l2, 0);
        // Compute exact phase-1 length (sum of widths from right of bot strictly < ra)
        let ra = init1.widths[a1 as usize] as u64;
        let phase1_len = |init: &InitBands| -> (usize, &'static str) {
            let mut rem = ra;
            let mut cnt = 0usize;
            for &id in init.bot_order.iter().rev() {
                let w = init.widths[id as usize] as u64;
                if rem > w {
                    rem -= w;
                    cnt += 1;
                } else if rem == w {
                    return (cnt, "tie");
                } else {
                    return (cnt, "winner_change");
                }
            }
            (cnt, "wrap")
        };
        let (p1_c1, r1) = phase1_len(&init1);
        let (p1_c2, r2) = phase1_len(&init2);
        let _ = (st1, st2);
        println!("{k}\t{front_eq}\t{km1_eq}\t{p1_c1}\t{p1_c2}\t{r1}\t{r2}\t{ok}");
    }
}

fn report_adv(name: &str, l: &[u8], p: usize) {
    let n = l.len();
    let truth = direct_inv_bwt(l, p);
    let init = build_init_bands(l, p);
    let elem = run_elementary(&init, n, false, Some(2_000_000)).unwrap();
    let (bt_mt, out_mt, _) = run_chunked_btree::<16>(&init, n, false, false);
    let (bt_ms, out_ms, _) = run_chunked_btree::<16>(&init, n, true, false);
    let (tr_mt, out_tr) = run_treap(&init, n, false);
    let ok = elem.output == truth && out_mt == truth && out_ms == truth && out_tr == truth
        && bt_mt.cuts_jumped + bt_mt.ties == elem.stats.cuts
        && bt_ms.cuts_jumped + bt_ms.ties == elem.stats.cuts;
    assert!(ok, "adversarial check failed on {name}");
    println!(
        "{name}\t{n}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{ok}",
        init.bytes.len(),
        elem.stats.cuts,
        elem.stats.width_reads,
        elem.stats.slot_writes,
        bt_mt.phases,
        bt_mt.max_kappa,
        bt_mt.total_width_reads(),
        bt_mt.total_tag_writes(),
        bt_mt.total_maint_writes(),
        bt_mt.slp_concats + bt_mt.slp_repeats,
        bt_ms.phases,
        bt_ms.mark_stops,
        tr_mt.total_width_reads(),
        tr_mt.total_maint_writes(),
        (elem.stats.induce_ns + elem.stats.write_ns) as f64 / 1000.0,
        (bt_mt.build_ns + bt_mt.induce_ns + bt_mt.write_ns) as f64 / 1000.0,
    );
}

// ============================================================================
// Subcommand 3: Real Wikidata 233-Block Census & Fanout Sweep
// ============================================================================

fn load_block(dir: &Path, idx: usize) -> (Vec<u8>, usize) {
    let l_path = dir.join(format!("{idx}.L"));
    let p_path = dir.join(format!("{idx}.primary"));
    let l = fs::read(&l_path).unwrap_or_else(|e| panic!("{}: {e}", l_path.display()));
    let p_str = fs::read_to_string(&p_path).unwrap_or_else(|e| panic!("{}: {e}", p_path.display()));
    let p: usize = p_str.trim().parse().unwrap();
    (l, p)
}

fn cmd_census(cols_dir: &Path, split: &str, count: usize, mode: &str) {
    let dir = cols_dir.join(split);
    println!(
        "split\tblock\tn\tr\tmode\tcuts\tphases\tphases_k1\tphases_multi_rot\tmax_kappa\tties\tclosed_unmarked\tmark_stops\tfront_wreads\tleaf_wreads\tint_wreads\ttot_wreads\tbuild_writes\ttie_maint_writes\tphase_maint_writes\tmaint_writes\ttag_apply_writes\ttag_push_writes\teager_slot_writes\tslp_concats\tslp_repeats\tmax_height\tbuild_us\tinduce_us\twrite_us\twriter_visits\twriter_dag_copies\twriter_rep_copies\twriter_bytes_copied\tverified"
    );

    for idx in 0..count {
        let (l, p) = load_block(&dir, idx);
        let n = l.len();
        let truth = direct_inv_bwt(&l, p);
        let init = build_init_bands(&l, p);
        let r = init.bytes.len();

        match mode {
            "elementary" => {
                let elem = run_elementary(&init, n, false, None).unwrap();
                let ok = elem.output == truth;
                assert!(ok, "elementary failed on {split}/{idx}");
                let s = &elem.stats;
                let front_reads = (s.ties + s.closed_unmarked + 1) * 2;
                let scan_reads = s.width_reads.saturating_sub(front_reads);
                println!(
                    "{split}\t{idx}\t{n}\t{r}\telementary\t{}\t0\t0\t0\t0\t{}\t{}\t0\t{}\t{}\t0\t{}\t0\t0\t0\t0\t0\t0\t{}\t{}\t0\t0\t0.0\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\t{ok}",
                    s.cuts, s.ties, s.closed_unmarked, front_reads, scan_reads, s.width_reads, s.slot_writes, s.rule_writes,
                    s.induce_ns as f64 / 1000.0, s.write_ns as f64 / 1000.0,
                    s.writer.node_visits, s.writer.dag_reuse_copies, s.writer.repeat_doubling_copies, s.writer.bytes_copied
                );
            }
            "treap_mt" | "treap_ms" => {
                let stop_m = mode == "treap_ms";
                let (s, out) = run_treap(&init, n, stop_m);
                let ok = out == truth;
                assert!(ok, "{mode} failed on {split}/{idx}");
                print_jump_row(split, idx, n, r, mode, &s, ok);
            }
            _ => {
                let (b_str, pol) = mode.split_once('_').unwrap();
                let stop_m = pol == "ms";
                macro_rules! run_b {
                    ($B:expr) => {{
                        let (s, out, _) = run_chunked_btree::<$B>(&init, n, stop_m, false);
                        let ok = out == truth;
                        assert!(ok, "{mode} failed on {split}/{idx}");
                        print_jump_row(split, idx, n, r, mode, &s, ok);
                    }};
                }
                match b_str {
                    "b4" => run_b!(4),
                    "b8" => run_b!(8),
                    "b16" => run_b!(16),
                    "b32" => run_b!(32),
                    "b64" => run_b!(64),
                    _ => panic!("unknown mode {mode}"),
                }
            }
        }
    }
}

fn print_jump_row(
    split: &str,
    idx: usize,
    n: usize,
    r: usize,
    mode: &str,
    s: &JumpStats,
    ok: bool,
) {
    println!(
        "{split}\t{idx}\t{n}\t{r}\t{mode}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\t{ok}",
        s.cuts_jumped + s.ties,
        s.phases,
        s.phases_k1,
        s.phases_multi_rot,
        s.max_kappa,
        s.ties,
        s.closed_unmarked,
        s.mark_stops,
        s.front_width_reads,
        s.leaf_width_reads,
        s.internal_width_reads,
        s.total_width_reads(),
        s.build_slot_writes + s.build_summary_writes,
        s.tie_maint_writes,
        s.phase_maint_writes,
        s.cur_maint_writes(),
        s.slot_writes_tag_apply,
        s.slot_writes_tag_push,
        s.eager_slot_writes_equiv,
        s.slp_concats,
        s.slp_repeats,
        s.max_height,
        s.build_ns as f64 / 1000.0,
        s.induce_ns as f64 / 1000.0,
        s.write_ns as f64 / 1000.0,
        s.writer.node_visits,
        s.writer.dag_reuse_copies,
        s.writer.repeat_doubling_copies,
        s.writer.bytes_copied,
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: phase_jump <selftest|adversarial|census COLS_DIR SPLIT COUNT MODE>");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "selftest" => cmd_selftest(),
        "adversarial" => cmd_adversarial(),
        "census" => {
            if args.len() < 6 {
                eprintln!("usage: phase_jump census COLS_DIR SPLIT COUNT MODE");
                std::process::exit(2);
            }
            let cols_dir = Path::new(&args[2]);
            let split = &args[3];
            let count: usize = args[4].parse().unwrap();
            let mode = &args[5];
            cmd_census(cols_dir, split, count, mode);
        }
        other => panic!("unknown command {other}"),
    }
}
