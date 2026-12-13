#![forbid(unsafe_code)]

pub const NONE: u32 = u32::MAX;
pub const SMALL_INLINE_LIMIT: u64 = 16;

/// Run-length split of a BWT column L[0..n) with primary row `orig_ptr` split into
/// a singleton marked band of width 1 (matching `src/cells.rs::slots`).
#[derive(Clone, Debug)]
pub struct RunBlock {
    pub n: usize,
    #[allow(dead_code)]
    pub orig_ptr: u32,
    pub widths: Vec<u32>,
    pub bytes: Vec<u8>,
    pub mark_band: u32,
}

impl RunBlock {
    pub fn from_bwt(ll: &[u8], orig_ptr: u32) -> Self {
        let n = ll.len();
        assert!(n > 0 && (orig_ptr as usize) < n);
        let p = orig_ptr as usize;
        let mut widths = Vec::new();
        let mut bytes = Vec::new();
        let mut mark_band = NONE;

        let mut i = 0;
        while i < n {
            let c = ll[i];
            let start = i;
            i += 1;
            while i < n && ll[i] == c {
                i += 1;
            }
            if start <= p && p < i {
                let before = p - start;
                let after = i - p - 1;
                if before > 0 {
                    widths.push(before as u32);
                    bytes.push(c);
                }
                mark_band = widths.len() as u32;
                widths.push(1);
                bytes.push(c);
                if after > 0 {
                    widths.push(after as u32);
                    bytes.push(c);
                }
            } else {
                widths.push((i - start) as u32);
                bytes.push(c);
            }
        }
        assert!(mark_band != NONE);
        Self {
            n,
            orig_ptr,
            widths,
            bytes,
            mark_band,
        }
    }

    pub fn d(&self) -> usize {
        self.widths.len()
    }

    /// Stable counting sort of band IDs `0..d` by their byte value (the initial bottom / F order).
    pub fn initial_bottom_order(&self) -> Vec<u32> {
        let d = self.d();
        let mut cnt = [0usize; 257];
        for &c in &self.bytes {
            cnt[c as usize + 1] += 1;
        }
        for i in 0..256 {
            cnt[i + 1] += cnt[i];
        }
        let mut bot = vec![0u32; d];
        for (id, &c) in self.bytes.iter().enumerate() {
            let pos = cnt[c as usize];
            cnt[c as usize] = pos + 1;
            bot[pos] = id as u32;
        }
        bot
    }
}

/// Exact separated cost counters for every engine.
#[derive(Clone, Debug, Default)]
pub struct Counters {
    // Initial boundary structure build charge
    pub init_width_reads: u64,
    pub init_slot_writes: u64,

    // Induction: width reads and slot/node writes counted SEPARATELY
    pub search_width_reads: u64, // width/boundary reads for comparisons, |Z|, and V predecessor search
    pub maint_width_reads: u64,  // width/sum reads inside tree pull/rebalance maintenance
    pub induce_width_reads: u64, // total = search_width_reads + maint_width_reads
    pub induce_slot_writes: u64,

    // Tree / lazy tag maintenance (0 for ElemCells)
    pub splay_rotations: u64,
    pub chunk_splits: u64,
    pub chunk_merges: u64,
    pub tag_pushes: u64,
    pub tag_composes: u64,

    // Recipe / grammar construction
    pub concat_rules: u64,
    pub power_rules: u64,
    pub power_binary_equiv_rules: u64,
    pub inline_w16_copies: u64,
    pub long_rule_writes: u64,

    // Phase & stopping statistics
    pub phases: u64,
    pub full_rot_phases: u64, // phases with kappa >= 1
    pub sum_kappa: u64,
    pub max_kappa: u64,
    pub elem_cuts: u64, // logical elementary cuts executed or jumped
    pub ties: u64,
    pub self_closures: u64,
    pub winner_change_stops: u64,
    pub tie_stops: u64,
    pub mark_stops: u64,

    // Writer expansion
    pub writer_nodes_visited: u64,
    pub writer_copies: u64,
    pub writer_bytes_copied: u64,
    pub writer_bytes_emitted: u64,

    // Wall clock (nanoseconds)
    pub build_ns: u64,
    pub induce_ns: u64,
    pub write_ns: u64,
}

