#![forbid(unsafe_code)]

use crate::grammar::{bottom_order_of, Grammar, Letter, EMPTY, NIL};
use crate::scalar::GeometrySnapshot;
use crate::splay_phase::PhaseEvent;
use std::time::Instant;

const L_CAP: usize = 32;
const I_CAP: usize = 16;

const INT_BIT: u32 = 1 << 31;

#[inline(always)]
fn is_internal(id: u32) -> bool {
    id != NIL && (id & INT_BIT) != 0
}
#[inline(always)]
fn int_idx(id: u32) -> usize {
    (id & !INT_BIT) as usize
}
#[inline(always)]
fn make_int(idx: usize) -> u32 {
    (idx as u32) | INT_BIT
}

#[derive(Clone, Copy)]
struct Leaf {
    items: [u32; L_CAP],
    len: u8,
    par: u32,
    sub_w: u32,
    sub_m: u8,
    tag: u64,
}

impl Default for Leaf {
    fn default() -> Self {
        Self {
            items: [0; L_CAP],
            len: 0,
            par: NIL,
            sub_w: 0,
            sub_m: 0,
            tag: EMPTY,
        }
    }
}

#[derive(Clone, Copy)]
struct Internal {
    children: [u32; I_CAP],
    child_w: [u32; I_CAP],
    child_cnt: [u32; I_CAP],
    child_m: u16,
    len: u8,
    height: u8,
    par: u32,
    sub_w: u32,
    sub_cnt: u32,
    sub_m: u8,
    tag: u64,
}

