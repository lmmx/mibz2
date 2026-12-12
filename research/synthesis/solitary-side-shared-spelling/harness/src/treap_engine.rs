#![forbid(unsafe_code)]

use crate::algebra::{ActionMode, ActionTag, AlgebraStats, SliceEvalStats, WordAlgebra, WordRef};
use crate::explicit::{ResidualSig, Run, Schedule};
use std::collections::VecDeque;

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
struct TNode {
    parent: u32,
    left: u32,
    right: u32,
    prio: u64,
    w: u32,
    sub_w: u32,
    sub_cnt: u32,
    own_tag: ActionTag,
    lazy_tag: ActionTag,
    /// Dominant forest endpoint hint for Arm S (`0` = none).
    hint_end: u32,
    /// Junction id valid when `parent == NONE`.
    junc: u32,
}

#[derive(Clone, Copy, Debug)]
struct Junction {
    roots: [u32; 2],
    alive: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TreapStats {
    pub peel_removals: u64,
    pub peel_by: [u64; 2],
    pub peel_units: u64,
    pub peel_max_moved: u64,
    pub post_peel_arcs: u64,
    pub post_peel_slots: u64,
    pub finish_splits: u64,
    pub finish_removals: u64,
    /// Locator work counters (charged honestly!):
    pub tree_splits: u64,
    pub tree_joins: u64,
    pub tree_pushes: u64,
    pub tree_boundary_probes: u64,
    pub tree_boundary_steps: u64,
    pub parent_climb_steps: u64,
    pub algebra: AlgebraStats,
    pub eval: SliceEvalStats,
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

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
}

pub struct SharedEngine {
    n: usize,
    mark: u32,
    live: usize,
    closed: bool,
    base_word: Vec<WordRef>,
    arc_alive: Vec<bool>,
    /// `sides[0]` = F-side (left actions / RevSlice), `sides[1]` = L-side (right actions / FwdSlice).
    sides: [Vec<TNode>; 2],
    juncs: Vec<Junction>,
    q: VecDeque<u64>,
    q_side: [VecDeque<u64>; 2],
    pub alg: WordAlgebra,
    pub stats: TreapStats,
}

impl SharedEngine {
    pub fn new(runs: &[Run], n: usize, primary: usize, mode: ActionMode) -> Self {
        let mut counts = [0usize; 256];
        for r in runs {
            counts[r.sym as usize] += r.len;
        }
        let mut starts = [0usize; 256];
        let mut acc = 0usize;
        for c in 0..256 {
            starts[c] = acc;
            acc += counts[c];
        }
        assert_eq!(acc, n);

        struct InitArc {
            w: u32,
            sym: u8,
            id: u32,
        }
        let mut init_arcs: Vec<InitArc> = Vec::with_capacity(runs.len() + 2);
        let mut mark = NONE;
        for r in runs {
            let l = r.start;
            let w = r.len;
            starts[r.sym as usize] += w;
            if primary >= l && primary < l + w {
                let p = primary - l;
                if p > 0 {
                    let id = init_arcs.len() as u32;
                    init_arcs.push(InitArc {
                        w: p as u32,
                        sym: r.sym,
                        id,
                    });
                }
                mark = init_arcs.len() as u32;
                init_arcs.push(InitArc {
                    w: 1,
                    sym: r.sym,
                    id: mark,
                });
                if w - p - 1 > 0 {
                    let id = init_arcs.len() as u32;
                    init_arcs.push(InitArc {
                        w: (w - p - 1) as u32,
                        sym: r.sym,
                        id,
                    });
                }
            } else {
                let id = init_arcs.len() as u32;
                init_arcs.push(InitArc {
                    w: w as u32,
                    sym: r.sym,
                    id,
                });
            }
        }
        assert_ne!(mark, NONE);
        let m = init_arcs.len();

        let mut f_buckets: Vec<Vec<u32>> = vec![Vec::new(); 256];
        for a in &init_arcs {
            f_buckets[a.sym as usize].push(a.id);
        }
        let mut f_order: Vec<u32> = Vec::with_capacity(m);
        for b in &f_buckets {
            f_order.extend_from_slice(b);
        }
        let l_order: Vec<u32> = (0..m as u32).collect();

        let mut base_word = Vec::with_capacity(m + 64);
        let mut arc_alive = Vec::with_capacity(m + 64);
        let mut side0 = Vec::with_capacity(m + 64);
        let mut side1 = Vec::with_capacity(m + 64);

        for a in &init_arcs {
            base_word.push(WordRef::Lit(a.sym));
            arc_alive.push(true);
            let make_node = |salt: u64| TNode {
                parent: NONE,
                left: NONE,
                right: NONE,
                prio: splitmix64((a.id as u64).wrapping_mul(2).wrapping_add(salt)),
                w: a.w,
                sub_w: a.w,
                sub_cnt: 1,
                own_tag: ActionTag::EMPTY,
                lazy_tag: ActionTag::EMPTY,
                hint_end: 0,
                junc: NONE,
            };
            side0.push(make_node(0x1111_2222_3333_4444));
            side1.push(make_node(0x5555_6666_7777_8888));
        }

        let mut eng = Self {
            n,
            mark,
            live: m,
            closed: false,
            base_word,
            arc_alive,
            sides: [side0, side1],
            juncs: Vec::new(),
            q: VecDeque::new(),
            q_side: [VecDeque::new(), VecDeque::new()],
            alg: WordAlgebra::new(mode),
            stats: TreapStats::default(),
        };

        let mut fi = 0usize;
        let mut li = 0usize;
        let mut f_start = 0usize;
        let mut l_start = 0usize;
        let mut f_sum = 0usize;
        let mut l_sum = 0usize;
        while fi < m || li < m {
            if f_sum <= l_sum {
                f_sum += init_arcs[f_order[fi] as usize].w as usize;
                fi += 1;
            } else {
                l_sum += init_arcs[l_order[li] as usize].w as usize;
                li += 1;
            }
            if f_sum == l_sum {
                let r0 = eng.build_treap_linear(0, &f_order[f_start..fi]);
                let r1 = eng.build_treap_linear(1, &l_order[l_start..li]);
                let jid = eng.alloc_junction(r0, r1);
                eng.offer_junction(jid);
                f_start = fi;
                l_start = li;
            }
        }
        assert_eq!(f_sum, n);
        assert_eq!(l_sum, n);
        eng
    }

