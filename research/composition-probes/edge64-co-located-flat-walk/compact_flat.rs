// Unified `u64`-backed `u128` inline-15 + `LONG`-only rule DAG + `LONG`-deduped Flat induction.
// Appended to `src/open/endpoint.rs` inside the scratch build directory ONLY.
// `#![forbid(unsafe_code)]`; zero 512 KiB flat tape, zero 1.75 MiB Fixed64kSoa allocation.

const COMPACT_NODE_U64: usize = 4; // 32 bytes = 1 half-cache-line per node
const COMPACT_RULE_U64: usize = 2; // 16 bytes per LONG/leaf rule
const COMPACT_LONG_TAG: u32 = u32::MAX;
const COMPACT_STEP_ROOM: usize = 8; // <= 3 rules = 6 u64s
const COMPACT_SPIRAL_ROOM: usize = 256; // <= (2*20 + 2)*3 rules = 252 u64s

const LONG_HASH_SLOTS: usize = 4096; // 16 KiB generation-tagged L1d table
const SHORT_HASH_SLOTS: usize = 1024; // 4 KiB generation-tagged L1d table (CF_SD only)

/// Co-located 64-bit transition band descriptor:
/// - `end`: exclusive cumulative retained rank end
/// - `dst`: destination start in `edges64`
/// - `hi`: pre-shifted upper 44 bits of `Edge64` (`bits 20..64`) ready to OR with `next_j`
#[derive(Clone, Copy)]
pub(in crate::open) struct Band64 {
    pub(in crate::open) end: u32,
    pub(in crate::open) dst: u32,
    pub(in crate::open) hi: u64,
}

/// Generation-tagged L1d-hot dictionary state (`20 KiB` persistent per worker; zero per-block memset).
pub(in crate::open) struct CompactDict {
    long_table: Vec<u32>,            // (gen16 << 16) | span_idx16
    long_spans: Vec<(u32, u32, u32)>, // (start, len, code)
    long_gen: u32,
    short_table: Vec<u32>,           // (gen16 << 16) | code16 (CF_SD only)
    short_gen: u32,
}

impl Default for CompactDict {
    fn default() -> Self {
        Self {
            long_table: vec![0; LONG_HASH_SLOTS],
            long_spans: Vec::new(),
            long_gen: 0,
            short_table: vec![0; SHORT_HASH_SLOTS],
            short_gen: 0,
        }
    }
}

impl CompactDict {
    #[inline(always)]
    fn next_block(&mut self, use_short_dedup: bool) {
        self.long_spans.clear();
        self.long_gen += 1;
        if self.long_gen >= (1u32 << 16) {
            self.long_table.fill(0);
            self.long_gen = 1;
        }
        if use_short_dedup {
            self.short_gen += 1;
            if self.short_gen >= (1u32 << 16) {
                self.short_table.fill(0);
                self.short_gen = 1;
            }
        }
    }

    #[inline(always)]
    fn hash_long(bytes: &[u8]) -> usize {
        let len = bytes.len();
        let low = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
        let high = u64::from_le_bytes(bytes[len - 8..len].try_into().unwrap());
        let mid = u64::from_le_bytes(bytes[len / 2 - 4..len / 2 + 4].try_into().unwrap());
        let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ((h ^ (h >> 30)) as usize) & (LONG_HASH_SLOTS - 1)
    }

