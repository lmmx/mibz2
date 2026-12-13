#![forbid(unsafe_code)]

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionMode {
    /// Arm L: plain lazy binary SLP tags (every composition creates a Cat node).
    LazySlp,
    /// Arm S: action-forest path slices with normal-form (head, slice) coalescing + Cat fallback.
    SliceForest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WordRef {
    Empty,
    Lit(u8),
    /// Path from ancestor `start` to descendant `end` (`start != end`) in forward forest:
    /// spells edges from `start` down to `end` in top-down order.
    FwdSlice {
        start: u32,
        end: u32,
    },
    /// Path from ancestor `start` to descendant `end` (`start != end`) in reverse forest:
    /// spells edges from `end` up to `start` in bottom-up order (prepended order).
    RevSlice {
        start: u32,
        end: u32,
    },
    /// Fallback binary concatenation node.
    Cat(u32),
}

impl WordRef {
    #[inline]
    pub fn is_empty(self) -> bool {
        matches!(self, WordRef::Empty)
    }
    #[inline]
    pub fn fwd_end(self) -> Option<u32> {
        match self {
            WordRef::FwdSlice { end, .. } => Some(end),
            _ => None,
        }
    }
    #[inline]
    pub fn rev_end(self) -> Option<u32> {
        match self {
            WordRef::RevSlice { end, .. } => Some(end),
            _ => None,
        }
    }
}

/// Two-part normal form for actions stored on treap nodes:
/// - On side 0 (F-side, left actions): represents `slice · rest` where `slice` is `Empty | RevSlice`.
/// - On side 1 (L-side, right actions): represents `rest · slice` where `slice` is `Empty | FwdSlice`.
/// Keeping the active slice exposed prevents non-empty `rest` from blocking slice coalescing!
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionTag {
    pub rest: WordRef,
    pub slice: WordRef,
}

impl ActionTag {
    pub const EMPTY: Self = Self {
        rest: WordRef::Empty,
        slice: WordRef::Empty,
    };
    #[inline]
    pub fn is_empty(self) -> bool {
        self.rest.is_empty() && self.slice.is_empty()
    }
    #[inline]
    pub fn from_slice(s: WordRef) -> Self {
        Self {
            rest: WordRef::Empty,
            slice: s,
        }
    }
    #[inline]
    pub fn from_rest(w: WordRef) -> Self {
        Self {
            rest: w,
            slice: WordRef::Empty,
        }
    }
    #[inline]
    pub fn slice_end(self, side: usize) -> Option<u32> {
        if side == 0 {
            self.slice.rev_end()
        } else {
            self.slice.fwd_end()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ForestEdge {
    pub parent: u32,
    pub word: WordRef,
    pub word_len: u32,
    pub prefix_len: u32,
    pub depth: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct CatNode {
    pub left: WordRef,
    pub right: WordRef,
    pub len: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AlgebraStats {
    pub fwd_edges: u64,
    pub rev_edges: u64,
    pub single_member_actions: u64,
    pub identity_composes: u64,
    pub normal_form_attach: u64,
    pub coalesced_composes: u64,
    pub cat_from_push: u64,
    pub cat_from_apply: u64,
    pub cat_from_assemble: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SliceEvalStats {
    /// Direct recursive expansion (counting every binary Cat and every forest edge step).
    pub direct_cat_visits: u64,
    pub direct_edge_steps: u64,
    /// HLD materialised shared-slice + copy-from-output evaluator:
    pub reachable_cats: u64,
    pub reachable_fwd_edges: u64,
    pub reachable_rev_edges: u64,
    /// Number of HLD chains materialised (those with strict reuse: emitted_bytes > active_bytes).
    pub materialised_chains: u64,
    /// Total scratch bytes written to materialise qualifying HLD chains (one-time cost).
    pub scratch_tape_bytes: u64,
    /// Total scratch bytes that COULD be eliminated because a single emitted slice covers the whole active span of its chain.
    pub zero_scratch_coverable_bytes: u64,
    /// Output emission commands:
    pub tape_slice_copies: u64,
    pub tape_slice_bytes: u64,
    pub out_cat_copies: u64,
    pub out_cat_bytes: u64,
    pub direct_inline_edge_steps: u64,
    pub eval_lit_writes: u64,
    pub eval_cat_expansions: u64,
    /// Total emission commands = tape_slice_copies + out_cat_copies + eval_lit_writes.
    pub total_emit_ops: u64,
}

pub struct WordAlgebra {
    pub mode: ActionMode,
    /// Index 0 is the virtual root of each forest.
    pub fwd: Vec<ForestEdge>,
    pub rev: Vec<ForestEdge>,
    pub cats: Vec<CatNode>,
    pub stats: AlgebraStats,
}

impl WordAlgebra {
    pub fn new(mode: ActionMode) -> Self {
        let root = ForestEdge {
            parent: 0,
            word: WordRef::Empty,
            word_len: 0,
            prefix_len: 0,
            depth: 0,
        };
        Self {
            mode,
            fwd: vec![root],
            rev: vec![root],
            cats: Vec::new(),
            stats: AlgebraStats::default(),
        }
    }

    #[inline]
    pub fn len(&self, w: WordRef) -> u32 {
        match w {
            WordRef::Empty => 0,
            WordRef::Lit(_) => 1,
            WordRef::FwdSlice { start, end } => {
                self.fwd[end as usize].prefix_len - self.fwd[start as usize].prefix_len
            }
            WordRef::RevSlice { start, end } => {
                self.rev[end as usize].prefix_len - self.rev[start as usize].prefix_len
            }
            WordRef::Cat(id) => self.cats[id as usize].len,
        }
    }

    #[inline]
    pub fn tag_len(&self, t: ActionTag) -> u32 {
        self.len(t.rest) + self.len(t.slice)
    }

    #[inline]
    fn mk_cat(
        &mut self,
        left: WordRef,
        right: WordRef,
        is_push: bool,
        is_assemble: bool,
    ) -> WordRef {
        if left.is_empty() {
            return right;
        }
        if right.is_empty() {
            return left;
        }
        let len = self.len(left) + self.len(right);
        let id = self.cats.len() as u32;
        self.cats.push(CatNode { left, right, len });
        if is_assemble {
            self.stats.cat_from_assemble += 1;
        } else if is_push {
            self.stats.cat_from_push += 1;
        } else {
            self.stats.cat_from_apply += 1;
        }
        WordRef::Cat(id)
    }

    /// Create an action tag for applying `word` to a list of `list_members` arcs on side `target_side`
    /// (`target_side == 1` for right action on L-list, `target_side == 0` for left action on F-list).
    /// Multi-member separation law: only `list_members >= 2` enters the shared action forest;
    /// 1-to-1 ties (`list_members == 1`) stay direct (`ActionTag::from_rest`) so single-use compound
    /// words never pollute shared tapes.
    #[inline]
    pub fn make_action(
        &mut self,
        target_side: usize,
        parent: u32,
        word: WordRef,
        list_members: u32,
    ) -> ActionTag {
        match self.mode {
            ActionMode::LazySlp => ActionTag::from_rest(word),
            ActionMode::SliceForest => {
                if list_members < 2 {
                    self.stats.single_member_actions += 1;
                    return ActionTag::from_rest(word);
                }
                let wlen = self.len(word);
                if target_side == 1 {
                    let p = self.fwd[parent as usize];
                    let id = self.fwd.len() as u32;
                    self.fwd.push(ForestEdge {
                        parent,
                        word,
                        word_len: wlen,
                        prefix_len: p.prefix_len + wlen,
                        depth: p.depth + 1,
                    });
                    self.stats.fwd_edges += 1;
                    ActionTag::from_slice(WordRef::FwdSlice {
                        start: parent,
                        end: id,
                    })
                } else {
                    let p = self.rev[parent as usize];
                    let id = self.rev.len() as u32;
                    self.rev.push(ForestEdge {
                        parent,
                        word,
                        word_len: wlen,
                        prefix_len: p.prefix_len + wlen,
                        depth: p.depth + 1,
                    });
                    self.stats.rev_edges += 1;
                    ActionTag::from_slice(WordRef::RevSlice {
                        start: parent,
                        end: id,
                    })
                }
            }
        }
    }

    /// Compose right actions (side 1): `(a.rest · a.slice) · (b.rest · b.slice)`.
    #[inline]
    pub fn compose_right(&mut self, a: ActionTag, b: ActionTag, is_push: bool) -> ActionTag {
        if a.is_empty() {
            self.stats.identity_composes += 1;
            return b;
        }
        if b.is_empty() {
            self.stats.identity_composes += 1;
            return a;
        }
        if b.rest.is_empty() {
            // b is pure FwdSlice!
            if a.slice.is_empty() {
                // (a.rest, Empty) · (Empty, b.slice) = (a.rest, b.slice) — 0 Cats!
                self.stats.normal_form_attach += 1;
                return ActionTag {
                    rest: a.rest,
                    slice: b.slice,
                };
            }
            if let (
                WordRef::FwdSlice { start: s1, end: e1 },
                WordRef::FwdSlice { start: s2, end: e2 },
            ) = (a.slice, b.slice)
            {
                if e1 == s2 {
                    self.stats.coalesced_composes += 1;
                    return ActionTag {
                        rest: a.rest,
                        slice: WordRef::FwdSlice { start: s1, end: e2 },
                    };
                }
            }
            // Mismatched endpoints: absorb a.slice into a.rest, keep b.slice exposed!
            let new_rest = self.mk_cat(a.rest, a.slice, is_push, false);
            ActionTag {
                rest: new_rest,
                slice: b.slice,
            }
        } else {
            // b has non-empty rest: flush a into rest, append b.rest, keep b.slice exposed!
            let a_flat = self.mk_cat(a.rest, a.slice, is_push, false);
            let new_rest = self.mk_cat(a_flat, b.rest, is_push, false);
            ActionTag {
                rest: new_rest,
                slice: b.slice,
            }
        }
    }

    /// Compose left actions (side 0): `(delta.slice · delta.rest) · (existing.slice · existing.rest)`.
    #[inline]
    pub fn compose_left(
        &mut self,
        delta: ActionTag,
        existing: ActionTag,
        is_push: bool,
    ) -> ActionTag {
        if existing.is_empty() {
            self.stats.identity_composes += 1;
            return delta;
        }
        if delta.is_empty() {
            self.stats.identity_composes += 1;
            return existing;
        }
        if delta.rest.is_empty() {
            // delta is pure RevSlice!
            if existing.slice.is_empty() {
                // (delta.slice, Empty) · (Empty, existing.rest) = (delta.slice, existing.rest) — 0 Cats!
                self.stats.normal_form_attach += 1;
                return ActionTag {
                    rest: existing.rest,
                    slice: delta.slice,
                };
            }
            if let (
                WordRef::RevSlice { start: s2, end: e2 },
                WordRef::RevSlice { start: s1, end: e1 },
            ) = (delta.slice, existing.slice)
            {
                if e1 == s2 {
                    self.stats.coalesced_composes += 1;
                    return ActionTag {
                        rest: existing.rest,
                        slice: WordRef::RevSlice { start: s1, end: e2 },
                    };
                }
            }
            // Mismatched endpoints: absorb existing.slice into existing.rest, keep delta.slice exposed!
            let new_rest = self.mk_cat(existing.slice, existing.rest, is_push, false);
            ActionTag {
                rest: new_rest,
                slice: delta.slice,
            }
        } else {
            // delta has non-empty rest: flatten existing, prepend delta.rest, keep delta.slice exposed!
            let ex_flat = self.mk_cat(existing.slice, existing.rest, is_push, false);
            let new_rest = self.mk_cat(delta.rest, ex_flat, is_push, false);
            ActionTag {
                rest: new_rest,
                slice: delta.slice,
            }
        }
    }

    /// Assemble full word `P · W0 · S` when suppressing solitary arc `d`.
    #[inline]
    pub fn assemble(
        &mut self,
        left_act: ActionTag,
        base: WordRef,
        right_act: ActionTag,
    ) -> WordRef {
        let p = self.mk_cat(left_act.slice, left_act.rest, false, true);
        let s = self.mk_cat(right_act.rest, right_act.slice, false, true);
        let mut cur = base;
        if !p.is_empty() {
            cur = self.mk_cat(p, cur, false, true);
        }
        if !s.is_empty() {
            cur = self.mk_cat(cur, s, false, true);
        }
        cur
    }

    /// Direct recursive expansion (exact semantic oracle for WordRef).
    pub fn eval_direct(&self, root: WordRef, out: &mut Vec<u8>) -> (u64, u64) {
        let mut cat_visits = 0u64;
        let mut edge_steps = 0u64;
        let mut stack = vec![root];
        let mut tmp_path = Vec::new();
        while let Some(w) = stack.pop() {
            match w {
                WordRef::Empty => {}
                WordRef::Lit(c) => {
                    out.push(c);
                }
                WordRef::Cat(id) => {
                    cat_visits += 1;
                    let c = self.cats[id as usize];
                    stack.push(c.right);
                    stack.push(c.left);
                }
                WordRef::FwdSlice { start, end } => {
                    let mut cur = end;
                    while cur != start {
                        edge_steps += 1;
                        let e = self.fwd[cur as usize];
                        stack.push(e.word);
                        cur = e.parent;
                    }
                }
                WordRef::RevSlice { start, end } => {
                    tmp_path.clear();
                    let mut cur = end;
                    while cur != start {
                        edge_steps += 1;
                        let e = self.rev[cur as usize];
                        tmp_path.push(e.word);
                        cur = e.parent;
                    }
                    for &ew in tmp_path.iter().rev() {
                        stack.push(ew);
                    }
                }
            }
        }
        (cat_visits, edge_steps)
    }

    /// HLD-based materialised shared-slice evaluator (with strict reuse filter & copy-from-output Cats).
    /// Verifies byte-exact equality against `eval_direct`.
    pub fn eval_hld_and_score(&self, root: WordRef) -> (Vec<u8>, SliceEvalStats) {
        let total_n = self.len(root) as usize;
        let mut direct_out = Vec::with_capacity(total_n);
        let (dc, de) = self.eval_direct(root, &mut direct_out);

        let mut st = SliceEvalStats {
            direct_cat_visits: dc,
            direct_edge_steps: de,
            ..Default::default()
        };

        let fwd_hld = ForestHld::build(&self.fwd, false);
        let rev_hld = ForestHld::build(&self.rev, true);

        let mut cat_seen = vec![false; self.cats.len()];
        let mut fwd_edge_uses = vec![0u32; self.fwd.len()];
        let mut rev_edge_uses = vec![0u32; self.rev.len()];
        let mut fwd_chain_stat = vec![ChainUsage::default(); fwd_hld.chains.len()];
        let mut rev_chain_stat = vec![ChainUsage::default(); rev_hld.chains.len()];

        {
            let mut stack = vec![root];
            let mut segs: Vec<(usize, usize, usize)> = Vec::new();
            while let Some(w) = stack.pop() {
                match w {
                    WordRef::Empty | WordRef::Lit(_) => {}
                    WordRef::Cat(id) => {
                        let idx = id as usize;
                        if !cat_seen[idx] {
                            cat_seen[idx] = true;
                            st.reachable_cats += 1;
                            let c = self.cats[idx];
                            stack.push(c.right);
                            stack.push(c.left);
                        }
                    }
                    WordRef::FwdSlice { start, end } => {
                        segs.clear();
                        fwd_hld.decompose(start, end, &mut segs);
                        for &(cid, lo, hi) in &segs {
                            let bytes = fwd_hld.segment_bytes(cid, lo, hi);
                            fwd_chain_stat[cid].record(lo, hi, bytes);
                            let nodes = &fwd_hld.chains[cid].nodes[lo..hi];
                            for &u in nodes {
                                let prev = fwd_edge_uses[u as usize];
                                fwd_edge_uses[u as usize] = prev.saturating_add(1);
                                if prev == 0 {
                                    st.reachable_fwd_edges += 1;
                                    stack.push(self.fwd[u as usize].word);
                                }
                            }
                        }
                    }
                    WordRef::RevSlice { start, end } => {
                        segs.clear();
                        rev_hld.decompose(start, end, &mut segs);
                        for &(cid, lo, hi) in &segs {
                            let bytes = rev_hld.segment_bytes(cid, lo, hi);
                            rev_chain_stat[cid].record(lo, hi, bytes);
                            let nodes = &rev_hld.chains[cid].nodes[lo..hi];
                            for &u in nodes {
                                let prev = rev_edge_uses[u as usize];
                                rev_edge_uses[u as usize] = prev.saturating_add(1);
                                if prev == 0 {
                                    st.reachable_rev_edges += 1;
                                    stack.push(self.rev[u as usize].word);
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut fwd_mat: Vec<Option<MaterialisedChain>> =
            (0..fwd_hld.chains.len()).map(|_| None).collect();
        let mut rev_mat: Vec<Option<MaterialisedChain>> =
            (0..rev_hld.chains.len()).map(|_| None).collect();

        for (cid, u) in fwd_chain_stat.iter().enumerate() {
            if u.slice_count >= 2 {
                let active_bytes = fwd_hld.segment_bytes(cid, u.min_lo, u.max_hi);
                if u.emitted_bytes > active_bytes as u64 && active_bytes > 0 {
                    st.materialised_chains += 1;
                    st.scratch_tape_bytes += active_bytes as u64;
                    if u.max_single_slice_bytes == active_bytes {
                        st.zero_scratch_coverable_bytes += active_bytes as u64;
                    }
                    let nodes = &fwd_hld.chains[cid].nodes[u.min_lo..u.max_hi];
                    let mut buf = Vec::with_capacity(active_bytes as usize);
                    let mut offs = Vec::with_capacity(nodes.len() + 1);
                    offs.push(0usize);
                    for &node in nodes {
                        self.eval_direct(self.fwd[node as usize].word, &mut buf);
                        offs.push(buf.len());
                    }
                    debug_assert_eq!(buf.len(), active_bytes as usize);
                    fwd_mat[cid] = Some(MaterialisedChain {
                        base_idx: u.min_lo,
                        offs,
                        buf,
                    });
                }
            }
        }

        for (cid, u) in rev_chain_stat.iter().enumerate() {
            if u.slice_count >= 2 {
                let active_bytes = rev_hld.segment_bytes(cid, u.min_lo, u.max_hi);
                if u.emitted_bytes > active_bytes as u64 && active_bytes > 0 {
                    st.materialised_chains += 1;
                    st.scratch_tape_bytes += active_bytes as u64;
                    if u.max_single_slice_bytes == active_bytes {
                        st.zero_scratch_coverable_bytes += active_bytes as u64;
                    }
                    let nodes = &rev_hld.chains[cid].nodes[u.min_lo..u.max_hi];
                    let mut buf = Vec::with_capacity(active_bytes as usize);
                    let mut offs = Vec::with_capacity(nodes.len() + 1);
                    offs.push(0usize);
                    for &node in nodes {
                        self.eval_direct(self.rev[node as usize].word, &mut buf);
                        offs.push(buf.len());
                    }
                    debug_assert_eq!(buf.len(), active_bytes as usize);
                    rev_mat[cid] = Some(MaterialisedChain {
                        base_idx: u.min_lo,
                        offs,
                        buf,
                    });
                }
            }
        }

        let mut out = Vec::with_capacity(total_n);
        let mut cat_pos: HashMap<u32, usize> = HashMap::new();
        enum Frame {
            Word(WordRef),
            RecordCat(u32, usize),
        }
        let mut stack = vec![Frame::Word(root)];
        let mut segs: Vec<(usize, usize, usize)> = Vec::new();

        while let Some(frame) = stack.pop() {
            match frame {
                Frame::RecordCat(id, start) => {
                    cat_pos.insert(id, start);
                }
                Frame::Word(w) => match w {
                    WordRef::Empty => {}
                    WordRef::Lit(c) => {
                        out.push(c);
                        st.eval_lit_writes += 1;
                    }
                    WordRef::Cat(id) => {
                        if let Some(&src) = cat_pos.get(&id) {
                            let len = self.cats[id as usize].len as usize;
                            st.out_cat_copies += 1;
                            st.out_cat_bytes += len as u64;
                            let dst = out.len();
                            out.resize(dst + len, 0);
                            out.copy_within(src..src + len, dst);
                        } else {
                            st.eval_cat_expansions += 1;
                            let start = out.len();
                            let c = self.cats[id as usize];
                            stack.push(Frame::RecordCat(id, start));
                            stack.push(Frame::Word(c.right));
                            stack.push(Frame::Word(c.left));
                        }
                    }
                    WordRef::FwdSlice { start, end } => {
                        segs.clear();
                        fwd_hld.decompose(start, end, &mut segs);
                        let all_mat = segs.iter().all(|&(cid, _, _)| fwd_mat[cid].is_some());
                        if all_mat {
                            for &(cid, lo, hi) in &segs {
                                let mc = fwd_mat[cid].as_ref().unwrap();
                                let b0 = mc.offs[lo - mc.base_idx];
                                let b1 = mc.offs[hi - mc.base_idx];
                                out.extend_from_slice(&mc.buf[b0..b1]);
                                st.tape_slice_copies += 1;
                                st.tape_slice_bytes += (b1 - b0) as u64;
                            }
                        } else {
                            for &(cid, lo, hi) in segs.iter().rev() {
                                if fwd_mat[cid].is_some() {
                                    let nodes = &fwd_hld.chains[cid].nodes;
                                    let sub_end = nodes[hi - 1];
                                    let sub_start = self.fwd[nodes[lo] as usize].parent;
                                    stack.push(Frame::Word(WordRef::FwdSlice {
                                        start: sub_start,
                                        end: sub_end,
                                    }));
                                } else {
                                    let nodes = &fwd_hld.chains[cid].nodes[lo..hi];
                                    for &u in nodes.iter().rev() {
                                        st.direct_inline_edge_steps += 1;
                                        stack.push(Frame::Word(self.fwd[u as usize].word));
                                    }
                                }
                            }
                        }
                    }
                    WordRef::RevSlice { start, end } => {
                        segs.clear();
                        rev_hld.decompose(start, end, &mut segs);
                        let all_mat = segs.iter().all(|&(cid, _, _)| rev_mat[cid].is_some());
                        if all_mat {
                            for &(cid, lo, hi) in &segs {
                                let mc = rev_mat[cid].as_ref().unwrap();
                                let b0 = mc.offs[lo - mc.base_idx];
                                let b1 = mc.offs[hi - mc.base_idx];
                                out.extend_from_slice(&mc.buf[b0..b1]);
                                st.tape_slice_copies += 1;
                                st.tape_slice_bytes += (b1 - b0) as u64;
                            }
                        } else {
                            for &(cid, lo, hi) in segs.iter().rev() {
                                if rev_mat[cid].is_some() {
                                    let nodes = &rev_hld.chains[cid].nodes;
                                    let sub_end = nodes[lo];
                                    let sub_start = self.rev[nodes[hi - 1] as usize].parent;
                                    stack.push(Frame::Word(WordRef::RevSlice {
                                        start: sub_start,
                                        end: sub_end,
                                    }));
                                } else {
                                    let nodes = &rev_hld.chains[cid].nodes[lo..hi];
                                    for &u in nodes.iter().rev() {
                                        st.direct_inline_edge_steps += 1;
                                        stack.push(Frame::Word(self.rev[u as usize].word));
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }

        assert_eq!(
            out, direct_out,
            "HLD materialised slice evaluation mismatch!"
        );
        st.total_emit_ops = st.tape_slice_copies + st.out_cat_copies + st.eval_lit_writes;
        (out, st)
    }
}

#[derive(Clone, Copy, Debug)]
struct ChainUsage {
    slice_count: u64,
    emitted_bytes: u64,
    min_lo: usize,
    max_hi: usize,
    max_single_slice_bytes: u32,
}

impl Default for ChainUsage {
    fn default() -> Self {
        Self {
            slice_count: 0,
            emitted_bytes: 0,
            min_lo: usize::MAX,
            max_hi: 0,
            max_single_slice_bytes: 0,
        }
    }
}

impl ChainUsage {
    fn record(&mut self, lo: usize, hi: usize, bytes: u32) {
        self.slice_count += 1;
        self.emitted_bytes += bytes as u64;
        if lo < self.min_lo {
            self.min_lo = lo;
        }
        if hi > self.max_hi {
            self.max_hi = hi;
        }
        if bytes > self.max_single_slice_bytes {
            self.max_single_slice_bytes = bytes;
        }
    }
}

struct MaterialisedChain {
    base_idx: usize,
    offs: Vec<usize>,
    buf: Vec<u8>,
}

struct HldChain {
    nodes: Vec<u32>,
    pref_bytes: Vec<u32>,
    head: u32,
}

struct ForestHld {
    is_rev: bool,
    parent: Vec<u32>,
    chain_id: Vec<u32>,
    pos_in_chain: Vec<u32>,
    chains: Vec<HldChain>,
}

impl ForestHld {
    fn build(edges: &[ForestEdge], is_rev: bool) -> Self {
        let m = edges.len();
        let mut parent = vec![0u32; m];
        let mut sub_sz = vec![1u32; m];
        let mut heavy = vec![0u32; m];
        let mut heavy_sz = vec![0u32; m];

        for i in 1..m {
            parent[i] = edges[i].parent;
        }
        for i in (1..m).rev() {
            let p = parent[i] as usize;
            let sz = sub_sz[i];
            if p > 0 {
                sub_sz[p] += sz;
                if sz > heavy_sz[p] {
                    heavy_sz[p] = sz;
                    heavy[p] = i as u32;
                }
            }
        }

        let mut chain_id = vec![u32::MAX; m];
        let mut pos_in_chain = vec![0u32; m];
        let mut chains: Vec<HldChain> = Vec::new();

        for i in 1..m {
            let p = parent[i] as usize;
            if p == 0 || heavy[p] != i as u32 {
                let cid = chains.len() as u32;
                let mut nodes = Vec::new();
                let mut cur = i as u32;
                while cur != 0 {
                    nodes.push(cur);
                    cur = heavy[cur as usize];
                }
                if is_rev {
                    nodes.reverse();
                }
                let mut pref_bytes = Vec::with_capacity(nodes.len() + 1);
                pref_bytes.push(0);
                let mut acc = 0u32;
                for (idx, &u) in nodes.iter().enumerate() {
                    chain_id[u as usize] = cid;
                    pos_in_chain[u as usize] = idx as u32;
                    acc += edges[u as usize].word_len;
                    pref_bytes.push(acc);
                }
                chains.push(HldChain {
                    nodes,
                    pref_bytes,
                    head: i as u32,
                });
            }
        }

        Self {
            is_rev,
            parent,
            chain_id,
            pos_in_chain,
            chains,
        }
    }

    #[inline]
    fn segment_bytes(&self, cid: usize, lo: usize, hi: usize) -> u32 {
        let p = &self.chains[cid].pref_bytes;
        p[hi] - p[lo]
    }

    fn decompose(&self, start: u32, end: u32, out: &mut Vec<(usize, usize, usize)>) {
        let mut cur = end;
        let start_cid = if start == 0 {
            u32::MAX
        } else {
            self.chain_id[start as usize]
        };
        while cur != start {
            let cid = self.chain_id[cur as usize];
            let ch = &self.chains[cid as usize];
            if cid == start_cid {
                let p_cur = self.pos_in_chain[cur as usize] as usize;
                let p_start = self.pos_in_chain[start as usize] as usize;
                if !self.is_rev {
                    out.push((cid as usize, p_start + 1, p_cur + 1));
                } else {
                    out.push((cid as usize, p_cur, p_start));
                }
                break;
            } else {
                let p_cur = self.pos_in_chain[cur as usize] as usize;
                if !self.is_rev {
                    out.push((cid as usize, 0, p_cur + 1));
                } else {
                    out.push((cid as usize, p_cur, ch.nodes.len()));
                }
                cur = self.parent[ch.head as usize];
            }
        }
        if !self.is_rev {
            out.reverse();
        }
    }
}