impl Counters {
    pub fn add_assign(&mut self, o: &Counters) {
        self.init_width_reads += o.init_width_reads;
        self.init_slot_writes += o.init_slot_writes;
        self.search_width_reads += o.search_width_reads;
        self.maint_width_reads += o.maint_width_reads;
        self.induce_width_reads += o.induce_width_reads;
        self.induce_slot_writes += o.induce_slot_writes;
        self.splay_rotations += o.splay_rotations;
        self.chunk_splits += o.chunk_splits;
        self.chunk_merges += o.chunk_merges;
        self.tag_pushes += o.tag_pushes;
        self.tag_composes += o.tag_composes;
        self.concat_rules += o.concat_rules;
        self.power_rules += o.power_rules;
        self.power_binary_equiv_rules += o.power_binary_equiv_rules;
        self.inline_w16_copies += o.inline_w16_copies;
        self.long_rule_writes += o.long_rule_writes;
        self.phases += o.phases;
        self.full_rot_phases += o.full_rot_phases;
        self.sum_kappa += o.sum_kappa;
        if o.max_kappa > self.max_kappa {
            self.max_kappa = o.max_kappa;
        }
        self.elem_cuts += o.elem_cuts;
        self.ties += o.ties;
        self.self_closures += o.self_closures;
        self.winner_change_stops += o.winner_change_stops;
        self.tie_stops += o.tie_stops;
        self.mark_stops += o.mark_stops;
        self.writer_nodes_visited += o.writer_nodes_visited;
        self.writer_copies += o.writer_copies;
        self.writer_bytes_copied += o.writer_bytes_copied;
        self.writer_bytes_emitted += o.writer_bytes_emitted;
        self.build_ns += o.build_ns;
        self.induce_ns += o.induce_ns;
        self.write_ns += o.write_ns;
    }

    #[allow(dead_code)]
    pub fn total_width_reads(&self) -> u64 {
        self.init_width_reads + self.induce_width_reads
    }

    #[allow(dead_code)]
    pub fn total_slot_writes(&self) -> u64 {
        self.init_slot_writes + self.induce_slot_writes
    }

    pub fn total_ns(&self) -> u64 {
        self.build_ns + self.induce_ns + self.write_ns
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Rule {
    Concat { left: u32, right: u32, len: u64 },
    Repeat { base: u32, count: u64, len: u64 },
}

impl Rule {
    #[inline]
    pub fn len(&self) -> u64 {
        match *self {
            Rule::Concat { len, .. } | Rule::Repeat { len, .. } => len,
        }
    }
}

/// RLSLP / SLP output recipe. IDs `0..256` are single-byte literals; `id >= 256` indexes
/// `rules[id - 256]`.
#[derive(Clone, Debug)]
pub struct Grammar {
    pub rules: Vec<Rule>,
}

impl Grammar {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            rules: Vec::with_capacity(cap),
        }
    }

    #[inline]
    pub fn len(&self, id: u32) -> u64 {
        if id < 256 {
            1
        } else {
            self.rules[(id - 256) as usize].len()
        }
    }

    #[inline]
    pub fn concat(&mut self, left: u32, right: u32, marked: bool, ctr: &mut Counters) -> u32 {
        let l = self.len(left) + self.len(right);
        let id = 256 + self.rules.len() as u32;
        self.rules.push(Rule::Concat {
            left,
            right,
            len: l,
        });
        ctr.concat_rules += 1;
        if !marked && l <= SMALL_INLINE_LIMIT {
            ctr.inline_w16_copies += 1;
        } else {
            ctr.long_rule_writes += 1;
        }
        id
    }

    #[inline]
    pub fn power(&mut self, base: u32, count: u64, ctr: &mut Counters) -> u32 {
        debug_assert!(count >= 1);
        if count == 1 {
            return base;
        }
        let l = self.len(base) * count;
        let id = 256 + self.rules.len() as u32;
        self.rules.push(Rule::Repeat {
            base,
            count,
            len: l,
        });
        ctr.power_rules += 1;
        // Pure binary-concat doubling equivalent for count >= 2:
        // floor(log2(count)) doublings + (popcount(count) - 1) additions.
        let floor_log2 = (63 - count.leading_zeros()) as u64;
        let pop = count.count_ones() as u64;
        ctr.power_binary_equiv_rules += floor_log2 + pop - 1;
        if l <= SMALL_INLINE_LIMIT {
            ctr.inline_w16_copies += 1;
        } else {
            ctr.long_rule_writes += 1;
        }
        id
    }

