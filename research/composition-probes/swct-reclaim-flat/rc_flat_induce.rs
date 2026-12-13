// Appended to `src/open/endpoint.rs` inside the isolated scratch build directory ONLY.
// Provides:
// 1. `Kernel::induced_flat_ref` (exact 512 KiB reference Flat from PR #3072 for `FT` arm)
// 2. `Kernel::induced_rc_flat` (Unique-Ownership Reclaiming-Compacting L2-Resident Flat `RC-Flat`
//    with O(1) LIFO reclamation, zero-alloc in-place live-list compaction, selective LONG-only
//    4 KiB stack dedup, and optional ActionSplit 8B/16B/LONG range-partitioned tables).

pub mod rc_flat_arena;
use rc_flat_arena::{
    flat_atom, long_hash, rc_atom, rc_is_dynamic, rc_pack, Flat, RcFlat, RC_ESC, RC_MAX_SPACE,
};
#[cfg(census)]
use rc_flat_arena::{
    ACT_LONG_TOTAL, ACT_MID15_TOTAL, ACT_PEAK_TABLE_BYTES, ACT_SHORT7_TOTAL, RC_COMPACTIONS,
    RC_FALLBACKS, RC_LONG_BANDS, RC_LONG_DEDUP_HITS, RC_PEAK_LIVE_AFTER_COMPACT, RC_PEAK_STOP,
};

// ============================================================================
// 1. Reference 512 KiB FlatElim (unchanged from PR #3072 for fair FT control)
// ============================================================================

struct RefFlatElim<'a, L: Links> {
    a: &'a mut [u32],
    tape: Flat<'a>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, L: Links> RefFlatElim<'a, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2] = w;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1]
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1] = w;
    }
    #[inline(always)]
    fn bottom(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::BOTTOM]
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * L::STRIDE + L::BOTTOM] = x;
    }

    fn assign_bottom(&mut self, rows: u32) {
        let mut first = L::next(self.a, 0, 1);
        let mut last = L::prev(self.a, 0, 1);
        let (mut lo, mut hi) = (0, rows);
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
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

    fn node(&mut self, width: u32, word: u32) -> u32 {
        let id = self.nodes;
        self.nodes += 1;
        self.set_width(id, width);
        self.set_word(id, word);
        id
    }

    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            L::set_next(self.a, *tail, side, id);
        }
        L::set_prev(self.a, id, side, *tail);
        *tail = id;
    }

    fn close(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            L::set_next(self.a, prev, side, head);
            L::set_prev(self.a, head, side, prev);
            prev = tail;
        }
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let (p, n) = (L::prev(self.a, id, side), L::next(self.a, id, side));
        L::set_next(self.a, p, side, n);
        L::set_prev(self.a, n, side, p);
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let prev = L::prev(self.a, id, side);
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn insert(&mut self, at: u32, id: u32, side: usize) {
        let next = L::next(self.a, at, side);
        L::set_prev(self.a, id, side, at);
        L::set_next(self.a, id, side, next);
        L::set_next(self.a, at, side, id);
        L::set_prev(self.a, next, side, id);
    }

    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.tape.put(acc, base);
            }
            e >>= 1;
            if e == 0 || self.tape.failed {
                break acc;
            }
            base = self.tape.put(base, base);
            if self.tape.failed {
                break 0;
            }
        }
    }

    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
        let (mut left, mut taken) = (*remaining, *steps);
        while left != 0 && !self.tape.failed {
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(self.word(x), q);
                    let word = self.tape.put(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(self.word(y), q);
                    let word = self.tape.put(self.word(x), tail);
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
            let word = self.tape.put(self.word(x), self.word(y));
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
        }
        (*remaining, *steps) = (left, taken);
    }
}

// ============================================================================
// 2. RC-FlatElim: Unique-Ownership LIFO + Zero-Alloc Live-List Compaction
// ============================================================================

