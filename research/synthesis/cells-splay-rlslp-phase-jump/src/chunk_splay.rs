#![forbid(unsafe_code)]

use std::time::Instant;

use crate::grammar::{Counters, Grammar, RunBlock, StateSnapshot, NONE};
use crate::splay::{PhaseEvent, StopKind};

pub const CHUNK_CAP: usize = 16;
const INIT_CHUNK: usize = 12;

#[derive(Clone, Copy, Debug)]
struct Chunk {
    parent: u32,
    ch: [u32; 2],
    bands: [u32; CHUNK_CAP],
    len: u8,
    own_sum: u64,
    sum: u64,
    count: u32,
    tag: u32,
}

impl Default for Chunk {
    fn default() -> Self {
        Self {
            parent: NONE,
            ch: [NONE, NONE],
            bands: [NONE; CHUNK_CAP],
            len: 0,
            own_sum: 0,
            sum: 0,
            count: 0,
            tag: NONE,
        }
    }
}

/// Cache-friendly B=16 chunked ordered-boundary splay tree (mark-crossing) with RLSLP power-tags.
pub struct ChunkSplayEngine {
    pub n: usize,
    pub d: usize,
    chunks: [Vec<Chunk>; 2],
    free: [Vec<u32>; 2],
    roots: [u32; 2],
    loc: [Vec<u32>; 2],

    width: Vec<u32>,
    word: Vec<u32>,
    is_mark: Vec<bool>,
    mark_band: u32,
    mark_offset: u64,

    pub grammar: Grammar,
    pub ctr: Counters,
    path_buf: Vec<u32>,

    pub done: bool,
    pub root_word: u32,
    pub root_mark_off: u64,
}

impl ChunkSplayEngine {
    pub fn new(blk: &RunBlock) -> Self {
        let t0 = Instant::now();
        let d = blk.d();
        let mut ctr = Counters::default();
        let width = blk.widths.clone();
        let word: Vec<u32> = blk.bytes.iter().map(|&b| b as u32).collect();
        let mut is_mark = vec![false; d];
        is_mark[blk.mark_band as usize] = true;

        let top_order: Vec<u32> = (0..d as u32).collect();
        let bot_order = blk.initial_bottom_order();

        let mut chunks_top = Vec::with_capacity(d / INIT_CHUNK + 8);
        let mut chunks_bot = Vec::with_capacity(d / INIT_CHUNK + 8);
        let mut loc_top = vec![NONE; d];
        let mut loc_bot = vec![NONE; d];

        let top_root =
            Self::build_chunks(&top_order, &width, &mut chunks_top, &mut loc_top, &mut ctr);
        let bot_root =
            Self::build_chunks(&bot_order, &width, &mut chunks_bot, &mut loc_bot, &mut ctr);
        ctr.build_ns = t0.elapsed().as_nanos() as u64;

        Self {
            n: blk.n,
            d,
            chunks: [chunks_top, chunks_bot],
            free: [Vec::new(), Vec::new()],
            roots: [top_root, bot_root],
            loc: [loc_top, loc_bot],
            width,
            word,
            is_mark,
            mark_band: blk.mark_band,
            mark_offset: 0,
            grammar: Grammar::with_capacity(d * 2),
            ctr,
            path_buf: Vec::with_capacity(64),
            done: false,
            root_word: NONE,
            root_mark_off: 0,
        }
    }

    fn build_chunks(
        order: &[u32],
        width: &[u32],
        chunks: &mut Vec<Chunk>,
        loc: &mut [u32],
        ctr: &mut Counters,
    ) -> u32 {
        let mut cids = Vec::with_capacity((order.len() + INIT_CHUNK - 1) / INIT_CHUNK);
        for slice in order.chunks(INIT_CHUNK) {
            let cid = chunks.len() as u32;
            let mut ch = Chunk::default();
            ch.len = slice.len() as u8;
            let mut os = 0u64;
            for (i, &b) in slice.iter().enumerate() {
                ch.bands[i] = b;
                loc[b as usize] = cid;
                os += width[b as usize] as u64;
                ctr.init_width_reads += 1;
            }
            ch.own_sum = os;
            ch.sum = os;
            ch.count = slice.len() as u32;
            chunks.push(ch);
            ctr.init_slot_writes += 1;
            cids.push(cid);
        }
        Self::link_balanced(&cids, chunks, ctr)
    }