    #[inline(always)]
    fn hash_short(lo: u64, hi: u64, len: u8) -> usize {
        let h = (lo ^ hi.rotate_left(17) ^ (u64::from(len) << 56))
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ((h ^ (h >> 32)) as usize) & (SHORT_HASH_SLOTS - 1)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CWord {
    tag: u32, // 0 = empty, 1..=15 = inline bytes, COMPACT_LONG_TAG = long rule
    lo: u64,  // inline bytes 0..8, OR (total_len << 32) | rule_id
    hi: u64,  // inline bytes 8..15 (top byte 0), OR 0
}

impl CWord {
    const EMPTY: Self = Self {
        tag: 0,
        lo: 0,
        hi: 0,
    };

    #[inline(always)]
    fn literal(c: u8) -> Self {
        Self {
            tag: 1,
            lo: u64::from(c),
            hi: 0,
        }
    }

    #[inline(always)]
    fn as_u128(self) -> u128 {
        u128::from(self.lo) | (u128::from(self.hi) << 64)
    }
}

struct CompactElim<'a> {
    a: &'a mut [u64],
    base: usize,
    top: usize,
    nodes: u32,
    short_joins: usize,
}

#[cold]
#[inline(never)]
fn grow_u64(v: &mut Vec<u64>, need: usize) {
    v.resize(need.max(2 * v.len()), 0);
}

impl CompactElim<'_> {
    #[inline(always)]
    fn prev(&self, id: u32, side: usize) -> u32 {
        let w = self.a[id as usize * COMPACT_NODE_U64];
        ((w >> (side * 32)) & 0xFFFF) as u32
    }
    #[inline(always)]
    fn next(&self, id: u32, side: usize) -> u32 {
        let w = self.a[id as usize * COMPACT_NODE_U64];
        ((w >> (side * 32 + 16)) & 0xFFFF) as u32
    }
    #[inline(always)]
    fn set_prev(&mut self, id: u32, side: usize, to: u32) {
        let shift = side * 32;
        let w = &mut self.a[id as usize * COMPACT_NODE_U64];
        *w = (*w & !(0xFFFFu64 << shift)) | (u64::from(to) << shift);
    }
    #[inline(always)]
    fn set_next(&mut self, id: u32, side: usize, to: u32) {
        let shift = side * 32 + 16;
        let w = &mut self.a[id as usize * COMPACT_NODE_U64];
        *w = (*w & !(0xFFFFu64 << shift)) | (u64::from(to) << shift);
    }
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * COMPACT_NODE_U64 + 1] as u32
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, width: u32) {
        let w = &mut self.a[id as usize * COMPACT_NODE_U64 + 1];
        *w = (*w & 0xFFFF_FFFF_0000_0000) | u64::from(width);
    }
    #[inline(always)]
    fn word(&self, id: u32) -> CWord {
        let i = id as usize * COMPACT_NODE_U64;
        CWord {
            tag: (self.a[i + 1] >> 32) as u32,
            lo: self.a[i + 2],
            hi: self.a[i + 3],
        }
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, cw: CWord) {
        let i = id as usize * COMPACT_NODE_U64;
        self.a[i + 1] = (self.a[i + 1] & 0xFFFF_FFFF) | (u64::from(cw.tag) << 32);
        self.a[i + 2] = cw.lo;
        self.a[i + 3] = cw.hi;
    }
    #[inline(always)]
    fn bottom(&self, id: u32) -> u32 {
        (self.a[id as usize * COMPACT_NODE_U64] >> 32) as u32
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, b: u32) {
        let w = &mut self.a[id as usize * COMPACT_NODE_U64];
        *w = (*w & 0xFFFF_FFFF) | (u64::from(b) << 32);
    }

    fn node(&mut self, width: u32, cw: CWord) -> u32 {
        let id = self.nodes;
        self.nodes += 1;
        let i = id as usize * COMPACT_NODE_U64;
        self.a[i] = 0;
        self.a[i + 1] = u64::from(width) | (u64::from(cw.tag) << 32);
        self.a[i + 2] = cw.lo;
        self.a[i + 3] = cw.hi;
        id
    }

    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            self.set_next(*tail, side, id);
        }
        self.set_prev(id, side, *tail);
        *tail = id;
    }

    fn close(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            self.set_next(prev, side, head);
            self.set_prev(head, side, prev);
            prev = tail;
        }
        self.set_next(prev, side, 0);
        self.set_prev(0, side, prev);
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let (p, n) = (self.prev(id, side), self.next(id, side));
        self.set_next(p, side, n);
        self.set_prev(n, side, p);
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let prev = self.prev(id, side);
        self.set_next(prev, side, 0);
        self.set_prev(0, side, prev);
    }

    #[inline(always)]
    fn insert(&mut self, at: u32, id: u32, side: usize) {
        let next = self.next(at, side);
        self.set_prev(id, side, at);
        self.set_next(id, side, next);
        self.set_next(at, side, id);
        self.set_prev(next, side, id);
    }

    fn assign_bottom(&mut self, rows: u32) {
        let mut first = self.next(0, 1);
        let mut last = self.prev(0, 1);
        let (mut lo, mut hi) = (0, rows);
        while first != last {
            let next = self.next(first, 1);
            let prev = self.prev(last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            self.set_bottom(first, lo);
            self.set_bottom(last, hi);
            lo += width;
            if next == last {
                assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.set_bottom(first, lo);
            lo += self.width(first);
        }
        assert_eq!(lo, hi);
    }

    #[inline(always)]
    fn rule_idx(&self, rule_id: u32) -> usize {
        self.base + (rule_id - 257) as usize * COMPACT_RULE_U64
    }

    #[inline(always)]
    fn push_rule(&mut self, w0: u64, w1: u64) -> u32 {
        let id = ((self.top - self.base) / COMPACT_RULE_U64) as u32 + 257;
        self.a[self.top] = w0;
        self.a[self.top + 1] = w1;
        self.top += COMPACT_RULE_U64;
        id
    }

    #[inline(always)]
    fn join(&mut self, left: CWord, right: CWord) -> CWord {
        if left.tag == 0 {
            return right;
        }
        if right.tag == 0 {
            return left;
        }
        if left.tag < 16 && right.tag < 16 && left.tag + right.tag < 16 {
            self.short_joins += 1;
            let combined = left.as_u128() | (right.as_u128() << (8 * left.tag));
            return CWord {
                tag: left.tag + right.tag,
                lo: combined as u64,
                hi: (combined >> 64) as u64,
            };
        }
        self.join_long(left, right)
    }

    #[cold]
    #[inline(never)]
    fn join_long(&mut self, left: CWord, right: CWord) -> CWord {
        let (lid, l_len) = if left.tag == COMPACT_LONG_TAG {
            (left.lo as u32, (left.lo >> 32) as u32)
        } else if left.tag == 1 {
            ((left.lo as u8) as u32 + 1, 1)
        } else {
            let id = self.push_rule(left.lo, left.hi | (u64::from(left.tag) << 56));
            (id, left.tag)
        };
        let (rid, r_len) = if left == right {
            (lid, l_len)
        } else if right.tag == COMPACT_LONG_TAG {
            (right.lo as u32, (right.lo >> 32) as u32)
        } else if right.tag == 1 {
            ((right.lo as u8) as u32 + 1, 1)
        } else {
            let id = self.push_rule(right.lo, right.hi | (u64::from(right.tag) << 56));
            (id, right.tag)
        };
        let total = l_len + r_len;
        let id = self.push_rule(
            u64::from(lid) | (u64::from(rid) << 32),
            u64::from(total) | (u64::from(u32::MAX) << 32),
        );
        CWord {
            tag: COMPACT_LONG_TAG,
            lo: u64::from(id) | (u64::from(total) << 32),
            hi: 0,
        }
    }

    fn power(&mut self, word: CWord, q: u32) -> CWord {
        let (mut acc, mut base, mut e) = (CWord::EMPTY, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.join(acc, base);
            }
            e >>= 1;
            if e == 0 {
                break acc;
            }
            base = self.join(base, base);
        }
    }

    #[inline(never)]
    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) -> bool {
        let (mut left, mut taken) = (*remaining, *steps);
        let room = if SPIRALS {
            COMPACT_SPIRAL_ROOM
        } else {
            COMPACT_STEP_ROOM
        };
        let done = loop {
            if left == 0 {
                break true;
            }
            if self.top + room > self.a.len() {
                break false;
            }
            let (x, y) = (self.prev(0, 0), self.prev(0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && self.prev(y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(self.word(x), q);
                    let word = self.join(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && self.prev(x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(self.word(y), q);
                    let word = self.join(self.word(x), tail);
                    self.set_word(x, word);
                    self.set_width(y, bw - q * aw);
                    left -= q * aw;
                    taken += q as usize;
                    continue;
                }
            }
            let w = aw.min(bw);
            assert!(w > 0 && w <= left);
            left -= w;
            taken += 1;
            if x == y {
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            let word = self.join(self.word(x), self.word(y));
            if aw <= bw {
                self.pop_tail(x, 0);
                self.insert(y, x, 0);
                self.set_word(x, word);
                if aw == bw {
                    self.cut(y, 0);
                    self.pop_tail(y, 1);
                } else {
                    self.set_width(y, bw - w);
                }
            } else {
                self.pop_tail(y, 1);
                self.insert(x, y, 1);
                self.set_word(y, word);
                self.set_width(x, aw - w);
            }
        };
        (*remaining, *steps) = (left, taken);
        done
    }

    fn append(&mut self, rule_id: u32, stack: &mut Vec<u32>, dest: &mut Vec<u8>) {
        stack.clear();
        stack.push(rule_id);
        while let Some(id) = stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let r = self.rule_idx(id);
                let w0 = self.a[r];
                let w1 = self.a[r + 1];
                let top = (w1 >> 56) as u8;
                if top < 0x80 {
                    let mut buf = [0u8; 16];
                    buf[0..8].copy_from_slice(&w0.to_le_bytes());
                    buf[8..16].copy_from_slice(&w1.to_le_bytes());
                    dest.extend_from_slice(&buf[..top as usize]);
                } else {
                    let memo = (w1 >> 32) as u32;
                    let total_len = w1 as u32 as usize;
                    if memo == u32::MAX {
                        let start = dest.len() as u32;
                        self.a[r + 1] =
                            u64::from(total_len as u32) | (u64::from(0x8000_0000 | start) << 32);
                        stack.push((w0 >> 32) as u32);
                        stack.push(w0 as u32);
                    } else {
                        let start = (memo & 0x7FFF_FFFF) as usize;
                        dest.extend_from_within(start..start + total_len);
                    }
                }
            }
        }
    }
}

impl Kernel {
    /// Run `CompactElim` inside `self.edges64` reading strips/image_order from `self.edges[..4*ns]`.
    /// Returns `(nodes, base, top, short_joins)` on success, or `None` if `wide(ns)`.
    fn run_compact_elim(
        &mut self,
        ns: usize,
        n: u32,
        stats: &mut Counts,
    ) -> Option<(u32, usize, usize, usize)> {
        if self.wide(ns) {
            return None;
        }
        let most = Self::nodes_most(ns);
        let init_u64 = (COMPACT_NODE_U64 * most + COMPACT_RULE_U64 * (ns + 64)).max(stats.retained);
        if self.edges64.len() < init_u64 {
            let add = init_u64 - self.edges64.len();
            self.edges64.reserve_exact(add);
            self.edges64.resize(init_u64, 0);
        }
        let strips_raw = &self.edges[..3 * ns];
        let image_order = &self.edges[3 * ns..4 * ns];
        let mut e = CompactElim {
            a: &mut self.edges64,
            base: 0,
            top: 0,
            nodes: 0,
            short_joins: 0,
        };
        e.node(0, CWord::EMPTY);
        let mut widest = 0u32;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, CWord::literal(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0u32;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, CWord::EMPTY);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, CWord::EMPTY);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, CWord::EMPTY);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, CWord::EMPTY);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        e.base = COMPACT_NODE_U64 * e.nodes as usize;
        e.top = e.base;
        let (mut remaining, mut steps) = (n, 0usize);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        while !if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps)
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps)
        } {
            let (base, top, nodes, short_joins) = (e.base, e.top, e.nodes, e.short_joins);
            grow_u64(&mut self.edges64, top + COMPACT_SPIRAL_ROOM);
            e = CompactElim {
                a: &mut self.edges64,
                base,
                top,
                nodes,
                short_joins,
            };
        }
        stats.steps = steps;
        stats.rules = (e.top - e.base) / COMPACT_RULE_U64;
        e.assign_bottom(stats.retained as u32);
        Some((e.nodes, e.base, e.top, e.short_joins))
    }

    /// `CF` / `CF_SD`: Build standard `Band`s + `inline16` + `lens` + compact deduped `LONG` `spelling`
    /// using `CompactElim` (zero 512 KiB tape; optional 1-probe `u128` short dedup).
    pub(super) fn induced_compact_u32<const SHORT_DEDUP: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize, usize)> {
        let (nodes, base, top, short_joins) = self.run_compact_elim(ns, n, stats)?;
        let long_rules = (top - base) / COMPACT_RULE_U64;
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges64,
            inline16,
            lens,
            compact_dict,
            ..
        } = self;
        compact_dict.next_block(SHORT_DEDUP);
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut e = CompactElim {
            a: edges64,
            base,
            top,
            nodes,
            short_joins,
        };
        let mut cursors = [0usize; 256];
        let mut id = e.next(0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let cw = e.word(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                let code = if cw.tag == 0 {
                    a as u32
                } else if cw.tag < 16 {
                    let total_len = (cw.tag + 1) as u8;
                    let mut val = cw.as_u128();
                    val |= u128::from(a as u8) << (8 * cw.tag);
                    let arr = val.to_le_bytes();
                    if SHORT_DEDUP {
                        let lo = val as u64;
                        let hi = (val >> 64) as u64;
                        let idx = CompactDict::hash_short(lo, hi, total_len);
                        let slot = compact_dict.short_table[idx];
                        let g = compact_dict.short_gen;
                        let existing = if (slot >> 16) == g {
                            let old = (slot & 0xFFFF) as usize;
                            if lens[old] == total_len && inline16[old] == arr {
                                Some(old as u32)
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        if let Some(c) = existing {
                            c
                        } else {
                            let c = lens.len() as u32;
                            inline16.push(arr);
                            lens.push(total_len);
                            if c < 65_536 {
                                compact_dict.short_table[idx] = (g << 16) | c;
                            }
                            c
                        }
                    } else {
                        let c = lens.len() as u32;
                        inline16.push(arr);
                        lens.push(total_len);
                        c
                    }
                } else {
                    let rule_id = cw.lo as u32;
                    let r = e.rule_idx(rule_id);
                    let memoized = ((e.a[r + 1] >> 32) as u32) != u32::MAX;
                    let start = spelling.len();
                    e.append(rule_id, &mut endpoint.stack, spelling);
                    spelling.push(a as u8);
                    let end_sp = spelling.len();
                    let bytes = &spelling[start..end_sp];
                    let idx = CompactDict::hash_long(bytes);
                    let slot = compact_dict.long_table[idx];
                    let g = compact_dict.long_gen;
                    let mut found = None;
                    if (slot >> 16) == g {
                        let sidx = (slot & 0xFFFF) as usize;
                        let (os, ol, oc) = compact_dict.long_spans[sidx];
                        if ol as usize == bytes.len()
                            && &spelling[os as usize..(os + ol) as usize] == bytes
                        {
                            found = Some(oc);
                        }
                    }
                    if let Some(oc) = found {
                        if memoized {
                            spelling.truncate(start);
                        } else {
                            spelling.pop();
                        }
                        oc
                    } else {
                        let c = lens.len() as u32;
                        inline16.push(super::long_slot(start as u32, end_sp as u32));
                        lens.push(LONG);
                        let sidx = compact_dict.long_spans.len();
                        compact_dict
                            .long_spans
                            .push((start as u32, (end_sp - start) as u32, c));
                        if sidx < 65_536 {
                            compact_dict.long_table[idx] = (g << 16) | (sidx as u32);
                        }
                        c
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = e.next(id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        Some((cursors, long_rules, short_joins))
    }

    /// `E64_*`: Build `Band64`s + compact `inline6_16` (`6..=16 B` ONLY) + deduped `LONG` `spelling`.
    /// `1..=5 B` words are packed directly into `Band64::hi` (zero dictionary entries, zero dedup!).
    /// `LONG` words pack `(start, wlen)` directly into `Band64::hi` (zero `inline6_16` entries!).
    /// Returns `None` if `wide(ns)` or if `inline6_16` / `spelling` exceeds `Edge64` bit limits.
    pub(super) fn induced_compact_e64(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize, usize)> {
        let (nodes, base, top, short_joins) = self.run_compact_elim(ns, n, stats)?;
        let long_rules = (top - base) / COMPACT_RULE_U64;
        let Kernel {
            endpoint,
            bands64,
            spelling,
            edges64,
            inline16,
            lens,
            compact_dict,
            ..
        } = self;
        compact_dict.next_block(false);
        bands64.clear();
        inline16.clear();
        lens.clear();
        let mut e = CompactElim {
            a: edges64,
            base,
            top,
            nodes,
            short_joins,
        };
        let mut cursors = [0usize; 256];
        let mut id = e.next(0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = bands64.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let cw = e.word(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                let hi = if cw.tag == 0 {
                    // 1-byte literal: tag=1, payload=a at bits 24..32
                    (1u64 << 20) | (u64::from(a as u8) << 24)
                } else if cw.tag <= 4 {
                    // 2..=5-byte direct inline payload in bits 24..64!
                    let total_len = u64::from(cw.tag + 1);
                    let payload = cw.lo | (u64::from(a as u8) << (8 * cw.tag));
                    (total_len << 20) | (payload << 24)
                } else if cw.tag < 16 {
                    // 6..=16-byte medium word: tag=6, bits 24..40 = code, bits 40..48 = total_len
                    let total_len = (cw.tag + 1) as u64;
                    let code = inline16.len();
                    if code >= 65_536 {
                        return None;
                    }
                    let mut val = cw.as_u128();
                    val |= u128::from(a as u8) << (8 * cw.tag);
                    inline16.push(val.to_le_bytes());
                    (6u64 << 20) | ((code as u64) << 24) | (total_len << 40)
                } else {
                    // LONG (>= 17 B): deduplicate into compact `spelling`, pack (start, wlen) directly!
                    let rule_id = cw.lo as u32;
                    let r = e.rule_idx(rule_id);
                    let memoized = ((e.a[r + 1] >> 32) as u32) != u32::MAX;
                    let start = spelling.len();
                    e.append(rule_id, &mut endpoint.stack, spelling);
                    spelling.push(a as u8);
                    let end_sp = spelling.len();
                    let bytes = &spelling[start..end_sp];
                    let idx = CompactDict::hash_long(bytes);
                    let slot = compact_dict.long_table[idx];
                    let g = compact_dict.long_gen;
                    let mut found = None;
                    if (slot >> 16) == g {
                        let sidx = (slot & 0xFFFF) as usize;
                        let (os, ol, _) = compact_dict.long_spans[sidx];
                        if ol as usize == bytes.len()
                            && &spelling[os as usize..(os + ol) as usize] == bytes
                        {
                            found = Some((os, ol));
                        }
                    }
                    let (sp_start, sp_len) = if let Some((os, ol)) = found {
                        if memoized {
                            spelling.truncate(start);
                        } else {
                            spelling.pop();
                        }
                        (os, ol)
                    } else {
                        let sp_start = start as u32;
                        let sp_len = (end_sp - start) as u32;
                        let sidx = compact_dict.long_spans.len();
                        compact_dict.long_spans.push((sp_start, sp_len, 0));
                        if sidx < 65_536 {
                            compact_dict.long_table[idx] = (g << 16) | (sidx as u32);
                        }
                        (sp_start, sp_len)
                    };
                    if sp_start >= (1 << 20) || sp_len >= (1 << 20) {
                        return None;
                    }
                    (7u64 << 20) | (u64::from(sp_start) << 24) | (u64::from(sp_len) << 44)
                };
                bands64.push(Band64 {
                    end: k + width,
                    dst,
                    hi,
                });
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = e.next(id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        Some((cursors, long_rules, short_joins))
    }
}
