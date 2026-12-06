//! Exact `Open^1(limit)` interval-exchange endpoint induction, forward edge wiring, DAG capture,
//! and online zero-search `DagSubspan` (`P1_dag`) materialisation.
//!
//! Matches `src/open.rs` + `src/open/endpoint.rs` semantics exactly (`#![forbid(unsafe_code)]`).

use crate::walk::{long_slot, long_word, INLINE, LONG};

const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const CERTIFIED_WIDTH: u32 = 32_768;

#[inline(always)]
fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

#[derive(Clone, Copy, Debug)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

#[derive(Clone, Copy, Debug)]
struct Band {
    end: u32,
    dst: u32,
    code: u32,
}

/// Binary rule node produced by endpoint elimination (`id >= 257`, stored at `dag_rules[id - 257]`).
#[derive(Clone, Copy, Debug)]
pub struct DagRule {
    pub left: u32,
    pub right: u32,
    pub len: u32,
    /// For short inline rules (`len < 16`), payload bytes; for long rules, unused.
    pub short_bytes: [u8; INLINE],
}

/// How a dictionary code was formed in the endpoint DAG.
#[derive(Clone, Copy, Debug)]
pub enum WordDag {
    Literal(u8),
    /// Open^1 word: excursion `rule_id` (1..=256 literal, >=257 `dag_rules[id-257]`) + trailing `byte`.
    Open1 {
        rule_id: u32,
        trail: u8,
    },
    /// Open^2 word: Level-2 excursion `rule_id` over Open^1 codes + trailing Open^1 `trail_code`.
    Open2 {
        rule_id: u32,
        trail_code: u32,
    },
}

/// Extracted exact labelled permutation (`Open^1` or `Open^2`) with DAG provenance & weights.
#[derive(Clone)]
pub struct OpenPerm {
    pub n: usize,
    pub m: u32,
    pub mark: u32,
    pub bits: u32,
    pub wide: bool,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub spelling: Vec<u8>,
    /// Retained rows per dictionary code (equals exact cycle visits on single-cycle BWTs).
    pub band_weights: Vec<u32>,
    /// Endpoint binary DAG rules (`id >= 257` -> index `id - 257`).
    pub dag_rules: Vec<DagRule>,
    /// Provenance of each dictionary code `0..lens.len()`.
    pub word_dag: Vec<WordDag>,
    /// Construction telemetry for Stage 1 / Stage 3 accounting.
    pub peak_scratch_bytes: usize,
    pub spelling_writes_bytes: usize,
    pub dag_subspan_hits: usize,
    pub dag_long_words: usize,
}

impl OpenPerm {
    #[inline(always)]
    pub fn next_and_code(&self, u: usize) -> (u32, u32) {
        if self.wide {
            (self.edges[u], self.extra[u])
        } else {
            let e = self.edges[u];
            let mask = (1u32 << self.bits) - 1;
            (e & mask, e >> self.bits)
        }
    }

    pub fn descriptor_bytes(&self) -> usize {
        self.inline16.len() * INLINE + self.lens.len()
    }

    pub fn edges_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4
    }

    /// Count exact cycle visits per code along the marked orbit (handles multi-cycle cleanly).
    pub fn exact_cycle_visits(&self) -> Vec<u32> {
        let mut vis = vec![0u32; self.lens.len()];
        let mut emitted = 0usize;
        let mut u = self.mark as usize;
        while emitted < self.n {
            let (next, code) = self.next_and_code(u);
            let cu = code as usize;
            vis[cu] = vis[cu].saturating_add(1);
            let wlen = if self.lens[cu] == LONG {
                long_word(&self.inline16[cu], &self.spelling).len()
            } else {
                usize::from(self.lens[cu])
            };
            emitted += wlen;
            u = next as usize;
        }
        vis
    }
}