    fn build_treap_linear(&mut self, s: usize, ids: &[u32]) -> u32 {
        let mut st: Vec<u32> = Vec::with_capacity(ids.len());
        for &id in ids {
            let prio = self.sides[s][id as usize].prio;
            let mut last = NONE;
            while let Some(&top) = st.last() {
                if self.sides[s][top as usize].prio < prio {
                    last = st.pop().unwrap();
                } else {
                    break;
                }
            }
            if last != NONE {
                self.sides[s][id as usize].left = last;
                self.sides[s][last as usize].parent = id;
            }
            if let Some(&top) = st.last() {
                self.sides[s][top as usize].right = id;
                self.sides[s][id as usize].parent = top;
            }
            st.push(id);
        }
        let root = st[0];
        self.sides[s][root as usize].parent = NONE;
        let mut order = Vec::with_capacity(ids.len());
        let mut dfs = vec![root];
        while let Some(u) = dfs.pop() {
            order.push(u);
            let l = self.sides[s][u as usize].left;
            let r = self.sides[s][u as usize].right;
            if l != NONE {
                dfs.push(l);
            }
            if r != NONE {
                dfs.push(r);
            }
        }
        for &u in order.iter().rev() {
            self.pull(s, u);
        }
        root
    }

    #[inline]
    fn alloc_junction(&mut self, r0: u32, r1: u32) -> u32 {
        let jid = self.juncs.len() as u32;
        self.sides[0][r0 as usize].parent = NONE;
        self.sides[0][r0 as usize].junc = jid;
        self.sides[1][r1 as usize].parent = NONE;
        self.sides[1][r1 as usize].junc = jid;
        debug_assert_eq!(
            self.sides[0][r0 as usize].sub_w,
            self.sides[1][r1 as usize].sub_w
        );
        self.juncs.push(Junction {
            roots: [r0, r1],
            alive: true,
        });
        jid
    }

