// Appended to `src/open/endpoint.rs` inside the scratch build directory ONLY.
// Provides compile-time specialized Flat & Linear-Ownership In-Place Flat elimination:
//   FLAT_MODE = 0: Stock endpoint.rs (unused here)
//   FLAT_MODE = 1: Naive Flat (512 KiB append-only tape, no dedup, reference baseline)
//   FLAT_MODE = 2: IPF_Bare (linear-ownership in-place tail-extension + dead-tail reclamation, no dedup)
//   FLAT_MODE = 3: IPF_LongComp (IPF into scratch + 4 KiB L1d generation-tagged LONG-only dedup -> compact L2 spelling, FLAT_LONG=false)
//   FLAT_MODE = 4: IPF_ActionShare (IPF into scratch + 4 KiB L1d LONG prefix sharing across terminal bytes c -> ultra-compact spelling, FLAT_LONG=true)

pub(super) const FLAT_SPACE: usize = 1 << 19; // 512 KiB ceiling (same as reference Flat)
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;
const LONG_CACHE_SLOTS: usize = 1024; // 4 KiB L1d-resident generation-tagged table

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

pub(super) struct FlatState {
    pub(super) scratch: Vec<u8>,
    pub(super) long_cache: Vec<u32>,
    pub(super) long_gen: u32,
}

impl Default for FlatState {
    fn default() -> Self {
        Self {
            scratch: Vec::new(),
            long_cache: Vec::new(),
            long_gen: 0,
        }
    }
}

impl FlatState {
    #[inline]
    fn begin_long_cache(&mut self) -> (&mut [u32], u32) {
        if self.long_cache.len() != LONG_CACHE_SLOTS {
            self.long_cache.resize(LONG_CACHE_SLOTS, 0);
            self.long_gen = 0;
        }
        self.long_gen += 1;
        if self.long_gen >= 0xFFFF {
            self.long_cache.fill(0);
            self.long_gen = 1;
        }
        (&mut self.long_cache, self.long_gen << 16)
    }

    pub(super) fn capacity_bytes(&self) -> usize {
        self.scratch.capacity() + self.long_cache.capacity() * std::mem::size_of::<u32>()
    }
}

struct IpFlat<'a, const INPLACE: bool> {
    v: &'a mut Vec<u8>,
    stop: usize,
    peak_stop: usize,
    failed: bool,
    tail_extends: usize,
    tail_reclaims: usize,
    bytes_saved: usize,
}

impl<'a, const INPLACE: bool> IpFlat<'a, INPLACE> {
    fn create(v: &'a mut Vec<u8>, fixed_full: bool) -> Self {
        let init_len = if fixed_full {
            FLAT_SPACE + 32
        } else {
            (64 * 1024 + 32).max(v.len())
        };
        if v.len() < init_len {
            let was_empty = v.len() < 256;
            v.resize(init_len, 0);
            if was_empty {
                for (x, b) in v[..256].iter_mut().enumerate() {
                    *b = x as u8;
                }
            }
        }
        Self {
            v,
            stop: 256,
            peak_stop: 256,
            failed: false,
            tail_extends: 0,
            tail_reclaims: 0,
            bytes_saved: 0,
        }
    }

