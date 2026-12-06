//! Exact Level-2 translation-strip contraction `Open^2(L1, L2)` on top of `OpenPerm`,
//! matching `#2319`'s mathematical contract, with BOTH:
//! - `build_c0`: standard flat `spelling` + `inline16` (reproducing `#2319`'s ~295 KiB/blk L2 overflow)
//! - `build_dag_online`: zero-search online `DagSubspan` sharing across Level-2 rules and
//!   their constituent Level-1 words (`Open^2 -> Open^1` constituent subspan reuse!).

use std::collections::HashMap;

use crate::open1::{spelling_hash, OpenPerm, WordDag};
use crate::walk::{long_slot, long_word, word_slice, INLINE, LONG};

const CERTIFIED_WIDTH: u32 = 32_768;

#[derive(Clone, Copy)]
struct Strip2 {
    src: u32,
    dst: u32,
    width: u32,
    code: u32,
}

#[derive(Clone, Copy)]
struct Rule2 {
    left: u32,
    right: u32,
    byte_len: u32,
    memo: u32,
}

#[derive(Default)]
pub struct Open2Scratch {
    strips: Vec<Strip2>,
    image_order: Vec<u32>,
    prev0: Vec<u32>,
    next0: Vec<u32>,
    prev1: Vec<u32>,
    next1: Vec<u32>,
    width: Vec<u32>,
    word: Vec<u32>,
    bottom: Vec<u32>,
    rules: Vec<Rule2>,
    rank: Vec<u32>,
    retained_rows: Vec<u32>,
    stack: Vec<u32>,
    frames: Vec<(u32, u32, u32)>,
}

impl Open2Scratch {
    #[inline(always)]
    fn node_byte_len(&self, id: u32, n_w1: u32, w1_lens: &[u32]) -> u32 {
        if id < n_w1 {
            w1_lens[id as usize]
        } else {
            self.rules[(id - n_w1) as usize].byte_len
        }
    }