    #[inline]
    fn set_junction_roots(&mut self, jid: u32, r0: u32, r1: u32) {
        self.sides[0][r0 as usize].parent = NONE;
        self.sides[0][r0 as usize].junc = jid;
        self.sides[1][r1 as usize].parent = NONE;
        self.sides[1][r1 as usize].junc = jid;
        debug_assert_eq!(
            self.sides[0][r0 as usize].sub_w,
            self.sides[1][r1 as usize].sub_w
        );
        self.juncs[jid as usize].roots = [r0, r1];
    }

    #[inline]
    fn apply_tag(&mut self, s: usize, u: u32, delta: ActionTag, is_push: bool) {
        if u == NONE || delta.is_empty() {
            return;
        }
        let has_children =
            self.sides[s][u as usize].left != NONE || self.sides[s][u as usize].right != NONE;
        let own = self.sides[s][u as usize].own_tag;
        let lazy = self.sides[s][u as usize].lazy_tag;
        if s == 0 {
            self.sides[0][u as usize].own_tag = self.alg.compose_left(delta, own, is_push);
            if has_children {
                self.sides[0][u as usize].lazy_tag = self.alg.compose_left(delta, lazy, is_push);
            }
            if let Some(e) = delta.slice_end(0) {
                self.sides[0][u as usize].hint_end = e;
            }
        } else {
            self.sides[1][u as usize].own_tag = self.alg.compose_right(own, delta, is_push);
            if has_children {
                self.sides[1][u as usize].lazy_tag = self.alg.compose_right(lazy, delta, is_push);
            }
            if let Some(e) = delta.slice_end(1) {
                self.sides[1][u as usize].hint_end = e;
            }
        }
    }

    #[inline]
    fn push(&mut self, s: usize, u: u32) {
        let tag = self.sides[s][u as usize].lazy_tag;
        if tag.is_empty() {
            return;
        }
        self.stats.tree_pushes += 1;
        let l = self.sides[s][u as usize].left;
        let r = self.sides[s][u as usize].right;
        if l != NONE {
            self.apply_tag(s, l, tag, true);
        }
        if r != NONE {
            self.apply_tag(s, r, tag, true);
        }
        self.sides[s][u as usize].lazy_tag = ActionTag::EMPTY;
    }

    #[inline]
    fn pull(&mut self, s: usize, u: u32) {
        let n = self.sides[s][u as usize];
        let (lw, lc, lh) = if n.left != NONE {
            let c = self.sides[s][n.left as usize];
            (c.sub_w, c.sub_cnt, c.hint_end)
        } else {
            (0, 0, 0)
        };
        let (rw, rc, rh) = if n.right != NONE {
            let c = self.sides[s][n.right as usize];
            (c.sub_w, c.sub_cnt, c.hint_end)
        } else {
            (0, 0, 0)
        };
        let node = &mut self.sides[s][u as usize];
        node.sub_w = lw + node.w + rw;
        node.sub_cnt = lc + 1 + rc;
        if let Some(e) = node.lazy_tag.slice_end(s) {
            node.hint_end = e;
        } else {
            let own_end = node.own_tag.slice_end(s).unwrap_or(0);
            let mut best_h = 0u32;
            let mut best_c = 0u32;
            if lh != 0 && lc > best_c {
                best_h = lh;
                best_c = lc;
            }
            if rh != 0 && rc > best_c {
                best_h = rh;
                best_c = rc;
            }
            if own_end != 0 && 1 > best_c {
                best_h = own_end;
            }
            node.hint_end = best_h;
        }
    }

    fn split_by_width(&mut self, s: usize, u: u32, target_w: u32) -> (u32, u32) {
        self.stats.tree_splits += 1;
        let (a, b) = self.split_rec(s, u, target_w);
        if a != NONE {
            self.sides[s][a as usize].parent = NONE;
        }
        if b != NONE {
            self.sides[s][b as usize].parent = NONE;
        }
        (a, b)
    }

