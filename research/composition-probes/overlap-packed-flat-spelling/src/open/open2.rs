#![forbid(unsafe_code)]

//! Exact Level-2 (and iterated Level-d) translation-strip contraction (`Open^2` / `Open^d`)
//! on any finite labelled bijection `pi: [0, m) -> [0, m)` with multi-byte word labels.
//!
//! # Mathematical Contract
//! Given a finite bijection `pi: [0, m) -> [0, m)` (`m >= 1`), word codes `code[u]` indexing a
//! word dictionary `W`, and marked row `mark in [0, m)`:
//!
//! A maximal **forward-domain translation strip** is a contiguous interval `[src, src + w)`
//! (not containing `mark`) such that for all `t in 0..w`:
//!   `pi(src + t) == dst + t`  and  `code[src + t] == c`.
//!
//! Partition `[0, m)` into retained rows `R` (`mark in R`, `|R| = m'`, monotone rank `rho: R -> [0, m')`)
//! and disjoint thick strips `S_i = (src_i, dst_i, w_i, c_i)` with `w_i > l2`.
//!
//! The exact first-return labelled bijection `(pi', W', mark')` on `[0, m')` satisfies:
//!   Starting from `mark' = rho(mark)`, walking `u' -> pi'(u')` emitting `W'[code'[u']]`
//!   produces the exact same infinite (and any finite prefix `n`) byte stream as starting
//!   from `mark` and walking `u -> pi(u)` emitting `W[code[u]]`.

pub const INLINE: usize = 16;
pub const LONG: u8 = u8::MAX;

#[inline(always)]
pub fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut b = [0u8; INLINE];
    b[0..4].copy_from_slice(&start.to_le_bytes());
    b[4..8].copy_from_slice(&end.to_le_bytes());
    b
}

#[inline(always)]
pub fn long_bounds(entry: &[u8; INLINE]) -> (usize, usize) {
    let start = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]) as usize;
    let end = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]) as usize;
    (start, end)
}

#[inline(always)]
pub fn word_slice<'a>(
    code: usize,
    inline16: &'a [[u8; INLINE]],
    lens: &[u8],
    spelling: &'a [u8],
) -> &'a [u8] {
    let len = lens[code];
    if len == LONG {
        let (s, e) = long_bounds(&inline16[code]);
        &spelling[s..e]
    } else {
        &inline16[code][..len as usize]
    }
}

/// A Level-2 (or higher) translation strip:
/// For `t in 0..width`, `pi(src + t) == dst + t` and `code[src + t] == code`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip2 {
    pub src: u32,
    pub dst: u32,
    pub width: u32,
    pub code: u32,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripOrientation {
    /// Forward-domain strip: consecutive `src` with `pi(src+t) = dst+t` and constant `code[src+t]`.
    ForwardDomain,
    /// Arrival-labelled strip: consecutive `dst` with `pi^{-1}(dst+t) = src+t` and constant `code[dst+t]`
    /// (i.e. strips of the arrival-emitted permutation where `w(v)` is emitted upon arriving at `v`).
    ArrivalLabel,
}

/// Statistics for one Level-2 contraction pass.
#[allow(dead_code)]
#[derive(Default, Clone, Debug)]
pub struct Level2Stats {
    pub m_in: usize,
    pub m_out: usize,
    pub strips: usize,
    pub thick_rows: usize,
    pub strips_gt_l1: usize,
    pub thick_rows_gt_l1: usize,
    pub max_strip_width: usize,
    pub elim_steps: usize,
    pub elim_rules: usize,
    pub spirals_used: bool,
    pub words_in: usize,
    pub words_out: usize,
    pub spelling_in: usize,
    pub spelling_out: usize,
    pub reused_edges: usize,
    pub new_word_edges: usize,
}

/// Extracted permutation representation (unpacked or packed).
#[derive(Default, Clone)]
pub struct LabelledPerm {
    pub m: u32,
    pub mark: u32,
    pub bits: u32,
    pub wide: bool,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub spelling: Vec<u8>,
}

impl LabelledPerm {
    #[inline(always)]
    pub fn next_and_code(&self, u: usize) -> (u32, u32) {
        let e = self.edges[u];
        if self.wide {
            (e, self.extra[u])
        } else {
            let mask = (1u32 << self.bits) - 1;
            (e & mask, e >> self.bits)
        }
    }

    /// Plain reference emitter (exact for any single-cycle, multi-cycle, or periodic orbit).
    pub fn emit_reference(&self, n: usize, out: &mut Vec<u8>) {
        out.clear();
        out.reserve(n);
        let mut u = self.mark as usize;
        while out.len() < n {
            let (next, code) = self.next_and_code(u);
            let w = word_slice(code as usize, &self.inline16, &self.lens, &self.spelling);
            let rem = n - out.len();
            if w.len() <= rem {
                out.extend_from_slice(w);
            } else {
                out.extend_from_slice(&w[..rem]);
                break;
            }
            u = next as usize;
        }
    }
}