impl Default for Internal {
    fn default() -> Self {
        Self {
            children: [NIL; I_CAP],
            child_w: [0; I_CAP],
            child_cnt: [0; I_CAP],
            child_m: 0,
            len: 0,
            height: 1,
            par: NIL,
            sub_w: 0,
            sub_cnt: 0,
            sub_m: 0,
            tag: EMPTY,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BTreeStats {
    pub elementary_steps: u64,
    pub phases_executed: u64,
    pub phases_k_ge_2: u64,
    pub steps_in_k_ge_2: u64,
    pub fast_k1_hits: u64,
    pub scalar_ties: u64,
    pub scalar_marks: u64,
    pub closures: u64,
    pub splits: u64,
    pub joins: u64,
    pub boundary_internal_hops: u64,
    pub boundary_leaf_scans: u64,
    pub tag_applies: u64,
    pub internal_pushdowns: u64,
    pub leaf_pushdowns: u64,
    pub leaf_word_concats: u64,
    pub child_tag_copies: u64,
    pub child_tag_concats: u64,
    pub max_height: u8,
    pub build_ns: u64,
    pub induce_ns: u64,
}

struct BTreeOrder {
    leaves: Vec<Leaf>,
    free_leaves: Vec<u32>,
    ints: Vec<Internal>,
    free_ints: Vec<u32>,
    band_leaf: Vec<u32>,
    root: u32,
}

impl BTreeOrder {
    fn build(order: &[u32], width: &[u32], mark: &[u8]) -> Self {
        let r = width.len();
        let mut band_leaf = vec![NIL; r];
        let mut leaves: Vec<Leaf> = Vec::with_capacity(order.len() / 16 + 4);
        let mut ints: Vec<Internal> = Vec::with_capacity(order.len() / 128 + 4);

        let target_leaf = 24usize;
        let mut cur_level: Vec<u32> = Vec::with_capacity(order.len() / target_leaf + 2);
        let mut i = 0;
        while i < order.len() {
            let end = (i + target_leaf).min(order.len());
            let lid = leaves.len() as u32;
            let mut leaf = Leaf::default();
            let mut sw = 0u32;
            let mut sm = 0u8;
            for (k, &h) in order[i..end].iter().enumerate() {
                leaf.items[k] = h;
                sw += width[h as usize];
                sm |= mark[h as usize];
                band_leaf[h as usize] = lid;
            }
            leaf.len = (end - i) as u8;
            leaf.sub_w = sw;
            leaf.sub_m = sm;
            leaves.push(leaf);
            cur_level.push(lid);
            i = end;
        }

        let mut height = 1u8;
        let target_int = 12usize;
        while cur_level.len() > 1 {
            let mut next_level = Vec::with_capacity(cur_level.len() / target_int + 2);
            let mut j = 0;
            while j < cur_level.len() {
                let end = (j + target_int).min(cur_level.len());
                let iid = make_int(ints.len());
                let mut node = Internal {
                    height,
                    len: (end - j) as u8,
                    ..Default::default()
                };
                let mut sw = 0u32;
                let mut sc = 0u32;
                let mut sm = 0u8;
                let mut cm = 0u16;
                for (k, &cid) in cur_level[j..end].iter().enumerate() {
                    node.children[k] = cid;
                    let (cw, cc, c_m) = if is_internal(cid) {
                        let c = &mut ints[int_idx(cid)];
                        c.par = iid;
                        (c.sub_w, c.sub_cnt, c.sub_m)
                    } else {
                        let c = &mut leaves[cid as usize];
                        c.par = iid;
                        (c.sub_w, c.len as u32, c.sub_m)
                    };
                    node.child_w[k] = cw;
                    node.child_cnt[k] = cc;
                    if c_m != 0 {
                        cm |= 1u16 << k;
                    }
                    sw += cw;
                    sc += cc;
                    sm |= c_m;
                }
                node.child_m = cm;
                node.sub_w = sw;
                node.sub_cnt = sc;
                node.sub_m = sm;
                ints.push(node);
                next_level.push(iid);
                j = end;
            }
            cur_level = next_level;
            height += 1;
        }

        let root = if cur_level.is_empty() {
            NIL
        } else {
            cur_level[0]
        };
        Self {
            leaves,
            free_leaves: Vec::new(),
            ints,
            free_ints: Vec::new(),
            band_leaf,
            root,
        }
    }

    #[inline]
    fn alloc_leaf(&mut self, leaf: Leaf) -> u32 {
        if let Some(id) = self.free_leaves.pop() {
            self.leaves[id as usize] = leaf;
            id
        } else {
            let id = self.leaves.len() as u32;
            self.leaves.push(leaf);
            id
        }
    }

    #[inline]
    fn free_leaf(&mut self, id: u32) {
        self.free_leaves.push(id);
    }

    #[inline]
    fn alloc_int(&mut self, node: Internal) -> u32 {
        if let Some(id) = self.free_ints.pop() {
            self.ints[int_idx(id)] = node;
            id
        } else {
            let id = make_int(self.ints.len());
            self.ints.push(node);
            id
        }
    }

    #[inline]
    fn free_int(&mut self, id: u32) {
        self.free_ints.push(id);
    }

    #[inline(always)]
    fn height_of(&self, id: u32) -> u8 {
        if is_internal(id) {
            self.ints[int_idx(id)].height
        } else {
            0
        }
    }

    #[inline(always)]
    fn meta_of(&self, id: u32) -> (u32, u32, u8) {
        if is_internal(id) {
            let n = &self.ints[int_idx(id)];
            (n.sub_w, n.sub_cnt, n.sub_m)
        } else {
            let l = &self.leaves[id as usize];
            (l.sub_w, l.len as u32, l.sub_m)
        }
    }

    #[inline(always)]
    fn set_par(&mut self, id: u32, par: u32) {
        if is_internal(id) {
            self.ints[int_idx(id)].par = par;
        } else {
            self.leaves[id as usize].par = par;
        }
    }

    #[inline(always)]
    fn par_of(&self, id: u32) -> u32 {
        if is_internal(id) {
            self.ints[int_idx(id)].par
        } else {
            self.leaves[id as usize].par
        }
    }

    #[inline(always)]
    fn tag_of(&self, id: u32) -> u64 {
        if is_internal(id) {
            self.ints[int_idx(id)].tag
        } else {
            self.leaves[id as usize].tag
        }
    }

    #[inline]
    fn recompute_leaf(&mut self, lid: u32, width: &[u32], mark: &[u8]) {
        let l = &mut self.leaves[lid as usize];
        let mut sw = 0u32;
        let mut sm = 0u8;
        for i in 0..l.len as usize {
            let h = l.items[i] as usize;
            sw += width[h];
            sm |= mark[h];
        }
        l.sub_w = sw;
        l.sub_m = sm;
    }

    /// Recompute `iid` from its own inline `child_w`/`child_cnt`/`child_m` arrays (zero child derefs).
    #[inline]
    fn refresh_int_sums(&mut self, iid: u32) {
        let n = &mut self.ints[int_idx(iid)];
        let len = n.len as usize;
        let mut sw = 0u32;
        let mut sc = 0u32;
        for i in 0..len {
            sw += n.child_w[i];
            sc += n.child_cnt[i];
        }
        n.sub_w = sw;
        n.sub_cnt = sc;
        n.sub_m = u8::from(n.child_m != 0);
    }

    #[inline]
    fn recompute_int_full(&mut self, iid: u32) {
        let idx = int_idx(iid);
        let len = self.ints[idx].len as usize;
        let children = self.ints[idx].children;
        let mut sw = 0u32;
        let mut sc = 0u32;
        let mut cm = 0u16;
        let mut cw_arr = [0u32; I_CAP];
        let mut cc_arr = [0u32; I_CAP];
        for i in 0..len {
            let (cw, cc, c_m) = self.meta_of(children[i]);
            cw_arr[i] = cw;
            cc_arr[i] = cc;
            if c_m != 0 {
                cm |= 1u16 << i;
            }
            sw += cw;
            sc += cc;
        }
        let n = &mut self.ints[idx];
        n.child_w = cw_arr;
        n.child_cnt = cc_arr;
        n.child_m = cm;
        n.sub_w = sw;
        n.sub_cnt = sc;
        n.sub_m = u8::from(cm != 0);
    }

    /// Propagate updated metadata of `child` up to root WITHOUT dereferencing any sibling children!
    #[inline]
    fn pull_up_from_child(&mut self, mut child: u32) {
        let (mut cw, mut cc, mut c_m) = self.meta_of(child);
        let mut p = self.par_of(child);
        while p != NIL {
            let n = &mut self.ints[int_idx(p)];
            let len = n.len as usize;
            let mut ci = 0usize;
            while ci < len && n.children[ci] != child {
                ci += 1;
            }
            debug_assert!(ci < len);
            let old_w = n.child_w[ci];
            let old_c = n.child_cnt[ci];
            let old_m = n.child_m;
            n.child_w[ci] = cw;
            n.child_cnt[ci] = cc;
            if c_m != 0 {
                n.child_m |= 1u16 << ci;
            } else {
                n.child_m &= !(1u16 << ci);
            }
            n.sub_w = n.sub_w.wrapping_sub(old_w).wrapping_add(cw);
            n.sub_cnt = n.sub_cnt.wrapping_sub(old_c).wrapping_add(cc);
            n.sub_m = u8::from(n.child_m != 0);
            if old_w == cw && old_c == cc && old_m == n.child_m {
                break;
            }
            cw = n.sub_w;
            cc = n.sub_cnt;
            c_m = n.sub_m;
            child = p;
            p = n.par;
        }
    }

    /// Recompute `leaf` and propagate its single-slot delta up to root (zero sibling derefs!).
    #[inline]
    fn pull_up_leaf(&mut self, lid: u32, width: &[u32], mark: &[u8]) {
        self.recompute_leaf(lid, width, mark);
        self.pull_up_from_child(lid);
    }

    #[inline]
    fn apply_tag_node<const IS_BOT: bool>(
        &mut self,
        id: u32,
        tag: u64,
        grammar: &mut Grammar,
        stats: &mut BTreeStats,
        count_apply: bool,
    ) {
        if tag == EMPTY {
            return;
        }
        if count_apply {
            stats.tag_applies += 1;
        }
        if is_internal(id) {
            let n = &mut self.ints[int_idx(id)];
            debug_assert_eq!(n.sub_m, 0);
            if n.tag == EMPTY {
                n.tag = tag;
                if !count_apply {
                    stats.child_tag_copies += 1;
                }
            } else {
                n.tag = if IS_BOT {
                    grammar.concat_tag(tag, n.tag)
                } else {
                    grammar.concat_tag(n.tag, tag)
                };
                if !count_apply {
                    stats.child_tag_concats += 1;
                }
            }
        } else {
            let l = &mut self.leaves[id as usize];
            debug_assert_eq!(l.sub_m, 0);
            if l.tag == EMPTY {
                l.tag = tag;
                if !count_apply {
                    stats.child_tag_copies += 1;
                }
            } else {
                l.tag = if IS_BOT {
                    grammar.concat_tag(tag, l.tag)
                } else {
                    grammar.concat_tag(l.tag, tag)
                };
                if !count_apply {
                    stats.child_tag_concats += 1;
                }
            }
        }
    }

    #[inline]
    fn push_node<const IS_BOT: bool>(
        &mut self,
        id: u32,
        word: &mut [u64],
        mark: &[u8],
        grammar: &mut Grammar,
        stats: &mut BTreeStats,
    ) {
        if is_internal(id) {
            let idx = int_idx(id);
            let tag = self.ints[idx].tag;
            if tag == EMPTY {
                return;
            }
            self.ints[idx].tag = EMPTY;
            stats.internal_pushdowns += 1;
            let len = self.ints[idx].len as usize;
            let children = self.ints[idx].children;
            for i in 0..len {
                self.apply_tag_node::<IS_BOT>(children[i], tag, grammar, stats, false);
            }
        } else {
            let lid = id as usize;
            let tag = self.leaves[lid].tag;
            if tag == EMPTY {
                return;
            }
            self.leaves[lid].tag = EMPTY;
            stats.leaf_pushdowns += 1;
            let len = self.leaves[lid].len as usize;
            let items = self.leaves[lid].items;
            for i in 0..len {
                let hu = items[i] as usize;
                debug_assert_eq!(mark[hu], 0);
                stats.leaf_word_concats += 1;
                word[hu] = if IS_BOT {
                    grammar.concat(tag, word[hu])
                } else {
                    grammar.concat(word[hu], tag)
                };
            }
        }
    }

    /// Push all tags on path from root down to `id` (inclusive); fast-skips if no node on path has a tag.
    #[inline]
    fn flush_to_node<const IS_BOT: bool>(
        &mut self,
        id: u32,
        path: &mut Vec<u32>,
        word: &mut [u64],
        mark: &[u8],
        grammar: &mut Grammar,
        stats: &mut BTreeStats,
    ) {
        path.clear();
        let mut cur = id;
        let mut any_tag = false;
        while cur != NIL {
            path.push(cur);
            if self.tag_of(cur) != EMPTY {
                any_tag = true;
            }
            cur = self.par_of(cur);
        }
        if !any_tag {
            return;
        }
        for i in (0..path.len()).rev() {
            self.push_node::<IS_BOT>(path[i], word, mark, grammar, stats);
        }
    }

    fn unwrap_root<const IS_BOT: bool>(
        &mut self,
        mut r: u32,
        word: &mut [u64],
        mark: &[u8],
        grammar: &mut Grammar,
        stats: &mut BTreeStats,
    ) -> u32 {
        while is_internal(r) && self.ints[int_idx(r)].len == 1 {
            self.push_node::<IS_BOT>(r, word, mark, grammar, stats);
            let child = self.ints[int_idx(r)].children[0];
            self.set_par(child, NIL);
            self.free_int(r);
            r = child;
        }
        if r != NIL {
            self.set_par(r, NIL);
        }
        r
    }

    fn make_parent(&mut self, children: &[u32], height: u8) -> u32 {
        debug_assert!(!children.is_empty() && children.len() <= I_CAP);
        if children.len() == 1 {
            let c = children[0];
            self.set_par(c, NIL);
            return c;
        }
        let iid = self.alloc_int(Internal {
            height,
            len: children.len() as u8,
            ..Default::default()
        });
        let idx = int_idx(iid);
        for (k, &c) in children.iter().enumerate() {
            self.ints[idx].children[k] = c;
            self.set_par(c, iid);
        }
        self.recompute_int_full(iid);
        iid
    }

    fn join<const IS_BOT: bool>(
        &mut self,
        a: u32,
        b: u32,
        _width: &[u32],
        mark: &[u8],
        word: &mut [u64],
        grammar: &mut Grammar,
        stats: &mut BTreeStats,
    ) -> u32 {
        if a == NIL {
            if b != NIL {
                self.set_par(b, NIL);
            }
            return b;
        }
        if b == NIL {
            self.set_par(a, NIL);
            return a;
        }
        stats.joins += 1;
        let a = self.unwrap_root::<IS_BOT>(a, word, mark, grammar, stats);
        let b = self.unwrap_root::<IS_BOT>(b, word, mark, grammar, stats);
        let ha = self.height_of(a);
        let hb = self.height_of(b);

        if ha == hb {
            let ta = self.tag_of(a);
            let tb = self.tag_of(b);
            if ha == 0 {
                let la = self.leaves[a as usize].len as usize;
                let lb = self.leaves[b as usize].len as usize;
                if la + lb <= L_CAP && ta == tb {
                    let items_b = self.leaves[b as usize].items;
                    let bw = self.leaves[b as usize].sub_w;
                    let bm = self.leaves[b as usize].sub_m;
                    for k in 0..lb {
                        let h = items_b[k];
                        self.leaves[a as usize].items[la + k] = h;
                        self.band_leaf[h as usize] = a;
                    }
                    self.leaves[a as usize].len = (la + lb) as u8;
                    self.leaves[a as usize].sub_w += bw;
                    self.leaves[a as usize].sub_m |= bm;
                    self.free_leaf(b);
                    self.set_par(a, NIL);
                    return a;
                }
            } else {
                let la = self.ints[int_idx(a)].len as usize;
                let lb = self.ints[int_idx(b)].len as usize;
                if la + lb <= I_CAP {
                    if ta != tb {
                        self.push_node::<IS_BOT>(a, word, mark, grammar, stats);
                        self.push_node::<IS_BOT>(b, word, mark, grammar, stats);
                    }
                    let bn = self.ints[int_idx(b)];
                    {
                        let an = &mut self.ints[int_idx(a)];
                        for k in 0..lb {
                            an.children[la + k] = bn.children[k];
                            an.child_w[la + k] = bn.child_w[k];
                            an.child_cnt[la + k] = bn.child_cnt[k];
                        }
                        an.child_m |= bn.child_m << la;
                        an.len = (la + lb) as u8;
                        an.sub_w += bn.sub_w;
                        an.sub_cnt += bn.sub_cnt;
                        an.sub_m |= bn.sub_m;
                    }
                    for k in 0..lb {
                        self.set_par(bn.children[k], a);
                    }
                    self.free_int(b);
                    self.set_par(a, NIL);
                    return a;
                }
            }
            let r = self.make_parent(&[a, b], ha + 1);
            if ha + 1 > stats.max_height {
                stats.max_height = ha + 1;
            }
            return r;
        }

        if ha > hb {
            let mut cur = a;
            while self.height_of(cur) > hb + 1 {
                self.push_node::<IS_BOT>(cur, word, mark, grammar, stats);
                let n = &self.ints[int_idx(cur)];
                cur = n.children[n.len as usize - 1];
            }
            self.push_node::<IS_BOT>(cur, word, mark, grammar, stats);
            self.insert_child_right(a, cur, b, stats)
        } else {
            let mut cur = b;
            while self.height_of(cur) > ha + 1 {
                self.push_node::<IS_BOT>(cur, word, mark, grammar, stats);
                cur = self.ints[int_idx(cur)].children[0];
            }
            self.push_node::<IS_BOT>(cur, word, mark, grammar, stats);
            self.insert_child_left(b, cur, a, stats)
        }
    }

    fn insert_child_right(
        &mut self,
        root: u32,
        mut p: u32,
        mut new_child: u32,
        stats: &mut BTreeStats,
    ) -> u32 {
        loop {
            let (nc_w, nc_c, nc_m) = self.meta_of(new_child);
            let idx = int_idx(p);
            let len = self.ints[idx].len as usize;
            if len < I_CAP {
                let n = &mut self.ints[idx];
                n.children[len] = new_child;
                n.child_w[len] = nc_w;
                n.child_cnt[len] = nc_c;
                if nc_m != 0 {
                    n.child_m |= 1u16 << len;
                }
                n.len = (len + 1) as u8;
                n.sub_w += nc_w;
                n.sub_cnt += nc_c;
                n.sub_m |= nc_m;
                self.set_par(new_child, p);
                self.pull_up_from_child(p);
                return root;
            }
            let mut all = [NIL; I_CAP + 1];
            all[..I_CAP].copy_from_slice(&self.ints[idx].children);
            all[I_CAP] = new_child;
            let mid = (I_CAP + 1) / 2;
            let h = self.ints[idx].height;
            let par = self.ints[idx].par;
            self.ints[idx].len = mid as u8;
            for k in 0..mid {
                self.ints[idx].children[k] = all[k];
                self.set_par(all[k], p);
            }
            self.recompute_int_full(p);
            let right_node = self.make_parent(&all[mid..I_CAP + 1], h);
            if par == NIL {
                let nr = self.make_parent(&[p, right_node], h + 1);
                if h + 1 > stats.max_height {
                    stats.max_height = h + 1;
                }
                return nr;
            }
            // Update `p`'s reduced metadata in `par` before inserting `right_node`.
            self.pull_up_from_child(p);
            p = par;
            new_child = right_node;
        }
    }

    fn insert_child_left(
        &mut self,
        root: u32,
        mut p: u32,
        mut new_child: u32,
        stats: &mut BTreeStats,
    ) -> u32 {
        loop {
            let (nc_w, nc_c, nc_m) = self.meta_of(new_child);
            let idx = int_idx(p);
            let len = self.ints[idx].len as usize;
            if len < I_CAP {
                let n = &mut self.ints[idx];
                for k in (0..len).rev() {
                    n.children[k + 1] = n.children[k];
                    n.child_w[k + 1] = n.child_w[k];
                    n.child_cnt[k + 1] = n.child_cnt[k];
                }
                n.child_m = (n.child_m << 1) | u16::from(nc_m != 0);
                n.children[0] = new_child;
                n.child_w[0] = nc_w;
                n.child_cnt[0] = nc_c;
                n.len = (len + 1) as u8;
                n.sub_w += nc_w;
                n.sub_cnt += nc_c;
                n.sub_m |= nc_m;
                self.set_par(new_child, p);
                self.pull_up_from_child(p);
                return root;
            }
            let mut all = [NIL; I_CAP + 1];
            all[0] = new_child;
            all[1..I_CAP + 1].copy_from_slice(&self.ints[idx].children);
            let mid = (I_CAP + 1) / 2;
            let h = self.ints[idx].height;
            let par = self.ints[idx].par;
            let left_node = self.make_parent(&all[0..mid], h);
            let rlen = I_CAP + 1 - mid;
            self.ints[idx].len = rlen as u8;
            for k in 0..rlen {
                self.ints[idx].children[k] = all[mid + k];
                self.set_par(all[mid + k], p);
            }
            self.recompute_int_full(p);
            if par == NIL {
                let nr = self.make_parent(&[left_node, p], h + 1);
                if h + 1 > stats.max_height {
                    stats.max_height = h + 1;
                }
                return nr;
            }
            self.pull_up_from_child(p);
            p = par;
            new_child = left_node;
        }
    }

    /// Insert detached band `new_h` directly after `after_h` inside `after_leaf` (must already be flushed!).
    /// Handles leaf overflow by splitting ONLY `after_leaf` in-place under its parent (zero tree splits/joins!).
    fn insert_after_in_leaf(
        &mut self,
        after_leaf: u32,
        after_pos: usize,
        new_h: u32,
        width: &[u32],
        mark: &[u8],
        stats: &mut BTreeStats,
    ) {
        let lid = after_leaf as usize;
        let len = self.leaves[lid].len as usize;
        let ins = after_pos + 1;
        if len < L_CAP {
            let l = &mut self.leaves[lid];
            for k in (ins..len).rev() {
                l.items[k + 1] = l.items[k];
            }
            l.items[ins] = new_h;
            l.len = (len + 1) as u8;
            self.band_leaf[new_h as usize] = after_leaf;
            self.pull_up_leaf(after_leaf, width, mark);
            return;
        }
        // Leaf full: split into two halves of ~16 items and insert sibling right after `after_leaf` in parent.
        let mut all = [0u32; L_CAP + 1];
        all[..ins].copy_from_slice(&self.leaves[lid].items[..ins]);
        all[ins] = new_h;
        all[ins + 1..L_CAP + 1].copy_from_slice(&self.leaves[lid].items[ins..L_CAP]);
        let mid = (L_CAP + 1) / 2;
        let par = self.leaves[lid].par;
        {
            let l = &mut self.leaves[lid];
            l.items[..mid].copy_from_slice(&all[..mid]);
            l.len = mid as u8;
        }
        for &h in &all[..mid] {
            self.band_leaf[h as usize] = after_leaf;
        }
        self.recompute_leaf(after_leaf, width, mark);

        let rlen = L_CAP + 1 - mid;
        let mut r_leaf = Leaf {
            len: rlen as u8,
            ..Default::default()
        };
        r_leaf.items[..rlen].copy_from_slice(&all[mid..L_CAP + 1]);
        let r_id = self.alloc_leaf(r_leaf);
        for &h in &all[mid..L_CAP + 1] {
            self.band_leaf[h as usize] = r_id;
        }
        self.recompute_leaf(r_id, width, mark);

        if par == NIL {
            self.root = self.make_parent(&[after_leaf, r_id], 1);
            if 1 > stats.max_height {
                stats.max_height = 1;
            }
            return;
        }
        self.pull_up_from_child(after_leaf);
        self.insert_sibling_after(par, after_leaf, r_id, stats);
    }

    fn insert_sibling_after(
        &mut self,
        mut p: u32,
        mut after_child: u32,
        mut new_child: u32,
        stats: &mut BTreeStats,
    ) {
        loop {
            let (nc_w, nc_c, nc_m) = self.meta_of(new_child);
            let idx = int_idx(p);
            let len = self.ints[idx].len as usize;
            let ci = (0..len)
                .find(|&k| self.ints[idx].children[k] == after_child)
                .unwrap();
            let ins = ci + 1;
            if len < I_CAP {
                let n = &mut self.ints[idx];
                for k in (ins..len).rev() {
                    n.children[k + 1] = n.children[k];
                    n.child_w[k + 1] = n.child_w[k];
                    n.child_cnt[k + 1] = n.child_cnt[k];
                }
                let lo_mask = (1u16 << ins) - 1;
                let hi_bits = (n.child_m & !lo_mask) << 1;
                n.child_m = (n.child_m & lo_mask) | (u16::from(nc_m != 0) << ins) | hi_bits;
                n.children[ins] = new_child;
                n.child_w[ins] = nc_w;
                n.child_cnt[ins] = nc_c;
                n.len = (len + 1) as u8;
                n.sub_w += nc_w;
                n.sub_cnt += nc_c;
                n.sub_m |= nc_m;
                self.set_par(new_child, p);
                self.pull_up_from_child(p);
                return;
            }
            let mut all = [NIL; I_CAP + 1];
            all[..ins].copy_from_slice(&self.ints[idx].children[..ins]);
            all[ins] = new_child;
            all[ins + 1..I_CAP + 1].copy_from_slice(&self.ints[idx].children[ins..I_CAP]);
            let mid = (I_CAP + 1) / 2;
            let h = self.ints[idx].height;
            let par = self.ints[idx].par;
            self.ints[idx].len = mid as u8;
            for k in 0..mid {
                self.ints[idx].children[k] = all[k];
                self.set_par(all[k], p);
            }
            self.recompute_int_full(p);
            let r_node = self.make_parent(&all[mid..I_CAP + 1], h);
            if par == NIL {
                self.root = self.make_parent(&[p, r_node], h + 1);
                if h + 1 > stats.max_height {
                    stats.max_height = h + 1;
                }
                return;
            }
            self.pull_up_from_child(p);
            after_child = p;
            p = par;
            new_child = r_node;
        }
    }

    fn split_at_leaf_pos<const IS_BOT: bool>(
        &mut self,
        leaf: u32,
        split_idx: usize,
        path: &mut Vec<u32>,
        width: &[u32],
        mark: &[u8],
        word: &mut [u64],
        grammar: &mut Grammar,
        stats: &mut BTreeStats,
    ) -> (u32, u32) {
        stats.splits += 1;
        self.flush_to_node::<IS_BOT>(leaf, path, word, mark, grammar, stats);
        let mut ancestors = [NIL; 64];
        let mut child_ids = [NIL; 64];
        let depth = path.len() - 1;
        debug_assert!(depth <= 64);
        for d in 0..depth {
            child_ids[d] = path[d];
            ancestors[d] = path[d + 1];
        }

        let l_len = self.leaves[leaf as usize].len as usize;
        let items = self.leaves[leaf as usize].items;
        let (mut left_t, mut right_t) = if split_idx == 0 {
            self.leaves[leaf as usize].par = NIL;
            (NIL, leaf)
        } else if split_idx == l_len {
            self.leaves[leaf as usize].par = NIL;
            (leaf, NIL)
        } else {
            self.leaves[leaf as usize].len = split_idx as u8;
            self.leaves[leaf as usize].par = NIL;
            self.recompute_leaf(leaf, width, mark);

            let r_len = l_len - split_idx;
            let mut r_leaf = Leaf {
                len: r_len as u8,
                ..Default::default()
            };
            r_leaf.items[..r_len].copy_from_slice(&items[split_idx..l_len]);
            let r_id = self.alloc_leaf(r_leaf);
            for k in 0..r_len {
                self.band_leaf[items[split_idx + k] as usize] = r_id;
            }
            self.recompute_leaf(r_id, width, mark);
            (leaf, r_id)
        };

        for d in 0..depth {
            let p = ancestors[d];
            let target_child = child_ids[d];
            let pidx = int_idx(p);
            let plen = self.ints[pidx].len as usize;
            let ph = self.ints[pidx].height;
            let p_children = self.ints[pidx].children;
            let ci = (0..plen).find(|&k| p_children[k] == target_child).unwrap();
            self.free_int(p);

            if ci > 0 {
                let l_sib = self.make_parent(&p_children[0..ci], ph);
                left_t = self.join::<IS_BOT>(l_sib, left_t, width, mark, word, grammar, stats);
            }
            if ci + 1 < plen {
                let r_sib = self.make_parent(&p_children[ci + 1..plen], ph);
                right_t = self.join::<IS_BOT>(right_t, r_sib, width, mark, word, grammar, stats);
            }
        }
        (left_t, right_t)
    }

    /// Return `(rightmost_leaf, rightmost_handle)` with rightmost path flushed.
    #[inline]
    fn rightmost_leaf_and_handle<const IS_BOT: bool>(
        &mut self,
        word: &mut [u64],
        mark: &[u8],
        grammar: &mut Grammar,
        stats: &mut BTreeStats,
    ) -> (u32, u32) {
        let mut cur = self.root;
        while is_internal(cur) {
            if self.ints[int_idx(cur)].tag != EMPTY {
                self.push_node::<IS_BOT>(cur, word, mark, grammar, stats);
            }
            let n = &self.ints[int_idx(cur)];
            cur = n.children[n.len as usize - 1];
        }
        if self.leaves[cur as usize].tag != EMPTY {
            self.push_node::<IS_BOT>(cur, word, mark, grammar, stats);
        }
        let l = &self.leaves[cur as usize];
        (cur, l.items[l.len as usize - 1])
    }

    /// Pop the rightmost handle directly from already-located & flushed `rightmost_leaf`.
    #[inline]
    fn pop_from_rightmost_leaf<const IS_BOT: bool>(
        &mut self,
        leaf: u32,
        width: &[u32],
        mark: &[u8],
        word: &mut [u64],
        grammar: &mut Grammar,
        stats: &mut BTreeStats,
    ) -> u32 {
        let l = &mut self.leaves[leaf as usize];
        l.len -= 1;
        let h = l.items[l.len as usize];
        let hu = h as usize;
        self.band_leaf[hu] = NIL;
        if l.len > 0 {
            l.sub_w -= width[hu];
            if mark[hu] != 0 {
                // Only rescan leaf marks when the popped item was marked.
                self.recompute_leaf(leaf, width, mark);
            }
            self.pull_up_from_child(leaf);
        } else {
            let mut empty_child = leaf;
            let mut p = l.par;
            self.free_leaf(leaf);
            while p != NIL {
                let pidx = int_idx(p);
                let plen = self.ints[pidx].len as usize;
                debug_assert_eq!(self.ints[pidx].children[plen - 1], empty_child);
                self.ints[pidx].len = (plen - 1) as u8;
                self.ints[pidx].child_m &= !(1u16 << (plen - 1));
                if self.ints[pidx].len > 0 {
                    self.refresh_int_sums(p);
                    self.pull_up_from_child(p);
                    self.root = self.unwrap_root::<IS_BOT>(self.root, word, mark, grammar, stats);
                    return h;
                }
                empty_child = p;
                p = self.ints[pidx].par;
                self.free_int(empty_child);
            }
            self.root = NIL;
        }
        h
    }

    fn split_eligible_suffix<const IS_BOT: bool>(
        &mut self,
        sub: u32,
        mut rem: u32,
        path: &mut Vec<u32>,
        width: &[u32],
        mark: &[u8],
        word: &mut [u64],
        grammar: &mut Grammar,
        stats: &mut BTreeStats,
    ) -> (u32, u32) {
        let (sub_w, _, sub_m) = self.meta_of(sub);
        if sub_m == 0 && sub_w <= rem {
            return (NIL, sub);
        }
        let mut cur = sub;
        while is_internal(cur) {
            stats.boundary_internal_hops += 1;
            if self.ints[int_idx(cur)].tag != EMPTY {
                self.push_node::<IS_BOT>(cur, word, mark, grammar, stats);
            }
            let idx = int_idx(cur);
            let len = self.ints[idx].len as usize;
            let cw = self.ints[idx].child_w;
            let cm = self.ints[idx].child_m;
            let mut next = NIL;
            for k in (0..len).rev() {
                if ((cm >> k) & 1) != 0 || cw[k] > rem {
                    next = self.ints[idx].children[k];
                    break;
                }
                rem -= cw[k];
            }
            debug_assert_ne!(next, NIL);
            cur = next;
        }
        stats.boundary_leaf_scans += 1;
        let lid = cur as usize;
        let len = self.leaves[lid].len as usize;
        let mut stop_idx = 0usize;
        for k in (0..len).rev() {
            let hu = self.leaves[lid].items[k] as usize;
            if mark[hu] != 0 || width[hu] > rem {
                stop_idx = k;
                break;
            }
            rem -= width[hu];
        }
        self.split_at_leaf_pos::<IS_BOT>(cur, stop_idx + 1, path, width, mark, word, grammar, stats)
    }

    fn walk_order(
        &self,
        id: u32,
        is_bot: bool,
        g: &Grammar,
        acc: &[u8],
        order: &mut Vec<u32>,
        tag_bytes: &mut [Vec<u8>],
    ) {
        if id == NIL {
            return;
        }
        let tag = self.tag_of(id);
        let next_acc = if tag == EMPTY {
            acc.to_vec()
        } else if is_bot {
            let mut v = acc.to_vec();
            g.expand_word(tag, &mut v);
            v
        } else {
            let mut v = Vec::new();
            g.expand_word(tag, &mut v);
            v.extend_from_slice(acc);
            v
        };
        if is_internal(id) {
            let n = &self.ints[int_idx(id)];
            for k in 0..n.len as usize {
                self.walk_order(n.children[k], is_bot, g, &next_acc, order, tag_bytes);
            }
        } else {
            let l = &self.leaves[id as usize];
            for k in 0..l.len as usize {
                let h = l.items[k];
                order.push(h);
                tag_bytes[h as usize] = next_acc.clone();
            }
        }
    }
}

/// Variant 2: High-fanout B+ Tree (L=32, B=16) dual-order one-turn winner-phase constructor
/// with O(1)-per-level delta pull-ups.
/// - `FAST == false`: uniform split+boundary+tag+join for all phases (including k=1).
/// - `FAST == true`:  in-leaf fast path for k=1 phases (zero tree splits/joins!) + zero-pull_up unmarked ties.
pub struct BTreePhase<const FAST: bool> {
    top: BTreeOrder,
    bot: BTreeOrder,
    width: Vec<u32>,
    mark: Vec<u8>,
    word: Vec<u64>,
    path: Vec<u32>,
    pub grammar: Grammar,
    pub stats: BTreeStats,
}

impl<const FAST: bool> BTreePhase<FAST> {
    pub fn new(letters: &[Letter]) -> Self {
        let t0 = Instant::now();
        let r = letters.len();
        let mut width = Vec::with_capacity(r);
        let mut mark = Vec::with_capacity(r);
        let mut word = Vec::with_capacity(r);
        for l in letters {
            width.push(l.width);
            mark.push(u8::from(l.mark));
            word.push(Grammar::literal(l.byte, l.mark));
        }
        let top_order: Vec<u32> = (0..r as u32).collect();
        let bot_order = bottom_order_of(letters);
        let top = BTreeOrder::build(&top_order, &width, &mark);
        let bot = BTreeOrder::build(&bot_order, &width, &mark);
        let max_h = top.height_of(top.root).max(bot.height_of(bot.root));
        let grammar = Grammar::new(r * 2);
        let build_ns = t0.elapsed().as_nanos() as u64;
        Self {
            top,
            bot,
            width,
            mark,
            word,
            path: Vec::with_capacity(16),
            grammar,
            stats: BTreeStats {
                max_height: max_h,
                build_ns,
                ..Default::default()
            },
        }
    }

    pub fn step_phase(&mut self) -> PhaseEvent {
        let (a_tleaf, a) = self.top.rightmost_leaf_and_handle::<false>(
            &mut self.word,
            &self.mark,
            &mut self.grammar,
            &mut self.stats,
        );
        let (b_bleaf, b1) = self.bot.rightmost_leaf_and_handle::<true>(
            &mut self.word,
            &self.mark,
            &mut self.grammar,
            &mut self.stats,
        );
        let au = a as usize;
        let bu = b1 as usize;

        // 1. Cycle closure
        if a == b1 {
            self.stats.closures += 1;
            if self.mark[au] != 0 {
                return PhaseEvent::ClosedMarked(self.word[au]);
            }
            self.top.pop_from_rightmost_leaf::<false>(
                a_tleaf,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );
            self.bot.pop_from_rightmost_leaf::<true>(
                b_bleaf,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );
            return PhaseEvent::ClosedUnmarked;
        }

        let wa = self.width[au];
        let wb = self.width[bu];

        // 2. Tie (`wa == wb`): fast zero-pull_up when unmarked!
        if wa == wb {
            self.stats.elementary_steps += 1;
            self.stats.scalar_ties += 1;
            let a_bleaf = self.bot.band_leaf[au];
            self.bot.flush_to_node::<true>(
                a_bleaf,
                &mut self.path,
                &mut self.word,
                &self.mark,
                &mut self.grammar,
                &mut self.stats,
            );
            let b_tleaf = self.top.band_leaf[bu];
            self.top.flush_to_node::<false>(
                b_tleaf,
                &mut self.path,
                &mut self.word,
                &self.mark,
                &mut self.grammar,
                &mut self.stats,
            );

            let cw = self.grammar.concat(self.word[au], self.word[bu]);
            let old_ma = self.mark[au];
            let old_mb = self.mark[bu];
            let m = old_ma | old_mb;

            self.top.pop_from_rightmost_leaf::<false>(
                a_tleaf,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );
            self.bot.pop_from_rightmost_leaf::<true>(
                b_bleaf,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );

            let tl = &mut self.top.leaves[b_tleaf as usize];
            let pos = (0..tl.len as usize).find(|&k| tl.items[k] == b1).unwrap();
            tl.items[pos] = a;
            self.top.band_leaf[au] = b_tleaf;
            self.top.band_leaf[bu] = NIL;

            self.word[au] = cw;
            self.mark[au] = m;
            // Since `width[a] == width[b1]`, neither `b_tleaf` nor `a_bleaf` changes width/count!
            // Pull up ONLY if a mark bit changed!
            if m != old_mb {
                self.top.pull_up_leaf(b_tleaf, &self.width, &self.mark);
            }
            if m != old_ma {
                let a_bleaf_now = self.bot.band_leaf[au];
                self.bot.pull_up_leaf(a_bleaf_now, &self.width, &self.mark);
            }
            return PhaseEvent::ScalarTie;
        }

        // 3. Marked front band (width == 1 loser)
        if self.mark[au] != 0 || self.mark[bu] != 0 {
            self.stats.elementary_steps += 1;
            self.stats.scalar_marks += 1;
            if wa > wb {
                let a_bleaf = self.bot.band_leaf[au];
                self.bot.flush_to_node::<true>(
                    a_bleaf,
                    &mut self.path,
                    &mut self.word,
                    &self.mark,
                    &mut self.grammar,
                    &mut self.stats,
                );
                let b_tleaf = self.top.band_leaf[bu];
                self.top.flush_to_node::<false>(
                    b_tleaf,
                    &mut self.path,
                    &mut self.word,
                    &self.mark,
                    &mut self.grammar,
                    &mut self.stats,
                );
                let cw = self.grammar.concat(self.word[au], self.word[bu]);
                self.width[au] = wa - wb;
                self.word[bu] = cw;
                self.top.pull_up_leaf(a_tleaf, &self.width, &self.mark);

                self.bot.pop_from_rightmost_leaf::<true>(
                    b_bleaf,
                    &self.width,
                    &self.mark,
                    &mut self.word,
                    &mut self.grammar,
                    &mut self.stats,
                );
                let a_bleaf_now = self.bot.band_leaf[au];
                let pos = {
                    let l = &self.bot.leaves[a_bleaf_now as usize];
                    (0..l.len as usize).find(|&k| l.items[k] == a).unwrap()
                };
                self.bot.insert_after_in_leaf(
                    a_bleaf_now,
                    pos,
                    b1,
                    &self.width,
                    &self.mark,
                    &mut self.stats,
                );
            } else {
                let b_tleaf = self.top.band_leaf[bu];
                self.top.flush_to_node::<false>(
                    b_tleaf,
                    &mut self.path,
                    &mut self.word,
                    &self.mark,
                    &mut self.grammar,
                    &mut self.stats,
                );
                let a_bleaf = self.bot.band_leaf[au];
                self.bot.flush_to_node::<true>(
                    a_bleaf,
                    &mut self.path,
                    &mut self.word,
                    &self.mark,
                    &mut self.grammar,
                    &mut self.stats,
                );
                let cw = self.grammar.concat(self.word[au], self.word[bu]);
                self.width[bu] = wb - wa;
                self.word[au] = cw;
                self.bot.pull_up_leaf(b_bleaf, &self.width, &self.mark);

                self.top.pop_from_rightmost_leaf::<false>(
                    a_tleaf,
                    &self.width,
                    &self.mark,
                    &mut self.word,
                    &mut self.grammar,
                    &mut self.stats,
                );
                let b_tleaf_now = self.top.band_leaf[bu];
                let pos = {
                    let l = &self.top.leaves[b_tleaf_now as usize];
                    (0..l.len as usize).find(|&k| l.items[k] == b1).unwrap()
                };
                self.top.insert_after_in_leaf(
                    b_tleaf_now,
                    pos,
                    a,
                    &self.width,
                    &self.mark,
                    &mut self.stats,
                );
            }
            return PhaseEvent::ScalarMark;
        }

        // 4. Unmarked strict winner: ONE-TURN WINNER PHASE!
        if wa > wb {
            // Fast k == 1 short-circuit: peek immediate left neighbour in `b_bleaf` (L1 cache hit)!
            if FAST {
                let bl = &self.bot.leaves[b_bleaf as usize];
                if bl.len >= 2 {
                    let b2 = bl.items[bl.len as usize - 2];
                    let b2u = b2 as usize;
                    if b2 == a || self.mark[b2u] != 0 || wb + self.width[b2u] >= wa {
                        self.stats.fast_k1_hits += 1;
                        self.stats.elementary_steps += 1;
                        self.stats.phases_executed += 1;
                        let a_bleaf = self.bot.band_leaf[au];
                        self.bot.flush_to_node::<true>(
                            a_bleaf,
                            &mut self.path,
                            &mut self.word,
                            &self.mark,
                            &mut self.grammar,
                            &mut self.stats,
                        );
                        let b_tleaf = self.top.band_leaf[bu];
                        self.top.flush_to_node::<false>(
                            b_tleaf,
                            &mut self.path,
                            &mut self.word,
                            &self.mark,
                            &mut self.grammar,
                            &mut self.stats,
                        );
                        self.word[bu] = self.grammar.concat(self.word[au], self.word[bu]);
                        self.width[au] = wa - wb;
                        self.top.pull_up_leaf(a_tleaf, &self.width, &self.mark);
                        self.bot.pop_from_rightmost_leaf::<true>(
                            b_bleaf,
                            &self.width,
                            &self.mark,
                            &mut self.word,
                            &mut self.grammar,
                            &mut self.stats,
                        );
                        let a_bleaf_now = self.bot.band_leaf[au];
                        let pos = {
                            let l = &self.bot.leaves[a_bleaf_now as usize];
                            (0..l.len as usize).find(|&k| l.items[k] == a).unwrap()
                        };
                        self.bot.insert_after_in_leaf(
                            a_bleaf_now,
                            pos,
                            b1,
                            &self.width,
                            &self.mark,
                            &mut self.stats,
                        );
                        return PhaseEvent::TopPhase { k: 1 };
                    }
                }
            }

            let a_bleaf = self.bot.band_leaf[au];
            let pos = {
                let l = &self.bot.leaves[a_bleaf as usize];
                (0..l.len as usize).find(|&k| l.items[k] == a).unwrap()
            };
            let (b_le, b_gt) = self.bot.split_at_leaf_pos::<true>(
                a_bleaf,
                pos + 1,
                &mut self.path,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );
            debug_assert_ne!(b_gt, NIL);

            let (mid, suffix) = self.bot.split_eligible_suffix::<true>(
                b_gt,
                wa - 1,
                &mut self.path,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );
            debug_assert_ne!(suffix, NIL);

            let (delta, k, _) = self.bot.meta_of(suffix);
            let w_a = self.word[au];

            self.bot
                .apply_tag_node::<true>(suffix, w_a, &mut self.grammar, &mut self.stats, true);

            self.width[au] = wa - delta;
            self.top.pull_up_leaf(a_tleaf, &self.width, &self.mark);
            let a_bleaf_now = self.bot.band_leaf[au];
            self.bot.pull_up_leaf(a_bleaf_now, &self.width, &self.mark);

            let left_joined = self.bot.join::<true>(
                b_le,
                suffix,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );
            self.bot.root = self.bot.join::<true>(
                left_joined,
                mid,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );

            self.stats.elementary_steps += k as u64;
            self.stats.phases_executed += 1;
            if k >= 2 {
                self.stats.phases_k_ge_2 += 1;
                self.stats.steps_in_k_ge_2 += k as u64;
            }
            PhaseEvent::TopPhase { k }
        } else {
            // Fast k == 1 short-circuit for bottom-wins
            if FAST {
                let tl = &self.top.leaves[a_tleaf as usize];
                if tl.len >= 2 {
                    let a2 = tl.items[tl.len as usize - 2];
                    let a2u = a2 as usize;
                    if a2 == b1 || self.mark[a2u] != 0 || wa + self.width[a2u] >= wb {
                        self.stats.fast_k1_hits += 1;
                        self.stats.elementary_steps += 1;
                        self.stats.phases_executed += 1;
                        let b_tleaf = self.top.band_leaf[bu];
                        self.top.flush_to_node::<false>(
                            b_tleaf,
                            &mut self.path,
                            &mut self.word,
                            &self.mark,
                            &mut self.grammar,
                            &mut self.stats,
                        );
                        let a_bleaf = self.bot.band_leaf[au];
                        self.bot.flush_to_node::<true>(
                            a_bleaf,
                            &mut self.path,
                            &mut self.word,
                            &self.mark,
                            &mut self.grammar,
                            &mut self.stats,
                        );
                        self.word[au] = self.grammar.concat(self.word[au], self.word[bu]);
                        self.width[bu] = wb - wa;
                        self.bot.pull_up_leaf(b_bleaf, &self.width, &self.mark);
                        self.top.pop_from_rightmost_leaf::<false>(
                            a_tleaf,
                            &self.width,
                            &self.mark,
                            &mut self.word,
                            &mut self.grammar,
                            &mut self.stats,
                        );
                        let b_tleaf_now = self.top.band_leaf[bu];
                        let pos = {
                            let l = &self.top.leaves[b_tleaf_now as usize];
                            (0..l.len as usize).find(|&k| l.items[k] == b1).unwrap()
                        };
                        self.top.insert_after_in_leaf(
                            b_tleaf_now,
                            pos,
                            a,
                            &self.width,
                            &self.mark,
                            &mut self.stats,
                        );
                        return PhaseEvent::BotPhase { k: 1 };
                    }
                }
            }

            let b_tleaf = self.top.band_leaf[bu];
            let pos = {
                let l = &self.top.leaves[b_tleaf as usize];
                (0..l.len as usize).find(|&k| l.items[k] == b1).unwrap()
            };
            let (t_le, t_gt) = self.top.split_at_leaf_pos::<false>(
                b_tleaf,
                pos + 1,
                &mut self.path,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );
            debug_assert_ne!(t_gt, NIL);

            let (mid, suffix) = self.top.split_eligible_suffix::<false>(
                t_gt,
                wb - 1,
                &mut self.path,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );
            debug_assert_ne!(suffix, NIL);

            let (delta, k, _) = self.top.meta_of(suffix);
            let w_b = self.word[bu];

            self.top
                .apply_tag_node::<false>(suffix, w_b, &mut self.grammar, &mut self.stats, true);

            self.width[bu] = wb - delta;
            self.bot.pull_up_leaf(b_bleaf, &self.width, &self.mark);
            let b_tleaf_now = self.top.band_leaf[bu];
            self.top.pull_up_leaf(b_tleaf_now, &self.width, &self.mark);

            let left_joined = self.top.join::<false>(
                t_le,
                suffix,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );
            self.top.root = self.top.join::<false>(
                left_joined,
                mid,
                &self.width,
                &self.mark,
                &mut self.word,
                &mut self.grammar,
                &mut self.stats,
            );

            self.stats.elementary_steps += k as u64;
            self.stats.phases_executed += 1;
            if k >= 2 {
                self.stats.phases_k_ge_2 += 1;
                self.stats.steps_in_k_ge_2 += k as u64;
            }
            PhaseEvent::BotPhase { k }
        }
    }

    pub fn run_to_end(&mut self) -> u64 {
        let t0 = Instant::now();
        let root = loop {
            if let PhaseEvent::ClosedMarked(w) = self.step_phase() {
                break w;
            }
        };
        self.stats.induce_ns = t0.elapsed().as_nanos() as u64;
        root
    }

    pub fn snapshot(&self) -> GeometrySnapshot {
        let r = self.width.len();
        let mut top_order = Vec::new();
        let mut bot_order = Vec::new();
        let mut l_bytes: Vec<Vec<u8>> = vec![Vec::new(); r];
        let mut r_bytes: Vec<Vec<u8>> = vec![Vec::new(); r];
        self.bot.walk_order(
            self.bot.root,
            true,
            &self.grammar,
            &[],
            &mut bot_order,
            &mut l_bytes,
        );
        self.top.walk_order(
            self.top.root,
            false,
            &self.grammar,
            &[],
            &mut top_order,
            &mut r_bytes,
        );
        let widths = top_order
            .iter()
            .map(|&h| (h, self.width[h as usize]))
            .collect();
        let marks = top_order
            .iter()
            .map(|&h| (h, self.mark[h as usize] != 0))
            .collect();
        let words = top_order
            .iter()
            .map(|&h| {
                let hu = h as usize;
                let mut w = l_bytes[hu].clone();
                self.grammar.expand_word(self.word[hu], &mut w);
                w.extend_from_slice(&r_bytes[hu]);
                (h, w)
            })
            .collect();
        GeometrySnapshot {
            top_order,
            bot_order,
            widths,
            marks,
            words,
        }
    }
}