    fn split_rec(&mut self, s: usize, u: u32, target_w: u32) -> (u32, u32) {
        if u == NONE {
            debug_assert_eq!(target_w, 0);
            return (NONE, NONE);
        }
        if target_w == 0 {
            return (NONE, u);
        }
        if target_w == self.sides[s][u as usize].sub_w {
            return (u, NONE);
        }
        self.push(s, u);
        let l = self.sides[s][u as usize].left;
        let lw = if l != NONE {
            self.sides[s][l as usize].sub_w
        } else {
            0
        };
        let uw = self.sides[s][u as usize].w;
        if target_w <= lw {
            let (a, b) = self.split_rec(s, l, target_w);
            self.sides[s][u as usize].left = b;
            if b != NONE {
                self.sides[s][b as usize].parent = u;
            }
            self.pull(s, u);
            (a, u)
        } else {
            debug_assert!(target_w >= lw + uw, "split inside arc width!");
            let r = self.sides[s][u as usize].right;
            let (a, b) = self.split_rec(s, r, target_w - lw - uw);
            self.sides[s][u as usize].right = a;
            if a != NONE {
                self.sides[s][a as usize].parent = u;
            }
            self.pull(s, u);
            (u, b)
        }
    }

    fn join(&mut self, s: usize, a: u32, b: u32) -> u32 {
        if a == NONE {
            if b != NONE {
                self.sides[s][b as usize].parent = NONE;
            }
            return b;
        }
        if b == NONE {
            self.sides[s][a as usize].parent = NONE;
            return a;
        }
        self.stats.tree_joins += 1;
        let r = self.join_rec(s, a, b);
        if r != NONE {
            self.sides[s][r as usize].parent = NONE;
        }
        r
    }

    fn join_rec(&mut self, s: usize, a: u32, b: u32) -> u32 {
        if a == NONE {
            return b;
        }
        if b == NONE {
            return a;
        }
        if self.sides[s][a as usize].prio >= self.sides[s][b as usize].prio {
            self.push(s, a);
            let ar = self.sides[s][a as usize].right;
            let nr = self.join_rec(s, ar, b);
            self.sides[s][a as usize].right = nr;
            if nr != NONE {
                self.sides[s][nr as usize].parent = a;
            }
            self.pull(s, a);
            a
        } else {
            self.push(s, b);
            let bl = self.sides[s][b as usize].left;
            let nl = self.join_rec(s, a, bl);
            self.sides[s][b as usize].left = nl;
            if nl != NONE {
                self.sides[s][nl as usize].parent = b;
            }
            self.pull(s, b);
            b
        }
    }

    fn root_and_offset(&mut self, s: usize, u: u32) -> (u32, u32, u32) {
        let mut cur = u;
        let l = self.sides[s][cur as usize].left;
        let mut off = if l != NONE {
            self.sides[s][l as usize].sub_w
        } else {
            0
        };
        while self.sides[s][cur as usize].parent != NONE {
            self.stats.parent_climb_steps += 1;
            let p = self.sides[s][cur as usize].parent;
            if self.sides[s][p as usize].right == cur {
                let pl = self.sides[s][p as usize].left;
                let plw = if pl != NONE {
                    self.sides[s][pl as usize].sub_w
                } else {
                    0
                };
                off += plw + self.sides[s][p as usize].w;
            }
            cur = p;
        }
        let jid = self.sides[s][cur as usize].junc;
        (cur, off, jid)
    }

    fn next_boundary_gt(&mut self, s: usize, root: u32, x: u32) -> u32 {
        self.stats.tree_boundary_probes += 1;
        let mut u = root;
        let mut acc = 0u32;
        loop {
            self.stats.tree_boundary_steps += 1;
            let n = self.sides[s][u as usize];
            let lw = if n.left != NONE {
                self.sides[s][n.left as usize].sub_w
            } else {
                0
            };
            let mid_lo = acc + lw;
            let mid_hi = mid_lo + n.w;
            if x < mid_lo {
                u = n.left;
            } else if x < mid_hi {
                return mid_hi;
            } else {
                acc = mid_hi;
                u = n.right;
            }
        }
    }