/// Discover maximal forward-domain translation strips of width `> l2` in `perm`.
/// Any strip containing `mark` is split around `mark` so `mark` is always retained as a singleton;
/// fragments keep thick classification ONLY if their own width `> l2` (or we can test splitting
/// before thresholding — either way every emitted strip is disjoint and excludes `mark`).
pub fn discover_strips_fwd(
    perm: &LabelledPerm,
    l2: u32,
    l1_ref: u32,
    out_strips: &mut Vec<Strip2>,
) -> (usize, usize, usize, usize) {
    out_strips.clear();
    let m = perm.m as usize;
    let mark = perm.mark;
    let mut i = 0usize;
    let mut thick_rows = 0usize;
    let mut strips_gt_l1 = 0usize;
    let mut thick_rows_gt_l1 = 0usize;
    let mut max_w = 0usize;

    let push_if_thick = |src: u32,
                         dst: u32,
                         w: u32,
                         code: u32,
                         out_strips: &mut Vec<Strip2>,
                         thick_rows: &mut usize,
                         strips_gt_l1: &mut usize,
                         thick_rows_gt_l1: &mut usize,
                         max_w: &mut usize| {
        if w > l2 {
            out_strips.push(Strip2 {
                src,
                dst,
                width: w,
                code,
            });
            *thick_rows += w as usize;
            if w > l1_ref {
                *strips_gt_l1 += 1;
                *thick_rows_gt_l1 += w as usize;
            }
            if w as usize > *max_w {
                *max_w = w as usize;
            }
        }
    };

    if !perm.wide {
        let mask = (1u32 << perm.bits) - 1;
        let bits = perm.bits;
        let edges = &perm.edges[..m];
        while i < m {
            let e0 = edges[i];
            let dst0 = e0 & mask;
            let code0 = e0 >> bits;
            let mut j = i + 1;
            let mut dst_expect = dst0 + 1;
            let mut expect = e0 + 1;
            // Guard `dst_expect < m` so `expect` never overflows from `dst` bits into `code` bits!
            while j < m && dst_expect < m as u32 && edges[j] == expect {
                j += 1;
                dst_expect += 1;
                expect += 1;
            }
            let src = i as u32;
            let w = (j - i) as u32;
            if w > l2 {
                if mark >= src && mark < src + w {
                    let left_w = mark - src;
                    let right_w = (src + w) - (mark + 1);
                    push_if_thick(
                        src,
                        dst0,
                        left_w,
                        code0,
                        out_strips,
                        &mut thick_rows,
                        &mut strips_gt_l1,
                        &mut thick_rows_gt_l1,
                        &mut max_w,
                    );
                    push_if_thick(
                        mark + 1,
                        dst0 + left_w + 1,
                        right_w,
                        code0,
                        out_strips,
                        &mut thick_rows,
                        &mut strips_gt_l1,
                        &mut thick_rows_gt_l1,
                        &mut max_w,
                    );
                } else {
                    push_if_thick(
                        src,
                        dst0,
                        w,
                        code0,
                        out_strips,
                        &mut thick_rows,
                        &mut strips_gt_l1,
                        &mut thick_rows_gt_l1,
                        &mut max_w,
                    );
                }
            }
            i = j;
        }
    } else {
        while i < m {
            let (dst0, code0) = (perm.edges[i], perm.extra[i]);
            let mut j = i + 1;
            while j < m && perm.edges[j] == dst0 + (j - i) as u32 && perm.extra[j] == code0 {
                j += 1;
            }
            let src = i as u32;
            let w = (j - i) as u32;
            if w > l2 {
                if mark >= src && mark < src + w {
                    let left_w = mark - src;
                    let right_w = (src + w) - (mark + 1);
                    push_if_thick(
                        src,
                        dst0,
                        left_w,
                        code0,
                        out_strips,
                        &mut thick_rows,
                        &mut strips_gt_l1,
                        &mut thick_rows_gt_l1,
                        &mut max_w,
                    );
                    push_if_thick(
                        mark + 1,
                        dst0 + left_w + 1,
                        right_w,
                        code0,
                        out_strips,
                        &mut thick_rows,
                        &mut strips_gt_l1,
                        &mut thick_rows_gt_l1,
                        &mut max_w,
                    );
                } else {
                    push_if_thick(
                        src,
                        dst0,
                        w,
                        code0,
                        out_strips,
                        &mut thick_rows,
                        &mut strips_gt_l1,
                        &mut thick_rows_gt_l1,
                        &mut max_w,
                    );
                }
            }
            i = j;
        }
    }
    (thick_rows, strips_gt_l1, thick_rows_gt_l1, max_w)
}

/// Structural census helper for arrival-labelled orientation (`ARR`):
/// `inv[pi(u)] = u`, arrival strip = consecutive `v` with `inv[v+1] == inv[v] + 1` and `code[v+1] == code[v]`.
pub fn census_strips_arr(
    perm: &LabelledPerm,
    l2: u32,
    l1_ref: u32,
) -> (usize, usize, usize, usize, usize) {
    let m = perm.m as usize;
    let mut inv = vec![0u32; m];
    for u in 0..m {
        let (v, _) = perm.next_and_code(u);
        inv[v as usize] = u as u32;
    }
    let mark = perm.mark;
    let mut strips = 0usize;
    let mut thick_rows = 0usize;
    let mut strips_gt_l1 = 0usize;
    let mut thick_rows_gt_l1 = 0usize;
    let mut max_w = 0usize;
    let mut i = 0usize;
    while i < m {
        let u0 = inv[i];
        let (_, c0) = perm.next_and_code(i);
        let mut j = i + 1;
        while j < m {
            let (_, cj) = perm.next_and_code(j);
            if inv[j] == u0 + (j - i) as u32 && cj == c0 {
                j += 1;
            } else {
                break;
            }
        }
        let v = i as u32;
        let w = (j - i) as u32;
        let mut record = |rw: u32| {
            if rw > l2 {
                strips += 1;
                thick_rows += rw as usize;
                if rw > l1_ref {
                    strips_gt_l1 += 1;
                    thick_rows_gt_l1 += rw as usize;
                }
                if rw as usize > max_w {
                    max_w = rw as usize;
                }
            }
        };
        if w > l2 {
            if mark >= v && mark < v + w {
                record(mark - v);
                record((v + w) - (mark + 1));
            } else {
                record(w);
            }
        }
        i = j;
    }
    (strips, thick_rows, strips_gt_l1, thick_rows_gt_l1, max_w)
}

/// Reusable scratch for Level-2 interval-exchange elimination (`#![forbid(unsafe_code)]`).
/// Uses clean unpacked `u32` SoA links for zero bit-packing overhead (and exact arbitrary node counts).
#[derive(Default)]
pub struct Level2Scratch {
    pub strips: Vec<Strip2>,
    /// Indices of strips sorted by `dst`
    dst_order: Vec<u32>,
    /// Interval-exchange node SoA arrays (index 0 = sentinel head/tail for both lists)
    prev0: Vec<u32>,
    next0: Vec<u32>,
    prev1: Vec<u32>,
    next1: Vec<u32>,
    width: Vec<u32>,
    /// Word handle for each node:
    ///   0 = empty word (epsilon)
    ///   1..=words_in => Level-1 word code `h - 1`
    ///   > words_in   => DAG rule index `(h - words_in - 1)` in `rules`
    word: Vec<u32>,
    /// Bottom coordinate (`src`-gap retained rank in `0..m_out`) assigned to surviving nodes
    bottom: Vec<u32>,
    /// DAG rules: `(left_handle, right_handle, total_byte_len, memo_offset_or_max)`
    rule_left: Vec<u32>,
    rule_right: Vec<u32>,
    rule_len: Vec<u32>,
    rule_memo: Vec<u32>,
    /// Stack for iterative DAG expansion
    stack: Vec<u32>,
    /// Direct return map indexed by `y in 0..m_in` (only populated for `y` in `dst`-gaps):
    /// `ret_next[y] = retained_rank in 0..m_out`, `ret_extra[y] = word_handle` (0 = empty)
    ret_next: Vec<u32>,
    ret_extra: Vec<u32>,
    /// Temporary byte buffer for concatenating a Level-2 word before deduplication
    tmp_word: Vec<u8>,
    /// Direct-mapped pair cache `(base_code, extra_handle) -> new_code`
    pair_key: Vec<u64>,
    pair_val: Vec<u32>,
    /// Direct-mapped content deduplication table (hash -> code)
    content_tab: Vec<u32>,
}