    fn link_balanced(cids: &[u32], chunks: &mut [Chunk], ctr: &mut Counters) -> u32 {
        if cids.is_empty() {
            return NONE;
        }
        let mid = cids.len() / 2;
        let u = cids[mid];
        let l = Self::link_balanced(&cids[..mid], chunks, ctr);
        let r = Self::link_balanced(&cids[mid + 1..], chunks, ctr);
        let mut sum = chunks[u as usize].own_sum;
        let mut count = chunks[u as usize].len as u32;
        if l != NONE {
            chunks[l as usize].parent = u;
            sum += chunks[l as usize].sum;
            count += chunks[l as usize].count;
            ctr.init_width_reads += 1;
        }
        if r != NONE {
            chunks[r as usize].parent = u;
            sum += chunks[r as usize].sum;
            count += chunks[r as usize].count;
            ctr.init_width_reads += 1;
        }
        chunks[u as usize].ch = [l, r];
        chunks[u as usize].parent = NONE;
        chunks[u as usize].sum = sum;
        chunks[u as usize].count = count;
        ctr.init_slot_writes += 1;
        u
    }

    #[inline]
    fn alloc_chunk(&mut self, side: usize) -> u32 {
        if let Some(cid) = self.free[side].pop() {
            self.chunks[side][cid as usize] = Chunk::default();
            cid
        } else {
            let cid = self.chunks[side].len() as u32;
            self.chunks[side].push(Chunk::default());
            cid
        }
    }

    #[inline]
    fn pull(&mut self, side: usize, c: u32) {
        let cu = c as usize;
        let l = self.chunks[side][cu].ch[0];
        let r = self.chunks[side][cu].ch[1];
        let mut sum = self.chunks[side][cu].own_sum;
        let mut count = self.chunks[side][cu].len as u32;
        let mut reads = 1u64;
        if l != NONE {
            let nl = &self.chunks[side][l as usize];
            sum += nl.sum;
            count += nl.count;
            reads += 1;
        }
        if r != NONE {
            let nr = &self.chunks[side][r as usize];
            sum += nr.sum;
            count += nr.count;
            reads += 1;
        }
        let nu = &mut self.chunks[side][cu];
        nu.sum = sum;
        nu.count = count;
        self.ctr.maint_width_reads += reads;
        self.ctr.induce_width_reads += reads;
        self.ctr.induce_slot_writes += 1;
    }

    #[inline]
    fn apply_tag(&mut self, side: usize, c: u32, tag: u32) {
        if c == NONE || tag == NONE {
            return;
        }
        let cur = self.chunks[side][c as usize].tag;
        if cur == NONE {
            self.chunks[side][c as usize].tag = tag;
        } else {
            let composed = if side == 1 {
                self.grammar.concat(tag, cur, false, &mut self.ctr)
            } else {
                self.grammar.concat(cur, tag, false, &mut self.ctr)
            };
            self.chunks[side][c as usize].tag = composed;
            self.ctr.tag_composes += 1;
        }
        self.ctr.induce_slot_writes += 1;
    }

    #[inline]
    fn push(&mut self, side: usize, c: u32) {
        let tag = self.chunks[side][c as usize].tag;
        if tag == NONE {
            return;
        }
        self.chunks[side][c as usize].tag = NONE;
        self.ctr.tag_pushes += 1;
        let cu = c as usize;
        let len = self.chunks[side][cu].len as usize;
        let bands = self.chunks[side][cu].bands;
        let tag_len = self.grammar.len(tag);
        for &b in &bands[..len] {
            let bu = b as usize;
            let m = self.is_mark[bu];
            if side == 1 {
                self.word[bu] = self.grammar.concat(tag, self.word[bu], m, &mut self.ctr);
                if m {
                    self.mark_offset += tag_len;
                }
            } else {
                self.word[bu] = self.grammar.concat(self.word[bu], tag, m, &mut self.ctr);
            }
            self.ctr.induce_slot_writes += 1;
        }
        let [c0, c1] = self.chunks[side][cu].ch;
        if c0 != NONE {
            self.apply_tag(side, c0, tag);
        }
        if c1 != NONE {
            self.apply_tag(side, c1, tag);
        }
    }