    #[inline]
    fn next_boundary_ge(&mut self, s: usize, root: u32, x: u32) -> u32 {
        debug_assert!(x > 0);
        self.next_boundary_gt(s, root, x - 1)
    }

    fn first_arc(&self, s: usize, mut u: u32) -> u32 {
        while self.sides[s][u as usize].left != NONE {
            u = self.sides[s][u as usize].left;
        }
        u
    }

    fn offer_junction(&mut self, jid: u32) {
        if !self.juncs[jid as usize].alive {
            return;
        }
        for s in 0..2 {
            let r = self.juncs[jid as usize].roots[s];
            if self.sides[s][r as usize].sub_cnt == 1 && r != self.mark {
                let item = ((r as u64) << 1) | (s as u64);
                self.q.push_back(item);
                self.q_side[s].push_back(item);
            }
        }
    }

    #[inline]
    fn can(&self, arc: u32, s: usize) -> bool {
        if arc == self.mark || !self.arc_alive[arc as usize] {
            return false;
        }
        let n = self.sides[s][arc as usize];
        n.parent == NONE && n.sub_cnt == 1
    }

    fn pop_next(
        &mut self,
        sched: Schedule,
        rng: &mut Rng64,
        alt_turn: &mut usize,
    ) -> Option<(u32, usize)> {
        match sched {
            Schedule::Fifo => self
                .q
                .pop_front()
                .map(|u| ((u >> 1) as u32, (u & 1) as usize)),
            Schedule::Lifo => self
                .q
                .pop_back()
                .map(|u| ((u >> 1) as u32, (u & 1) as usize)),
            Schedule::Random(_) => {
                if self.q.is_empty() {
                    return None;
                }
                let idx = (rng.next() as usize) % self.q.len();
                let u = self.q.swap_remove_back(idx).unwrap();
                Some(((u >> 1) as u32, (u & 1) as usize))
            }
            Schedule::LeftOnly => {
                while let Some(u) = self.q_side[0].pop_front() {
                    let a = (u >> 1) as u32;
                    if self.can(a, 0) {
                        return Some((a, 0));
                    }
                }
                while let Some(u) = self.q_side[1].pop_front() {
                    let a = (u >> 1) as u32;
                    if self.can(a, 1) {
                        return Some((a, 1));
                    }
                }
                None
            }
            Schedule::RightOnly => {
                while let Some(u) = self.q_side[1].pop_front() {
                    let a = (u >> 1) as u32;
                    if self.can(a, 1) {
                        return Some((a, 1));
                    }
                }
                while let Some(u) = self.q_side[0].pop_front() {
                    let a = (u >> 1) as u32;
                    if self.can(a, 0) {
                        return Some((a, 0));
                    }
                }
                None
            }
            Schedule::Alternating => {
                for step in 0..2 {
                    let s = (*alt_turn + step) & 1;
                    while let Some(u) = self.q_side[s].pop_front() {
                        let a = (u >> 1) as u32;
                        if self.can(a, s) {
                            *alt_turn = 1 - s;
                            return Some((a, s));
                        }
                    }
                }
                None
            }
        }
    }