    /// Expand a single grammar node to its exact byte string (used for exhaustive band-by-band checks).
    pub fn expand_word(&self, id: u32, out: &mut Vec<u8>) {
        if id < 256 {
            out.push(id as u8);
            return;
        }
        // Iterative explicit stack to avoid deep recursion on tall grammars
        let mut stack: Vec<(u32, u64)> = vec![(id, 1)];
        while let Some((cur, mult)) = stack.pop() {
            if mult == 0 {
                continue;
            }
            if cur < 256 {
                for _ in 0..mult {
                    out.push(cur as u8);
                }
                continue;
            }
            if mult > 1 {
                let start = out.len();
                stack.push((cur, 1));
                // Evaluate one copy cleanly via recursion/loop below by expanding directly
                let mut single = Vec::new();
                self.expand_word(cur, &mut single);
                out.reserve(single.len() * (mult as usize));
                for _ in 0..mult {
                    out.extend_from_slice(&single);
                }
                let _ = start;
                continue;
            }
            match self.rules[(cur - 256) as usize] {
                Rule::Concat { left, right, .. } => {
                    stack.push((right, 1));
                    stack.push((left, 1));
                }
                Rule::Repeat { base, count, .. } => {
                    let start = out.len();
                    self.expand_word(base, out);
                    let unit = out.len() - start;
                    let total = unit * (count as usize);
                    out.resize(start + total, 0);
                    let mut filled = unit;
                    while filled < total {
                        let step = filled.min(total - filled);
                        out.copy_within(start..start + step, start + filled);
                        filled += step;
                    }
                }
            }
        }
    }

    /// Memoized first-occurrence RLSLP writer: expands `root` into `cycle_buf[0..period]`,
    /// then rotates by `(mark_offset + 1) % period` (`SHIFT = 1`) into `out[0..n]`,
    /// repeating the cycle if `period < n` (matching `src/cells.rs::write_cells`).
    pub fn write_block(
        &self,
        root: u32,
        mark_offset: u64,
        n: usize,
        out: &mut Vec<u8>,
        ctr: &mut Counters,
    ) {
        let period = self.len(root) as usize;
        assert!(period > 0 && period <= n);
        let mut cycle = vec![0u8; period];
        let mut first_pos = vec![NONE; self.rules.len()];

        // Iterative expansion with explicit frames: (node_id, dst_offset, repeat_total_len)
        // For Repeat(base, count): push a DoublingFrame after expanding `base` once!
        enum Frame {
            Expand {
                id: u32,
                dst: usize,
            },
            Double {
                dst: usize,
                unit: usize,
                total: usize,
            },
        }
        let mut stack = Vec::with_capacity(128);
        stack.push(Frame::Expand { id: root, dst: 0 });

        while let Some(frame) = stack.pop() {
            match frame {
                Frame::Double { dst, unit, total } => {
                    let mut filled = unit;
                    while filled < total {
                        let step = filled.min(total - filled);
                        cycle.copy_within(dst..dst + step, dst + filled);
                        ctr.writer_copies += 1;
                        ctr.writer_bytes_copied += step as u64;
                        filled += step;
                    }
                }
                Frame::Expand { id, dst } => {
                    ctr.writer_nodes_visited += 1;
                    if id < 256 {
                        cycle[dst] = id as u8;
                        continue;
                    }
                    let ridx = (id - 256) as usize;
                    let r = self.rules[ridx];
                    let rlen = r.len() as usize;
                    let fp = first_pos[ridx];
                    if fp != NONE {
                        let src = fp as usize;
                        cycle.copy_within(src..src + rlen, dst);
                        ctr.writer_copies += 1;
                        ctr.writer_bytes_copied += rlen as u64;
                        continue;
                    }
                    first_pos[ridx] = dst as u32;
                    match r {
                        Rule::Concat { left, right, .. } => {
                            let llen = self.len(left) as usize;
                            stack.push(Frame::Expand {
                                id: right,
                                dst: dst + llen,
                            });
                            stack.push(Frame::Expand { id: left, dst });
                        }
                        Rule::Repeat { base, count, len } => {
                            let unit = self.len(base) as usize;
                            let total = len as usize;
                            debug_assert_eq!(unit * count as usize, total);
                            if count > 1 {
                                stack.push(Frame::Double { dst, unit, total });
                            }
                            stack.push(Frame::Expand { id: base, dst });
                        }
                    }
                }
            }
        }

        // Rotate by SHIFT = 1 after mark_offset, then repeat to n if period < n.
        let shift = ((mark_offset as usize) + 1) % period;
        out.clear();
        out.resize(n, 0);
        let tail = period - shift;
        out[..tail].copy_from_slice(&cycle[shift..period]);
        out[tail..period].copy_from_slice(&cycle[..shift]);
        let mut filled = period;
        while filled < n {
            let step = filled.min(n - filled);
            out.copy_within(0..step, filled);
            filled += step;
        }
        ctr.writer_bytes_emitted += n as u64;
    }
}

/// Snapshot of live geometry and words for phase-by-phase equivalence testing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateSnapshot {
    pub top_order: Vec<u32>,
    pub bot_order: Vec<u32>,
    pub widths: Vec<u32>,    // indexed by position in top_order
    pub words: Vec<Vec<u8>>, // expanded bytes, indexed by position in top_order
    pub mark_top_pos: Option<usize>,
    pub mark_offset: u64,
}