const PAIR_MASK: usize = 4095; // 4096 entries
const CONTENT_MASK: usize = 8191; // 8192 entries
const CERTIFIED_WIDTH_L2: u32 = 16_384;

#[inline(always)]
fn hash_bytes(bytes: &[u8]) -> usize {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    (h ^ (h >> 32)) as usize
}

impl Level2Scratch {
    #[inline(always)]
    fn push_node(&mut self, w: u32, word_handle: u32) -> u32 {
        let id = self.width.len() as u32;
        self.prev0.push(0);
        self.next0.push(0);
        self.prev1.push(0);
        self.next1.push(0);
        self.width.push(w);
        self.word.push(word_handle);
        id
    }

    #[inline(always)]
    fn append_side(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        if list.0 == 0 {
            *list = (id, id);
        } else {
            let tail = list.1;
            if side == 0 {
                self.next0[tail as usize] = id;
                self.prev0[id as usize] = tail;
            } else {
                self.next1[tail as usize] = id;
                self.prev1[id as usize] = tail;
            }
            list.1 = id;
        }
    }

    #[inline(always)]
    fn close_side(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let (head, tail) = match (first, second) {
            ((0, _), s) => s,
            (f, (0, _)) => f,
            ((fh, ft), (sh, st)) => {
                if side == 0 {
                    self.next0[ft as usize] = sh;
                    self.prev0[sh as usize] = ft;
                } else {
                    self.next1[ft as usize] = sh;
                    self.prev1[sh as usize] = ft;
                }
                (fh, st)
            }
        };
        if side == 0 {
            self.next0[0] = head;
            self.prev0[head as usize] = 0;
            self.prev0[0] = tail;
            self.next0[tail as usize] = 0;
        } else {
            self.next1[0] = head;
            self.prev1[head as usize] = 0;
            self.prev1[0] = tail;
            self.next1[tail as usize] = 0;
        }
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        if side == 0 {
            let p = self.prev0[id as usize];
            self.prev0[0] = p;
            self.next0[p as usize] = 0;
        } else {
            let p = self.prev1[id as usize];
            self.prev1[0] = p;
            self.next1[p as usize] = 0;
        }
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        if side == 0 {
            let p = self.prev0[id as usize];
            let n = self.next0[id as usize];
            self.next0[p as usize] = n;
            self.prev0[n as usize] = p;
        } else {
            let p = self.prev1[id as usize];
            let n = self.next1[id as usize];
            self.next1[p as usize] = n;
            self.prev1[n as usize] = p;
        }
    }

    #[inline(always)]
    fn insert_after(&mut self, at: u32, id: u32, side: usize) {
        if side == 0 {
            let n = self.next0[at as usize];
            self.prev0[id as usize] = at;
            self.next0[id as usize] = n;
            self.next0[at as usize] = id;
            self.prev0[n as usize] = id;
        } else {
            let n = self.next1[at as usize];
            self.prev1[id as usize] = at;
            self.next1[id as usize] = n;
            self.next1[at as usize] = id;
            self.prev1[n as usize] = id;
        }
    }

    #[inline(always)]
    fn handle_byte_len(
        &self,
        h: u32,
        words_in: u32,
        inline16: &[[u8; INLINE]],
        lens: &[u8],
    ) -> u32 {
        if h == 0 {
            0
        } else if h <= words_in {
            let c = (h - 1) as usize;
            let l = lens[c];
            if l == LONG {
                let (s, e) = long_bounds(&inline16[c]);
                (e - s) as u32
            } else {
                u32::from(l)
            }
        } else {
            self.rule_len[(h - words_in - 1) as usize]
        }
    }