    #[inline(always)]
    fn ensure_cap(&mut self, need: usize) -> bool {
        if need > FLAT_SPACE {
            self.failed = true;
            return false;
        }
        let target = need + 32;
        if target > self.v.len() {
            let new_len = (self.v.len() * 2).max(target).min(FLAT_SPACE + 32);
            self.v.resize(new_len, 0);
        }
        true
    }

    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= FLAT_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }

    #[inline(always)]
    fn reclaim_if_tail(&mut self, x: u32) {
        if !INPLACE || x == 0 {
            return;
        }
        let (a, m) = self.get(x);
        if a >= 256 && a + m == self.stop {
            let prefix = if m >= FLAT_ESC { 4 } else { 0 };
            self.stop = a - prefix;
            self.tail_reclaims += 1;
            self.bytes_saved += m + prefix;
        }
    }

    /// Standard append keeping both operands alive (used by `power()` and naive Flat).
    #[inline(always)]
    fn put_keep(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        self.append_new(a, m, b, n)
    }

    /// Linear-ownership append when left operand `x` is uniquely owned and immediately overwritten (`aw <= bw`).
    #[inline(always)]
    fn put_consume_left(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        if INPLACE && a >= 256 && a + m == self.stop {
            let len = m + n;
            let crosses_esc = m < FLAT_ESC && len >= FLAT_ESC;
            if !crosses_esc {
                let new_stop = self.stop + n;
                if !self.ensure_cap(new_stop) {
                    return 0;
                }
                if n <= INLINE {
                    let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
                    self.v[a + m..a + m + INLINE].copy_from_slice(&w);
                } else {
                    self.v.copy_within(b..b + n, a + m);
                }
                if m >= FLAT_ESC {
                    self.v[a - 4..a].copy_from_slice(&(len as u32).to_le_bytes());
                }
                self.stop = new_stop;
                if new_stop > self.peak_stop {
                    self.peak_stop = new_stop;
                }
                self.tail_extends += 1;
                self.bytes_saved += m;
                return ((len.min(FLAT_ESC) as u32) << 19) | (a as u32);
            }
        }
        self.append_new(a, m, b, n)
    }

    /// Linear-ownership prepend when right operand `y` is uniquely owned and immediately overwritten (`aw > bw`).
    #[inline(always)]
    fn put_consume_right(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        if INPLACE && b >= 256 && b + n == self.stop {
            let len = m + n;
            let crosses_esc = n < FLAT_ESC && len >= FLAT_ESC;
            if !crosses_esc {
                let new_stop = self.stop + m;
                if !self.ensure_cap(new_stop) {
                    return 0;
                }
                // `x != y` and `b + n == stop`, so `a + m <= b` (strictly disjoint!).
                if m <= INLINE && n <= INLINE {
                    let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
                    let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
                    self.v[b..b + INLINE].copy_from_slice(&u);
                    self.v[b + m..b + m + INLINE].copy_from_slice(&w);
                } else {
                    self.v.copy_within(b..b + n, b + m);
                    self.v.copy_within(a..a + m, b);
                }
                if n >= FLAT_ESC {
                    self.v[b - 4..b].copy_from_slice(&(len as u32).to_le_bytes());
                }
                self.stop = new_stop;
                if new_stop > self.peak_stop {
                    self.peak_stop = new_stop;
                }
                self.tail_reclaims += 1;
                self.bytes_saved += n;
                return ((len.min(FLAT_ESC) as u32) << 19) | (b as u32);
            }
        }
        self.append_new(a, m, b, n)
    }

    #[inline(always)]
    fn append_new(&mut self, a: usize, m: usize, b: usize, n: usize) -> u32 {
        let len = m + n;
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if !self.ensure_cap(stop) {
            return 0;
        }
        let p = self.stop + prefix;
        self.stop = stop;
        if stop > self.peak_stop {
            self.peak_stop = stop;
        }
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if m <= INLINE && n <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + m, p);
            self.v.copy_within(b..b + n, p + m);
        }
        ((len.min(FLAT_ESC) as u32) << 19) | (p as u32)
    }

    #[inline(always)]
    fn seal_direct(
        &self,
        x: u32,
        c: u8,
        slots: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
    ) -> u32 {
        let (p, n) = self.get(x);
        if n == 0 {
            return u32::from(c);
        }
        let code = lens.len();
        if n < INLINE {
            let mut arr: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            arr[n] = c;
            slots.push(arr);
            lens.push((n + 1) as u8);
        } else {
            let mut arr = super::long_slot(p as u32, (p + n) as u32);
            arr[8] = c;
            slots.push(arr);
            lens.push(LONG);
        }
        code as u32
    }
}

#[inline(always)]
fn long_hash_bytes(w: &[u8], extra_c: Option<u8>) -> usize {
    let n = w.len();
    let lo = u64::from_le_bytes(w[0..8].try_into().unwrap());
    let hi = u64::from_le_bytes(w[n - 8..n].try_into().unwrap());
    let mid = u64::from_le_bytes(w[n / 2 - 4..n / 2 + 4].try_into().unwrap());
    let tail = match extra_c {
        Some(c) => ((n as u64) << 8) | u64::from(c),
        None => n as u64,
    };
    let h = lo.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ hi.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ tail.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h ^ (h >> 30)) as usize) & (LONG_CACHE_SLOTS - 1)
}