    fn rotate(&mut self, side: usize, x: u32) {
        let p = self.chunks[side][x as usize].parent;
        let g = self.chunks[side][p as usize].parent;
        let dir = usize::from(self.chunks[side][p as usize].ch[1] == x);
        let b = self.chunks[side][x as usize].ch[dir ^ 1];

        self.chunks[side][p as usize].ch[dir] = b;
        if b != NONE {
            self.chunks[side][b as usize].parent = p;
        }
        self.chunks[side][x as usize].ch[dir ^ 1] = p;
        self.chunks[side][p as usize].parent = x;
        self.chunks[side][x as usize].parent = g;
        if g != NONE {
            let gdir = usize::from(self.chunks[side][g as usize].ch[1] == p);
            self.chunks[side][g as usize].ch[gdir] = x;
        }
        self.ctr.splay_rotations += 1;
        self.ctr.induce_slot_writes += 2;
        self.pull(side, p);
        self.pull(side, x);
    }

    fn splay_detached(&mut self, side: usize, x: u32) {
        self.path_buf.clear();
        let mut cur = x;
        while cur != NONE {
            self.path_buf.push(cur);
            cur = self.chunks[side][cur as usize].parent;
        }
        for i in (0..self.path_buf.len()).rev() {
            let u = self.path_buf[i];
            self.push(side, u);
        }

        while self.chunks[side][x as usize].parent != NONE {
            let p = self.chunks[side][x as usize].parent;
            let g = self.chunks[side][p as usize].parent;
            if g == NONE {
                self.rotate(side, x);
            } else {
                let p_dir = self.chunks[side][g as usize].ch[1] == p;
                let x_dir = self.chunks[side][p as usize].ch[1] == x;
                if p_dir == x_dir {
                    self.rotate(side, p);
                    self.rotate(side, x);
                } else {
                    self.rotate(side, x);
                    self.rotate(side, x);
                }
            }
        }
    }

    #[inline]
    fn splay_root(&mut self, side: usize, x: u32) {
        self.splay_detached(side, x);
        self.roots[side] = x;
    }

    fn rightmost_splay(&mut self, side: usize, mut r: u32, is_whole_tree: bool) -> u32 {
        debug_assert!(r != NONE);
        loop {
            self.push(side, r);
            let rc = self.chunks[side][r as usize].ch[1];
            if rc == NONE {
                break;
            }
            r = rc;
        }
        self.splay_detached(side, r);
        if is_whole_tree {
            self.roots[side] = r;
        }
        r
    }

    fn leftmost_splay(&mut self, side: usize, mut r: u32) -> u32 {
        debug_assert!(r != NONE);
        loop {
            self.push(side, r);
            let lc = self.chunks[side][r as usize].ch[0];
            if lc == NONE {
                break;
            }
            r = lc;
        }
        self.splay_detached(side, r);
        r
    }