    #[inline(always)]
    fn join2(&mut self, left: u32, right: u32, n_w1: u32, w1_lens: &[u32]) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let lid = left - 1;
        let rid = right - 1;
        let ll = self.node_byte_len(lid, n_w1, w1_lens);
        let rl = self.node_byte_len(rid, n_w1, w1_lens);
        let id = n_w1 + self.rules.len() as u32;
        self.rules.push(Rule2 {
            left: lid,
            right: rid,
            byte_len: ll + rl,
            memo: u32::MAX,
        });
        id + 1
    }

    fn power2(&mut self, word: u32, q: u32, n_w1: u32, w1_lens: &[u32]) -> u32 {
        let (mut acc, mut base, mut e) = (0u32, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.join2(acc, base, n_w1, w1_lens);
            }
            e >>= 1;
            if e == 0 {
                return acc;
            }
            base = self.join2(base, base, n_w1, w1_lens);
        }
    }

    #[inline(always)]
    fn pop_tail0(&mut self, id: u32) {
        let p = self.prev0[id as usize];
        self.next0[p as usize] = 0;
        self.prev0[0] = p;
    }

    #[inline(always)]
    fn pop_tail1(&mut self, id: u32) {
        let p = self.prev1[id as usize];
        self.next1[p as usize] = 0;
        self.prev1[0] = p;
    }

    #[inline(always)]
    fn cut0(&mut self, id: u32) {
        let p = self.prev0[id as usize];
        let n = self.next0[id as usize];
        self.next0[p as usize] = n;
        self.prev0[n as usize] = p;
    }

    #[inline(always)]
    fn insert_after0(&mut self, at: u32, id: u32) {
        let n = self.next0[at as usize];
        self.prev0[id as usize] = at;
        self.next0[id as usize] = n;
        self.next0[at as usize] = id;
        self.prev0[n as usize] = id;
    }

    #[inline(always)]
    fn insert_after1(&mut self, at: u32, id: u32) {
        let n = self.next1[at as usize];
        self.prev1[id as usize] = at;
        self.next1[id as usize] = n;
        self.next1[at as usize] = id;
        self.prev1[n as usize] = id;
    }

    /// Build exact `Open^2(L1, L2)` with standard flat `C0` dictionary.
    pub fn build_c0(&mut self, p1: &OpenPerm, l2: u32) -> OpenPerm {
        self.build_inner(p1, l2, false)
    }

    /// Build exact `Open^2(L1, L2)` with zero-search online `DagSubspan` (`P1_dag`) dictionary.
    pub fn build_dag_online(&mut self, p1: &OpenPerm, l2: u32) -> OpenPerm {
        self.build_inner(p1, l2, true)
    }

    /// Exact forward Level-2 elimination:
    /// Put `dst` on side 0 and `src` on side 1 so `x` (exiting into a strip) precedes `y`
    /// (entering the next strip) -> `join2(wx, wy)` is exact forward order!
    /// Side 0 `terminals[0]` = `src` gaps (retained rows `k = 0..m2`).
    /// Side 1 `terminals[1]` = `dst` gaps (image gaps `gr = 0..m2`).
    /// After elimination, `node(k)` on side 0 gives `(src_gr = bottom, exc = word)` mapping
    /// image gap `src_gr` -> retained row `dest_r2 = k` with forward excursion `exc`!
    #[allow(clippy::type_complexity)]
    fn run_level2_exact(
        &mut self,
        p1: &OpenPerm,
        l2: u32,
    ) -> (u32, u32, Vec<u32>, Vec<(u32, u32, u32)>) {
        let m1 = p1.m as usize;
        let mark1 = p1.mark;
        let n_w1 = p1.lens.len() as u32;
        let w1_lens: Vec<u32> = (0..p1.lens.len())
            .map(|c| word_slice(c, &p1.inline16, &p1.lens, &p1.spelling).len() as u32)
            .collect();

        self.strips.clear();
        self.rank.clear();
        self.rank.resize(m1, u32::MAX);
        self.retained_rows.clear();

        let mut i = 0usize;
        while i < m1 {
            let (dst0, c0) = p1.next_and_code(i);
            let mut w = 1usize;
            while i + w < m1 {
                let (dn, cn) = p1.next_and_code(i + w);
                if cn == c0 && dn == dst0 + w as u32 {
                    w += 1;
                } else {
                    break;
                }
            }
            let src = i as u32;
            let end = src + w as u32;
            if (w as u32) > l2 && mark1 >= src && mark1 < end {
                let lw = mark1 - src;
                if lw > l2 {
                    self.strips.push(Strip2 {
                        src,
                        dst: dst0,
                        width: lw,
                        code: c0,
                    });
                } else {
                    for u in src..mark1 {
                        self.rank[u as usize] = self.retained_rows.len() as u32;
                        self.retained_rows.push(u);
                    }
                }
                self.rank[mark1 as usize] = self.retained_rows.len() as u32;
                self.retained_rows.push(mark1);
                let rw = end - mark1 - 1;
                if rw > l2 {
                    self.strips.push(Strip2 {
                        src: mark1 + 1,
                        dst: dst0 + lw + 1,
                        width: rw,
                        code: c0,
                    });
                } else {
                    for u in (mark1 + 1)..end {
                        self.rank[u as usize] = self.retained_rows.len() as u32;
                        self.retained_rows.push(u);
                    }
                }
            } else if (w as u32) > l2 {
                self.strips.push(Strip2 {
                    src,
                    dst: dst0,
                    width: w as u32,
                    code: c0,
                });
            } else {
                for u in src..end {
                    self.rank[u as usize] = self.retained_rows.len() as u32;
                    self.retained_rows.push(u);
                }
            }
            i += w;
        }

        let m2 = self.retained_rows.len() as u32;
        let mark2 = self.rank[mark1 as usize];
        let ns = self.strips.len();

        // `image_order`: strips sorted by `dst` (for side 0). `0..ns` is already sorted by `src` (side 1).
        self.image_order.clear();
        self.image_order.extend(0..ns as u32);
        let strips_ref = &self.strips;
        self.image_order
            .sort_unstable_by_key(|&idx| strips_ref[idx as usize].dst);

        self.prev0.clear();
        self.next0.clear();
        self.prev1.clear();
        self.next1.clear();
        self.width.clear();
        self.word.clear();
        self.bottom.clear();
        self.rules.clear();

        let push_node = |s: &mut Self, w: u32, wd: u32| -> u32 {
            let id = s.width.len() as u32;
            s.prev0.push(0);
            s.next0.push(0);
            s.prev1.push(0);
            s.next1.push(0);
            s.width.push(w);
            s.word.push(wd);
            s.bottom.push(0);
            id
        };
        push_node(self, 0, 0);
        let mut widest = 0u32;
        for si in 0..ns {
            let s = self.strips[si];
            push_node(self, s.width, s.code + 1);
            widest = widest.max(s.width);
        }

        let append_to = |prev: &mut [u32], next: &mut [u32], list: &mut (u32, u32), id: u32| {
            let (head, tail) = list;
            if *tail == 0 {
                *head = id;
            } else {
                next[*tail as usize] = id;
                prev[id as usize] = *tail;
            }
            *tail = id;
        };

        let mut terminals = [(0u32, 0u32); 2];
        let mut order = [(0u32, 0u32); 2];

        // Side 0 (`dst` order): gaps in `dst` go to `order[0]` and `terminals[1]`.
        let mut x = 0u32;
        for oi in 0..ns {
            let idx = self.image_order[oi] as usize;
            let s = self.strips[idx];
            if x < s.dst {
                let gw = s.dst - x;
                widest = widest.max(gw);
                let id = push_node(self, gw, 0);
                append_to(&mut self.prev0, &mut self.next0, &mut order[0], id);
                append_to(&mut self.prev1, &mut self.next1, &mut terminals[1], id);
            }
            append_to(
                &mut self.prev0,
                &mut self.next0,
                &mut order[0],
                idx as u32 + 1,
            );
            x = s.dst + s.width;
        }
        if x < m1 as u32 {
            let gw = m1 as u32 - x;
            widest = widest.max(gw);
            let id = push_node(self, gw, 0);
            append_to(&mut self.prev0, &mut self.next0, &mut order[0], id);
            append_to(&mut self.prev1, &mut self.next1, &mut terminals[1], id);
        }

        // Side 1 (`src` order): gaps in `src` (the retained rows!) go to `order[1]` and `terminals[0]`.
        x = 0;
        for si in 0..ns {
            let s = self.strips[si];
            if x < s.src {
                let gw = s.src - x;
                widest = widest.max(gw);
                let id = push_node(self, gw, 0);
                append_to(&mut self.prev1, &mut self.next1, &mut order[1], id);
                append_to(&mut self.prev0, &mut self.next0, &mut terminals[0], id);
            }
            append_to(
                &mut self.prev1,
                &mut self.next1,
                &mut order[1],
                si as u32 + 1,
            );
            x = s.src + s.width;
        }
        if x < m1 as u32 {
            let gw = m1 as u32 - x;
            widest = widest.max(gw);
            let id = push_node(self, gw, 0);
            append_to(&mut self.prev1, &mut self.next1, &mut order[1], id);
            append_to(&mut self.prev0, &mut self.next0, &mut terminals[0], id);
        }

        for side in 0..2 {
            let (prev, next) = if side == 0 {
                (&mut self.prev0, &mut self.next0)
            } else {
                (&mut self.prev1, &mut self.next1)
            };
            let (th, tt) = terminals[side];
            let (oh, ot) = order[side];
            let (first, last) = match (th != 0, oh != 0) {
                (true, true) => {
                    next[tt as usize] = oh;
                    prev[oh as usize] = tt;
                    (th, ot)
                }
                (true, false) => (th, tt),
                (false, true) => (oh, ot),
                (false, false) => (0, 0),
            };
            next[0] = first;
            prev[0] = last;
            if first != 0 {
                prev[first as usize] = 0;
                next[last as usize] = 0;
            }
        }

        // Exact `endpoint.rs` elimination loop.
        let use_spirals = widest > CERTIFIED_WIDTH;
        let mut left = m1 as u32;
        while left > 0 {
            let x = self.prev0[0];
            let y = self.prev1[0];
            let aw = self.width[x as usize];
            let bw = self.width[y as usize];
            if use_spirals && x != y {
                if aw > bw && self.prev1[y as usize] == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power2(self.word[x as usize], q, n_w1, &w1_lens);
                    let word = self.join2(head, self.word[y as usize], n_w1, &w1_lens);
                    self.word[y as usize] = word;
                    self.width[x as usize] = aw - q * bw;
                    left -= q * bw;
                    continue;
                }
                if aw < bw && self.prev0[x as usize] == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.power2(self.word[y as usize], q, n_w1, &w1_lens);
                    let word = self.join2(self.word[x as usize], tail, n_w1, &w1_lens);
                    self.word[x as usize] = word;
                    self.width[y as usize] = bw - q * aw;
                    left -= q * aw;
                    continue;
                }
            }
            let w = aw.min(bw);
            left -= w;
            if x == y {
                self.pop_tail0(x);
                self.pop_tail1(x);
                continue;
            }
            let word = self.join2(self.word[x as usize], self.word[y as usize], n_w1, &w1_lens);
            if aw <= bw {
                self.pop_tail0(x);
                self.insert_after0(y, x);
                self.word[x as usize] = word;
                if aw == bw {
                    self.cut0(y);
                    self.pop_tail1(y);
                } else {
                    self.width[y as usize] = bw - w;
                }
            } else {
                self.pop_tail1(y);
                self.insert_after1(x, y);
                self.word[y as usize] = word;
                self.width[x as usize] = aw - w;
            }
        }

        // Assign side-1 coordinates (`gr = 0..m2`, the `dst` gaps).
        let mut cur = self.next1[0];
        let mut lo = 0u32;
        while cur != 0 {
            self.bottom[cur as usize] = lo;
            lo += self.width[cur as usize];
            cur = self.next1[cur as usize];
        }
        debug_assert_eq!(lo, m2);

        // Build `img_to_ret[gr] = (dest_r2, exc_handle)` by walking side 0 (`k = dest_r2 in 0..m2`).
        let mut img_to_ret = vec![(0u32, 0u32); m2 as usize];
        let mut id = self.next0[0];
        let mut k = 0u32;
        while id != 0 {
            let w = self.width[id as usize];
            let gr0 = self.bottom[id as usize];
            let wd = self.word[id as usize];
            for t in 0..w {
                img_to_ret[(gr0 + t) as usize] = (k + t, wd);
            }
            k += w;
            id = self.next0[id as usize];
        }
        debug_assert_eq!(k, m2);

        // Compute `img_rank[v]` for every `v` not covered by any strip's `dst`.
        let mut img_covered = vec![false; m1];
        for s in &self.strips {
            for v in s.dst..(s.dst + s.width) {
                img_covered[v as usize] = true;
            }
        }
        let mut img_rank = vec![u32::MAX; m1];
        let mut gr = 0u32;
        for v in 0..m1 {
            if !img_covered[v] {
                img_rank[v] = gr;
                gr += 1;
            }
        }
        debug_assert_eq!(gr, m2);

        let mut raw_edges: Vec<(u32, u32, u32)> = Vec::with_capacity(m2 as usize);
        for r2 in 0..m2 {
            let u = self.retained_rows[r2 as usize] as usize;
            let (dst1, c1) = p1.next_and_code(u);
            let gr_u = img_rank[dst1 as usize];
            debug_assert!(gr_u < m2);
            let (dest_r2, exc_handle) = img_to_ret[gr_u as usize];
            raw_edges.push((dest_r2, c1, exc_handle));
        }
        (m2, mark2, w1_lens, raw_edges)
    }

    fn build_inner(&mut self, p1: &OpenPerm, l2: u32, use_dag: bool) -> OpenPerm {
        let (m2, mark2, w1_lens, raw_edges) = self.run_level2_exact(p1, l2);
        let n_w1 = p1.lens.len() as u32;

        let mut inline16: Vec<[u8; INLINE]> = Vec::new();
        let mut lens: Vec<u8> = Vec::new();
        let mut spelling: Vec<u8> = Vec::new();
        let mut word_dag: Vec<WordDag> = Vec::new();
        let mut band_weights: Vec<u32> = Vec::new();
        let mut pair_map: HashMap<(u32, u32), u32> = HashMap::new();
        let mut content_map: HashMap<u64, Vec<u32>> = HashMap::new();
        let mut spelling_writes = 0usize;
        let mut dag_hits = 0usize;
        let mut long_words = 0usize;

        let mut row_codes = vec![0u32; m2 as usize];
        if !use_dag {
            for (r2, &(_, c1, exc)) in raw_edges.iter().enumerate() {
                let code = if let Some(&c) = pair_map.get(&(c1, exc)) {
                    c
                } else {
                    let c = self.materialize_pair_c0(
                        c1,
                        exc,
                        n_w1,
                        &w1_lens,
                        p1,
                        &mut inline16,
                        &mut lens,
                        &mut spelling,
                        &mut word_dag,
                        &mut band_weights,
                        &mut content_map,
                        &mut spelling_writes,
                        &mut long_words,
                    );
                    pair_map.insert((c1, exc), c);
                    c
                };
                row_codes[r2] = code;
                band_weights[code as usize] += 1;
            }
        } else {
            let mut unique_pairs: Vec<(u32, u32, u32)> = Vec::new();
            let mut seen: HashMap<(u32, u32), usize> = HashMap::new();
            for &(_, c1, exc) in &raw_edges {
                if let std::collections::hash_map::Entry::Vacant(e) = seen.entry((c1, exc)) {
                    let blen = w1_lens[c1 as usize]
                        + if exc == 0 {
                            0
                        } else {
                            self.node_byte_len(exc - 1, n_w1, &w1_lens)
                        };
                    e.insert(unique_pairs.len());
                    unique_pairs.push((blen, c1, exc));
                }
            }
            unique_pairs.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));

            let mut w1_sub: Vec<(u32, u32)> = vec![(0, 0); n_w1 as usize];
            let mut tmp_buf: Vec<u8> = Vec::new();

            for &(blen, c1, exc) in &unique_pairs {
                if blen as usize <= INLINE {
                    tmp_buf.clear();
                    self.expand_forward_short(
                        c1,
                        exc,
                        n_w1,
                        p1,
                        &mut tmp_buf,
                        &mut spelling_writes,
                    );
                    let mut entry = [0u8; INLINE];
                    entry[..tmp_buf.len()].copy_from_slice(&tmp_buf);
                    let code = dedup_insert(
                        entry,
                        tmp_buf.len() as u8,
                        &tmp_buf,
                        c1,
                        exc,
                        &mut inline16,
                        &mut lens,
                        &spelling,
                        &mut word_dag,
                        &mut band_weights,
                        &mut content_map,
                        &mut long_words,
                    );
                    pair_map.insert((c1, exc), code);
                } else if exc == 0 && w1_sub[c1 as usize].1 > w1_sub[c1 as usize].0 {
                    let (s, e) = w1_sub[c1 as usize];
                    dag_hits += 1;
                    let entry = long_slot(s, e);
                    let bytes = &spelling[s as usize..e as usize];
                    let code = dedup_insert(
                        entry,
                        LONG,
                        bytes,
                        c1,
                        exc,
                        &mut inline16,
                        &mut lens,
                        &spelling,
                        &mut word_dag,
                        &mut band_weights,
                        &mut content_map,
                        &mut long_words,
                    );
                    pair_map.insert((c1, exc), code);
                } else {
                    let (s, e) = self.expand_forward_dag(
                        c1,
                        exc,
                        n_w1,
                        p1,
                        &mut spelling,
                        &mut spelling_writes,
                    );
                    for fi in 0..self.frames.len() {
                        let (fid, fstart, flen) = self.frames[fi];
                        if fid < n_w1 && w1_sub[fid as usize].1 == 0 {
                            w1_sub[fid as usize] = (fstart, fstart + flen);
                        }
                    }
                    let entry = long_slot(s, e);
                    let bytes = &spelling[s as usize..e as usize];
                    let code = dedup_insert(
                        entry,
                        LONG,
                        bytes,
                        c1,
                        exc,
                        &mut inline16,
                        &mut lens,
                        &spelling,
                        &mut word_dag,
                        &mut band_weights,
                        &mut content_map,
                        &mut long_words,
                    );
                    pair_map.insert((c1, exc), code);
                }
            }
            for (r2, &(_, c1, exc)) in raw_edges.iter().enumerate() {
                let code = pair_map[&(c1, exc)];
                row_codes[r2] = code;
                band_weights[code as usize] += 1;
            }
        }

        let words = lens.len();
        let bits = if m2 <= 1 {
            1
        } else {
            32 - (m2 - 1).leading_zeros()
        };
        let wide = bits >= 32 || (words > 0 && (words - 1) > ((u32::MAX >> bits) as usize));
        let mut edges = vec![0u32; m2 as usize];
        let mut extra = if wide {
            vec![0u32; m2 as usize]
        } else {
            Vec::new()
        };
        for (r2, &(dest_r2, _, _)) in raw_edges.iter().enumerate() {
            let code = row_codes[r2];
            if wide {
                edges[r2] = dest_r2;
                extra[r2] = code;
            } else {
                edges[r2] = (code << bits) | dest_r2;
            }
        }

        OpenPerm {
            n: p1.n,
            m: m2,
            mark: mark2,
            bits,
            wide,
            edges,
            extra,
            inline16,
            lens,
            spelling,
            band_weights,
            dag_rules: Vec::new(),
            word_dag,
            peak_scratch_bytes: 0,
            spelling_writes_bytes: spelling_writes,
            dag_subspan_hits: dag_hits,
            dag_long_words: long_words,
        }
    }

    fn expand_forward_short(
        &mut self,
        c1: u32,
        exc: u32,
        n_w1: u32,
        p1: &OpenPerm,
        dest: &mut Vec<u8>,
        writes: &mut usize,
    ) {
        self.stack.clear();
        if exc != 0 {
            self.stack.push(exc - 1);
        }
        self.stack.push(c1);
        while let Some(id) = self.stack.pop() {
            if id < n_w1 {
                let s = word_slice(id as usize, &p1.inline16, &p1.lens, &p1.spelling);
                dest.extend_from_slice(s);
                *writes += s.len();
            } else {
                let ridx = (id - n_w1) as usize;
                let l = self.rules[ridx].left;
                let r = self.rules[ridx].right;
                self.stack.push(r);
                self.stack.push(l);
            }
        }
    }

    fn expand_forward_dag(
        &mut self,
        c1: u32,
        exc: u32,
        n_w1: u32,
        p1: &OpenPerm,
        dest: &mut Vec<u8>,
        writes: &mut usize,
    ) -> (u32, u32) {
        let root_start = dest.len() as u32;
        self.stack.clear();
        self.frames.clear();
        if exc != 0 {
            self.stack.push(exc - 1);
        }
        self.stack.push(c1);
        while let Some(id) = self.stack.pop() {
            let start = dest.len() as u32;
            if id < n_w1 {
                let s = word_slice(id as usize, &p1.inline16, &p1.lens, &p1.spelling);
                dest.extend_from_slice(s);
                *writes += s.len();
                if s.len() > INLINE {
                    self.frames.push((id, start, s.len() as u32));
                }
            } else {
                let ridx = (id - n_w1) as usize;
                let len = self.rules[ridx].byte_len;
                let memo = self.rules[ridx].memo;
                if memo != u32::MAX {
                    let s = memo as usize;
                    dest.extend_from_within(s..s + len as usize);
                    *writes += len as usize;
                } else {
                    self.rules[ridx].memo = start;
                    let l = self.rules[ridx].left;
                    let r = self.rules[ridx].right;
                    self.stack.push(r);
                    self.stack.push(l);
                }
            }
        }
        (root_start, dest.len() as u32)
    }

    #[allow(clippy::too_many_arguments)]
    fn materialize_pair_c0(
        &mut self,
        c1: u32,
        exc: u32,
        n_w1: u32,
        w1_lens: &[u32],
        p1: &OpenPerm,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
        word_dag: &mut Vec<WordDag>,
        band_weights: &mut Vec<u32>,
        content_map: &mut HashMap<u64, Vec<u32>>,
        spelling_writes: &mut usize,
        long_words: &mut usize,
    ) -> u32 {
        let total_len = w1_lens[c1 as usize]
            + if exc == 0 {
                0
            } else {
                self.node_byte_len(exc - 1, n_w1, w1_lens)
            };
        if total_len as usize <= INLINE {
            let mut tmp = Vec::with_capacity(INLINE);
            self.expand_forward_short(c1, exc, n_w1, p1, &mut tmp, spelling_writes);
            let mut entry = [0u8; INLINE];
            entry[..tmp.len()].copy_from_slice(&tmp);
            dedup_insert(
                entry,
                tmp.len() as u8,
                &tmp,
                c1,
                exc,
                inline16,
                lens,
                spelling,
                word_dag,
                band_weights,
                content_map,
                long_words,
            )
        } else {
            let start = spelling.len();
            self.stack.clear();
            if exc != 0 {
                self.stack.push(exc - 1);
            }
            self.stack.push(c1);
            let mut fresh_memo = false;
            while let Some(id) = self.stack.pop() {
                if id < n_w1 {
                    let s = word_slice(id as usize, &p1.inline16, &p1.lens, &p1.spelling);
                    spelling.extend_from_slice(s);
                    *spelling_writes += s.len();
                } else {
                    let ridx = (id - n_w1) as usize;
                    let memo = self.rules[ridx].memo;
                    if memo != u32::MAX {
                        let s = memo as usize;
                        let len = self.rules[ridx].byte_len as usize;
                        spelling.extend_from_within(s..s + len);
                        *spelling_writes += len;
                    } else {
                        self.rules[ridx].memo = spelling.len() as u32;
                        fresh_memo = true;
                        let l = self.rules[ridx].left;
                        let r = self.rules[ridx].right;
                        self.stack.push(r);
                        self.stack.push(l);
                    }
                }
            }
            let end = spelling.len();
            let entry = long_slot(start as u32, end as u32);
            let h = spelling_hash(&entry, LONG, &spelling[start..end]);
            if let Some(bucket) = content_map.get(&h) {
                for &old in bucket {
                    if lens[old as usize] == LONG
                        && long_word(&inline16[old as usize], spelling) == &spelling[start..end]
                    {
                        if !fresh_memo {
                            spelling.truncate(start);
                        }
                        return old;
                    }
                }
            }
            let code = lens.len() as u32;
            inline16.push(entry);
            lens.push(LONG);
            word_dag.push(WordDag::Open2 {
                rule_id: exc,
                trail_code: c1,
            });
            band_weights.push(0);
            *long_words += 1;
            content_map.entry(h).or_default().push(code);
            code
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn dedup_insert(
    entry: [u8; INLINE],
    len: u8,
    bytes: &[u8],
    c1: u32,
    exc: u32,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &[u8],
    word_dag: &mut Vec<WordDag>,
    band_weights: &mut Vec<u32>,
    content_map: &mut HashMap<u64, Vec<u32>>,
    long_words: &mut usize,
) -> u32 {
    let h = spelling_hash(&entry, len, bytes);
    if let Some(bucket) = content_map.get(&h) {
        for &old in bucket {
            if lens[old as usize] == len {
                let matches = if len == LONG {
                    long_word(&inline16[old as usize], spelling) == bytes
                } else {
                    inline16[old as usize] == entry
                };
                if matches {
                    return old;
                }
            }
        }
    }
    let code = lens.len() as u32;
    inline16.push(entry);
    lens.push(len);
    word_dag.push(WordDag::Open2 {
        rule_id: exc,
        trail_code: c1,
    });
    band_weights.push(0);
    if len == LONG {
        *long_words += 1;
    }
    content_map.entry(h).or_default().push(code);
    code
}