struct IpFlatElim<'a, 'b, L: Links, const INPLACE: bool> {
    a: &'a mut [u32],
    tape: IpFlat<'b, INPLACE>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, 'b, L: Links, const INPLACE: bool> IpFlatElim<'a, 'b, L, INPLACE> {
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
                acc = self.tape.put_keep(acc, base);
            }
            e >>= 1;
            if e == 0 || self.tape.failed {
                break acc;
            }
            base = self.tape.put_keep(base, base);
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
                    let word = self.tape.put_keep(head, self.word(y));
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
                    let word = self.tape.put_keep(self.word(x), tail);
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
                self.tape.reclaim_if_tail(wx);
                self.pop_tail(x, 0);
                self.pop_tail(x, 1);
                continue;
            }
            let wx = self.word(x);
            let wy = self.word(y);
            if aw <= bw {
                let word = self.tape.put_consume_left(wx, wy);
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
                let word = self.tape.put_consume_right(wx, wy);
                self.pop_tail(y, 1);
                self.insert(x, y, 1);
                self.set_word(y, word);
                self.set_width(x, aw - w);
            }
        }
        (*remaining, *steps) = (left, taken);
    }
}

impl Kernel {
    pub(super) fn arena_words_ipf(&self, ns: usize, m: usize) -> usize {
        let stride = if self.wide(ns) {
            Wide::STRIDE
        } else {
            Narrow::STRIDE
        };
        (4 * ns + stride * Self::nodes_most(ns)).max(m)
    }

