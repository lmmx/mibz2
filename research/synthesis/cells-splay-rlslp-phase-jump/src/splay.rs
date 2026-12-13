#![forbid(unsafe_code)]

use std::time::Instant;

use crate::grammar::{Counters, Grammar, RunBlock, StateSnapshot, NONE};

#[derive(Clone, Copy, Debug)]
struct Node {
    parent: u32,
    ch: [u32; 2],
    sum: u64,
    count: u32,
    tag: u32, // side 0 (top_tree) => right-append tag; side 1 (bot_tree) => left-prepend tag
    has_mark: bool,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            parent: NONE,
            ch: [NONE, NONE],
            sum: 0,
            count: 0,
            tag: NONE,
            has_mark: false,
        }
    }
}

/// Result of executing one phase/tie/closure event in `SplayEngine`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseEvent {
    SelfClosureDone,
    SelfClosureDrop,
    Tie,
    Phase {
        elem_cuts: u64,
        kappa: u64,
        v_bands: u32,
        z_bands: u32,
        stop_kind: StopKind,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopKind {
    WinnerChange,
    TieNext,
    MarkStop,
}

/// I–Köppl two-splay-tree phase-jump engine with associative non-commutative RLSLP power-tags.
/// - `MARK_STOP = false`: Mark-crossing (`SplayCross`, full `O(d log n)` phase bound).
/// - `MARK_STOP = true`: Mark-stopping (`SplayStop`, stops before `MARK` via 1-bit `has_mark` barrier).
pub struct SplayEngine<const MARK_STOP: bool> {
    pub n: usize,
    pub d: usize,
    /// `trees[0]` = top order (carries right-append tags from bottom-winner phases)
    /// `trees[1]` = bot order (carries left-prepend tags from top-winner phases)
    trees: [Vec<Node>; 2],
    roots: [u32; 2],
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

impl<const MARK_STOP: bool> SplayEngine<MARK_STOP> {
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

        let mut top_nodes = vec![Node::default(); d];
        let mut bot_nodes = vec![Node::default(); d];

        let top_root = Self::build_balanced(&top_order, &mut top_nodes, &width, &is_mark, &mut ctr);
        let bot_root = Self::build_balanced(&bot_order, &mut bot_nodes, &width, &is_mark, &mut ctr);
        ctr.build_ns = t0.elapsed().as_nanos() as u64;

        Self {
            n: blk.n,
            d,
            trees: [top_nodes, bot_nodes],
            roots: [top_root, bot_root],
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

    fn build_balanced(
        order: &[u32],
        nodes: &mut [Node],
        width: &[u32],
        is_mark: &[bool],
        ctr: &mut Counters,
    ) -> u32 {
        if order.is_empty() {
            return NONE;
        }
        let mid = order.len() / 2;
        let u = order[mid];
        let l = Self::build_balanced(&order[..mid], nodes, width, is_mark, ctr);
        let r = Self::build_balanced(&order[mid + 1..], nodes, width, is_mark, ctr);
        let mut sum = width[u as usize] as u64;
        ctr.init_width_reads += 1;
        let mut count = 1u32;
        let mut hm = is_mark[u as usize];
        if l != NONE {
            nodes[l as usize].parent = u;
            sum += nodes[l as usize].sum;
            count += nodes[l as usize].count;
            hm |= nodes[l as usize].has_mark;
            ctr.init_width_reads += 1;
        }
        if r != NONE {
            nodes[r as usize].parent = u;
            sum += nodes[r as usize].sum;
            count += nodes[r as usize].count;
            hm |= nodes[r as usize].has_mark;
            ctr.init_width_reads += 1;
        }
        nodes[u as usize] = Node {
            parent: NONE,
            ch: [l, r],
            sum,
            count,
            tag: NONE,
            has_mark: hm,
        };
        ctr.init_slot_writes += 1;
        u
    }

    #[inline]
    fn pull(&mut self, side: usize, u: u32) {
        let uu = u as usize;
        let l = self.trees[side][uu].ch[0];
        let r = self.trees[side][uu].ch[1];
        let mut sum = self.width[uu] as u64;
        let mut reads = 1u64;
        let mut count = 1u32;
        let mut hm = self.is_mark[uu];
        if l != NONE {
            let nl = &self.trees[side][l as usize];
            sum += nl.sum;
            count += nl.count;
            hm |= nl.has_mark;
            reads += 1;
        }
        if r != NONE {
            let nr = &self.trees[side][r as usize];
            sum += nr.sum;
            count += nr.count;
            hm |= nr.has_mark;
            reads += 1;
        }
        let nu = &mut self.trees[side][uu];
        nu.sum = sum;
        nu.count = count;
        nu.has_mark = hm;
        self.ctr.maint_width_reads += reads;
        self.ctr.induce_width_reads += reads;
        self.ctr.induce_slot_writes += 1;
    }

    #[inline]
    fn apply_tag(&mut self, side: usize, u: u32, tag: u32) {
        if u == NONE || tag == NONE {
            return;
        }
        let cur = self.trees[side][u as usize].tag;
        if cur == NONE {
            self.trees[side][u as usize].tag = tag;
        } else {
            // side 1 (bot_tree) => left-prepend: new tag goes on the LEFT of old tag.
            // side 0 (top_tree) => right-append: new tag goes on the RIGHT of old tag.
            let composed = if side == 1 {
                self.grammar.concat(tag, cur, false, &mut self.ctr)
            } else {
                self.grammar.concat(cur, tag, false, &mut self.ctr)
            };
            self.trees[side][u as usize].tag = composed;
            self.ctr.tag_composes += 1;
        }
        self.ctr.induce_slot_writes += 1;
    }

    #[inline]
    fn push(&mut self, side: usize, u: u32) {
        let tag = self.trees[side][u as usize].tag;
        if tag == NONE {
            return;
        }
        self.trees[side][u as usize].tag = NONE;
        self.ctr.tag_pushes += 1;
        let uu = u as usize;
        let m = self.is_mark[uu];
        if side == 1 {
            // Left-prepend tag onto band u's base word
            self.word[uu] = self.grammar.concat(tag, self.word[uu], m, &mut self.ctr);
            if m {
                self.mark_offset += self.grammar.len(tag);
            }
        } else {
            // Right-append tag onto band u's base word
            self.word[uu] = self.grammar.concat(self.word[uu], tag, m, &mut self.ctr);
        }
        self.ctr.induce_slot_writes += 1;
        let [c0, c1] = self.trees[side][uu].ch;
        if c0 != NONE {
            self.apply_tag(side, c0, tag);
        }
        if c1 != NONE {
            self.apply_tag(side, c1, tag);
        }
    }

    fn rotate(&mut self, side: usize, x: u32) {
        let p = self.trees[side][x as usize].parent;
        let g = self.trees[side][p as usize].parent;
        let dir = usize::from(self.trees[side][p as usize].ch[1] == x);
        let b = self.trees[side][x as usize].ch[dir ^ 1];

        self.trees[side][p as usize].ch[dir] = b;
        if b != NONE {
            self.trees[side][b as usize].parent = p;
        }
        self.trees[side][x as usize].ch[dir ^ 1] = p;
        self.trees[side][p as usize].parent = x;
        self.trees[side][x as usize].parent = g;
        if g != NONE {
            let gdir = usize::from(self.trees[side][g as usize].ch[1] == p);
            self.trees[side][g as usize].ch[gdir] = x;
        }
        self.ctr.splay_rotations += 1;
        self.ctr.induce_slot_writes += 2;
        self.pull(side, p);
        self.pull(side, x);
    }

    /// Splay `x` up to the root of its (possibly detached) tree (`parent == NONE`)
    /// without modifying `self.roots[side]`.
    fn splay_detached(&mut self, side: usize, x: u32) {
        self.path_buf.clear();
        let mut cur = x;
        while cur != NONE {
            self.path_buf.push(cur);
            cur = self.trees[side][cur as usize].parent;
        }
        for i in (0..self.path_buf.len()).rev() {
            let u = self.path_buf[i];
            self.push(side, u);
        }

        while self.trees[side][x as usize].parent != NONE {
            let p = self.trees[side][x as usize].parent;
            let g = self.trees[side][p as usize].parent;
            if g == NONE {
                self.rotate(side, x);
            } else {
                let p_dir = self.trees[side][g as usize].ch[1] == p;
                let x_dir = self.trees[side][p as usize].ch[1] == x;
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

    /// Splay `x` to the root of the main tree `self.roots[side]`.
    #[inline]
    fn splay_root(&mut self, side: usize, x: u32) {
        self.splay_detached(side, x);
        self.roots[side] = x;
    }

    /// Find rightmost node in subtree rooted at `r` (pushing tags down the right spine)
    /// and splay it to be the root of that subtree (`parent == NONE`).
    fn rightmost_splay(&mut self, side: usize, mut r: u32, is_whole_tree: bool) -> u32 {
        debug_assert!(r != NONE);
        loop {
            self.push(side, r);
            let rc = self.trees[side][r as usize].ch[1];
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

    /// Join two disjoint detached subtrees `left` and `right` (`parent == NONE`).
    fn join_detached(&mut self, side: usize, left: u32, right: u32) -> u32 {
        if left == NONE {
            return right;
        }
        if right == NONE {
            return left;
        }
        let rm = self.rightmost_splay(side, left, false);
        debug_assert_eq!(self.trees[side][rm as usize].ch[1], NONE);
        debug_assert_eq!(self.trees[side][rm as usize].tag, NONE);
        self.trees[side][rm as usize].ch[1] = right;
        self.trees[side][right as usize].parent = rm;
        self.ctr.induce_slot_writes += 1;
        self.pull(side, rm);
        rm
    }

    /// Flush all pending tags on band `u` in BOTH trees so `self.word[u]` is exact.
    fn flush_both(&mut self, u: u32) {
        self.splay_root(0, u);
        self.push(0, u);
        self.splay_root(1, u);
        self.push(1, u);
    }

    /// Predecessor search inside detached subtree `z_root` (with `sum(z_root) > rem`):
    /// finds the rightmost node `z_star` such that suffix strictly right of `z_star` has
    /// width `<= rem`, while including `z_star` gives width `> rem`.
    /// Splays `z_star` to the root of `z_root` and returns `(u_root = z_star, v_root)`.
    fn split_suffix_by_width(&mut self, side: usize, z_root: u32, mut rem: u64) -> (u32, u32) {
        let mut cur = z_root;
        loop {
            self.push(side, cur);
            let rc = self.trees[side][cur as usize].ch[1];
            let rsum = if rc != NONE {
                self.ctr.search_width_reads += 1;
                self.ctr.induce_width_reads += 1;
                self.trees[side][rc as usize].sum
            } else {
                0
            };
            if rsum > rem {
                cur = rc;
            } else {
                self.ctr.search_width_reads += 1;
                self.ctr.induce_width_reads += 1;
                let w = self.width[cur as usize] as u64;
                if rsum + w > rem {
                    break;
                } else {
                    rem -= rsum + w;
                    cur = self.trees[side][cur as usize].ch[0];
                    debug_assert!(cur != NONE);
                }
            }
        }
        let z_star = cur;
        self.splay_detached(side, z_star);
        let v_root = self.trees[side][z_star as usize].ch[1];
        if v_root != NONE {
            self.trees[side][z_star as usize].ch[1] = NONE;
            self.trees[side][v_root as usize].parent = NONE;
            self.ctr.induce_slot_writes += 1;
            self.pull(side, z_star);
        }
        (z_star, v_root)
    }

    /// Execute ONE phase (or one tie or one self-closure).
    pub fn step_phase(&mut self) -> PhaseEvent {
        debug_assert!(!self.done);
        let a = self.rightmost_splay(0, self.roots[0], true);
        let b = self.rightmost_splay(1, self.roots[1], true);

        if a == b {
            self.ctr.self_closures += 1;
            self.flush_both(a);
            if self.is_mark[a as usize] {
                self.done = true;
                self.root_word = self.word[a as usize];
                self.root_mark_off = self.mark_offset;
                return PhaseEvent::SelfClosureDone;
            }
            // Drop unmarked closed cycle from both trees
            for side in 0..2 {
                debug_assert_eq!(self.roots[side], a);
                debug_assert_eq!(self.trees[side][a as usize].ch[1], NONE);
                let l = self.trees[side][a as usize].ch[0];
                if l != NONE {
                    self.trees[side][l as usize].parent = NONE;
                }
                self.roots[side] = l;
                self.trees[side][a as usize] = Node::default();
                self.ctr.induce_slot_writes += 1;
            }
            return PhaseEvent::SelfClosureDrop;
        }

        self.ctr.search_width_reads += 2;
        self.ctr.induce_width_reads += 2;
        let wa = self.width[a as usize] as u64;
        let wb = self.width[b as usize] as u64;

        if wa == wb {
            // Exact tie: exhaust both A and B, merge into surviving band A at (B's top pos, A's bot pos)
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

            // Remove A from rightmost of top_tree (side 0)
            self.splay_root(0, a);
            debug_assert_eq!(self.trees[0][a as usize].ch[1], NONE);
            let top_rest = self.trees[0][a as usize].ch[0];
            if top_rest != NONE {
                self.trees[0][top_rest as usize].parent = NONE;
            }
            self.roots[0] = top_rest;
            self.trees[0][a as usize] = Node::default();

            // Replace B with A in top_tree (side 0)
            self.splay_root(0, b);
            self.push(0, b);
            let [bl, br] = self.trees[0][b as usize].ch;
            self.trees[0][a as usize].parent = NONE;
            self.trees[0][a as usize].ch = [bl, br];
            self.trees[0][a as usize].tag = NONE;
            if bl != NONE {
                self.trees[0][bl as usize].parent = a;
            }
            if br != NONE {
                self.trees[0][br as usize].parent = a;
            }
            self.trees[0][b as usize] = Node::default();
            self.roots[0] = a;
            self.ctr.induce_slot_writes += 2;
            self.pull(0, a);

            // Remove B from rightmost of bot_tree (side 1)
            self.splay_root(1, b);
            debug_assert_eq!(self.trees[1][b as usize].ch[1], NONE);
            let bot_rest = self.trees[1][b as usize].ch[0];
            if bot_rest != NONE {
                self.trees[1][bot_rest as usize].parent = NONE;
            }
            self.roots[1] = bot_rest;
            self.trees[1][b as usize] = Node::default();
            self.ctr.induce_slot_writes += 1;

            // Update A's has_mark in bot_tree if B was marked
            if m_b {
                self.splay_root(1, a);
                self.pull(1, a);
            }
            return PhaseEvent::Tie;
        }

        // Strict phase!
        let (win_side, opp_side, gamma, w_gamma) = if wa > wb {
            (0usize, 1usize, a, wa)
        } else {
            (1usize, 0usize, b, wb)
        };
        debug_assert!(
            !self.is_mark[gamma as usize],
            "marked band always has width 1"
        );

        // Flush gamma in both trees so gamma is root of win_side AND root of opp_side with no tags.
        self.flush_both(gamma);
        let w_word = self.word[gamma as usize];

        // Detach Z = right subtree of gamma in opp_side.
        let z_root = self.trees[opp_side][gamma as usize].ch[1];
        debug_assert!(z_root != NONE);
        self.trees[opp_side][gamma as usize].ch[1] = NONE;
        self.trees[opp_side][z_root as usize].parent = NONE;

        let z_bands = self.trees[opp_side][z_root as usize].count;
        self.ctr.search_width_reads += 1;
        self.ctr.induce_width_reads += 1;
        let z_sum = self.trees[opp_side][z_root as usize].sum;

        if MARK_STOP && self.trees[opp_side][z_root as usize].has_mark {
            // Mark-stopping regime: locate mark_band inside Z via splay (O(log d), 0 scans).
            let m = self.mark_band;
            self.splay_detached(opp_side, m);
            self.push(opp_side, m);
            let z_left = self.trees[opp_side][m as usize].ch[0];
            let z_right = self.trees[opp_side][m as usize].ch[1];

            if z_right == NONE {
                // Marked band is ALREADY rightmost in opp_side: execute 1 explicit marked cut.
                self.trees[opp_side][m as usize].ch[0] = NONE;
                if z_left != NONE {
                    self.trees[opp_side][z_left as usize].parent = NONE;
                }
                self.pull(opp_side, m);

                // Apply single step word update directly to m
                if opp_side == 1 {
                    self.word[m as usize] =
                        self.grammar
                            .concat(w_word, self.word[m as usize], true, &mut self.ctr);
                    self.mark_offset += self.grammar.len(w_word);
                } else {
                    self.word[m as usize] =
                        self.grammar
                            .concat(self.word[m as usize], w_word, true, &mut self.ctr);
                }
                self.width[gamma as usize] -= 1;
                // Rotate m to front of Z: join(m, z_left)
                let z_new = self.join_detached(opp_side, m, z_left);
                self.trees[opp_side][gamma as usize].ch[1] = z_new;
                self.trees[opp_side][z_new as usize].parent = gamma;
                self.ctr.induce_slot_writes += 2;
                self.pull(opp_side, gamma);
                self.pull(win_side, gamma);

                self.ctr.phases += 1;
                self.ctr.elem_cuts += 1;
                self.ctr.mark_stops += 1;
                return PhaseEvent::Phase {
                    elem_cuts: 1,
                    kappa: 0,
                    v_bands: 1,
                    z_bands,
                    stop_kind: StopKind::MarkStop,
                };
            }

            self.ctr.search_width_reads += 1;
            self.ctr.induce_width_reads += 1;
            let zr_sum = self.trees[opp_side][z_right as usize].sum;
            let zr_bands = self.trees[opp_side][z_right as usize].count;

            if zr_sum <= w_gamma - 1 {
                // Entire suffix z_right before m fits! Jump z_right and stop right at m.
                self.trees[opp_side][m as usize].ch[1] = NONE;
                self.trees[opp_side][z_right as usize].parent = NONE;
                self.pull(opp_side, m);

                self.width[gamma as usize] = (w_gamma - zr_sum) as u32;
                self.apply_tag(opp_side, z_right, w_word);
                let z_new = self.join_detached(opp_side, z_right, m);
                self.trees[opp_side][gamma as usize].ch[1] = z_new;
                self.trees[opp_side][z_new as usize].parent = gamma;
                self.ctr.induce_slot_writes += 2;
                self.pull(opp_side, gamma);
                self.pull(win_side, gamma);

                self.ctr.phases += 1;
                self.ctr.elem_cuts += zr_bands as u64;
                self.ctr.mark_stops += 1;
                return PhaseEvent::Phase {
                    elem_cuts: zr_bands as u64,
                    kappa: 0,
                    v_bands: zr_bands,
                    z_bands,
                    stop_kind: StopKind::MarkStop,
                };
            } else {
                // Winner runs out before reaching m: predecessor search inside z_right with rem = w_gamma - 1.
                self.trees[opp_side][m as usize].ch[1] = NONE;
                self.trees[opp_side][z_right as usize].parent = NONE;
                let (u_r, v_root) = self.split_suffix_by_width(opp_side, z_right, w_gamma - 1);
                let z_star = u_r; // rightmost node of u_r
                self.trees[opp_side][m as usize].ch[1] = u_r;
                self.trees[opp_side][u_r as usize].parent = m;
                self.pull(opp_side, m);

                let (v_sum, v_bands) = if v_root != NONE {
                    self.ctr.search_width_reads += 1;
                    self.ctr.induce_width_reads += 1;
                    (
                        self.trees[opp_side][v_root as usize].sum,
                        self.trees[opp_side][v_root as usize].count,
                    )
                } else {
                    (0, 0)
                };
                let new_w = w_gamma - v_sum;
                self.width[gamma as usize] = new_w as u32;
                if v_root != NONE {
                    self.apply_tag(opp_side, v_root, w_word);
                }
                let z_new = self.join_detached(opp_side, v_root, m);
                self.trees[opp_side][gamma as usize].ch[1] = z_new;
                self.trees[opp_side][z_new as usize].parent = gamma;
                self.ctr.induce_slot_writes += 2;
                self.pull(opp_side, gamma);
                self.pull(win_side, gamma);

                let stop_kind = if self.width[z_star as usize] as u64 == new_w {
                    self.ctr.tie_stops += 1;
                    StopKind::TieNext
                } else {
                    self.ctr.winner_change_stops += 1;
                    StopKind::WinnerChange
                };
                self.ctr.phases += 1;
                self.ctr.elem_cuts += v_bands as u64;
                return PhaseEvent::Phase {
                    elem_cuts: v_bands as u64,
                    kappa: 0,
                    v_bands,
                    z_bands,
                    stop_kind,
                };
            }
        }

        // Standard I–Köppl quotient/remainder phase jump (either MARK_STOP=false, or no mark in Z).
        let kappa = (w_gamma - 1) / z_sum;
        let rem = (w_gamma - 1) % z_sum;

        let (u_root, v_root) = self.split_suffix_by_width(opp_side, z_root, rem);
        let z_star = u_root; // z_star is splayed to root of u_root and has ch[1] == NONE

        let (v_sum, v_bands) = if v_root != NONE {
            self.ctr.search_width_reads += 1;
            self.ctr.induce_width_reads += 1;
            (
                self.trees[opp_side][v_root as usize].sum,
                self.trees[opp_side][v_root as usize].count,
            )
        } else {
            (0, 0)
        };

        let new_w = w_gamma - kappa * z_sum - v_sum;
        debug_assert!(new_w >= 1);
        self.width[gamma as usize] = new_w as u32;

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

        // Rotate Z: V moves in front of U
        let z_new = self.join_detached(opp_side, v_root, u_root);
        self.trees[opp_side][gamma as usize].ch[1] = z_new;
        self.trees[opp_side][z_new as usize].parent = gamma;
        self.ctr.induce_slot_writes += 2;
        self.pull(opp_side, gamma);
        self.pull(win_side, gamma);

        let elem_cuts = kappa * (z_bands as u64) + (v_bands as u64);
        debug_assert!(elem_cuts >= 1);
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

    /// Materialize exact live state (flushing tags nondestructively along paths) for phase-by-phase
    /// verification against `ElemCells::snapshot()`.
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
            // Ancestor tags collected root-to-node:
            // - For side 1 (left-prepend): root tag is NEWEST (outermost left), leaf tag is OLDEST.
            //   So expanded bytes = L_root · ... · L_leaf · word[u] · R_leaf · ... · R_root!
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
        u: u32,
        anc_tags: &mut Vec<u32>,
        out_ids: &mut Vec<u32>,
        node_tags: &mut [Vec<u32>],
    ) {
        if u == NONE {
            return;
        }
        let nu = self.trees[side][u as usize];
        let pushed = nu.tag != NONE;
        if pushed {
            anc_tags.push(nu.tag);
        }
        self.collect_inorder(side, nu.ch[0], anc_tags, out_ids, node_tags);
        out_ids.push(u);
        node_tags[u as usize] = anc_tags.clone();
        self.collect_inorder(side, nu.ch[1], anc_tags, out_ids, node_tags);
        if pushed {
            anc_tags.pop();
        }
    }
}