    /// Join two disjoint detached subtrees `left` and `right`, coalescing boundary chunks
    /// when their combined length fits in `CHUNK_CAP` to keep chunk utilization high.
    fn join_detached(&mut self, side: usize, left: u32, right: u32) -> u32 {
        if left == NONE {
            return right;
        }
        if right == NONE {
            return left;
        }
        let rm = self.rightmost_splay(side, left, false);
        debug_assert_eq!(self.chunks[side][rm as usize].ch[1], NONE);
        debug_assert_eq!(self.chunks[side][rm as usize].tag, NONE);

        // Coalesce if rm is at most half full
        if (self.chunks[side][rm as usize].len as usize) <= CHUNK_CAP / 2 {
            let lm = self.leftmost_splay(side, right);
            debug_assert_eq!(self.chunks[side][lm as usize].ch[0], NONE);
            debug_assert_eq!(self.chunks[side][lm as usize].tag, NONE);
            let l1 = self.chunks[side][rm as usize].len as usize;
            let l2 = self.chunks[side][lm as usize].len as usize;
            if l1 + l2 <= CHUNK_CAP {
                let lm_bands = self.chunks[side][lm as usize].bands;
                let lm_own = self.chunks[side][lm as usize].own_sum;
                let lm_rc = self.chunks[side][lm as usize].ch[1];
                for i in 0..l2 {
                    let b = lm_bands[i];
                    self.chunks[side][rm as usize].bands[l1 + i] = b;
                    self.loc[side][b as usize] = rm;
                }
                self.chunks[side][rm as usize].len = (l1 + l2) as u8;
                self.chunks[side][rm as usize].own_sum += lm_own;
                self.chunks[side][rm as usize].ch[1] = lm_rc;
                if lm_rc != NONE {
                    self.chunks[side][lm_rc as usize].parent = rm;
                }
                self.free[side].push(lm);
                self.ctr.chunk_merges += 1;
                self.ctr.induce_slot_writes += 1;
                self.pull(side, rm);
                return rm;
            }
            // Did not fit; lm is now root of right
            self.chunks[side][rm as usize].ch[1] = lm;
            self.chunks[side][lm as usize].parent = rm;
            self.ctr.induce_slot_writes += 1;
            self.pull(side, rm);
            return rm;
        }

        self.chunks[side][rm as usize].ch[1] = right;
        self.chunks[side][right as usize].parent = rm;
        self.ctr.induce_slot_writes += 1;
        self.pull(side, rm);
        rm
    }

    fn flush_both(&mut self, b: u32) {
        let c0 = self.loc[0][b as usize];
        self.splay_root(0, c0);
        self.push(0, c0);
        let c1 = self.loc[1][b as usize];
        self.splay_root(1, c1);
        self.push(1, c1);
    }

    /// Split chunk `c` (already pushed, `tag == NONE`) keeping `0..=keep_last` in `c`,
    /// moving `keep_last + 1..len` into a newly allocated detached chunk returned (or `NONE` if empty).
    fn split_chunk_after(&mut self, side: usize, c: u32, keep_last: usize) -> u32 {
        let len = self.chunks[side][c as usize].len as usize;
        debug_assert!(keep_last < len);
        if keep_last + 1 == len {
            return NONE;
        }
        let right_cid = self.alloc_chunk(side);
        let bands = self.chunks[side][c as usize].bands;
        let rlen = len - (keep_last + 1);
        let mut r_own = 0u64;
        for i in 0..rlen {
            let b = bands[keep_last + 1 + i];
            self.chunks[side][right_cid as usize].bands[i] = b;
            self.loc[side][b as usize] = right_cid;
            r_own += self.width[b as usize] as u64;
            self.ctr.maint_width_reads += 1;
            self.ctr.induce_width_reads += 1;
        }
        self.chunks[side][right_cid as usize].len = rlen as u8;
        self.chunks[side][right_cid as usize].own_sum = r_own;
        self.chunks[side][right_cid as usize].sum = r_own;
        self.chunks[side][right_cid as usize].count = rlen as u32;

        self.chunks[side][c as usize].len = (keep_last + 1) as u8;
        self.chunks[side][c as usize].own_sum -= r_own;
        self.ctr.chunk_splits += 1;
        self.ctr.induce_slot_writes += 2;
        right_cid
    }

    fn pop_rightmost_band(&mut self, side: usize, b: u32) {
        let c = self.loc[side][b as usize];
        self.splay_root(side, c);
        self.push(side, c);
        debug_assert_eq!(self.chunks[side][c as usize].ch[1], NONE);
        let len = self.chunks[side][c as usize].len as usize;
        debug_assert_eq!(self.chunks[side][c as usize].bands[len - 1], b);
        self.loc[side][b as usize] = NONE;
        if len > 1 {
            self.chunks[side][c as usize].len = (len - 1) as u8;
            self.chunks[side][c as usize].own_sum -= self.width[b as usize] as u64;
            self.pull(side, c);
        } else {
            let lc = self.chunks[side][c as usize].ch[0];
            if lc != NONE {
                self.chunks[side][lc as usize].parent = NONE;
            }
            self.roots[side] = lc;
            self.free[side].push(c);
            self.ctr.induce_slot_writes += 1;
        }
    }