    fn split_coincidences_in_range(&mut self, jid: u32, lo: u32, hi: u32) {
        let mut r0 = self.juncs[jid as usize].roots[0];
        let mut r1 = self.juncs[jid as usize].roots[1];
        if lo >= hi {
            self.offer_junction(jid);
            return;
        }
        let mut cuts: Vec<u32> = Vec::new();
        let mut c0 = self.next_boundary_gt(0, r0, lo);
        let mut c1 = self.next_boundary_gt(1, r1, lo);
        while c0 < hi && c1 < hi {
            if c0 == c1 {
                cuts.push(c0);
                c0 = self.next_boundary_gt(0, r0, c0);
                c1 = self.next_boundary_gt(1, r1, c1);
            } else if c0 < c1 {
                c0 = self.next_boundary_ge(0, r0, c1);
            } else {
                c1 = self.next_boundary_ge(1, r1, c0);
            }
        }

        if cuts.is_empty() {
            self.offer_junction(jid);
            return;
        }

        let mut prev = 0u32;
        let mut first = true;
        for &cut in &cuts {
            let delta = cut - prev;
            let (l0, rem0) = self.split_by_width(0, r0, delta);
            let (l1, rem1) = self.split_by_width(1, r1, delta);
            if first {
                self.set_junction_roots(jid, l0, l1);
                self.offer_junction(jid);
                first = false;
            } else {
                let nj = self.alloc_junction(l0, l1);
                self.offer_junction(nj);
            }
            r0 = rem0;
            r1 = rem1;
            prev = cut;
        }
        let nj = self.alloc_junction(r0, r1);
        self.offer_junction(nj);
    }

    fn erase(&mut self, d: u32, s: usize, in_finish: bool) {
        let t = 1 - s;
        let j_src = self.sides[s][d as usize].junc;
        debug_assert!(self.juncs[j_src as usize].alive);
        debug_assert_eq!(self.juncs[j_src as usize].roots[s], d);
        let moved_root = self.juncs[j_src as usize].roots[t];
        let w = self.sides[s][d as usize].w;

        let (dst_root, off_d, j_dst) = self.root_and_offset(t, d);
        if j_dst == j_src {
            self.closed = true;
            return;
        }

        let moved_cnt = self.sides[t][moved_root as usize].sub_cnt;
        if in_finish {
            self.stats.finish_removals += 1;
        } else {
            self.stats.peel_removals += 1;
            self.stats.peel_by[s] += 1;
            if w == 1 {
                self.stats.peel_units += 1;
            }
            if moved_cnt as u64 > self.stats.peel_max_moved {
                self.stats.peel_max_moved = moved_cnt as u64;
            }
        }

        self.juncs[j_src as usize].alive = false;
        self.arc_alive[d as usize] = false;
        self.live -= 1;

        let (a, rest) = self.split_by_width(t, dst_root, off_d);
        let (d_iso, b) = self.split_by_width(t, rest, w);
        debug_assert_eq!(d_iso, d);
        debug_assert_eq!(self.sides[t][d as usize].sub_cnt, 1);

        let p_d = self.sides[0][d as usize].own_tag;
        let s_d = self.sides[1][d as usize].own_tag;
        let w_d = self.alg.assemble(p_d, self.base_word[d as usize], s_d);

        let hint = self.sides[t][moved_root as usize].hint_end;
        let action = self.alg.make_action(t, hint, w_d, moved_cnt);
        self.apply_tag(t, moved_root, action, false);

        let ab = self.join(t, a, moved_root);
        let new_t_root = self.join(t, ab, b);
        self.juncs[j_dst as usize].roots[t] = new_t_root;
        self.sides[t][new_t_root as usize].parent = NONE;
        self.sides[t][new_t_root as usize].junc = j_dst;

        self.split_coincidences_in_range(j_dst, off_d, off_d + w);
    }

    pub fn peel(&mut self, sched: Schedule) -> bool {
        let seed = match sched {
            Schedule::Random(s) => s.max(1),
            _ => 1,
        };
        let mut rng = Rng64(seed);
        let mut alt_turn = 0usize;
        while let Some((arc, s)) = self.pop_next(sched, &mut rng, &mut alt_turn) {
            if !self.can(arc, s) {
                continue;
            }
            self.erase(arc, s, false);
            if self.closed {
                return false;
            }
        }
        let mut slots = 0u64;
        let mut links = 0u64;
        for (i, &alive) in self.arc_alive.iter().enumerate() {
            if alive {
                slots += self.sides[0][i].w as u64;
                links += 1;
            }
        }
        debug_assert_eq!(links as usize, self.live);
        self.stats.post_peel_arcs = links;
        self.stats.post_peel_slots = slots;
        true
    }