/// Reusable scratch for paid online Open^1 construction (`C0_flat` and `P1_dag`).
#[derive(Default)]
pub struct Open1Scratch {
    strips: Vec<Strip>,
    image_order: Vec<u32>,
    /// Per-byte thin-row retained ranks (for forward wiring).
    thin_buckets: Vec<Vec<u32>>,
    /// Endpoint elimination linked-list node arrays (unpacked SoA for clean safe speed).
    prev0: Vec<u32>,
    next0: Vec<u32>,
    prev1: Vec<u32>,
    next1: Vec<u32>,
    width: Vec<u32>,
    word: Vec<u32>,
    bottom: Vec<u32>,
    /// Rules: `(left_or_short0, right_or_short1, len_or_short2, tag_or_short3)`.
    rules: Vec<[u32; 4]>,
    /// Direct-mapped caches matching `src/open/endpoint.rs`.
    pairs: Vec<u32>,
    contents: Vec<u32>,
    stack: Vec<u32>,
    /// Additional scratch for online `P1_dag`:
    /// Pending bands before top-down long materialisation: `(end, dst, handle, byte, width)`.
    pending_bands: Vec<(u32, u32, u32, u8, u32)>,
    /// Indices of pending bands with long excursions, sorted descending by rule id.
    long_order: Vec<u32>,
    /// Per-rule subspan slot: `(offset_in_spelling, next_byte)` stored as `(u32, u16)` (`u16::MAX` unset),
    /// plus secondary slot to handle two distinct trailing bytes per rule cleanly.
    rule_sub0: Vec<(u32, u16)>,
    rule_sub1: Vec<(u32, u16)>,
    /// Stack for tracking `(rule_id, start_offset)` during top-down DFS expansion.
    expand_frames: Vec<(u32, u32)>,
    bands: Vec<Band>,
}

impl Open1Scratch {
    pub fn new() -> Self {
        Self {
            thin_buckets: vec![Vec::new(); 256],
            pairs: vec![0u32; 2 * 1024],
            contents: vec![0u32; 4096],
            ..Self::default()
        }
    }

    pub fn scratch_bytes(&self, include_dag: bool) -> usize {
        let mut b = self.strips.capacity() * std::mem::size_of::<Strip>()
            + self.image_order.capacity() * 4
            + self.prev0.capacity() * 4
            + self.next0.capacity() * 4
            + self.prev1.capacity() * 4
            + self.next1.capacity() * 4
            + self.width.capacity() * 4
            + self.word.capacity() * 4
            + self.bottom.capacity() * 4
            + self.rules.capacity() * 16
            + self.pairs.capacity() * 4
            + self.contents.capacity() * 4
            + self.stack.capacity() * 4
            + self.bands.capacity() * std::mem::size_of::<Band>();
        for tb in &self.thin_buckets {
            b += tb.capacity() * 4;
        }
        if include_dag {
            b += self.pending_bands.capacity() * std::mem::size_of::<(u32, u32, u32, u8, u32)>()
                + self.long_order.capacity() * 4
                + self.rule_sub0.capacity() * std::mem::size_of::<(u32, u16)>()
                + self.rule_sub1.capacity() * std::mem::size_of::<(u32, u16)>()
                + self.expand_frames.capacity() * 8;
        }
        b
    }

    #[inline(always)]
    fn short_payload(&self, id: u32) -> u128 {
        if id <= 256 {
            u128::from(id - 1)
        } else {
            let r = self.rules[(id - 257) as usize];
            u128::from(r[0])
                | (u128::from(r[1]) << 32)
                | (u128::from(r[2]) << 64)
                | (u128::from(r[3] & 0x00FF_FFFF) << 96)
        }
    }

    #[inline(always)]
    fn rule_len(&self, id: u32) -> u32 {
        if id <= 256 {
            1
        } else {
            let r = self.rules[(id - 257) as usize];
            let tag = r[3];
            if tag >> 28 == 0 {
                tag >> 24
            } else {
                r[2]
            }
        }
    }

