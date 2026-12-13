#![forbid(unsafe_code)]

use crate::grammar::{bottom_order_of, Grammar, Letter, EMPTY, NIL};
use crate::scalar::GeometrySnapshot;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseEvent {
    ClosedMarked(u64),
    ClosedUnmarked,
    ScalarTie,
    ScalarMark,
    TopPhase { k: u32 },
    BotPhase { k: u32 },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SplayStats {
    #[allow(dead_code)]
    pub letters: u64,
    pub elementary_steps: u64,
    pub phases_executed: u64, // TopPhase + BotPhase (including k=1)
    pub phases_k_ge_2: u64,
    pub steps_in_k_ge_2: u64,
    pub scalar_ties: u64,
    pub scalar_marks: u64,
    pub closures: u64,
    // Locator & lazy-tag work counters
    pub splays: u64,
    pub rotations: u64,
    pub boundary_hops: u64,
    pub tag_applies: u64,       // O(1) lazy tag writes at subtree root
    pub tag_pushdowns: u64,     // internal nodes where a non-empty tag was pushed down
    pub tag_word_concats: u64,  // word[u] <- tag · word[u] or word[u] · tag during pushdown
    pub tag_child_copies: u64,  // child tag was EMPTY -> copied pointer (0 grammar concats)
    pub tag_child_concats: u64, // child tag was non-EMPTY -> composed tag (1 grammar concat)
    // Timing breakdown
    pub build_ns: u64,
    pub induce_ns: u64,
}

#[derive(Clone, Copy)]
struct Node {
    left: u32,
    right: u32,
    par: u32,
    sub_w: u32,
    sub_cnt: u32,
    sub_m: u8,
    tag: u64, // LTag in bottom tree, RTag in top tree
}

impl Default for Node {
    fn default() -> Self {
        Self {
            left: NIL,
            right: NIL,
            par: NIL,
            sub_w: 0,
            sub_cnt: 0,
            sub_m: 0,
            tag: EMPTY,
        }
    }
}

/// Variant 1: Dual Splay Tree one-turn winner-phase constructor with two-sided lazy winner tags.
/// - Bottom tree (`bot`) holds `LTag` (`w -> ltag · w`) for top-wins phases.
/// - Top tree (`top`) holds `RTag` (`w -> w · rtag`) for bottom-wins phases.
/// Because left and right concatenation commute in the free monoid, tags in `bot` and `top`
/// never require cross-tree flushing until a band is actually needed at a front.
pub struct SplayPhase {
    top: Vec<Node>,
    bot: Vec<Node>,
    t_root: u32,
    b_root: u32,
    width: Vec<u32>,
    mark: Vec<u8>,
    word: Vec<u64>,
    path: Vec<u32>,
    pub grammar: Grammar,
    pub stats: SplayStats,
}

impl SplayPhase {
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

        let mut top = vec![Node::default(); r];
        let mut bot = vec![Node::default(); r];
        let t_root = Self::build_balanced(&top_order, &width, &mark, &mut top);
        let b_root = Self::build_balanced(&bot_order, &width, &mark, &mut bot);

        let grammar = Grammar::new(r * 2);
        let build_ns = t0.elapsed().as_nanos() as u64;
        Self {
            top,
            bot,
            t_root,
            b_root,
            width,
            mark,
            word,
            path: Vec::with_capacity(64),
            grammar,
            stats: SplayStats {
                letters: r as u64,
                build_ns,
                ..Default::default()
            },
        }
    }

    fn build_balanced(order: &[u32], width: &[u32], mark: &[u8], nodes: &mut [Node]) -> u32 {
        fn rec(
            order: &[u32],
            lo: usize,
            hi: usize,
            par: u32,
            width: &[u32],
            mark: &[u8],
            nodes: &mut [Node],
        ) -> u32 {
            if lo >= hi {
                return NIL;
            }
            let mid = lo + (hi - lo) / 2;
            let u = order[mid];
            let uu = u as usize;
            let lc = rec(order, lo, mid, u, width, mark, nodes);
            let rc = rec(order, mid + 1, hi, u, width, mark, nodes);
            let mut sw = width[uu];
            let mut sc = 1u32;
            let mut sm = mark[uu];
            if lc != NIL {
                let l = &nodes[lc as usize];
                sw += l.sub_w;
                sc += l.sub_cnt;
                sm |= l.sub_m;
            }
            if rc != NIL {
                let r = &nodes[rc as usize];
                sw += r.sub_w;
                sc += r.sub_cnt;
                sm |= r.sub_m;
            }
            nodes[uu] = Node {
                left: lc,
                right: rc,
                par,
                sub_w: sw,
                sub_cnt: sc,
                sub_m: sm,
                tag: EMPTY,
            };
            u
        }
        rec(order, 0, order.len(), NIL, width, mark, nodes)
    }

    #[inline(always)]
    fn pull(nodes: &mut [Node], width: &[u32], mark: &[u8], u: u32) {
        let uu = u as usize;
        let lc = nodes[uu].left;
        let rc = nodes[uu].right;
        let mut sw = width[uu];
        let mut sc = 1u32;
        let mut sm = mark[uu];
        if lc != NIL {
            let l = &nodes[lc as usize];
            sw += l.sub_w;
            sc += l.sub_cnt;
            sm |= l.sub_m;
        }
        if rc != NIL {
            let r = &nodes[rc as usize];
            sw += r.sub_w;
            sc += r.sub_cnt;
            sm |= r.sub_m;
        }
        let n = &mut nodes[uu];
        n.sub_w = sw;
        n.sub_cnt = sc;
        n.sub_m = sm;
    }

    /// Push lazy tag from `u` down to `word[u]` and `u`'s children.
    /// `IS_BOT == true`: `tag` is an `LTag` (prepend on LEFT).
    /// `IS_BOT == false`: `tag` is an `RTag` (append on RIGHT).
    #[inline]
    fn push<const IS_BOT: bool>(&mut self, u: u32) {
        let uu = u as usize;
        let (tag, lc, rc) = if IS_BOT {
            let n = &mut self.bot[uu];
            let t = n.tag;
            if t == EMPTY {
                return;
            }
            n.tag = EMPTY;
            (t, n.left, n.right)
        } else {
            let n = &mut self.top[uu];
            let t = n.tag;
            if t == EMPTY {
                return;
            }
            n.tag = EMPTY;
            (t, n.left, n.right)
        };
        debug_assert_eq!(self.mark[uu], 0, "lazy tag must never touch a marked band");
        self.stats.tag_pushdowns += 1;
        self.stats.tag_word_concats += 1;
        if IS_BOT {
            self.word[uu] = self.grammar.concat(tag, self.word[uu]);
            if lc != NIL {
                let cur = self.bot[lc as usize].tag;
                if cur == EMPTY {
                    self.bot[lc as usize].tag = tag;
                    self.stats.tag_child_copies += 1;
                } else {
                    self.bot[lc as usize].tag = self.grammar.concat_tag(tag, cur);
                    self.stats.tag_child_concats += 1;
                }
            }
            if rc != NIL {
                let cur = self.bot[rc as usize].tag;
                if cur == EMPTY {
                    self.bot[rc as usize].tag = tag;
                    self.stats.tag_child_copies += 1;
                } else {
                    self.bot[rc as usize].tag = self.grammar.concat_tag(tag, cur);
                    self.stats.tag_child_concats += 1;
                }
            }
        } else {
            self.word[uu] = self.grammar.concat(self.word[uu], tag);
            if lc != NIL {
                let cur = self.top[lc as usize].tag;
                if cur == EMPTY {
                    self.top[lc as usize].tag = tag;
                    self.stats.tag_child_copies += 1;
                } else {
                    self.top[lc as usize].tag = self.grammar.concat_tag(cur, tag);
                    self.stats.tag_child_concats += 1;
                }
            }
            if rc != NIL {
                let cur = self.top[rc as usize].tag;
                if cur == EMPTY {
                    self.top[rc as usize].tag = tag;
                    self.stats.tag_child_copies += 1;
                } else {
                    self.top[rc as usize].tag = self.grammar.concat_tag(cur, tag);
                    self.stats.tag_child_concats += 1;
                }
            }
        }
    }

    #[inline]
    fn apply_tag<const IS_BOT: bool>(&mut self, u: u32, winner_word: u64) {
        let uu = u as usize;
        self.stats.tag_applies += 1;
        if IS_BOT {
            debug_assert_eq!(self.bot[uu].sub_m, 0);
            let cur = self.bot[uu].tag;
            if cur == EMPTY {
                self.bot[uu].tag = winner_word;
            } else {
                self.bot[uu].tag = self.grammar.concat_tag(winner_word, cur);
            }
        } else {
            debug_assert_eq!(self.top[uu].sub_m, 0);
            let cur = self.top[uu].tag;
            if cur == EMPTY {
                self.top[uu].tag = winner_word;
            } else {
                self.top[uu].tag = self.grammar.concat_tag(cur, winner_word);
            }
        }
    }

    #[inline]
    fn rotate<const IS_BOT: bool>(&mut self, x: u32) {
        self.stats.rotations += 1;
        let nodes = if IS_BOT { &mut self.bot } else { &mut self.top };
        let xu = x as usize;
        let p = nodes[xu].par;
        let pu = p as usize;
        let g = nodes[pu].par;
        let is_left = nodes[pu].left == x;
        if is_left {
            let b = nodes[xu].right;
            nodes[pu].left = b;
            if b != NIL {
                nodes[b as usize].par = p;
            }
            nodes[xu].right = p;
        } else {
            let b = nodes[xu].left;
            nodes[pu].right = b;
            if b != NIL {
                nodes[b as usize].par = p;
            }
            nodes[xu].left = p;
        }
        nodes[pu].par = x;
        nodes[xu].par = g;
        if g != NIL {
            let gu = g as usize;
            if nodes[gu].left == p {
                nodes[gu].left = x;
            } else {
                nodes[gu].right = x;
            }
        }
        Self::pull(nodes, &self.width, &self.mark, p);
        Self::pull(nodes, &self.width, &self.mark, x);
    }

    /// Splay node `x` to the root of its current connected tree (which may be a detached subtree).
    /// Returns `x` (the new root). Pushes all lazy tags on the path from root down to `x`.
    fn splay_in_subtree<const IS_BOT: bool>(&mut self, x: u32) -> u32 {
        self.stats.splays += 1;
        self.path.clear();
        let mut cur = x;
        {
            let nodes = if IS_BOT { &self.bot } else { &self.top };
            while cur != NIL {
                self.path.push(cur);
                cur = nodes[cur as usize].par;
            }
        }
        for i in (0..self.path.len()).rev() {
            let u = self.path[i];
            self.push::<IS_BOT>(u);
        }
        loop {
            let (p, g, x_left, p_left) = {
                let nodes = if IS_BOT { &self.bot } else { &self.top };
                let p = nodes[x as usize].par;
                if p == NIL {
                    break;
                }
                let g = nodes[p as usize].par;
                let x_left = nodes[p as usize].left == x;
                let p_left = if g != NIL {
                    nodes[g as usize].left == p
                } else {
                    false
                };
                (p, g, x_left, p_left)
            };
            if g == NIL {
                self.rotate::<IS_BOT>(x);
            } else if x_left == p_left {
                self.rotate::<IS_BOT>(p);
                self.rotate::<IS_BOT>(x);
            } else {
                self.rotate::<IS_BOT>(x);
                self.rotate::<IS_BOT>(x);
            }
        }
        x
    }

    #[inline]
    fn splay_root<const IS_BOT: bool>(&mut self, x: u32) {
        let r = self.splay_in_subtree::<IS_BOT>(x);
        if IS_BOT {
            self.b_root = r;
        } else {
            self.t_root = r;
        }
    }

    #[inline]
    fn splay_rightmost_in<const IS_BOT: bool>(&mut self, mut u: u32) -> u32 {
        loop {
            self.push::<IS_BOT>(u);
            let r = if IS_BOT {
                self.bot[u as usize].right
            } else {
                self.top[u as usize].right
            };
            if r == NIL {
                break;
            }
            u = r;
        }
        self.splay_in_subtree::<IS_BOT>(u)
    }

    #[inline]
    fn splay_leftmost_in<const IS_BOT: bool>(&mut self, mut u: u32) -> u32 {
        loop {
            self.push::<IS_BOT>(u);
            let l = if IS_BOT {
                self.bot[u as usize].left
            } else {
                self.top[u as usize].left
            };
            if l == NIL {
                break;
            }
            u = l;
        }
        self.splay_in_subtree::<IS_BOT>(u)
    }

    /// One boundary lookup in `sub` (which is strictly after the winner in its order)
    /// to split `sub` into `(mid, suffix)` where `suffix` is the maximal unmarked suffix
    /// with total width `<= rem` (`rem = winner_width - 1`).
    /// Never pushes down or visits nodes strictly inside the accepted suffix!
    fn split_eligible_suffix<const IS_BOT: bool>(&mut self, sub: u32, mut rem: u32) -> (u32, u32) {
        let (sub_m, sub_w) = if IS_BOT {
            let n = &self.bot[sub as usize];
            (n.sub_m, n.sub_w)
        } else {
            let n = &self.top[sub as usize];
            (n.sub_m, n.sub_w)
        };
        if sub_m == 0 && sub_w <= rem {
            // Whole `sub` is eligible (one full turn of `sub`, stopping before winner itself).
            return (NIL, sub);
        }
        // Descend from the right to find the stopping band `stop`.
        let mut u = sub;
        let stop = loop {
            self.stats.boundary_hops += 1;
            self.push::<IS_BOT>(u);
            let r = if IS_BOT {
                self.bot[u as usize].right
            } else {
                self.top[u as usize].right
            };
            if r != NIL {
                let (rm, rw) = if IS_BOT {
                    let rn = &self.bot[r as usize];
                    (rn.sub_m, rn.sub_w)
                } else {
                    let rn = &self.top[r as usize];
                    (rn.sub_m, rn.sub_w)
                };
                if rm != 0 || rw > rem {
                    u = r;
                    continue;
                }
                rem -= rw;
            }
            let uu = u as usize;
            if self.mark[uu] != 0 || self.width[uu] > rem {
                break u;
            }
            rem -= self.width[uu];
            u = if IS_BOT {
                self.bot[uu].left
            } else {
                self.top[uu].left
            };
            debug_assert_ne!(u, NIL, "stopping band must exist");
        };

        // Splay `stop` to the root of `sub`; its right child is the entire eligible suffix!
        let mid = self.splay_in_subtree::<IS_BOT>(stop);
        let suffix = if IS_BOT {
            let s = self.bot[mid as usize].right;
            self.bot[mid as usize].right = NIL;
            if s != NIL {
                self.bot[s as usize].par = NIL;
            }
            Self::pull(&mut self.bot, &self.width, &self.mark, mid);
            s
        } else {
            let s = self.top[mid as usize].right;
            self.top[mid as usize].right = NIL;
            if s != NIL {
                self.top[s as usize].par = NIL;
            }
            Self::pull(&mut self.top, &self.width, &self.mark, mid);
            s
        };
        (mid, suffix)
    }

    /// Execute one phase (or closure / scalar tie / scalar marked step).
    pub fn step_phase(&mut self) -> PhaseEvent {
        // Bring rightmost of top (`a`) and rightmost of bottom (`b1`) to their roots.
        let a = self.splay_rightmost_in::<false>(self.t_root);
        self.t_root = a;
        let b1 = self.splay_rightmost_in::<true>(self.b_root);
        self.b_root = b1;

        let au = a as usize;
        let bu = b1 as usize;

        // 1. Cycle closure: `a == b1` (last in both orders).
        if a == b1 {
            self.stats.closures += 1;
            if self.mark[au] != 0 {
                return PhaseEvent::ClosedMarked(self.word[au]);
            }
            // Pop `a` from both roots (`t_right[a] == NIL` and `b_right[a] == NIL`).
            let tl = self.top[au].left;
            if tl != NIL {
                self.top[tl as usize].par = NIL;
            }
            self.t_root = tl;
            let bl = self.bot[au].left;
            if bl != NIL {
                self.bot[bl as usize].par = NIL;
            }
            self.b_root = bl;
            return PhaseEvent::ClosedUnmarked;
        }

        let wa = self.width[au];
        let wb = self.width[bu];

        // 2. Tie (`wa == wb`): scalar merge.
        if wa == wb {
            self.stats.elementary_steps += 1;
            self.stats.scalar_ties += 1;
            // Flush `a` in bottom tree and `b1` in top tree so both words are exact.
            self.splay_root::<true>(a);
            self.splay_root::<false>(b1);
            let cw = self.grammar.concat(self.word[au], self.word[bu]);
            let m = self.mark[au] | self.mark[bu];

            // Remove `a` from right end of top tree.
            let a_top = self.splay_rightmost_in::<false>(self.t_root);
            debug_assert_eq!(a_top, a);
            let tl = self.top[au].left;
            if tl != NIL {
                self.top[tl as usize].par = NIL;
            }
            self.t_root = tl;

            // Remove `b1` from right end of bottom tree.
            let b_bot = self.splay_rightmost_in::<true>(self.b_root);
            debug_assert_eq!(b_bot, b1);
            let bl = self.bot[bu].left;
            if bl != NIL {
                self.bot[bl as usize].par = NIL;
            }
            self.b_root = bl;

            // Replace `b1` by `a` at `b1`'s position in top tree.
            self.splay_root::<false>(b1);
            let lb = self.top[bu].left;
            let rb = self.top[bu].right;
            self.top[au] = Node {
                left: lb,
                right: rb,
                par: NIL,
                sub_w: 0,
                sub_cnt: 0,
                sub_m: 0,
                tag: EMPTY,
            };
            if lb != NIL {
                self.top[lb as usize].par = a;
            }
            if rb != NIL {
                self.top[rb as usize].par = a;
            }
            self.t_root = a;

            self.word[au] = cw;
            self.mark[au] = m;
            Self::pull(&mut self.top, &self.width, &self.mark, a);
            // Update `a` in bottom tree (splay to root so `sub_m` propagates cleanly).
            self.splay_root::<true>(a);
            Self::pull(&mut self.bot, &self.width, &self.mark, a);
            return PhaseEvent::ScalarTie;
        }

        // 3. Marked front band (remember invariant: marked band always has width 1, so it loses!).
        if self.mark[au] != 0 || self.mark[bu] != 0 {
            self.stats.elementary_steps += 1;
            self.stats.scalar_marks += 1;
            if wa > wb {
                // `b1` is marked (width 1) and loses to `a`.
                debug_assert_eq!(self.mark[bu], 1);
                debug_assert_eq!(self.mark[au], 0);
                // Flush `a` in bot (`a` becomes `b_root`, `b1` is rightmost of `b_right[a]`)
                // and flush `b1` in top (`b1` becomes `t_root`).
                self.splay_root::<true>(a);
                self.splay_root::<false>(b1);
                let cw = self.grammar.concat(self.word[au], self.word[bu]);
                self.width[au] = wa - wb;
                self.word[bu] = cw;
                // Update `a` in top tree (`width[a]` changed).
                self.splay_root::<false>(a);
                Self::pull(&mut self.top, &self.width, &self.mark, a);

                // In bottom tree: remove `b1` from right end of `b_right[a]`, insert right after `a`.
                let b_gt = self.bot[au].right;
                debug_assert_ne!(b_gt, NIL);
                self.bot[au].right = NIL;
                self.bot[b_gt as usize].par = NIL;
                let b_last = self.splay_rightmost_in::<true>(b_gt);
                debug_assert_eq!(b_last, b1);
                let mid = self.bot[bu].left;
                self.bot[bu].left = NIL;
                self.bot[bu].right = NIL;
                self.bot[bu].par = NIL;
                if mid != NIL {
                    self.bot[mid as usize].par = NIL;
                    self.bot[bu].right = mid;
                    self.bot[mid as usize].par = b1;
                }
                Self::pull(&mut self.bot, &self.width, &self.mark, b1);
                self.bot[au].right = b1;
                self.bot[b1 as usize].par = a;
                Self::pull(&mut self.bot, &self.width, &self.mark, a);
                self.b_root = a;
            } else {
                // `a` is marked (width 1) and loses to `b1`.
                debug_assert_eq!(self.mark[au], 1);
                debug_assert_eq!(self.mark[bu], 0);
                self.splay_root::<false>(b1);
                self.splay_root::<true>(a);
                let cw = self.grammar.concat(self.word[au], self.word[bu]);
                self.width[bu] = wb - wa;
                self.word[au] = cw;
                // Update `b1` in bottom tree (`width[b1]` changed).
                self.splay_root::<true>(b1);
                Self::pull(&mut self.bot, &self.width, &self.mark, b1);

                // In top tree: remove `a` from right end of `t_right[b1]`, insert right after `b1`.
                let t_gt = self.top[bu].right;
                debug_assert_ne!(t_gt, NIL);
                self.top[bu].right = NIL;
                self.top[t_gt as usize].par = NIL;
                let a_last = self.splay_rightmost_in::<false>(t_gt);
                debug_assert_eq!(a_last, a);
                let mid = self.top[au].left;
                self.top[au].left = NIL;
                self.top[au].right = NIL;
                self.top[au].par = NIL;
                if mid != NIL {
                    self.top[mid as usize].par = NIL;
                    self.top[au].right = mid;
                    self.top[mid as usize].par = a;
                }
                Self::pull(&mut self.top, &self.width, &self.mark, a);
                self.top[bu].right = a;
                self.top[au].par = b1;
                Self::pull(&mut self.top, &self.width, &self.mark, b1);
                self.t_root = b1;
            }
            return PhaseEvent::ScalarMark;
        }

        // 4. Unmarked strict winner: ONE-TURN WINNER PHASE!
        if wa > wb {
            // Top-wins phase: `a` wins over unmarked suffix `S` of `B_{> a}`.
            // Splay `a` in bottom tree: flushes `a`'s LTag (so `word[a]` is exact!)
            // AND splits bottom tree at `a` into `B_{<= a}` and `B_{> a} = bot[a].right`!
            self.splay_root::<true>(a);
            let b_gt = self.bot[au].right;
            debug_assert_ne!(b_gt, NIL);
            self.bot[au].right = NIL;
            self.bot[b_gt as usize].par = NIL;

            // ONE boundary lookup locating stopping band (no per-loser reads inside S!).
            let (mid, suffix) = self.split_eligible_suffix::<true>(b_gt, wa - 1);
            debug_assert_ne!(suffix, NIL);

            let delta = self.bot[suffix as usize].sub_w;
            let k = self.bot[suffix as usize].sub_cnt;
            let w_a = self.word[au];

            // ONE lazy left-tag write on `root(suffix)` (no per-loser writes inside S!).
            self.apply_tag::<true>(suffix, w_a);

            // Update winner width (`a` is root of BOTH `top` and `bot` -> O(1) pull!).
            self.width[au] = wa - delta;
            Self::pull(&mut self.top, &self.width, &self.mark, a);

            // Order-preserving splice of `suffix` immediately after `a`: `B_{<= a} · suffix · mid`.
            // Splay LEFTMOST of `mid` so we attach `suffix` as its left child WITHOUT touching `suffix`!
            let right_part = if mid == NIL {
                suffix
            } else {
                let m_first = self.splay_leftmost_in::<true>(mid);
                debug_assert_eq!(self.bot[m_first as usize].left, NIL);
                self.bot[m_first as usize].left = suffix;
                self.bot[suffix as usize].par = m_first;
                Self::pull(&mut self.bot, &self.width, &self.mark, m_first);
                m_first
            };
            self.bot[au].right = right_part;
            self.bot[right_part as usize].par = a;
            Self::pull(&mut self.bot, &self.width, &self.mark, a);
            self.b_root = a;

            self.stats.elementary_steps += k as u64;
            self.stats.phases_executed += 1;
            if k >= 2 {
                self.stats.phases_k_ge_2 += 1;
                self.stats.steps_in_k_ge_2 += k as u64;
            }
            PhaseEvent::TopPhase { k }
        } else {
            // Bottom-wins phase: `b1` wins over unmarked suffix `S` of `T_{> b1}`.
            self.splay_root::<false>(b1);
            let t_gt = self.top[bu].right;
            debug_assert_ne!(t_gt, NIL);
            self.top[bu].right = NIL;
            self.top[t_gt as usize].par = NIL;

            let (mid, suffix) = self.split_eligible_suffix::<false>(t_gt, wb - 1);
            debug_assert_ne!(suffix, NIL);

            let delta = self.top[suffix as usize].sub_w;
            let k = self.top[suffix as usize].sub_cnt;
            let w_b = self.word[bu];

            // ONE lazy right-tag write on `root(suffix)`.
            self.apply_tag::<false>(suffix, w_b);

            // Update winner width (`b1` is root of BOTH `bot` and `top` -> O(1) pull!).
            self.width[bu] = wb - delta;
            Self::pull(&mut self.bot, &self.width, &self.mark, b1);

            let right_part = if mid == NIL {
                suffix
            } else {
                let m_first = self.splay_leftmost_in::<false>(mid);
                debug_assert_eq!(self.top[m_first as usize].left, NIL);
                self.top[m_first as usize].left = suffix;
                self.top[suffix as usize].par = m_first;
                Self::pull(&mut self.top, &self.width, &self.mark, m_first);
                m_first
            };
            self.top[bu].right = right_part;
            self.top[right_part as usize].par = b1;
            Self::pull(&mut self.top, &self.width, &self.mark, b1);
            self.t_root = b1;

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

    /// Non-mutating geometry & expanded-word snapshot (verifies free-monoid commutativity directly
    /// without flushing or disturbing lazy tags!).
    pub fn snapshot(&self) -> GeometrySnapshot {
        let r = self.width.len();
        let mut top_order = Vec::new();
        let mut bot_order = Vec::new();
        let mut l_bytes: Vec<Vec<u8>> = vec![Vec::new(); r];
        let mut r_bytes: Vec<Vec<u8>> = vec![Vec::new(); r];

        fn walk_bot(
            nodes: &[Node],
            g: &Grammar,
            u: u32,
            acc: &[u8],
            order: &mut Vec<u32>,
            l_bytes: &mut [Vec<u8>],
        ) {
            if u == NIL {
                return;
            }
            let n = &nodes[u as usize];
            let mut next_acc = acc.to_vec();
            if n.tag != EMPTY {
                g.expand_word(n.tag, &mut next_acc);
            }
            walk_bot(nodes, g, n.left, &next_acc, order, l_bytes);
            order.push(u);
            l_bytes[u as usize] = next_acc.clone();
            walk_bot(nodes, g, n.right, &next_acc, order, l_bytes);
        }

        fn walk_top(
            nodes: &[Node],
            g: &Grammar,
            u: u32,
            acc: &[u8],
            order: &mut Vec<u32>,
            r_bytes: &mut [Vec<u8>],
        ) {
            if u == NIL {
                return;
            }
            let n = &nodes[u as usize];
            let mut next_acc = Vec::new();
            if n.tag != EMPTY {
                g.expand_word(n.tag, &mut next_acc);
            }
            next_acc.extend_from_slice(acc);
            walk_top(nodes, g, n.left, &next_acc, order, r_bytes);
            order.push(u);
            r_bytes[u as usize] = next_acc.clone();
            walk_top(nodes, g, n.right, &next_acc, order, r_bytes);
        }

        walk_bot(
            &self.bot,
            &self.grammar,
            self.b_root,
            &[],
            &mut bot_order,
            &mut l_bytes,
        );
        walk_top(
            &self.top,
            &self.grammar,
            self.t_root,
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