struct RcFlatElim<'a, L: Links> {
    a: &'a mut [u32],
    tape: RcFlat<'a>,
    scratch: &'a mut Vec<Band>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, L: Links> RcFlatElim<'a, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 2] = w;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1]
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u32) {
        self.a[id as usize * L::STRIDE + L::STRIDE - 1] = w;
    }
    #[inline(always)]
    fn bottom(&self, id: u32) -> u32 {
        self.a[id as usize * L::STRIDE + L::BOTTOM]
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * L::STRIDE + L::BOTTOM] = x;
    }

    fn assign_bottom(&mut self, rows: u32) {
        let mut first = L::next(self.a, 0, 1);
        let mut last = L::prev(self.a, 0, 1);
        let (mut lo, mut hi) = (0, rows);
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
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

    fn node(&mut self, width: u32, word: u32) -> u32 {
        let id = self.nodes;
        self.nodes += 1;
        self.set_width(id, width);
        self.set_word(id, word);
        id
    }

    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        let (head, tail) = list;
        if *tail == 0 {
            *head = id;
        } else {
            L::set_next(self.a, *tail, side, id);
        }
        L::set_prev(self.a, id, side, *tail);
        *tail = id;
    }

    fn close(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            L::set_next(self.a, prev, side, head);
            L::set_prev(self.a, head, side, prev);
            prev = tail;
        }
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let (p, n) = (L::prev(self.a, id, side), L::next(self.a, id, side));
        L::set_next(self.a, p, side, n);
        L::set_prev(self.a, n, side, p);
    }

    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let prev = L::prev(self.a, id, side);
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }

    #[inline(always)]
    fn insert(&mut self, at: u32, id: u32, side: usize) {
        let next = L::next(self.a, at, side);
        L::set_prev(self.a, id, side, at);
        L::set_next(self.a, id, side, next);
        L::set_next(self.a, at, side, id);
        L::set_prev(self.a, next, side, id);
    }

    /// Strictly in-place live-list compaction using `self.scratch` (the empty `bands` Vec).
    /// Walks all live nodes on side 0 (identical to side 1) plus up to two temporary spiral roots,
    /// sorts by ascending tape offset `p`, and slides every live slice downward so `dst <= old_p`.
    #[cold]
    #[inline(never)]
    fn compact(&mut self, extra: &mut [u32; 2]) {
        #[cfg(census)]
        RC_COMPACTIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        self.scratch.clear();
        let mut id = L::next(self.a, 0, 0);
        while id != 0 {
            let h = self.word(id);
            if rc_is_dynamic(h) {
                let p = (h & rc_flat_arena::RC_OFF_MASK) as u64;
                self.scratch.push(Band((p << 32) | u64::from(id)));
            }
            id = L::next(self.a, id, 0);
        }
        for (k, &h) in extra.iter().enumerate() {
            if rc_is_dynamic(h) {
                let p = (h & rc_flat_arena::RC_OFF_MASK) as u64;
                let tag = u32::MAX - k as u32;
                self.scratch.push(Band((p << 32) | u64::from(tag)));
            }
        }
        self.scratch.sort_unstable_by_key(|b| b.0);
        let mut write_pos = 256usize;
        for i in 0..self.scratch.len() {
            let raw = self.scratch[i].0;
            let tag = raw as u32;
            let h = if tag == u32::MAX {
                extra[0]
            } else if tag == u32::MAX - 1 {
                extra[1]
            } else {
                self.word(tag)
            };
            let (old_p, len) = self.tape.get(h);
            let prefix = if len >= RC_ESC { 4 } else { 0 };
            let dst = write_pos + prefix;
            debug_assert!(dst <= old_p, "compaction overlap: dst={dst} > old_p={old_p}");
            if dst != old_p {
                self.tape.v.copy_within(old_p..old_p + len, dst);
                if prefix != 0 {
                    self.tape.v[dst - 4..dst].copy_from_slice(&(len as u32).to_le_bytes());
                }
            }
            let nh = rc_pack(dst, len);
            if tag == u32::MAX {
                extra[0] = nh;
            } else if tag == u32::MAX - 1 {
                extra[1] = nh;
            } else {
                self.set_word(tag, nh);
            }
            write_pos = dst + len;
        }
        self.tape.stop = write_pos;
        self.scratch.clear();
        #[cfg(census)]
        RC_PEAK_LIVE_AFTER_COMPACT.fetch_max(write_pos, std::sync::atomic::Ordering::Relaxed);
    }

    #[inline(always)]
    fn put_nodes(&mut self, x: u32, y: u32, x_dead: bool, y_dead: bool) -> u32 {
        let wx = self.word(x);
        let wy = self.word(y);
        if let Some(h) = self.tape.try_put(wx, wy, x_dead, y_dead) {
            return h;
        }
        let mut none = [0u32; 2];
        self.compact(&mut none);
        let wx2 = self.word(x);
        let wy2 = self.word(y);
        match self.tape.try_put(wx2, wy2, x_dead, y_dead) {
            Some(h) => h,
            None => {
                self.tape.failed = true;
                0
            }
        }
    }

    /// Compute `word(src_node)^q` with strict unique ownership of temporary roots across compaction.
    fn power(&mut self, src_node: u32, q: u32) -> u32 {
        let mut extra = [0u32; 2]; // extra[0] = acc (owned), extra[1] = base (owned if base_owned)
        let mut base_owned = false;
        let mut e = q;
        loop {
            if e & 1 == 1 {
                let base_h = if base_owned {
                    extra[1]
                } else {
                    self.word(src_node)
                };
                let next_acc = match self.tape.try_put(extra[0], base_h, true, false) {
                    Some(h) => h,
                    None => {
                        self.compact(&mut extra);
                        let b2 = if base_owned {
                            extra[1]
                        } else {
                            self.word(src_node)
                        };
                        match self.tape.try_put(extra[0], b2, true, false) {
                            Some(h) => h,
                            None => {
                                self.tape.failed = true;
                                return 0;
                            }
                        }
                    }
                };
                extra[0] = next_acc;
            }
            e >>= 1;
            if e == 0 || self.tape.failed {
                if base_owned {
                    self.tape.rewind_if_top(extra[1]);
                }
                return extra[0];
            }
            let base_h = if base_owned {
                extra[1]
            } else {
                self.word(src_node)
            };
            // Note: `base_h` appears on BOTH sides, so neither side can be mutated in place
            // before reading both; pass `x_dead = false, y_dead = false`.
            let next_base = match self.tape.try_put(base_h, base_h, false, false) {
                Some(h) => h,
                None => {
                    self.compact(&mut extra);
                    let b2 = if base_owned {
                        extra[1]
                    } else {
                        self.word(src_node)
                    };
                    match self.tape.try_put(b2, b2, false, false) {
                        Some(h) => h,
                        None => {
                            self.tape.failed = true;
                            return 0;
                        }
                    }
                }
            };
            extra[1] = next_base;
            base_owned = true;
        }
    }

    fn put_with_temp(&mut self, temp: u32, node: u32, temp_first: bool) -> u32 {
        let mut extra = [temp, 0];
        let nw = self.word(node);
        let first = if temp_first { extra[0] } else { nw };
        let second = if temp_first { nw } else { extra[0] };
        if let Some(h) = self.tape.try_put(first, second, true, true) {
            return h;
        }
        self.compact(&mut extra);
        let nw2 = self.word(node);
        let f2 = if temp_first { extra[0] } else { nw2 };
        let s2 = if temp_first { nw2 } else { extra[0] };
        match self.tape.try_put(f2, s2, true, true) {
            Some(h) => h,
            None => {
                self.tape.failed = true;
                0
            }
        }
    }

    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
        let (mut left, mut taken) = (*remaining, *steps);
        while left != 0 && !self.tape.failed {
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    assert!(q * bw < aw && q * bw <= left);
                    let head = self.power(x, q);
                    if self.tape.failed {
                        break;
                    }
                    let word = self.put_with_temp(head, y, true);
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    assert!(q * aw < bw && q * aw <= left);
                    let tail = self.power(y, q);
                    if self.tape.failed {
                        break;
                    }
                    let word = self.put_with_temp(tail, x, false);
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
                let wx = self.word(x);
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                self.tape.rewind_if_top(wx);
                continue;
            }
            let x_dead = aw <= bw;
            let y_dead = aw >= bw;
            let word = self.put_nodes(x, y, x_dead, y_dead);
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
        }
        (*remaining, *steps) = (left, taken);
    }
}