    pub(super) fn induced_ipf<const MODE: u8>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize)> {
        let most = Self::nodes_most(ns);
        match (self.wide(ns), MODE) {
            (true, 1) => self.induced_ipf_with::<Wide, 1, false, false>(ns, n, thin, stats, most),
            (false, 1) => self.induced_ipf_with::<Narrow, 1, false, false>(ns, n, thin, stats, most),
            (true, 2) => self.induced_ipf_with::<Wide, 2, true, false>(ns, n, thin, stats, most),
            (false, 2) => self.induced_ipf_with::<Narrow, 2, true, false>(ns, n, thin, stats, most),
            (true, 3) => self.induced_ipf_with::<Wide, 3, true, true>(ns, n, thin, stats, most),
            (false, 3) => self.induced_ipf_with::<Narrow, 3, true, true>(ns, n, thin, stats, most),
            (true, _) => self.induced_ipf_with::<Wide, 4, true, true>(ns, n, thin, stats, most),
            (false, _) => self.induced_ipf_with::<Narrow, 4, true, true>(ns, n, thin, stats, most),
        }
    }

    fn induced_ipf_with<
        L: Links,
        const MODE: u8,
        const INPLACE: bool,
        const COMPACT_LONG: bool,
    >(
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
            flat_state,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);

        let tape_vec: &mut Vec<u8> = if COMPACT_LONG {
            &mut flat_state.scratch
        } else {
            spelling
        };

        let mut e = IpFlatElim::<L, INPLACE> {
            a: arena,
            tape: IpFlat::<INPLACE>::create(tape_vec, MODE == 1),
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
        let tape_stop = e.tape.stop;
        let peak_stop = e.tape.peak_stop;
        let tail_extends = e.tape.tail_extends;
        let tail_reclaims = e.tape.tail_reclaims;
        let bytes_saved = e.tape.bytes_saved;
        e.assign_bottom(stats.retained as u32);
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);

        let mut cursors = [0; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0;
        let mut k = 0;

        let mut long_bands = 0usize;
        let mut long_dedup_hits = 0usize;
        let mut long_action_shares = 0usize;

        if !COMPACT_LONG {
            for a in 0..256 {
                cursors[a] = bands.len();
                let end = k + thin[a];
                while k < end {
                    let node_width = e.width(id);
                    let node_word = e.word(id);
                    let width = (end - k).min(node_width - in_node);
                    assert!(width > 0);
                    let dst = e.bottom(id) + in_node;
                    let code = e.tape.seal_direct(node_word, a as u8, inline16, lens);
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
            #[cfg(diag)]
            super::skeleton_tour::record_ipf_diag(
                tape_stop,
                peak_stop,
                tape_stop,
                tail_extends,
                tail_reclaims,
                bytes_saved,
                0,
                0,
                0,
                lens.len(),
            );
            let _ = (peak_stop, tail_extends, tail_reclaims, bytes_saved, long_bands, long_dedup_hits, long_action_shares);
            return Some((cursors, tape_stop));
        }

        // Release mutable borrow on flat_state.scratch before borrowing flat_state.long_cache
        let e_a = e.a;
        drop(e.tape);
        let scratch = &flat_state.scratch;
        let (cache, gen_tag) = if flat_state.long_cache.len() != LONG_CACHE_SLOTS {
            flat_state.long_cache.resize(LONG_CACHE_SLOTS, 0);
            flat_state.long_gen = 1;
            (&mut flat_state.long_cache[..], 1u32 << 16)
        } else {
            flat_state.long_gen += 1;
            if flat_state.long_gen >= 0xFFFF {
                flat_state.long_cache.fill(0);
                flat_state.long_gen = 1;
            }
            (&mut flat_state.long_cache[..], flat_state.long_gen << 16)
        };

        spelling.clear();
        if n >= 65_536 && spelling.capacity() < 48 * 1024 {
            spelling.reserve_exact(48 * 1024 - spelling.len());
        }

        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            let c = a as u8;
            while k < end {
                let node_width = e_a[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = e_a[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e_a[id as usize * L::STRIDE + L::BOTTOM] + in_node;

                let code = if node_word == 0 {
                    u32::from(c)
                } else {
                    let p = (node_word & FLAT_MASK) as usize;
                    let n_raw = (node_word >> 19) as usize;
                    let wlen = if n_raw >= FLAT_ESC {
                        u32::from_le_bytes(scratch[p - 4..p].try_into().unwrap()) as usize
                    } else {
                        n_raw
                    };
                    if wlen < INLINE {
                        let code = lens.len() as u32;
                        let mut arr: [u8; INLINE] = scratch[p..p + INLINE].try_into().unwrap();
                        arr[wlen] = c;
                        inline16.push(arr);
                        lens.push((wlen + 1) as u8);
                        code
                    } else {
                        long_bands += 1;
                        let wslice = &scratch[p..p + wlen];
                        if MODE == 3 {
                            // IPF_LongComp: deduplicate full (wslice || c) into compact L2 spelling
                            let slot = long_hash_bytes(wslice, Some(c));
                            let entry = cache[slot];
                            let mut found = None;
                            if (entry & 0xFFFF_0000) == gen_tag {
                                let old = (entry & 0xFFFF) as usize;
                                let existing = super::long_word(&inline16[old], spelling);
                                if existing.len() == wlen + 1
                                    && existing[wlen] == c
                                    && &existing[..wlen] == wslice
                                {
                                    found = Some(old as u32);
                                }
                            }
                            if let Some(old_code) = found {
                                long_dedup_hits += 1;
                                old_code
                            } else {
                                let start = spelling.len() as u32;
                                spelling.extend_from_slice(wslice);
                                spelling.push(c);
                                let end_sp = spelling.len() as u32;
                                let code = lens.len() as u32;
                                inline16.push(super::long_slot(start, end_sp));
                                lens.push(LONG);
                                if code <= 0xFFFF {
                                    cache[slot] = gen_tag | code;
                                }
                                code
                            }
                        } else {
                            // MODE == 4: IPF_ActionShare: deduplicate LONG prefix wslice across distinct terminal bytes c!
                            let slot = long_hash_bytes(wslice, None);
                            let entry = cache[slot];
                            let mut matched_span = None;
                            if (entry & 0xFFFF_0000) == gen_tag {
                                let old = (entry & 0xFFFF) as usize;
                                let existing = super::long_word(&inline16[old], spelling);
                                if existing == wslice {
                                    if inline16[old][8] == c {
                                        long_dedup_hits += 1;
                                        matched_span = Some((old as u32, true));
                                    } else {
                                        long_action_shares += 1;
                                        matched_span = Some((old as u32, false));
                                    }
                                }
                            }
                            match matched_span {
                                Some((old_code, true)) => old_code,
                                Some((old_code, false)) => {
                                    let mut arr = inline16[old_code as usize];
                                    arr[8] = c;
                                    let code = lens.len() as u32;
                                    inline16.push(arr);
                                    lens.push(LONG);
                                    code
                                }
                                None => {
                                    let start = spelling.len() as u32;
                                    spelling.extend_from_slice(wslice);
                                    let end_sp = spelling.len() as u32;
                                    let mut arr = super::long_slot(start, end_sp);
                                    arr[8] = c;
                                    let code = lens.len() as u32;
                                    inline16.push(arr);
                                    lens.push(LONG);
                                    if code <= 0xFFFF {
                                        cache[slot] = gen_tag | code;
                                    }
                                    code
                                }
                            }
                        }
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(e_a, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        #[cfg(diag)]
        super::skeleton_tour::record_ipf_diag(
            tape_stop,
            peak_stop,
            spelling.len(),
            tail_extends,
            tail_reclaims,
            bytes_saved,
            long_bands,
            long_dedup_hits,
            long_action_shares,
            lens.len(),
        );
        let _ = (peak_stop, tail_extends, tail_reclaims, bytes_saved, long_bands, long_dedup_hits, long_action_shares);
        Some((cursors, spelling.len()))
    }
}