    #[inline(always)]
    fn join_words(
        &mut self,
        left: u32,
        right: u32,
        words_in: u32,
        inline16: &[[u8; INLINE]],
        lens: &[u8],
    ) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let ll = self.handle_byte_len(left, words_in, inline16, lens);
        let rl = self.handle_byte_len(right, words_in, inline16, lens);
        let total = ll.saturating_add(rl);
        let rule_idx = self.rule_left.len() as u32;
        self.rule_left.push(left);
        self.rule_right.push(right);
        self.rule_len.push(total);
        self.rule_memo.push(u32::MAX);
        words_in + 1 + rule_idx
    }

    fn power_word(
        &mut self,
        word: u32,
        q: u32,
        words_in: u32,
        inline16: &[[u8; INLINE]],
        lens: &[u8],
    ) -> u32 {
        if word == 0 || q == 0 {
            return 0;
        }
        let (mut acc, mut base, mut e) = (0u32, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.join_words(acc, base, words_in, inline16, lens);
            }
            e >>= 1;
            if e == 0 {
                break acc;
            }
            base = self.join_words(base, base, words_in, inline16, lens);
        }
    }

    /// Expand a DAG handle into `self.tmp_word` using `self.rule_memo` (`memo_buf`) so shared
    /// long DAG nodes are expanded at most once!
    fn expand_handle_into_tmp(
        &mut self,
        handle: u32,
        words_in: u32,
        inline16: &[[u8; INLINE]],
        lens: &[u8],
        spelling: &[u8],
        memo_buf: &mut Vec<u8>,
    ) {
        if handle == 0 {
            return;
        }
        self.stack.clear();
        self.stack.push(handle);
        while let Some(h) = self.stack.pop() {
            if h == 0 {
                continue;
            }
            if h <= words_in {
                let c = (h - 1) as usize;
                let w = word_slice(c, inline16, lens, spelling);
                self.tmp_word.extend_from_slice(w);
            } else {
                let r = (h - words_in - 1) as usize;
                let memo = self.rule_memo[r];
                if memo != u32::MAX {
                    let st = memo as usize;
                    let len = self.rule_len[r] as usize;
                    self.tmp_word.extend_from_slice(&memo_buf[st..st + len]);
                } else {
                    // Expand sub-DAG once into memo_buf if it's long, else just push children
                    let len = self.rule_len[r] as usize;
                    if len <= 64 {
                        self.stack.push(self.rule_right[r]);
                        self.stack.push(self.rule_left[r]);
                    } else {
                        let st = memo_buf.len();
                        let mut sub = vec![h];
                        while let Some(sh) = sub.pop() {
                            if sh == 0 {
                                continue;
                            }
                            if sh <= words_in {
                                let c = (sh - 1) as usize;
                                memo_buf.extend_from_slice(word_slice(c, inline16, lens, spelling));
                            } else {
                                let sr = (sh - words_in - 1) as usize;
                                let sm = self.rule_memo[sr];
                                if sm != u32::MAX {
                                    let sst = sm as usize;
                                    let slen = self.rule_len[sr] as usize;
                                    memo_buf.extend_from_within(sst..sst + slen);
                                } else {
                                    sub.push(self.rule_right[sr]);
                                    sub.push(self.rule_left[sr]);
                                }
                            }
                        }
                        self.rule_memo[r] = st as u32;
                        self.tmp_word.extend_from_slice(&memo_buf[st..st + len]);
                    }
                }
            }
        }
    }

    /// Run exact Level-2 contraction on `perm` using already-discovered `self.strips`
    /// (sorted by `src`, disjoint, excluding `perm.mark`), with live-word-only dictionary
    /// pruning (zero dead Level-1 words copied!) and memoized DAG expansion.
    pub fn contract_with_strips(
        &mut self,
        perm: &LabelledPerm,
        thick_rows: usize,
        strips_gt_l1: usize,
        thick_rows_gt_l1: usize,
        max_strip_width: usize,
        out: &mut LabelledPerm,
    ) -> Level2Stats {
        let m_in = perm.m;
        let words_in = perm.lens.len() as u32;
        let ns = self.strips.len();
        let m_out = m_in - thick_rows as u32;

        let mut stats = Level2Stats {
            m_in: m_in as usize,
            m_out: m_out as usize,
            strips: ns,
            thick_rows,
            strips_gt_l1,
            thick_rows_gt_l1,
            max_strip_width,
            words_in: perm.lens.len(),
            spelling_in: perm.spelling.len(),
            ..Level2Stats::default()
        };

        if ns == 0 {
            out.m = perm.m;
            out.mark = perm.mark;
            out.bits = perm.bits;
            out.wide = perm.wide;
            out.edges.clear();
            out.edges.extend_from_slice(&perm.edges[..m_in as usize]);
            out.extra.clear();
            if perm.wide {
                out.extra.extend_from_slice(&perm.extra[..m_in as usize]);
            }
            out.inline16.clear();
            out.inline16.extend_from_slice(&perm.inline16);
            out.lens.clear();
            out.lens.extend_from_slice(&perm.lens);
            out.spelling.clear();
            out.spelling.extend_from_slice(&perm.spelling);
            stats.words_out = out.lens.len();
            stats.spelling_out = out.spelling.len();
            stats.reused_edges = m_in as usize;
            return stats;
        }

        // 1. Sort strip indices by `dst`
        self.dst_order.clear();
        self.dst_order.extend(0..ns as u32);
        let strips_ref = &self.strips;
        self.dst_order
            .sort_unstable_by_key(|&idx| strips_ref[idx as usize].dst);

        // 2. Build auxiliary interval exchange
        let est_nodes = 1 + 3 * ns + 2;
        self.prev0.clear();
        self.next0.clear();
        self.prev1.clear();
        self.next1.clear();
        self.width.clear();
        self.word.clear();
        self.prev0.reserve(est_nodes);
        self.next0.reserve(est_nodes);
        self.prev1.reserve(est_nodes);
        self.next1.reserve(est_nodes);
        self.width.reserve(est_nodes);
        self.word.reserve(est_nodes);
        self.rule_left.clear();
        self.rule_right.clear();
        self.rule_len.clear();
        self.rule_memo.clear();

        self.push_node(0, 0);

        let mut widest = 0u32;
        for i in 0..ns {
            let s = self.strips[i];
            self.push_node(s.width, s.code + 1);
            widest = widest.max(s.width);
        }

        let mut terminals = [(0u32, 0u32); 2];
        let mut order = [(0u32, 0u32); 2];

        let mut x = 0u32;
        for k in 0..ns {
            let idx = self.dst_order[k];
            let s = self.strips[idx as usize];
            if x < s.dst {
                let gw = s.dst - x;
                widest = widest.max(gw);
                let gid = self.push_node(gw, 0);
                self.append_side(&mut order[0], gid, 0);
                self.append_side(&mut terminals[1], gid, 1);
            }
            self.append_side(&mut order[0], idx + 1, 0);
            x = s.dst + s.width;
        }
        if x < m_in {
            let gw = m_in - x;
            widest = widest.max(gw);
            let gid = self.push_node(gw, 0);
            self.append_side(&mut order[0], gid, 0);
            self.append_side(&mut terminals[1], gid, 1);
        }

        x = 0;
        for i in 0..ns {
            let s = self.strips[i];
            if x < s.src {
                let gw = s.src - x;
                widest = widest.max(gw);
                let gid = self.push_node(gw, 0);
                self.append_side(&mut order[1], gid, 1);
                self.append_side(&mut terminals[0], gid, 0);
            }
            self.append_side(&mut order[1], i as u32 + 1, 1);
            x = s.src + s.width;
        }
        if x < m_in {
            let gw = m_in - x;
            widest = widest.max(gw);
            let gid = self.push_node(gw, 0);
            self.append_side(&mut order[1], gid, 1);
            self.append_side(&mut terminals[0], gid, 0);
        }

        self.close_side(0, terminals[0], order[0]);
        self.close_side(1, terminals[1], order[1]);

        // 3. Eliminate `remaining = m_in` rows
        let use_spirals = widest > CERTIFIED_WIDTH_L2 || m_in <= 2048;
        stats.spirals_used = use_spirals;
        let mut remaining = m_in;
        let mut steps = 0usize;
        let inline_ref = &perm.inline16;
        let lens_ref = &perm.lens;

        while remaining > 0 {
            let x_id = self.prev0[0];
            let y_id = self.prev1[0];
            let aw = self.width[x_id as usize];
            let bw = self.width[y_id as usize];

            if use_spirals && x_id != y_id {
                if aw > bw && self.prev1[y_id as usize] == x_id && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    debug_assert!(q * bw < aw && q * bw <= remaining);
                    let wx = self.word[x_id as usize];
                    let wy = self.word[y_id as usize];
                    let head = self.power_word(wx, q, words_in, inline_ref, lens_ref);
                    let wnew = self.join_words(head, wy, words_in, inline_ref, lens_ref);
                    self.word[y_id as usize] = wnew;
                    self.width[x_id as usize] = aw - q * bw;
                    remaining -= q * bw;
                    steps += q as usize;
                    continue;
                }
                if aw < bw && self.prev0[x_id as usize] == y_id && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    debug_assert!(q * aw < bw && q * aw <= remaining);
                    let wx = self.word[x_id as usize];
                    let wy = self.word[y_id as usize];
                    let tail = self.power_word(wy, q, words_in, inline_ref, lens_ref);
                    let wnew = self.join_words(wx, tail, words_in, inline_ref, lens_ref);
                    self.word[x_id as usize] = wnew;
                    self.width[y_id as usize] = bw - q * aw;
                    remaining -= q * aw;
                    steps += q as usize;
                    continue;
                }
            }

            let w = aw.min(bw);
            debug_assert!(w > 0 && w <= remaining);
            remaining -= w;
            steps += 1;

            if x_id == y_id {
                self.pop_tail(x_id, 0);
                self.pop_tail(x_id, 1);
                continue;
            }

            let wx = self.word[x_id as usize];
            let wy = self.word[y_id as usize];
            let wnew = self.join_words(wx, wy, words_in, inline_ref, lens_ref);

            if aw <= bw {
                self.pop_tail(x_id, 0);
                self.insert_after(y_id, x_id, 0);
                self.word[x_id as usize] = wnew;
                if aw == bw {
                    self.cut(y_id, 0);
                    self.pop_tail(y_id, 1);
                } else {
                    self.width[y_id as usize] = bw - w;
                }
            } else {
                self.pop_tail(y_id, 1);
                self.insert_after(x_id, y_id, 1);
                self.word[y_id as usize] = wnew;
                self.width[x_id as usize] = aw - w;
            }
        }
        stats.elim_steps = steps;
        stats.elim_rules = self.rule_left.len();

        // 4. Assign Side-0 coordinates (`0..m_out`)
        let num_nodes = self.width.len();
        if self.bottom.len() < num_nodes {
            self.bottom.resize(num_nodes, 0);
        }
        let mut ret_pos = 0u32;
        let mut id = self.next0[0];
        while id != 0 {
            self.bottom[id as usize] = ret_pos;
            ret_pos += self.width[id as usize];
            id = self.next0[id as usize];
        }
        debug_assert_eq!(ret_pos, m_out);

        // 5. Walk Side 1 (`dst`-gaps in ascending `y`) to fill `ret_next[y]` and `ret_extra[y]`
        if self.ret_next.len() < m_in as usize {
            self.ret_next.resize(m_in as usize, 0);
            self.ret_extra.resize(m_in as usize, 0);
        }
        let mut dst_strip_idx = 0usize;
        let mut cur_y = 0u32;
        let mut cur_y_end = self.strips[self.dst_order[0] as usize].dst;
        let advance_dst_gap = |cur_y: &mut u32, cur_y_end: &mut u32, idx: &mut usize| {
            while *cur_y >= *cur_y_end && *idx < ns {
                let s = self.strips[self.dst_order[*idx] as usize];
                *cur_y = s.dst + s.width;
                *idx += 1;
                *cur_y_end = if *idx < ns {
                    self.strips[self.dst_order[*idx] as usize].dst
                } else {
                    m_in
                };
            }
        };
        advance_dst_gap(&mut cur_y, &mut cur_y_end, &mut dst_strip_idx);

        let mut id1 = self.next1[0];
        while id1 != 0 {
            let mut rem_w = self.width[id1 as usize];
            let mut r_dst = self.bottom[id1 as usize];
            let extra_h = self.word[id1 as usize];
            while rem_w > 0 {
                let avail = cur_y_end - cur_y;
                let take = rem_w.min(avail);
                let y0 = cur_y as usize;
                for t in 0..take as usize {
                    self.ret_next[y0 + t] = r_dst + t as u32;
                    self.ret_extra[y0 + t] = extra_h;
                }
                cur_y += take;
                r_dst += take;
                rem_w -= take;
                if cur_y >= cur_y_end {
                    advance_dst_gap(&mut cur_y, &mut cur_y_end, &mut dst_strip_idx);
                }
            }
            id1 = self.next1[id1 as usize];
        }

        // 6. Wire Level-2 output with LIVE-WORD-ONLY dictionary (zero dead Level-1 words!)
        out.inline16.clear();
        out.lens.clear();
        out.spelling.clear();
        let mut l1_remap = vec![u32::MAX; words_in as usize];
        let mut memo_buf = Vec::new();

        if self.pair_key.len() != PAIR_MASK + 1 {
            self.pair_key.resize(PAIR_MASK + 1, u64::MAX);
            self.pair_val.resize(PAIR_MASK + 1, 0);
        } else {
            self.pair_key.fill(u64::MAX);
        }
        if self.content_tab.len() != CONTENT_MASK + 1 {
            self.content_tab.resize(CONTENT_MASK + 1, u32::MAX);
        } else {
            self.content_tab.fill(u32::MAX);
        }

        let bits = (u32::BITS - m_out.saturating_sub(1).leading_zeros()).max(1);
        out.edges.clear();
        out.edges.resize(m_out as usize, 0);
        out.extra.clear();
        out.extra.resize(m_out as usize, 0);

        let mut out_rank = 0usize;
        let mut mark_out = 0u32;
        let mut reused = 0usize;
        let mut new_word_edges = 0usize;

        let mut src_pos = 0u32;
        for strip_i in 0..=ns {
            let gap_end = if strip_i < ns {
                self.strips[strip_i].src
            } else {
                m_in
            };
            for u in src_pos..gap_end {
                if u == perm.mark {
                    mark_out = out_rank as u32;
                }
                let (y, base_code) = perm.next_and_code(u as usize);
                let next_r = self.ret_next[y as usize];
                let extra_h = self.ret_extra[y as usize];
                let final_code = if extra_h == 0 {
                    reused += 1;
                    let mapped = l1_remap[base_code as usize];
                    if mapped != u32::MAX {
                        mapped
                    } else {
                        let nc = out.lens.len() as u32;
                        let blen = perm.lens[base_code as usize];
                        if blen == LONG {
                            let (bs, be) = long_bounds(&perm.inline16[base_code as usize]);
                            let st = out.spelling.len() as u32;
                            out.spelling.extend_from_slice(&perm.spelling[bs..be]);
                            out.inline16.push(long_slot(st, out.spelling.len() as u32));
                            out.lens.push(LONG);
                        } else {
                            out.inline16.push(perm.inline16[base_code as usize]);
                            out.lens.push(blen);
                        }
                        l1_remap[base_code as usize] = nc;
                        nc
                    }
                } else {
                    new_word_edges += 1;
                    let key = (u64::from(base_code) << 32) | u64::from(extra_h);
                    let slot = (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 52) as usize & PAIR_MASK;
                    if self.pair_key[slot] == key {
                        self.pair_val[slot]
                    } else {
                        self.tmp_word.clear();
                        let bw = word_slice(
                            base_code as usize,
                            &perm.inline16,
                            &perm.lens,
                            &perm.spelling,
                        );
                        self.tmp_word.extend_from_slice(bw);
                        self.expand_handle_into_tmp(
                            extra_h,
                            words_in,
                            &perm.inline16,
                            &perm.lens,
                            &perm.spelling,
                            &mut memo_buf,
                        );
                        let h = hash_bytes(&self.tmp_word) & CONTENT_MASK;
                        let existing = self.content_tab[h];
                        let code = if existing != u32::MAX
                            && word_slice(
                                existing as usize,
                                &out.inline16,
                                &out.lens,
                                &out.spelling,
                            ) == self.tmp_word.as_slice()
                        {
                            existing
                        } else {
                            let new_code = out.lens.len() as u32;
                            if self.tmp_word.len() <= INLINE {
                                let mut arr = [0u8; INLINE];
                                arr[..self.tmp_word.len()].copy_from_slice(&self.tmp_word);
                                out.inline16.push(arr);
                                out.lens.push(self.tmp_word.len() as u8);
                            } else {
                                let st = out.spelling.len() as u32;
                                out.spelling.extend_from_slice(&self.tmp_word);
                                let en = out.spelling.len() as u32;
                                out.inline16.push(long_slot(st, en));
                                out.lens.push(LONG);
                            }
                            self.content_tab[h] = new_code;
                            new_code
                        };
                        self.pair_key[slot] = key;
                        self.pair_val[slot] = code;
                        code
                    }
                };
                out.edges[out_rank] = next_r;
                out.extra[out_rank] = final_code;
                out_rank += 1;
            }
            if strip_i < ns {
                src_pos = self.strips[strip_i].src + self.strips[strip_i].width;
            }
        }
        debug_assert_eq!(out_rank, m_out as usize);

        let wide = out.lens.len().saturating_sub(1) > (u32::MAX >> bits) as usize;
        out.m = m_out;
        out.mark = mark_out;
        out.bits = bits;
        out.wide = wide;
        if !wide {
            for i in 0..m_out as usize {
                out.edges[i] |= out.extra[i] << bits;
            }
            out.extra.clear();
        }

        stats.words_out = out.lens.len();
        stats.spelling_out = out.spelling.len();
        stats.reused_edges = reused;
        stats.new_word_edges = new_word_edges;
        stats
    }

    /// Convenience wrapper: discover strips at threshold `l2` and run exact Level-2 contraction.
    pub fn contract(
        &mut self,
        perm: &LabelledPerm,
        l2: u32,
        l1_ref: u32,
        out: &mut LabelledPerm,
    ) -> Level2Stats {
        let (thick_rows, strips_gt_l1, thick_rows_gt_l1, max_w) =
            discover_strips_fwd(perm, l2, l1_ref, &mut self.strips);
        self.contract_with_strips(perm, thick_rows, strips_gt_l1, thick_rows_gt_l1, max_w, out)
    }

    /// Rescue variant (`V3_onehop`): exact O(m) non-recursive 1-hop strip contraction.
    /// Zero linked lists, zero sorting, zero interval exchange, zero DAG rules!
    /// Eliminates every row `y` inside a Level-2 strip (`width > l2`, excluding `mark`) whose
    /// target `pi(y)` is NOT inside any Level-2 strip, guaranteeing every eliminated row exits
    /// directly into `R_2` in exactly 1 hop.
    pub fn contract_onehop(
        &mut self,
        perm: &LabelledPerm,
        l2: u32,
        l1_ref: u32,
        out: &mut LabelledPerm,
    ) -> Level2Stats {
        let m_in = perm.m as usize;
        let (_raw_thick, strips_gt_l1, thick_rows_gt_l1, max_w) =
            discover_strips_fwd(perm, l2, l1_ref, &mut self.strips);
        let ns = self.strips.len();
        let mut stats = Level2Stats {
            m_in,
            m_out: m_in,
            strips: ns,
            strips_gt_l1,
            thick_rows_gt_l1,
            max_strip_width: max_w,
            words_in: perm.lens.len(),
            spelling_in: perm.spelling.len(),
            ..Level2Stats::default()
        };
        if ns == 0 {
            out.m = perm.m;
            out.mark = perm.mark;
            out.bits = perm.bits;
            out.wide = perm.wide;
            out.edges.clear();
            out.edges.extend_from_slice(&perm.edges[..m_in]);
            out.extra.clear();
            if perm.wide {
                out.extra.extend_from_slice(&perm.extra[..m_in]);
            }
            out.inline16.clear();
            out.inline16.extend_from_slice(&perm.inline16);
            out.lens.clear();
            out.lens.extend_from_slice(&perm.lens);
            out.spelling.clear();
            out.spelling.extend_from_slice(&perm.spelling);
            stats.words_out = out.lens.len();
            stats.spelling_out = out.spelling.len();
            stats.reused_edges = m_in;
            return stats;
        }

        // Reuse `ret_extra` as `in_strip` flag (0/1) and `ret_next` as `new_rank` (u32::MAX if eliminated)
        if self.ret_extra.len() < m_in {
            self.ret_extra.resize(m_in, 0);
            self.ret_next.resize(m_in, 0);
        }
        self.ret_extra[..m_in].fill(0);
        for s in &self.strips {
            let a = s.src as usize;
            let b = a + s.width as usize;
            self.ret_extra[a..b].fill(1);
        }

        // Mark 1-hop eliminable rows (`in_strip[y] == 1 && in_strip[pi(y)] == 0`)
        let mut elim_count = 0usize;
        let mut rank = 0u32;
        for u in 0..m_in {
            if self.ret_extra[u] == 1 {
                let (dst, _) = perm.next_and_code(u);
                if self.ret_extra[dst as usize] == 0 {
                    self.ret_next[u] = u32::MAX;
                    elim_count += 1;
                    continue;
                }
            }
            self.ret_next[u] = rank;
            rank += 1;
        }
        let m_out = rank;
        stats.m_out = m_out as usize;
        stats.thick_rows = elim_count;

        if elim_count == 0 {
            out.m = perm.m;
            out.mark = perm.mark;
            out.bits = perm.bits;
            out.wide = perm.wide;
            out.edges.clear();
            out.edges.extend_from_slice(&perm.edges[..m_in]);
            out.extra.clear();
            if perm.wide {
                out.extra.extend_from_slice(&perm.extra[..m_in]);
            }
            out.inline16.clear();
            out.inline16.extend_from_slice(&perm.inline16);
            out.lens.clear();
            out.lens.extend_from_slice(&perm.lens);
            out.spelling.clear();
            out.spelling.extend_from_slice(&perm.spelling);
            stats.words_out = out.lens.len();
            stats.spelling_out = out.spelling.len();
            stats.reused_edges = m_in;
            return stats;
        }

        // Copy Level-1 dict (fast reuse without remapping; `l1` dict is tiny ~30 KiB)
        out.inline16.clear();
        out.inline16.extend_from_slice(&perm.inline16);
        out.lens.clear();
        out.lens.extend_from_slice(&perm.lens);
        out.spelling.clear();
        out.spelling.extend_from_slice(&perm.spelling);

        if self.pair_key.len() != PAIR_MASK + 1 {
            self.pair_key.resize(PAIR_MASK + 1, u64::MAX);
            self.pair_val.resize(PAIR_MASK + 1, 0);
        } else {
            self.pair_key.fill(u64::MAX);
        }
        if self.content_tab.len() != CONTENT_MASK + 1 {
            self.content_tab.resize(CONTENT_MASK + 1, u32::MAX);
        } else {
            self.content_tab.fill(u32::MAX);
        }

        let bits = (u32::BITS - m_out.saturating_sub(1).leading_zeros()).max(1);
        out.edges.clear();
        out.edges.resize(m_out as usize, 0);
        out.extra.clear();
        out.extra.resize(m_out as usize, 0);

        let mut reused = 0usize;
        let mut new_edges = 0usize;
        for u in 0..m_in {
            let r_u = self.ret_next[u];
            if r_u == u32::MAX {
                continue;
            }
            let (y, c1) = perm.next_and_code(u);
            let r_y = self.ret_next[y as usize];
            if r_y != u32::MAX {
                reused += 1;
                out.edges[r_u as usize] = r_y;
                out.extra[r_u as usize] = c1;
            } else {
                new_edges += 1;
                let (z, c2) = perm.next_and_code(y as usize);
                let r_z = self.ret_next[z as usize];
                debug_assert_ne!(r_z, u32::MAX);
                let key = (u64::from(c1) << 32) | u64::from(c2);
                let slot = (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 52) as usize & PAIR_MASK;
                let final_code = if self.pair_key[slot] == key {
                    self.pair_val[slot]
                } else {
                    let l1 = perm.lens[c1 as usize];
                    let l2_len = perm.lens[c2 as usize];
                    let code = if l1 != LONG
                        && l2_len != LONG
                        && (l1 as usize + l2_len as usize) <= INLINE
                    {
                        let tot = l1 as usize + l2_len as usize;
                        let mut arr = [0u8; INLINE];
                        arr[..l1 as usize]
                            .copy_from_slice(&perm.inline16[c1 as usize][..l1 as usize]);
                        arr[l1 as usize..tot]
                            .copy_from_slice(&perm.inline16[c2 as usize][..l2_len as usize]);
                        let h = hash_bytes(&arr[..tot]) & CONTENT_MASK;
                        let ex = self.content_tab[h];
                        if ex != u32::MAX
                            && out.lens[ex as usize] == tot as u8
                            && out.inline16[ex as usize] == arr
                        {
                            ex
                        } else {
                            let nc = out.lens.len() as u32;
                            out.inline16.push(arr);
                            out.lens.push(tot as u8);
                            self.content_tab[h] = nc;
                            nc
                        }
                    } else {
                        self.tmp_word.clear();
                        self.tmp_word.extend_from_slice(word_slice(
                            c1 as usize,
                            &perm.inline16,
                            &perm.lens,
                            &perm.spelling,
                        ));
                        self.tmp_word.extend_from_slice(word_slice(
                            c2 as usize,
                            &perm.inline16,
                            &perm.lens,
                            &perm.spelling,
                        ));
                        let h = hash_bytes(&self.tmp_word) & CONTENT_MASK;
                        let ex = self.content_tab[h];
                        if ex != u32::MAX
                            && word_slice(ex as usize, &out.inline16, &out.lens, &out.spelling)
                                == self.tmp_word.as_slice()
                        {
                            ex
                        } else {
                            let nc = out.lens.len() as u32;
                            let st = out.spelling.len() as u32;
                            out.spelling.extend_from_slice(&self.tmp_word);
                            out.inline16.push(long_slot(st, out.spelling.len() as u32));
                            out.lens.push(LONG);
                            self.content_tab[h] = nc;
                            nc
                        }
                    };
                    self.pair_key[slot] = key;
                    self.pair_val[slot] = code;
                    code
                };
                out.edges[r_u as usize] = r_z;
                out.extra[r_u as usize] = final_code;
            }
        }

        let wide = out.lens.len().saturating_sub(1) > (u32::MAX >> bits) as usize;
        out.m = m_out;
        out.mark = self.ret_next[perm.mark as usize];
        out.bits = bits;
        out.wide = wide;
        if !wide {
            for i in 0..m_out as usize {
                out.edges[i] |= out.extra[i] << bits;
            }
            out.extra.clear();
        }
        stats.words_out = out.lens.len();
        stats.spelling_out = out.spelling.len();
        stats.reused_edges = reused;
        stats.new_word_edges = new_edges;
        stats
    }

    /// Approximate peak scratch bytes currently held by `Level2Scratch`.
    pub fn scratch_bytes(&self) -> usize {
        self.strips.capacity() * std::mem::size_of::<Strip2>()
            + self.dst_order.capacity() * 4
            + (self.prev0.capacity()
                + self.next0.capacity()
                + self.prev1.capacity()
                + self.next1.capacity()
                + self.width.capacity()
                + self.word.capacity()
                + self.bottom.capacity()
                + self.rule_left.capacity()
                + self.rule_right.capacity()
                + self.rule_len.capacity()
                + self.rule_memo.capacity()
                + self.stack.capacity()
                + self.ret_next.capacity()
                + self.ret_extra.capacity()
                + self.pair_val.capacity()
                + self.content_tab.capacity())
                * 4
            + self.pair_key.capacity() * 8
            + self.tmp_word.capacity()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_perm(next: &[u32], words: &[&[u8]], mark: u32) -> LabelledPerm {
        let m = next.len() as u32;
        let bits = (u32::BITS - m.saturating_sub(1).leading_zeros()).max(1);
        let mut inline16 = Vec::new();
        let mut lens = Vec::new();
        let mut spelling = Vec::new();
        let mut codes = Vec::with_capacity(words.len());
        for &w in words {
            // Dedup identical words so translation strips can form!
            if let Some(pos) =
                (0..lens.len()).position(|c| word_slice(c, &inline16, &lens, &spelling) == w)
            {
                codes.push(pos as u32);
            } else {
                let c = lens.len() as u32;
                if w.len() <= INLINE {
                    let mut arr = [0u8; INLINE];
                    arr[..w.len()].copy_from_slice(w);
                    inline16.push(arr);
                    lens.push(w.len() as u8);
                } else {
                    let s = spelling.len() as u32;
                    spelling.extend_from_slice(w);
                    inline16.push(long_slot(s, spelling.len() as u32));
                    lens.push(LONG);
                }
                codes.push(c);
            }
        }
        let wide = lens.len().saturating_sub(1) > (u32::MAX >> bits) as usize;
        let mut edges = Vec::with_capacity(m as usize);
        let mut extra = Vec::new();
        if wide {
            edges.extend_from_slice(next);
            extra = codes;
        } else {
            for i in 0..m as usize {
                edges.push(next[i] | (codes[i] << bits));
            }
        }
        LabelledPerm {
            m,
            mark,
            bits,
            wide,
            edges,
            extra,
            inline16,
            lens,
            spelling,
        }
    }

    fn next_permutation(a: &mut [u32]) -> bool {
        let n = a.len();
        if n < 2 {
            return false;
        }
        let mut i = n - 2;
        while a[i] >= a[i + 1] {
            if i == 0 {
                return false;
            }
            i -= 1;
        }
        let mut j = n - 1;
        while a[j] <= a[i] {
            j -= 1;
        }
        a.swap(i, j);
        a[i + 1..].reverse();
        true
    }

    #[test]
    fn exhaustive_all_permutations_n1_to_n6() {
        let mut scratch = Level2Scratch::default();
        let mut out_perm = LabelledPerm::default();
        let mut want = Vec::new();
        let mut got = Vec::new();
        let mut total_checks = 0usize;

        // Multi-byte labels with deliberate repeats so strips of width 2..6 fire densely
        let alphabet: [&[u8]; 3] = [b"a", b"bc", b"def"];

        for n in 1..=6usize {
            let mut p: Vec<u32> = (0..n as u32).collect();
            loop {
                // Test two label patterns: constant label (maximizes strips) and alternating/paired
                for pat in 0..3 {
                    let words: Vec<&[u8]> = (0..n)
                        .map(|i| match pat {
                            0 => alphabet[0],
                            1 => alphabet[(i / 2) % 3],
                            _ => alphabet[i % 2],
                        })
                        .collect();
                    for mark in 0..n as u32 {
                        let perm = make_perm(&p, &words, mark);
                        let emit_len = 4 * n + 7; // wraps past cycle length to test periodic orbits!
                        perm.emit_reference(emit_len, &mut want);
                        for l2 in [1u32, 2, 3] {
                            let st = scratch.contract(&perm, l2, 16, &mut out_perm);
                            assert!(st.m_out >= 1 && st.m_out <= n);
                            out_perm.emit_reference(emit_len, &mut got);
                            assert_eq!(
                                want, got,
                                "mismatch n={n} p={p:?} pat={pat} mark={mark} l2={l2}"
                            );
                            let st_oh = scratch.contract_onehop(&perm, l2, 16, &mut out_perm);
                            assert!(st_oh.m_out >= 1 && st_oh.m_out <= n);
                            out_perm.emit_reference(emit_len, &mut got);
                            assert_eq!(
                                want, got,
                                "onehop mismatch n={n} p={p:?} pat={pat} mark={mark} l2={l2}"
                            );
                            total_checks += 1;
                        }
                    }
                }
                if !next_permutation(&mut p) {
                    break;
                }
            }
        }
        assert!(
            total_checks > 30_000,
            "expected >30k checks, got {total_checks}"
        );
    }

    #[test]
    fn spiral_rotation_1024_and_long_words() {
        // Single-cycle rotation of length 1024 with 19-byte long word -> tests spiral contraction + LONG words!
        let m = 1024usize;
        let next: Vec<u32> = (0..m).map(|i| ((i + 1) % m) as u32).collect();
        let long_w = b"0123456789abcdefXYZ"; // 19 bytes > INLINE=16
        let words = vec![&long_w[..]; m];
        let perm = make_perm(&next, &words, 37);
        let mut scratch = Level2Scratch::default();
        let mut out_perm = LabelledPerm::default();
        let st = scratch.contract(&perm, 1, 16, &mut out_perm);
        // Strips: [0..37) (w=37), [38..1023) (w=985); retained: mark=37 and wrap row 1023 (w=1)
        assert_eq!(
            st.m_out, 2,
            "rotation_1024 must collapse to mark + wrap row 1023"
        );
        let mut want = Vec::new();
        let mut got = Vec::new();
        let emit_len = m * long_w.len();
        perm.emit_reference(emit_len, &mut want);
        out_perm.emit_reference(emit_len, &mut got);
        assert_eq!(want, got);

        // Also test multi-cycle + non-unit shift rotation (shift +7 mod 1024)
        let next7: Vec<u32> = (0..m).map(|i| ((i + 7) % m) as u32).collect();
        let perm7 = make_perm(&next7, &words, 500);
        let st7 = scratch.contract(&perm7, 1, 16, &mut out_perm);
        assert!(
            st7.m_out <= 3,
            "shift-7 rotation should collapse tightly, got {}",
            st7.m_out
        );
        perm7.emit_reference(emit_len, &mut want);
        out_perm.emit_reference(emit_len, &mut got);
        assert_eq!(want, got);
    }

    #[test]
    fn iterated_open3_on_nested_coalescing_strips() {
        // Construct a permutation where Level-2 collapses strips and creates new Level-3 strips
        let m = 64usize;
        let mut next = vec![0u32; m];
        for (i, slot) in next.iter_mut().enumerate() {
            *slot = ((i * 5 + 3) % m) as u32;
        }
        // Group into blocks of 4 shifting in parallel
        for g in 0..16 {
            let base_dst = ((g * 7 + 1) % 16) * 4;
            for t in 0..4 {
                next[g * 4 + t] = (base_dst + t) as u32;
            }
        }
        let words: Vec<&[u8]> = (0..m)
            .map(|i| {
                if (i / 4) % 2 == 0 {
                    &b"XY"[..]
                } else {
                    &b"ZWQ"[..]
                }
            })
            .collect();
        let perm = make_perm(&next, &words, 11);
        let mut s1 = Level2Scratch::default();
        let mut p2 = LabelledPerm::default();
        let mut p3 = LabelledPerm::default();
        let st2 = s1.contract(&perm, 1, 16, &mut p2);
        let st3 = s1.contract(&p2, 1, 16, &mut p3);
        assert!(st2.m_out < m);
        assert!(st3.m_out <= st2.m_out);
        let mut want = Vec::new();
        let mut got2 = Vec::new();
        let mut got3 = Vec::new();
        perm.emit_reference(500, &mut want);
        p2.emit_reference(500, &mut got2);
        p3.emit_reference(500, &mut got3);
        assert_eq!(want, got2);
        assert_eq!(want, got3);
    }
}