    pub fn residual_signature(&mut self) -> ResidualSig {
        let mut f_pos = vec![0usize; self.arc_alive.len()];
        let mut l_pos = vec![0usize; self.arc_alive.len()];
        let mut f_start_coinc = vec![false; self.arc_alive.len()];
        let mut l_start_coinc = vec![false; self.arc_alive.len()];
        let mut at = Vec::new();

        let mut base = 0usize;
        let mut order0 = Vec::new();
        let mut order1 = Vec::new();
        for jid in 0..self.juncs.len() {
            if !self.juncs[jid].alive {
                continue;
            }
            let r0 = self.juncs[jid].roots[0];
            let r1 = self.juncs[jid].roots[1];
            let jw = self.sides[0][r0 as usize].sub_w as usize;
            order0.clear();
            order1.clear();
            self.inorder(0, r0, &mut order0);
            self.inorder(1, r1, &mut order1);

            let mut off = 0usize;
            for (idx, &a) in order0.iter().enumerate() {
                f_pos[a as usize] = base + off;
                f_start_coinc[a as usize] = idx == 0;
                let w = self.sides[0][a as usize].w as usize;
                for _ in 0..w {
                    at.push(a);
                }
                off += w;
            }
            debug_assert_eq!(off, jw);
            off = 0;
            for (idx, &a) in order1.iter().enumerate() {
                l_pos[a as usize] = base + off;
                l_start_coinc[a as usize] = idx == 0;
                off += self.sides[1][a as usize].w as usize;
            }
            debug_assert_eq!(off, jw);
            base += jw;
        }
        assert_eq!(base, self.stats.post_peel_slots as usize);

        let mut sig = Vec::with_capacity(base);
        let mut next = self.mark;
        let mut k = 0usize;
        for step in 0..base {
            let i = next;
            if step > 0 {
                assert_ne!(i, self.mark);
            }
            let w = self.sides[0][i as usize].w as usize;
            sig.push((w, k, f_start_coinc[i as usize], l_start_coinc[i as usize]));
            let l = l_pos[i as usize] + k;
            next = at[l];
            k = l - f_pos[next as usize];
        }
        assert_eq!(next, self.mark);
        assert_eq!(k, 0);
        ResidualSig {
            live_arcs: self.live,
            live_slots: base,
            cycle_sig: sig,
        }
    }

    fn inorder(&self, s: usize, u: u32, out: &mut Vec<u32>) {
        if u == NONE {
            return;
        }
        self.inorder(s, self.sides[s][u as usize].left, out);
        out.push(u);
        self.inorder(s, self.sides[s][u as usize].right, out);
    }

    fn split_arc(&mut self, target: u32, k: u32) {
        self.stats.finish_splits += 1;
        let w = self.sides[0][target as usize].w;
        debug_assert!(k > 0 && k < w);
        let rem = w - k;
        let new_id = self.base_word.len() as u32;
        self.base_word.push(self.base_word[target as usize]);
        self.arc_alive.push(true);
        self.live += 1;

        for s in 0..2 {
            self.sides[s].push(TNode {
                parent: NONE,
                left: NONE,
                right: NONE,
                prio: splitmix64(
                    (new_id as u64)
                        .wrapping_mul(2)
                        .wrapping_add(s as u64 * 0x5555_6666_7777_8888 + 0x1111_2222_3333_4444),
                ),
                w: rem,
                sub_w: rem,
                sub_cnt: 1,
                own_tag: ActionTag::EMPTY,
                lazy_tag: ActionTag::EMPTY,
                hint_end: 0,
                junc: NONE,
            });
        }

        let mut touched: [(u32, u32); 2] = [(NONE, 0); 2];
        for s in 0..2 {
            let (root, off, jid) = self.root_and_offset(s, target);
            let (a, rest) = self.split_by_width(s, root, off);
            let (t_iso, b) = self.split_by_width(s, rest, w);
            debug_assert_eq!(t_iso, target);
            let tag = self.sides[s][target as usize].own_tag;
            let hint = self.sides[s][target as usize].hint_end;
            self.sides[s][target as usize].w = k;
            self.sides[s][target as usize].sub_w = k;
            self.sides[s][new_id as usize].own_tag = tag;
            self.sides[s][new_id as usize].hint_end = hint;
            let pair = self.join(s, target, new_id);
            let ab = self.join(s, a, pair);
            let nr = self.join(s, ab, b);
            self.juncs[jid as usize].roots[s] = nr;
            self.sides[s][nr as usize].parent = NONE;
            self.sides[s][nr as usize].junc = jid;
            touched[s] = (jid, off + k);
        }

        if touched[0].0 == touched[1].0 {
            let jid = touched[0].0;
            let lo = touched[0].1.min(touched[1].1).saturating_sub(1);
            let hi = (touched[0].1.max(touched[1].1) + 1)
                .min(self.sides[0][self.juncs[jid as usize].roots[0] as usize].sub_w);
            self.split_coincidences_in_range(jid, lo, hi);
        } else {
            for &(jid, cut) in &touched {
                if self.juncs[jid as usize].alive {
                    let jw = self.sides[0][self.juncs[jid as usize].roots[0] as usize].sub_w;
                    let lo = cut.saturating_sub(1);
                    let hi = (cut + 1).min(jw);
                    self.split_coincidences_in_range(jid, lo, hi);
                }
            }
        }
    }