    /// Predecessor search inside detached `z_root` for `rem < sum(z_root)`.
    /// Returns `(u_root, v_root, z_star_band)`.
    fn split_suffix_by_width(&mut self, side: usize, z_root: u32, mut rem: u64) -> (u32, u32, u32) {
        let mut cur = z_root;
        loop {
            self.push(side, cur);
            let rc = self.chunks[side][cur as usize].ch[1];
            let rsum = if rc != NONE {
                self.ctr.search_width_reads += 1;
                self.ctr.induce_width_reads += 1;
                self.chunks[side][rc as usize].sum
            } else {
                0
            };
            if rsum > rem {
                cur = rc;
            } else {
                self.ctr.search_width_reads += 1;
                self.ctr.induce_width_reads += 1;
                let os = self.chunks[side][cur as usize].own_sum;
                if rsum + os > rem {
                    // z_star is inside chunk `cur`!
                    rem -= rsum;
                    break;
                } else {
                    rem -= rsum + os;
                    cur = self.chunks[side][cur as usize].ch[0];
                    debug_assert!(cur != NONE);
                }
            }
        }
        // Scan backwards inside chunk `cur` (<= 16 entries in L1 cache)
        let len = self.chunks[side][cur as usize].len as usize;
        let bands = self.chunks[side][cur as usize].bands;
        let mut acc = 0u64;
        let mut split_idx = 0usize;
        for i in (0..len).rev() {
            self.ctr.search_width_reads += 1;
            self.ctr.induce_width_reads += 1;
            let w = self.width[bands[i] as usize] as u64;
            if acc + w > rem {
                split_idx = i;
                break;
            }
            acc += w;
        }
        let z_star = bands[split_idx];
        self.splay_detached(side, cur);
        let old_rc = self.chunks[side][cur as usize].ch[1];
        if old_rc != NONE {
            self.chunks[side][cur as usize].ch[1] = NONE;
            self.chunks[side][old_rc as usize].parent = NONE;
        }
        let v_head = self.split_chunk_after(side, cur, split_idx);
        self.pull(side, cur);
        let v_root = self.join_detached(side, v_head, old_rc);
        (cur, v_root, z_star)
    }