// ============================================================================
// 3. Kernel entry points
// ============================================================================

impl Kernel {
    pub(super) fn arena_words_flat(&self, ns: usize, m: usize) -> usize {
        let stride = if self.wide(ns) {
            Wide::STRIDE
        } else {
            Narrow::STRIDE
        };
        (4 * ns + stride * Self::nodes_most(ns)).max(m)
    }

    pub(super) fn induced_flat_ref(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_flat_ref_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_flat_ref_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    fn induced_flat_ref_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> Option<([usize; 256], usize)> {
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = RefFlatElim::<L> {
            a: arena,
            tape: Flat::create(spelling),
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let node_word = e.word(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                let code = e.tape.seal(node_word, a as u8, inline16, lens);
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(e.a, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        Some((cursors, e.tape.stop))
    }

    /// RC-Flat entry point:
    /// - `cap`: tape ceiling (`<= 128 KiB`, default `128 KiB`)
    /// - `action_split`: if `true`, populates `self.action_table` (8B `short7` / 16B `mid15` / 8B
    ///   `longs` with `4 KiB` stack `LONG`-only dedup) and remaps `bands` in one pass; if `false`,
    ///   populates `inline16` + `lens` with `4 KiB` stack `LONG`-only dedup.
    pub(super) fn induced_rc_flat(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        cap: usize,
        action_split: bool,
    ) -> Option<([usize; 256], usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_rc_flat_with::<Wide>(ns, n, thin, stats, most, cap, action_split)
        } else {
            self.induced_rc_flat_with::<Narrow>(ns, n, thin, stats, most, cap, action_split)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn induced_rc_flat_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        cap: usize,
        action_split: bool,
    ) -> Option<([usize; 256], usize)> {
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            action_table,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = RcFlatElim::<L> {
            a: arena,
            tape: RcFlat::create(spelling, cap.min(RC_MAX_SPACE)),
            scratch: bands,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, rc_atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed {
            #[cfg(census)]
            RC_FALLBACKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        let final_stop = e.tape.stop;
        #[cfg(census)]
        RC_PEAK_STOP.fetch_max(final_stop, std::sync::atomic::Ordering::Relaxed);

        e.assign_bottom(stats.retained as u32);
        let RcFlatElim {
            a: arena_ref,
            tape,
            scratch: bands_out,
            ..
        } = e;
        bands_out.clear();

        let mut cursors = [0; 256];
        let mut long_ht = [u32::MAX; 1024]; // 4 KiB L1-hot stack HT for LONG-only dedup!

        if action_split {
            action_table.clear();
            action_table.active = true;
            if n >= 65_536 {
                action_table.short7.reserve(1024);
                action_table.mid15.reserve(256);
                action_table.longs.reserve(512);
            }
            let mut id = L::next(arena_ref, 0, 0);
            let mut in_node = 0u32;
            let mut k = 0u32;
            for a in 0..256 {
                cursors[a] = bands_out.len();
                let end = k + thin[a];
                let byte = a as u8;
                while k < end {
                    let node_width = arena_ref[id as usize * L::STRIDE + L::STRIDE - 2];
                    let node_word = arena_ref[id as usize * L::STRIDE + L::STRIDE - 1];
                    let width = (end - k).min(node_width - in_node);
                    assert!(width > 0);
                    let dst = arena_ref[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                    let code = if node_word == 0 {
                        u32::from(byte)
                    } else {
                        let (p, wn) = tape.get(node_word);
                        if wn <= 6 {
                            // Total len 2..=7 -> 8-byte short7 slot `[b0..b6, len]`
                            let mut arr = [0u8; 8];
                            arr[..wn].copy_from_slice(&tape.v[p..p + wn]);
                            arr[wn] = byte;
                            arr[7] = (wn + 1) as u8;
                            let idx = action_table.short7.len() as u32;
                            action_table.short7.push(arr);
                            (1u32 << 22) | idx
                        } else if wn <= 14 {
                            // Total len 8..=15 -> 16-byte mid15 slot `[b0..b14, len]`
                            let mut arr: [u8; 16] = tape.v[p..p + 16].try_into().unwrap();
                            arr[wn] = byte;
                            arr[15] = (wn + 1) as u8;
                            let idx = action_table.mid15.len() as u32;
                            action_table.mid15.push(arr);
                            (2u32 << 22) | idx
                        } else {
                            // Total len >= 16 -> LONG with 4 KiB stack dedup!
                            #[cfg(census)]
                            RC_LONG_BANDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let bytes = &tape.v[p..p + wn];
                            let h = long_hash(bytes, byte);
                            let old = long_ht[h];
                            let idx = if old != u32::MAX {
                                let [w0, old_len] = action_table.longs[old as usize];
                                let old_extra = (w0 >> 24) as u8;
                                let old_start = (w0 & 0x00FF_FFFF) as usize;
                                if old_extra == byte
                                    && old_len as usize == wn
                                    && &tape.v[old_start..old_start + wn] == bytes
                                {
                                    #[cfg(census)]
                                    RC_LONG_DEDUP_HITS
                                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                    old
                                } else {
                                    let ni = action_table.longs.len() as u32;
                                    action_table
                                        .longs
                                        .push([(p as u32) | (u32::from(byte) << 24), wn as u32]);
                                    long_ht[h] = ni;
                                    ni
                                }
                            } else {
                                let ni = action_table.longs.len() as u32;
                                action_table
                                    .longs
                                    .push([(p as u32) | (u32::from(byte) << 24), wn as u32]);
                                long_ht[h] = ni;
                                ni
                            };
                            (3u32 << 22) | idx
                        }
                    };
                    bands_out.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = L::next(arena_ref, id, 0);
                        in_node = 0;
                    }
                }
            }
            assert_eq!(id, 0);
            // Single O(bands) pass (~3 us) assigning contiguous range-partitioned codes:
            // [0..256) literals, [256..mid) short7, [mid..long) mid15, [long..total) longs
            let base_short = 256u32;
            let base_mid = base_short + action_table.short7.len() as u32;
            let base_long = base_mid + action_table.mid15.len() as u32;
            for b in bands_out.iter_mut() {
                let raw_code = b.code();
                let tag = raw_code >> 22;
                if tag != 0 {
                    let idx = raw_code & 0x3F_FFFF;
                    let mapped = match tag {
                        1 => base_short + idx,
                        2 => base_mid + idx,
                        _ => base_long + idx,
                    };
                    *b = Band::new(b.end(), b.dst(), mapped);
                }
            }
            #[cfg(census)]
            {
                ACT_SHORT7_TOTAL
                    .fetch_add(action_table.short7.len(), std::sync::atomic::Ordering::Relaxed);
                ACT_MID15_TOTAL
                    .fetch_add(action_table.mid15.len(), std::sync::atomic::Ordering::Relaxed);
                ACT_LONG_TOTAL
                    .fetch_add(action_table.longs.len(), std::sync::atomic::Ordering::Relaxed);
                ACT_PEAK_TABLE_BYTES.fetch_max(
                    action_table.live_bytes(),
                    std::sync::atomic::Ordering::Relaxed,
                );
            }
            // Keep `lens.len()` accurate for `bits` / `fits` checks without touching `inline16`!
            lens.clear();
            return Some((cursors, final_stop));
        }

        // Non-ActionSplit RC-Flat path (populates standard `inline16` + `lens` with LONG-only dedup)
        action_table.active = false;
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut id = L::next(arena_ref, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = bands_out.len();
            let end = k + thin[a];
            let byte = a as u8;
            while k < end {
                let node_width = arena_ref[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = arena_ref[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = arena_ref[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let code = if node_word == 0 {
                    u32::from(byte)
                } else {
                    let (p, wn) = tape.get(node_word);
                    if wn < INLINE {
                        let mut arr: [u8; INLINE] = tape.v[p..p + INLINE].try_into().unwrap();
                        arr[wn] = byte;
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push((wn + 1) as u8);
                        code
                    } else {
                        #[cfg(census)]
                        RC_LONG_BANDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let bytes = &tape.v[p..p + wn];
                        let h = long_hash(bytes, byte);
                        let old = long_ht[h];
                        if old != u32::MAX {
                            let old_slot = &inline16[old as usize];
                            if old_slot[8] == byte && super::long_word(old_slot, tape.v) == bytes {
                                #[cfg(census)]
                                RC_LONG_DEDUP_HITS
                                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                old
                            } else {
                                let code = lens.len() as u32;
                                let mut arr = super::long_slot(p as u32, (p + wn) as u32);
                                arr[8] = byte;
                                inline16.push(arr);
                                lens.push(LONG);
                                long_ht[h] = code;
                                code
                            }
                        } else {
                            let code = lens.len() as u32;
                            let mut arr = super::long_slot(p as u32, (p + wn) as u32);
                            arr[8] = byte;
                            inline16.push(arr);
                            lens.push(LONG);
                            long_ht[h] = code;
                            code
                        }
                    }
                };
                bands_out.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(arena_ref, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        Some((cursors, final_stop))
    }
}