    #[inline(always)]
    fn join(&mut self, left: u32, right: u32) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let lh = left >> ID_BITS;
        let rh = right >> ID_BITS;
        let lid = left & ID_MASK;
        let rid = right & ID_MASK;
        if lh + rh < INLINE as u32 {
            let total = lh + rh;
            let bytes = self.short_payload(lid) | (self.short_payload(rid) << (8 * lh));
            let id = self.rules.len() as u32 + 257;
            self.rules.push([
                bytes as u32,
                (bytes >> 32) as u32,
                (bytes >> 64) as u32,
                ((bytes >> 96) as u32) | (total << 24),
            ]);
            (total << ID_BITS) | id
        } else {
            let ll = if lh == SATURATED {
                self.rule_len(lid)
            } else {
                lh
            };
            let rl = if rh == SATURATED {
                self.rule_len(rid)
            } else {
                rh
            };
            let total = ll + rl;
            let id = self.rules.len() as u32 + 257;
            self.rules.push([lid, rid, total, u32::MAX]);
            let grade = total.min(SATURATED);
            (grade << ID_BITS) | id
        }
    }

    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0u32, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.join(acc, base);
            }
            e >>= 1;
            if e == 0 {
                return acc;
            }
            base = self.join(base, base);
        }
    }

    fn append_c0(&mut self, word_id: u32, dest: &mut Vec<u8>, writes: &mut usize) {
        self.stack.clear();
        self.stack.push(word_id);
        while let Some(id) = self.stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
                *writes += 1;
            } else {
                let idx = (id - 257) as usize;
                let tag = self.rules[idx][3];
                if tag >> 28 == 0 {
                    let len = (tag >> 24) as usize;
                    let bytes = self.short_payload(id).to_le_bytes();
                    dest.extend_from_slice(&bytes[..len]);
                    *writes += len;
                    continue;
                }
                if tag == u32::MAX {
                    self.rules[idx][3] = 0x8000_0000 | (dest.len() as u32);
                    let r0 = self.rules[idx][0];
                    let r1 = self.rules[idx][1];
                    self.stack.push(r1);
                    self.stack.push(r0);
                } else {
                    let start = (tag & 0x7FFF_FFFF) as usize;
                    let len = self.rules[idx][2] as usize;
                    dest.extend_from_within(start..start + len);
                    *writes += len;
                }
            }
        }
    }

    #[inline(always)]
    fn record_subspan(&mut self, id: u32, start: u32, next_b: u8) {
        if id < 257 {
            return;
        }
        let idx = (id - 257) as usize;
        let nb = u16::from(next_b);
        if self.rule_sub0[idx].1 == u16::MAX {
            self.rule_sub0[idx] = (start, nb);
        } else if self.rule_sub0[idx].1 != nb && self.rule_sub1[idx].1 == u16::MAX {
            self.rule_sub1[idx] = (start, nb);
        }
    }

    #[inline(always)]
    fn lookup_subspan(&self, id: u32, trail: u8) -> Option<(u32, u32)> {
        if id < 257 {
            return None;
        }
        let idx = (id - 257) as usize;
        let nb = u16::from(trail);
        if self.rule_sub0[idx].1 == nb {
            let start = self.rule_sub0[idx].0;
            let len = self.rules[idx][2];
            return Some((start, start + len + 1));
        }
        if self.rule_sub1[idx].1 == nb {
            let start = self.rule_sub1[idx].0;
            let len = self.rules[idx][2];
            return Some((start, start + len + 1));
        }
        None
    }

    /// Expand `word_id` followed by `trail` into `dest`, recording every interior long sub-rule's
    /// `(start_offset, immediately_following_byte)` for zero-search `DagSubspan` sharing!
    fn append_dag_subspan(
        &mut self,
        word_id: u32,
        trail: u8,
        dest: &mut Vec<u8>,
        writes: &mut usize,
    ) -> (u32, u32) {
        let root_start = dest.len() as u32;
        self.stack.clear();
        self.expand_frames.clear();
        self.stack.push(word_id);
        while let Some(id) = self.stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
                *writes += 1;
            } else {
                let idx = (id - 257) as usize;
                let tag = self.rules[idx][3];
                if tag >> 28 == 0 {
                    let len = (tag >> 24) as usize;
                    let bytes = self.short_payload(id).to_le_bytes();
                    dest.extend_from_slice(&bytes[..len]);
                    *writes += len;
                    continue;
                }
                let start = dest.len() as u32;
                let len = self.rules[idx][2];
                if len >= INLINE as u32 {
                    self.expand_frames.push((id, start));
                }
                if tag == u32::MAX {
                    self.rules[idx][3] = 0x8000_0000 | start;
                    let r0 = self.rules[idx][0];
                    let r1 = self.rules[idx][1];
                    self.stack.push(r1);
                    self.stack.push(r0);
                } else {
                    let prev_start = (tag & 0x7FFF_FFFF) as usize;
                    dest.extend_from_within(prev_start..prev_start + len as usize);
                    *writes += len as usize;
                }
            }
        }
        dest.push(trail);
        *writes += 1;
        let root_end = dest.len() as u32;

        // Every expanded long sub-rule `u` at `start` is now contiguously followed by
        // `dest[start + len]` inside `[root_start..root_end]`. Record it in O(1)!
        let frames_len = self.expand_frames.len();
        for fi in 0..frames_len {
            let (id, start) = self.expand_frames[fi];
            let len = self.rules[(id - 257) as usize][2];
            let next_pos = (start + len) as usize;
            debug_assert!(next_pos < dest.len());
            let next_b = dest[next_pos];
            self.record_subspan(id, start, next_b);
        }
        (root_start, root_end)
    }

    fn run_elimination(
        &mut self,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
    ) -> (u32, u32, [u32; 256]) {
        self.strips.clear();
        for tb in &mut self.thin_buckets {
            tb.clear();
        }
        let mut counts = [0u32; 256];
        let mut thin = [0u32; 256];
        let mut m = 0u32;
        let mut mark = 0u32;

        // Pass 1: maximal runs -> thin ranks + thick strips (exact match to `src/open.rs`).
        let mut pos = 0u32;
        let mut i = 0usize;
        while i < records.len() {
            let rec = records[i];
            let c = (rec >> 8) as u8;
            let mut w = u32::from(rec & 0xFF);
            i += 1;
            while i < records.len() && (records[i] >> 8) as u8 == c {
                w += u32::from(records[i] & 0xFF);
                i += 1;
            }
            let cu = usize::from(c);
            counts[cu] += w;
            let end = pos + w;
            if w <= limit {
                if p >= pos && p < end {
                    mark = m + (p - pos);
                }
                let tb = &mut self.thin_buckets[cu];
                for r in m..m + w {
                    tb.push(r);
                }
                thin[cu] += w;
                m += w;
            } else if p >= pos && p < end {
                if pos < p {
                    self.strips.push(Strip {
                        from: pos,
                        to: 0,
                        width: p - pos,
                        byte: c,
                    });
                }
                mark = m;
                self.thin_buckets[cu].push(m);
                thin[cu] += 1;
                m += 1;
                if p + 1 < end {
                    self.strips.push(Strip {
                        from: p + 1,
                        to: 0,
                        width: end - p - 1,
                        byte: c,
                    });
                }
            } else {
                self.strips.push(Strip {
                    from: pos,
                    to: 0,
                    width: w,
                    byte: c,
                });
            }
            pos = end;
        }
        debug_assert_eq!(pos, n);

        // Assign destination `to` in F-order for each strip and build `image_order`.
        let mut f_base = [0u32; 256];
        let mut acc = 0u32;
        for c in 0..256 {
            f_base[c] = acc;
            acc += counts[c];
        }
        let mut f_cur = f_base;
        let mut byte_strip_cnt = [0u32; 256];
        // Re-walk runs in L-order to set `strip.to` accurately (accounting for thin rows too).
        let mut s_idx = 0usize;
        pos = 0;
        i = 0;
        while i < records.len() {
            let rec = records[i];
            let c = (rec >> 8) as u8;
            let mut w = u32::from(rec & 0xFF);
            i += 1;
            while i < records.len() && (records[i] >> 8) as u8 == c {
                w += u32::from(records[i] & 0xFF);
                i += 1;
            }
            let cu = usize::from(c);
            let end = pos + w;
            if w <= limit {
                f_cur[cu] += w;
            } else if p >= pos && p < end {
                if pos < p {
                    let lw = p - pos;
                    self.strips[s_idx].to = f_cur[cu];
                    f_cur[cu] += lw;
                    byte_strip_cnt[cu] += 1;
                    s_idx += 1;
                }
                f_cur[cu] += 1;
                if p + 1 < end {
                    let rw = end - p - 1;
                    self.strips[s_idx].to = f_cur[cu];
                    f_cur[cu] += rw;
                    byte_strip_cnt[cu] += 1;
                    s_idx += 1;
                }
            } else {
                self.strips[s_idx].to = f_cur[cu];
                f_cur[cu] += w;
                byte_strip_cnt[cu] += 1;
                s_idx += 1;
            }
            pos = end;
        }
        debug_assert_eq!(s_idx, self.strips.len());

        let ns = self.strips.len();
        self.image_order.clear();
        self.image_order.resize(ns, 0);
        let mut b_off = [0usize; 256];
        let mut s_acc = 0usize;
        for c in 0..256 {
            b_off[c] = s_acc;
            s_acc += byte_strip_cnt[c] as usize;
        }
        for (idx, s) in self.strips.iter().enumerate() {
            let cu = usize::from(s.byte);
            let dst = b_off[cu];
            b_off[cu] += 1;
            self.image_order[dst] = idx as u32;
        }

        // Build interval exchange nodes on side 0 (domain) and side 1 (image).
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
        push_node(self, 0, 0); // sentinel 0
        let mut widest = 0u32;
        for si in 0..ns {
            let s = self.strips[si];
            push_node(self, s.width, literal(s.byte));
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
        let mut x = 0u32;
        for si in 0..ns {
            let s = self.strips[si];
            if x < s.from {
                let gw = s.from - x;
                widest = widest.max(gw);
                let id = push_node(self, gw, 0);
                append_to(&mut self.prev0, &mut self.next0, &mut order[0], id);
                append_to(&mut self.prev1, &mut self.next1, &mut terminals[1], id);
            }
            let sid = si as u32 + 1;
            append_to(&mut self.prev0, &mut self.next0, &mut order[0], sid);
            x = s.from + s.width;
        }
        if x < n {
            let gw = n - x;
            widest = widest.max(gw);
            let id = push_node(self, gw, 0);
            append_to(&mut self.prev0, &mut self.next0, &mut order[0], id);
            append_to(&mut self.prev1, &mut self.next1, &mut terminals[1], id);
        }

        x = 0;
        for oi in 0..ns {
            let idx = self.image_order[oi] as usize;
            let s = self.strips[idx];
            if x < s.to {
                let gw = s.to - x;
                widest = widest.max(gw);
                let id = push_node(self, gw, 0);
                append_to(&mut self.prev1, &mut self.next1, &mut order[1], id);
                append_to(&mut self.prev0, &mut self.next0, &mut terminals[0], id);
            }
            let sid = idx as u32 + 1;
            append_to(&mut self.prev1, &mut self.next1, &mut order[1], sid);
            x = s.to + s.width;
        }
        if x < n {
            let gw = n - x;
            widest = widest.max(gw);
            let id = push_node(self, gw, 0);
            append_to(&mut self.prev1, &mut self.next1, &mut order[1], id);
            append_to(&mut self.prev0, &mut self.next0, &mut terminals[0], id);
        }

        // Close circular doubly-linked lists on sides 0 and 1.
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

        // Endpoint elimination loop (exact match to `src/open/endpoint.rs`, with spiral contraction).
        let use_spirals = widest > CERTIFIED_WIDTH;
        let mut left = n;
        while left > 0 {
            let x = self.prev0[0];
            let y = self.prev1[0];
            let aw = self.width[x as usize];
            let bw = self.width[y as usize];
            if use_spirals && x != y {
                if aw > bw && self.prev1[y as usize] == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power(self.word[x as usize], q);
                    let word = self.join(head, self.word[y as usize]);
                    self.word[y as usize] = word;
                    self.width[x as usize] = aw - q * bw;
                    left -= q * bw;
                    continue;
                }
                if aw < bw && self.prev0[x as usize] == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.power(self.word[y as usize], q);
                    let word = self.join(self.word[x as usize], tail);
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
            let word = self.join(self.word[x as usize], self.word[y as usize]);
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

        // Assign bottom coordinates along side 1.
        let mut cur = self.next1[0];
        let mut lo = 0u32;
        while cur != 0 {
            self.bottom[cur as usize] = lo;
            lo += self.width[cur as usize];
            cur = self.next1[cur as usize];
        }
        debug_assert_eq!(lo, m);
        (m, mark, thin)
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

    fn export_dag_rules(&self) -> Vec<DagRule> {
        let mut out = Vec::with_capacity(self.rules.len());
        for (idx, r) in self.rules.iter().enumerate() {
            let tag = r[3];
            if tag >> 28 == 0 {
                let len = tag >> 24;
                let id = idx as u32 + 257;
                out.push(DagRule {
                    left: 0,
                    right: 0,
                    len,
                    short_bytes: self.short_payload(id).to_le_bytes(),
                });
            } else {
                out.push(DagRule {
                    left: r[0],
                    right: r[1],
                    len: r[2],
                    short_bytes: [0; INLINE],
                });
            }
        }
        out
    }

    fn wire_forward_edges(
        &self,
        m: u32,
        words: usize,
        cursors: &[usize; 256],
    ) -> (u32, bool, Vec<u32>, Vec<u32>) {
        let bits = if m <= 1 {
            1
        } else {
            32 - (m - 1).leading_zeros()
        };
        let wide = bits >= 32 || (words - 1) > ((u32::MAX >> bits) as usize);
        let mut edges = vec![0u32; m as usize];
        let mut extra = if wide {
            vec![0u32; m as usize]
        } else {
            Vec::new()
        };

        let mut k_global = 0u32;
        for a in 0..256 {
            let ranks = &self.thin_buckets[a];
            let b_start = cursors[a];
            let b_end = if a + 1 < 256 {
                cursors[a + 1]
            } else {
                self.bands.len()
            };
            let mut local = 0usize;
            for band in &self.bands[b_start..b_end] {
                let width = (band.end - k_global) as usize;
                let mut dst = band.dst;
                let code = band.code;
                if wide {
                    for &row in &ranks[local..local + width] {
                        edges[dst as usize] = row;
                        extra[dst as usize] = code;
                        dst += 1;
                    }
                } else {
                    let hi = code << bits;
                    for &row in &ranks[local..local + width] {
                        edges[dst as usize] = hi | row;
                        dst += 1;
                    }
                }
                local += width;
                k_global = band.end;
            }
            debug_assert_eq!(local, ranks.len());
        }
        (bits, wide, edges, extra)
    }

    /// Build exact `Open^1(limit)` with shipped `C0_flat` dictionary (control).
    pub fn build_c0(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        limit: u32,
        capture_dag: bool,
    ) -> OpenPerm {
        let (m, mark, thin) = self.run_elimination(records, n as u32, p, limit);
        self.pairs.fill(0);
        self.contents.fill(0);
        self.bands.clear();

        let mut inline16: Vec<[u8; INLINE]> =
            Vec::with_capacity(if n >= 65_536 { 1536 } else { 256 });
        let mut lens: Vec<u8> = Vec::with_capacity(if n >= 65_536 { 1536 } else { 256 });
        let mut word_dag: Vec<WordDag> = Vec::with_capacity(256);
        for b in 0..=255u8 {
            let mut e = [0u8; INLINE];
            e[0] = b;
            inline16.push(e);
            lens.push(1);
            word_dag.push(WordDag::Literal(b));
        }
        let mut spelling: Vec<u8> = Vec::new();
        let mut band_weights: Vec<u32> = vec![0; 256];
        let mut spelling_writes = 0usize;
        let mut long_words = 0usize;

        let mut cursors = [0usize; 256];
        let mut id = self.next0[0];
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = self.bands.len();
            let end = k + thin[a];
            while k < end {
                let node_w = self.width[id as usize];
                let node_word = self.word[id as usize];
                let w = (end - k).min(node_w - in_node);
                let dst = self.bottom[id as usize] + in_node;
                let code = self.dict_code_c0(
                    node_word,
                    a as u8,
                    &mut inline16,
                    &mut lens,
                    &mut spelling,
                    &mut word_dag,
                    &mut band_weights,
                    &mut spelling_writes,
                    &mut long_words,
                );
                band_weights[code as usize] += w;
                self.bands.push(Band {
                    end: k + w,
                    dst,
                    code,
                });
                in_node += w;
                k += w;
                if in_node == node_w {
                    id = self.next0[id as usize];
                    in_node = 0;
                }
            }
        }
        debug_assert_eq!(id, 0);

        let (bits, wide, edges, extra) = self.wire_forward_edges(m, lens.len(), &cursors);
        let dag_rules = if capture_dag {
            self.export_dag_rules()
        } else {
            Vec::new()
        };
        let peak_scratch = self.scratch_bytes(false);
        OpenPerm {
            n,
            m,
            mark,
            bits,
            wide,
            edges,
            extra,
            inline16,
            lens,
            spelling,
            band_weights,
            dag_rules,
            word_dag,
            peak_scratch_bytes: peak_scratch,
            spelling_writes_bytes: spelling_writes,
            dag_subspan_hits: 0,
            dag_long_words: long_words,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn dict_code_c0(
        &mut self,
        handle: u32,
        byte: u8,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
        word_dag: &mut Vec<WordDag>,
        band_weights: &mut Vec<u32>,
        spelling_writes: &mut usize,
        long_words: &mut usize,
    ) -> u32 {
        if handle == 0 {
            return u32::from(byte);
        }
        let id = handle & ID_MASK;
        let key = (id << 8) | u32::from(byte);
        let slot = 2 * (key.wrapping_mul(0x9E37_79B9) >> 22) as usize;
        if self.pairs[slot] == key {
            return self.pairs[slot + 1];
        }
        let height = (handle >> ID_BITS) as usize;
        let start = spelling.len();
        let memoized = height >= INLINE && self.rules[(id - 257) as usize][3] != u32::MAX;
        let (entry, len) = if height < INLINE {
            let mut bytes = self.short_payload(id).to_le_bytes();
            bytes[height] = byte;
            (bytes, (height + 1) as u8)
        } else {
            let s32 = spelling.len() as u32;
            self.append_c0(id, spelling, spelling_writes);
            spelling.push(byte);
            *spelling_writes += 1;
            (long_slot(s32, spelling.len() as u32), LONG)
        };
        let bytes = if len == LONG {
            &spelling[start..]
        } else {
            &entry[..usize::from(len)]
        };
        let index = spelling_hash(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && lens[old] == len
            && if len == LONG {
                long_word(&inline16[old], spelling) == bytes
            } else {
                inline16[old] == entry
            };
        let code = if same {
            if len == LONG {
                if memoized {
                    spelling.truncate(start);
                } else {
                    spelling.pop();
                }
            }
            old as u32
        } else {
            let code = lens.len() as u32;
            inline16.push(entry);
            lens.push(len);
            word_dag.push(WordDag::Open1 {
                rule_id: id,
                trail: byte,
            });
            band_weights.push(0);
            if len == LONG {
                *long_words += 1;
            }
            self.contents[index] = code;
            code
        };
        self.pairs[slot] = key;
        self.pairs[slot + 1] = code;
        code
    }

    /// Build exact `Open^1(limit)` with **online zero-search `DagSubspan` (`P1_dag`)**:
    /// collects bands, resolves short (`<= 16 B`) words immediately, then materializes long
    /// excursion bands in descending `rule_id` (topological parent-before-child) order so every
    /// right-spine `(R, b)` and interior left-child `(L, first(R))` descendant reuses its
    /// ancestor's contiguous slice in `spelling` with zero string search and zero redundant copies!
    pub fn build_dag_online(&mut self, records: &[u16], n: usize, p: u32, limit: u32) -> OpenPerm {
        let (m, mark, thin) = self.run_elimination(records, n as u32, p, limit);
        self.pairs.fill(0);
        self.contents.fill(0);
        self.pending_bands.clear();
        self.long_order.clear();
        self.bands.clear();

        let nr = self.rules.len();
        self.rule_sub0.clear();
        self.rule_sub0.resize(nr, (0, u16::MAX));
        self.rule_sub1.clear();
        self.rule_sub1.resize(nr, (0, u16::MAX));

        let mut inline16: Vec<[u8; INLINE]> =
            Vec::with_capacity(if n >= 65_536 { 1536 } else { 256 });
        let mut lens: Vec<u8> = Vec::with_capacity(if n >= 65_536 { 1536 } else { 256 });
        let mut word_dag: Vec<WordDag> = Vec::with_capacity(256);
        for b in 0..=255u8 {
            let mut e = [0u8; INLINE];
            e[0] = b;
            inline16.push(e);
            lens.push(1);
            word_dag.push(WordDag::Literal(b));
        }
        let mut spelling: Vec<u8> = Vec::new();
        let mut band_weights: Vec<u32> = vec![0; 256];
        let mut spelling_writes = 0usize;
        let mut dag_hits = 0usize;
        let mut long_words = 0usize;

        // Pass A: collect all bands; materialize short words inline immediately; queue long bands.
        let mut cursors = [0usize; 256];
        let mut id = self.next0[0];
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = self.bands.len();
            let end = k + thin[a];
            while k < end {
                let node_w = self.width[id as usize];
                let node_word = self.word[id as usize];
                let w = (end - k).min(node_w - in_node);
                let dst = self.bottom[id as usize] + in_node;
                let bidx = self.bands.len();
                let height = (node_word >> ID_BITS) as usize;
                if node_word == 0 {
                    let code = a as u32;
                    band_weights[code as usize] += w;
                    self.bands.push(Band {
                        end: k + w,
                        dst,
                        code,
                    });
                } else if height < INLINE {
                    let code = self.dict_code_c0(
                        node_word,
                        a as u8,
                        &mut inline16,
                        &mut lens,
                        &mut spelling,
                        &mut word_dag,
                        &mut band_weights,
                        &mut spelling_writes,
                        &mut long_words,
                    );
                    band_weights[code as usize] += w;
                    self.bands.push(Band {
                        end: k + w,
                        dst,
                        code,
                    });
                } else {
                    self.bands.push(Band {
                        end: k + w,
                        dst,
                        code: 0,
                    });
                    self.pending_bands
                        .push((bidx as u32, node_word, w, a as u8, 0));
                    self.long_order.push((self.pending_bands.len() - 1) as u32);
                }
                in_node += w;
                k += w;
                if in_node == node_w {
                    id = self.next0[id as usize];
                    in_node = 0;
                }
            }
        }
        debug_assert_eq!(id, 0);

        // Pass B: sort long pending bands by descending rule_id (parents strictly precede children!).
        let pend = &self.pending_bands;
        self.long_order.sort_unstable_by(|&a, &b| {
            (pend[b as usize].1 & ID_MASK).cmp(&(pend[a as usize].1 & ID_MASK))
        });

        for li in 0..self.long_order.len() {
            let pi = self.long_order[li] as usize;
            let (bidx, handle, w, byte, _) = self.pending_bands[pi];
            let rid = handle & ID_MASK;
            let key = (rid << 8) | u32::from(byte);
            let slot = 2 * (key.wrapping_mul(0x9E37_79B9) >> 22) as usize;
            let code = if self.pairs[slot] == key {
                self.pairs[slot + 1]
            } else if let Some((s, e)) = self.lookup_subspan(rid, byte) {
                // ZERO-COPY DAG SUBSPAN HIT! Exact word already lives inside an ancestor span!
                dag_hits += 1;
                let entry = long_slot(s, e);
                let bytes = &spelling[s as usize..e as usize];
                let index = spelling_hash(&entry, LONG, bytes) as usize & (self.contents.len() - 1);
                let old = self.contents[index] as usize;
                let same =
                    old != 0 && lens[old] == LONG && long_word(&inline16[old], &spelling) == bytes;
                let c = if same {
                    old as u32
                } else {
                    let c = lens.len() as u32;
                    inline16.push(entry);
                    lens.push(LONG);
                    word_dag.push(WordDag::Open1 {
                        rule_id: rid,
                        trail: byte,
                    });
                    band_weights.push(0);
                    long_words += 1;
                    self.contents[index] = c;
                    c
                };
                self.pairs[slot] = key;
                self.pairs[slot + 1] = c;
                c
            } else {
                let start_before = spelling.len();
                let memoized = self.rules[(rid - 257) as usize][3] != u32::MAX;
                let (s, e) =
                    self.append_dag_subspan(rid, byte, &mut spelling, &mut spelling_writes);
                let entry = long_slot(s, e);
                let bytes = &spelling[s as usize..e as usize];
                let index = spelling_hash(&entry, LONG, bytes) as usize & (self.contents.len() - 1);
                let old = self.contents[index] as usize;
                let same =
                    old != 0 && lens[old] == LONG && long_word(&inline16[old], &spelling) == bytes;
                let c = if same {
                    // Only truncate if no fresh rule_sub / memo entry points into [start_before..].
                    if memoized && self.expand_frames.is_empty() {
                        spelling.truncate(start_before);
                    }
                    old as u32
                } else {
                    let c = lens.len() as u32;
                    inline16.push(entry);
                    lens.push(LONG);
                    word_dag.push(WordDag::Open1 {
                        rule_id: rid,
                        trail: byte,
                    });
                    band_weights.push(0);
                    long_words += 1;
                    self.contents[index] = c;
                    c
                };
                self.pairs[slot] = key;
                self.pairs[slot + 1] = c;
                c
            };
            self.bands[bidx as usize].code = code;
            band_weights[code as usize] += w;
        }

        let (bits, wide, edges, extra) = self.wire_forward_edges(m, lens.len(), &cursors);
        let peak_scratch = self.scratch_bytes(true);
        OpenPerm {
            n,
            m,
            mark,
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
            peak_scratch_bytes: peak_scratch,
            spelling_writes_bytes: spelling_writes,
            dag_subspan_hits: dag_hits,
            dag_long_words: long_words,
        }
    }
}

#[inline(always)]
pub fn spelling_hash(entry: &[u8; INLINE], len: u8, bytes: &[u8]) -> u64 {
    let (low, high, middle) = if len == LONG {
        let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
        (part(0), part(bytes.len() - 8), part(bytes.len() / 2 - 4))
    } else {
        let value = u128::from_le_bytes(*entry);
        (value as u64, (value >> 64) as u64, 0)
    };
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}