    pub fn step_phase(&mut self) -> PhaseEvent {
        debug_assert!(!self.done);
        let ca = self.rightmost_splay(0, self.roots[0], true);
        let a = self.chunks[0][ca as usize].bands[self.chunks[0][ca as usize].len as usize - 1];
        let cb = self.rightmost_splay(1, self.roots[1], true);
        let b = self.chunks[1][cb as usize].bands[self.chunks[1][cb as usize].len as usize - 1];

        if a == b {
            self.ctr.self_closures += 1;
            self.flush_both(a);
            if self.is_mark[a as usize] {
                self.done = true;
                self.root_word = self.word[a as usize];
                self.root_mark_off = self.mark_offset;
                return PhaseEvent::SelfClosureDone;
            }
            self.pop_rightmost_band(0, a);
            self.pop_rightmost_band(1, a);
            return PhaseEvent::SelfClosureDrop;
        }

        self.ctr.search_width_reads += 2;
        self.ctr.induce_width_reads += 2;
        let wa = self.width[a as usize] as u64;
        let wb = self.width[b as usize] as u64;

        if wa == wb {
            self.ctr.ties += 1;
            self.ctr.elem_cuts += 1;
            self.flush_both(a);
            self.flush_both(b);

            let m_a = self.is_mark[a as usize];
            let m_b = self.is_mark[b as usize];
            let m_c = m_a || m_b;
            let len_a = self.grammar.len(self.word[a as usize]);
            let wc = self.grammar.concat(
                self.word[a as usize],
                self.word[b as usize],
                m_c,
                &mut self.ctr,
            );
            self.word[a as usize] = wc;
            self.is_mark[a as usize] = m_c;
            self.is_mark[b as usize] = false;
            if m_b {
                self.mark_band = a;
                self.mark_offset += len_a;
            }

            // Remove A from rightmost of top, replace B with A in top, remove B from rightmost of bot
            self.pop_rightmost_band(0, a);
            let cb_top = self.loc[0][b as usize];
            self.splay_root(0, cb_top);
            self.push(0, cb_top);
            let len = self.chunks[0][cb_top as usize].len as usize;
            let pos = (0..len)
                .find(|&i| self.chunks[0][cb_top as usize].bands[i] == b)
                .unwrap();
            self.chunks[0][cb_top as usize].bands[pos] = a;
            self.loc[0][a as usize] = cb_top;
            self.loc[0][b as usize] = NONE;
            self.ctr.induce_slot_writes += 1;

            self.pop_rightmost_band(1, b);
            return PhaseEvent::Tie;
        }

        let (win_side, opp_side, gamma, w_gamma) = if wa > wb {
            (0usize, 1usize, a, wa)
        } else {
            (1usize, 0usize, b, wb)
        };
        self.flush_both(gamma);
        let w_word = self.word[gamma as usize];

        // Detach Z strictly right of gamma in opp_side
        let c_opp = self.loc[opp_side][gamma as usize];
        let len_opp = self.chunks[opp_side][c_opp as usize].len as usize;
        let idx_opp = (0..len_opp)
            .find(|&i| self.chunks[opp_side][c_opp as usize].bands[i] == gamma)
            .unwrap();
        let old_rc = self.chunks[opp_side][c_opp as usize].ch[1];
        if old_rc != NONE {
            self.chunks[opp_side][c_opp as usize].ch[1] = NONE;
            self.chunks[opp_side][old_rc as usize].parent = NONE;
        }
        let z_head = self.split_chunk_after(opp_side, c_opp, idx_opp);
        let z_root = self.join_detached(opp_side, z_head, old_rc);
        debug_assert!(z_root != NONE);

        let z_bands = self.chunks[opp_side][z_root as usize].count;
        self.ctr.search_width_reads += 1;
        self.ctr.induce_width_reads += 1;
        let z_sum = self.chunks[opp_side][z_root as usize].sum;

        let kappa = (w_gamma - 1) / z_sum;
        let rem = (w_gamma - 1) % z_sum;

        let (u_root, v_root, z_star) = self.split_suffix_by_width(opp_side, z_root, rem);
        let (v_sum, v_bands) = if v_root != NONE {
            self.ctr.search_width_reads += 1;
            self.ctr.induce_width_reads += 1;
            (
                self.chunks[opp_side][v_root as usize].sum,
                self.chunks[opp_side][v_root as usize].count,
            )
        } else {
            (0, 0)
        };

        let delta = kappa * z_sum + v_sum;
        let new_w = w_gamma - delta;
        self.width[gamma as usize] = new_w as u32;

        // Update gamma's own_sum in both trees (both c_win and c_opp are roots!)
        let c_win = self.loc[win_side][gamma as usize];
        self.chunks[win_side][c_win as usize].own_sum -= delta;
        self.chunks[opp_side][c_opp as usize].own_sum -= delta;

        if kappa > 0 {
            let p_k = self.grammar.power(w_word, kappa, &mut self.ctr);
            self.apply_tag(opp_side, u_root, p_k);
            if v_root != NONE {
                let p_k1 = self.grammar.power(w_word, kappa + 1, &mut self.ctr);
                self.apply_tag(opp_side, v_root, p_k1);
            }
            self.ctr.full_rot_phases += 1;
            self.ctr.sum_kappa += kappa;
            if kappa > self.ctr.max_kappa {
                self.ctr.max_kappa = kappa;
            }
        } else if v_root != NONE {
            self.apply_tag(opp_side, v_root, w_word);
        }

        let z_new = self.join_detached(opp_side, v_root, u_root);
        self.chunks[opp_side][c_opp as usize].ch[1] = z_new;
        self.chunks[opp_side][z_new as usize].parent = c_opp;
        self.ctr.induce_slot_writes += 2;
        self.pull(opp_side, c_opp);
        self.pull(win_side, c_win);

        let elem_cuts = kappa * (z_bands as u64) + (v_bands as u64);
        self.ctr.phases += 1;
        self.ctr.elem_cuts += elem_cuts;

        let stop_kind = if self.width[z_star as usize] as u64 == new_w {
            self.ctr.tie_stops += 1;
            StopKind::TieNext
        } else {
            self.ctr.winner_change_stops += 1;
            StopKind::WinnerChange
        };

        PhaseEvent::Phase {
            elem_cuts,
            kappa,
            v_bands,
            z_bands,
            stop_kind,
        }
    }