    pub fn finish(&mut self) -> bool {
        let mut live_juncs: Vec<u32> = (0..self.juncs.len() as u32)
            .filter(|&j| self.juncs[j as usize].alive)
            .collect();
        let mut next_junc_scan = self.juncs.len() as u32;
        let mut rng = Rng64(1);
        let mut alt_turn = 0usize;

        while self.live > 1 {
            while next_junc_scan < self.juncs.len() as u32 {
                if self.juncs[next_junc_scan as usize].alive {
                    live_juncs.push(next_junc_scan);
                }
                next_junc_scan += 1;
            }
            live_juncs.retain(|&j| self.juncs[j as usize].alive);

            let mut best: Option<(u32, u32, u32)> = None;
            for &jid in &live_juncs {
                let r0 = self.juncs[jid as usize].roots[0];
                let r1 = self.juncs[jid as usize].roots[1];
                let a0 = self.first_arc(0, r0);
                let a1 = self.first_arc(1, r1);
                if a0 == a1 {
                    return false;
                }
                let w0 = self.sides[0][a0 as usize].w;
                let w1 = self.sides[1][a1 as usize].w;
                if w0 == w1 {
                    return false;
                }
                let sc = w0.min(w1);
                if best.is_none() || sc > best.unwrap().2 {
                    let target = if w0 > w1 { a0 } else { a1 };
                    best = Some((target, sc, sc));
                }
            }
            let Some((target, k, _)) = best else {
                return false;
            };
            self.split_arc(target, k);
            while let Some((arc, s)) = self.pop_next(Schedule::Lifo, &mut rng, &mut alt_turn) {
                if !self.can(arc, s) {
                    continue;
                }
                self.erase(arc, s, true);
                if self.closed {
                    return false;
                }
            }
        }
        assert_eq!(self.live, 1);
        assert!(self.arc_alive[self.mark as usize]);
        assert_eq!(self.sides[0][self.mark as usize].w, 1);
        true
    }

    pub fn emit_and_score(&mut self) -> Vec<u8> {
        let p_m = self.sides[0][self.mark as usize].own_tag;
        let s_m = self.sides[1][self.mark as usize].own_tag;
        // Theorem 1: phase = 1 + |P(mark)| automatically!
        let phase = 1usize + self.alg.tag_len(p_m) as usize;
        let root_word = self
            .alg
            .assemble(p_m, self.base_word[self.mark as usize], s_m);
        assert_eq!(self.alg.len(root_word) as usize, self.n);

        let (mut out, eval_stats) = self.alg.eval_hld_and_score(root_word);
        assert_eq!(out.len(), self.n);
        let rot = phase % self.n;
        out.rotate_left(rot);

        self.stats.algebra = self.alg.stats;
        self.stats.eval = eval_stats;
        out
    }
}