    pub fn run_all(&mut self, out: &mut Vec<u8>) {
        let t0 = Instant::now();
        while !self.done {
            self.step_phase();
        }
        self.ctr.induce_ns = t0.elapsed().as_nanos() as u64;

        let t1 = Instant::now();
        self.grammar.write_block(
            self.root_word,
            self.root_mark_off,
            self.n,
            out,
            &mut self.ctr,
        );
        self.ctr.write_ns = t1.elapsed().as_nanos() as u64;
    }

    pub fn snapshot(&self) -> StateSnapshot {
        assert!(!self.done);
        let mut top_ids = Vec::new();
        let mut right_tags = vec![Vec::<u32>::new(); self.d];
        self.collect_inorder(
            0,
            self.roots[0],
            &mut Vec::new(),
            &mut top_ids,
            &mut right_tags,
        );

        let mut bot_ids = Vec::new();
        let mut left_tags = vec![Vec::<u32>::new(); self.d];
        self.collect_inorder(
            1,
            self.roots[1],
            &mut Vec::new(),
            &mut bot_ids,
            &mut left_tags,
        );

        assert_eq!(top_ids.len(), bot_ids.len());
        let k = top_ids.len();
        let mut rank_of_id = vec![NONE; self.d];
        for (idx, &id) in top_ids.iter().enumerate() {
            rank_of_id[id as usize] = idx as u32;
        }
        let bot_order: Vec<u32> = bot_ids.iter().map(|&id| rank_of_id[id as usize]).collect();

        let mut widths = Vec::with_capacity(k);
        let mut words = Vec::with_capacity(k);
        let mut mark_top_pos = None;
        let mut mark_offset = self.mark_offset;

        for (idx, &id) in top_ids.iter().enumerate() {
            let u = id as usize;
            widths.push(self.width[u]);
            let mut buf = Vec::new();
            let mut extra_left = 0u64;
            for &lt in &left_tags[u] {
                extra_left += self.grammar.len(lt);
                self.grammar.expand_word(lt, &mut buf);
            }
            self.grammar.expand_word(self.word[u], &mut buf);
            for &rt in right_tags[u].iter().rev() {
                self.grammar.expand_word(rt, &mut buf);
            }
            words.push(buf);
            if self.is_mark[u] {
                mark_top_pos = Some(idx);
                mark_offset += extra_left;
            }
        }

        StateSnapshot {
            top_order: (0..k as u32).collect(),
            bot_order,
            widths,
            words,
            mark_top_pos,
            mark_offset,
        }
    }

    fn collect_inorder(
        &self,
        side: usize,
        c: u32,
        anc_tags: &mut Vec<u32>,
        out_ids: &mut Vec<u32>,
        node_tags: &mut [Vec<u32>],
    ) {
        if c == NONE {
            return;
        }
        let ch = self.chunks[side][c as usize];
        let pushed = ch.tag != NONE;
        if pushed {
            anc_tags.push(ch.tag);
        }
        self.collect_inorder(side, ch.ch[0], anc_tags, out_ids, node_tags);
        for &b in &ch.bands[..ch.len as usize] {
            out_ids.push(b);
            node_tags[b as usize] = anc_tags.clone();
        }
        self.collect_inorder(side, ch.ch[1], anc_tags, out_ids, node_tags);
        if pushed {
            anc_tags.pop();
        }
    }
}
