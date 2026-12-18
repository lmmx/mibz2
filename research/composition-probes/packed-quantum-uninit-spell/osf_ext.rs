// Appended to `src/open/endpoint/out_scratch_flat.rs` by `stage.py`.
// Unifies `FlatSlice` and `FlatUninit` (`#3485` M2b), `ord_regw_pre` (`#3487`), and
// `SelfDesc16` / `Slot16` dedup (`#3485` M3b / `#3492`) with zero code duplication.

trait OsfTape {
    fn get(&self, x: u32) -> (usize, usize);
    fn put(&mut self, x: u32, y: u32) -> u32;
    fn put_short(&mut self, x: u32, y: u32) -> u32;
    fn failed(&self) -> bool;
    fn bytes(&self, p: usize, n: usize) -> &[u8];
    fn short_array(&self, p: usize) -> [u8; INLINE];
}

impl FlatSlice<'_> {
    #[inline(always)]
    fn put_short_branchless(&mut self, x: u32, y: u32) -> u32 {
        let m = (x >> 19) as usize;
        let n = (y >> 19) as usize;
        let p = self.stop;
        let len = m + n;
        if (m | n) >= INLINE || p + len > self.limit {
            return self.put(x, y);
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
        let v: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
        self.v[p..p + INLINE].copy_from_slice(&u);
        self.v[p + m..p + m + INLINE].copy_from_slice(&v);
        self.stop = p + len;
        if len == 0 {
            0
        } else {
            ((len as u32) << 19) | (p as u32)
        }
    }
}

impl OsfTape for FlatSlice<'_> {
    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        FlatSlice::get(self, x)
    }
    #[inline(always)]
    fn put(&mut self, x: u32, y: u32) -> u32 {
        FlatSlice::put(self, x, y)
    }
    #[inline(always)]
    fn put_short(&mut self, x: u32, y: u32) -> u32 {
        FlatSlice::put_short_branchless(self, x, y)
    }
    #[inline(always)]
    fn failed(&self) -> bool {
        self.failed
    }
    #[inline(always)]
    fn bytes(&self, p: usize, n: usize) -> &[u8] {
        FlatSlice::bytes(self, p, n)
    }
    #[inline(always)]
    fn short_array(&self, p: usize) -> [u8; INLINE] {
        FlatSlice::short_array(self, p)
    }
}

impl OsfTape for super::super::uninit_out::FlatUninit<'_> {
    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        super::super::uninit_out::FlatUninit::get(self, x)
    }
    #[inline(always)]
    fn put(&mut self, x: u32, y: u32) -> u32 {
        super::super::uninit_out::FlatUninit::put(self, x, y)
    }
    #[inline(always)]
    fn put_short(&mut self, x: u32, y: u32) -> u32 {
        super::super::uninit_out::FlatUninit::put_short(self, x, y)
    }
    #[inline(always)]
    fn failed(&self) -> bool {
        self.failed
    }
    #[inline(always)]
    fn bytes(&self, p: usize, n: usize) -> &[u8] {
        super::super::uninit_out::FlatUninit::bytes(self, p, n)
    }
    #[inline(always)]
    fn short_array(&self, p: usize) -> [u8; INLINE] {
        super::super::uninit_out::FlatUninit::short_array(self, p)
    }
}

/// Pre-copy hash of `(prefix || a)` where `prefix.len() >= 15`, bit-identical to `long_hash`.
#[inline(always)]
fn long_hash_plus(prefix: &[u8], a: u8) -> u64 {
    let wlen = prefix.len();
    debug_assert!(wlen >= INLINE - 1);
    let full_len = wlen + 1;
    let low = u64::from_le_bytes(prefix[0..8].try_into().unwrap());
    let tail8 = u64::from_le_bytes(prefix[wlen - 8..wlen].try_into().unwrap());
    let high = (tail8 >> 8) | (u64::from(a) << 56);
    let mid_off = full_len / 2 - 4;
    let middle = u64::from_le_bytes(prefix[mid_off..mid_off + 8].try_into().unwrap());
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (full_len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

fn ordered_lists_narrow(
    raw: &[u32],
    order: &[u32],
    n: u32,
    arena: &mut [u32],
    most: usize,
) -> (u32, u32) {
    let (a, ids) = arena.split_at_mut(4 * most);
    let (mut t, mut prev, mut y, mut start, mut widest) = (0usize, 0u32, 0usize, 0, 0);
    macro_rules! node {
        ($w:expr,$word:expr) => {{
            t += 1;
            let w = $w;
            widest = widest.max(w);
            let here = 4 * t;
            let data = [((t as u32 + 1) << 16) | (t as u32 - 1), 0, w, $word];
            a[here..here + 4].copy_from_slice(&data);
        }};
    }
    macro_rules! bottom {
        ($b:expr) => {{
            let b = $b;
            a[4 * y + 1] = ((b as u32) << 16) | prev;
            prev = y as u32;
            y = b;
        }};
    }
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let s = Strip::unpack(sw);
        if start < s.from {
            node!(s.from - start, 0);
            bottom!(t);
        }
        node!(s.width, flat_atom(s.byte));
        ids[i] = t as u32;
        start = s.from + s.width;
    }
    if start < n {
        node!(n - start, 0);
        bottom!(t);
    }
    let x = t;
    start = 0;
    for &j in order {
        let i = j as usize;
        let s = Strip::unpack(&raw[3 * i..3 * i + 3]);
        if start < s.to {
            node!(s.to - start, 0);
            bottom!(t);
        }
        bottom!(ids[i] as usize);
        start = s.to + s.width;
    }
    if start < n {
        node!(n - start, 0);
        bottom!(t);
    }
    a[4 * y + 1] = prev;
    a[1] |= y as u32;
    a[4 * x] &= 65535;
    let mut first = 1;
    if x < t {
        a[4 * (x + 1)] &= 0xffff_0000;
        a[4 * t] = (a[4 * t] & 65535) | (1 << 16);
        a[4] |= t as u32;
        first = x + 1;
    }
    a[0] = ((first as u32) << 16) | x as u32;
    a[2] = 0;
    a[3] = 0;
    ((t + 1) as u32, widest)
}

struct GenFlatElim<'a, L: Links, T: OsfTape> {
    a: &'a mut [u32],
    tape: T,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<L: Links, T: OsfTape> GenFlatElim<'_, L, T> {
    #[inline(always)]
    fn width(&self, i: u32) -> u32 {
        self.a[i as usize * L::STRIDE + L::STRIDE - 2]
    }
    #[inline(always)]
    fn set_width(&mut self, i: u32, w: u32) {
        self.a[i as usize * L::STRIDE + L::STRIDE - 2] = w;
    }
    #[inline(always)]
    fn word(&self, i: u32) -> u32 {
        self.a[i as usize * L::STRIDE + L::STRIDE - 1]
    }
    #[inline(always)]
    fn set_word(&mut self, i: u32, w: u32) {
        self.a[i as usize * L::STRIDE + L::STRIDE - 1] = w;
    }
    #[inline(always)]
    fn node(&mut self, w: u32, word: u32) -> u32 {
        let i = self.nodes;
        self.nodes += 1;
        let base = i as usize * L::STRIDE;
        for slot in &mut self.a[base..base + L::STRIDE - 2] {
            *slot = 0;
        }
        self.a[base + L::STRIDE - 2] = w;
        self.a[base + L::STRIDE - 1] = word;
        i
    }
    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), i: u32, side: usize) {
        if list.0 == 0 {
            list.0 = i;
        } else {
            L::set_next(self.a, list.1, side, i);
            L::set_prev(self.a, i, side, list.1);
        }
        list.1 = i;
    }
    #[inline(always)]
    fn close(&mut self, side: usize, term: (u32, u32), ord: (u32, u32)) {
        let (first, last) = match (term.0 != 0, ord.0 != 0) {
            (true, true) => {
                L::set_next(self.a, term.1, side, ord.0);
                L::set_prev(self.a, ord.0, side, term.1);
                (term.0, ord.1)
            }
            (true, false) => term,
            (false, true) => ord,
            (false, false) => (0, 0),
        };
        L::set_next(self.a, 0, side, first);
        L::set_prev(self.a, 0, side, last);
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
            if e == 0 || self.tape.failed() {
                break acc;
            }
            base = self.tape.put(base, base);
            if self.tape.failed() {
                break 0;
            }
        }
    }
    #[inline(never)]
    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
        let (mut left, mut taken) = (*remaining, *steps);
        while left != 0 && !self.tape.failed() {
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
        *remaining = left;
        *steps = taken;
    }

    #[inline(always)]
    fn shift_narrow(&mut self, i: u32, at: u32, side: usize) -> u32 {
        let p = Narrow::prev(self.a, i, side);
        let next = Narrow::next(self.a, at, side);
        self.a[4 * i as usize + side] = (next << 16) | at;
        Narrow::set_next(self.a, at, side, i);
        if p != at {
            Narrow::set_prev(self.a, next, side, i);
            p
        } else {
            i
        }
    }

    #[inline(always)]
    fn merge_narrow(&mut self, x: u32, y: u32) -> (u32, u32) {
        let p = Narrow::prev(self.a, x, 0);
        let q = Narrow::prev(self.a, y, 1);
        if x == y {
            return (p, q);
        }
        let ay = self.a[y as usize * 4];
        let b = ay & 65535;
        let d = ay >> 16;
        self.a[x as usize * 4] = ay;
        Narrow::set_next(self.a, b, 0, x);
        if p == y {
            (x, q)
        } else {
            Narrow::set_prev(self.a, d, 0, x);
            (p, q)
        }
    }

    #[inline(never)]
    fn ordered_reduce_regword(&mut self, left: &mut u32, steps: &mut usize) {
        debug_assert_eq!(L::STRIDE, Narrow::STRIDE);
        let mut x = Narrow::prev(self.a, 0, 0);
        let mut y = Narrow::prev(self.a, 0, 1);
        let mut wx = self.width(x);
        let mut wy = self.width(y);
        let mut word_x = self.word(x);
        let mut word_y = self.word(y);
        let mut n = *left;
        let mut s = 0;
        while n != 0 {
            let z = wx.min(wy);
            assert!(z > 0 && z <= n);
            n -= z;
            s += 1;
            let w = if x == y {
                0
            } else {
                self.tape.put_short(word_x, word_y)
            };
            if self.tape.failed() {
                return;
            }
            let m = if wx <= wy { x } else { y };
            self.set_word(m, w);
            self.set_width(m, z);
            if wx < wy {
                let next_x = self.shift_narrow(x, y, 0);
                wy -= wx;
                if next_x == x {
                    word_x = w;
                } else {
                    x = next_x;
                    wx = self.width(x);
                    word_x = self.word(x);
                }
            } else if wx > wy {
                let next_y = self.shift_narrow(y, x, 1);
                wx -= wy;
                if next_y == y {
                    word_y = w;
                } else {
                    y = next_y;
                    wy = self.width(y);
                    word_y = self.word(y);
                }
            } else {
                (x, y) = self.merge_narrow(x, y);
                wx = self.width(x);
                wy = self.width(y);
                word_x = self.word(x);
                word_y = self.word(y);
            }
        }
        Narrow::set_next(self.a, x, 0, 0);
        Narrow::set_next(self.a, y, 1, 0);
        Narrow::set_prev(self.a, 0, 0, x);
        Narrow::set_prev(self.a, 0, 1, y);
        self.set_width(x, wx);
        self.set_width(y, wy);
        *left = n;
        *steps = s;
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
}

impl Kernel {
    pub(in crate::open) fn induced_out_scratch_flat_uninit(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [std::mem::MaybeUninit<u8>],
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_uninit_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_uninit_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }

    fn induced_out_scratch_flat_uninit_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [std::mem::MaybeUninit<u8>],
    ) -> Option<[usize; 256]> {
        let tape = super::super::uninit_out::FlatUninit::create(scratch_out)?;
        self.induced_out_scratch_flat_core::<L, _>(ns, n, thin, stats, most, tape)
    }

    pub(in crate::open) fn induced_out_scratch_flat_init(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_init_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_init_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }

    fn induced_out_scratch_flat_init_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let tape = FlatSlice::create(scratch_out)?;
        self.induced_out_scratch_flat_core::<L, _>(ns, n, thin, stats, most, tape)
    }

    fn induced_out_scratch_flat_core<L: Links, T: OsfTape>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        tape: T,
    ) -> Option<[usize; 256]> {
        let use_ord = crate::probe_cfg::has(crate::probe_cfg::F_ORD_INDUCE);
        let use_selfdesc = crate::probe_cfg::has(crate::probe_cfg::F_SELFDESC);
        let use_short_dedup = use_selfdesc && crate::probe_cfg::has(crate::probe_cfg::F_SLOT_DEDUP);

        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            slot16_ready,
            ..
        } = self;

        let nodes_words = L::STRIDE * most;
        let need_words = if use_ord && L::STRIDE == Narrow::STRIDE {
            4 * ns + nodes_words + ns
        } else {
            4 * ns + nodes_words
        };
        if edges.len() < need_words {
            edges.resize(need_words, 0);
        }
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = GenFlatElim::<L, T> {
            a: arena,
            tape,
            nodes: 0,
            _links: std::marker::PhantomData,
        };

        let widest;
        if use_ord && L::STRIDE == Narrow::STRIDE {
            let (nodes, w) = ordered_lists_narrow(strips_raw, image_order, n, e.a, most);
            e.nodes = nodes;
            widest = w;
            stats.open_nodes = nodes as usize - 1;
        } else {
            e.node(0, 0);
            let mut wmax = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, flat_atom(s.byte));
                wmax = wmax.max(s.width);
            }
            let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
            let mut x = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                if x < s.from {
                    wmax = wmax.max(s.from - x);
                    let id = e.node(s.from - x, 0);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                }
                e.append_to(&mut order[0], i as u32 + 1, 0);
                x = s.from + s.width;
            }
            if x < n {
                wmax = wmax.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            x = 0;
            for &i in image_order.iter() {
                let idx = i as usize;
                let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                if x < s.to {
                    wmax = wmax.max(s.to - x);
                    let id = e.node(s.to - x, 0);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                }
                e.append_to(&mut order[1], i + 1, 1);
                x = s.to + s.width;
            }
            if x < n {
                wmax = wmax.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            widest = wmax;
            stats.open_nodes = e.nodes as usize - 1;
            for side in 0..2 {
                e.close(side, terminals[side], order[side]);
            }
        }

        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else if use_ord && L::STRIDE == Narrow::STRIDE {
            e.ordered_reduce_regword(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed() {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        let live_nodes_words = L::STRIDE * e.nodes as usize;
        let tape = e.tape;

        *slot16_ready = use_selfdesc;
        const LONG_TABLE: usize = 1024;
        const SHORT_TABLE: usize = 2048;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let (long_table, short_table) =
            if use_short_dedup && header.len() >= LONG_TABLE + SHORT_TABLE {
                header[..LONG_TABLE + SHORT_TABLE].fill(0);
                let (lt, st) = header.split_at_mut(LONG_TABLE);
                (lt, &mut st[..SHORT_TABLE])
            } else if header.len() >= LONG_TABLE {
                header[..LONG_TABLE].fill(0);
                (&mut header[..LONG_TABLE], &mut [][..])
            } else if tail.len() >= LONG_TABLE {
                tail[..LONG_TABLE].fill(0);
                (&mut tail[..LONG_TABLE], &mut [][..])
            } else {
                (&mut [][..], &mut [][..])
            };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        if use_selfdesc {
            for slot in &mut inline16[..256] {
                slot[15] = 1;
            }
        }

        let max_inline_wlen = if use_selfdesc { INLINE - 1 } else { INLINE };
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let (p, wlen) = tape.get(node_word);
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < max_inline_wlen {
                    let out_len = wlen + 1;
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    if use_selfdesc {
                        if !short_table.is_empty() {
                            debug_assert!((1..=15).contains(&out_len));
                            let mask = (1u128 << (out_len * 8)) - 1;
                            let key = (u128::from_le_bytes(arr) & mask)
                                | ((out_len as u128) << 120);
                            let arr_clean = key.to_le_bytes();
                            let lo = key as u64;
                            let hi = (key >> 64) as u64;
                            let h = (lo ^ hi.rotate_left(17)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                            let idx = ((h >> 53) as usize) & (SHORT_TABLE - 1);
                            let old = short_table[idx] as usize;
                            if old != 0 && inline16[old] == arr_clean {
                                old as u32
                            } else {
                                let code = lens.len() as u32;
                                inline16.push(arr_clean);
                                lens.push(out_len as u8);
                                short_table[idx] = code;
                                code
                            }
                        } else {
                            arr[15] = out_len as u8;
                            let code = lens.len() as u32;
                            inline16.push(arr);
                            lens.push(out_len as u8);
                            code
                        }
                    } else {
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push(out_len as u8);
                        code
                    }
                } else if use_ord && !long_table.is_empty() {
                    let prefix = tape.bytes(p, wlen);
                    let idx = long_hash_plus(prefix, a as u8) as usize & (LONG_TABLE - 1);
                    let old = long_table[idx] as usize;
                    if old != 0 && lens[old] == LONG {
                        let prev = super::super::long_word(&inline16[old], spelling);
                        if prev.len() == wlen + 1 && prev[wlen] == a as u8 && &prev[..wlen] == prefix
                        {
                            old as u32
                        } else {
                            let start = spelling.len();
                            spelling.extend_from_slice(prefix);
                            spelling.push(a as u8);
                            let code = lens.len() as u32;
                            let mut slot =
                                super::super::long_slot(start as u32, spelling.len() as u32);
                            if use_selfdesc {
                                slot[15] = LONG;
                            }
                            inline16.push(slot);
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let start = spelling.len();
                        spelling.extend_from_slice(prefix);
                        spelling.push(a as u8);
                        let code = lens.len() as u32;
                        let mut slot =
                            super::super::long_slot(start as u32, spelling.len() as u32);
                        if use_selfdesc {
                            slot[15] = LONG;
                        }
                        inline16.push(slot);
                        lens.push(LONG);
                        long_table[idx] = code;
                        code
                    }
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            let mut slot =
                                super::super::long_slot(start as u32, spelling.len() as u32);
                            if use_selfdesc {
                                slot[15] = LONG;
                            }
                            inline16.push(slot);
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let code = lens.len() as u32;
                        let mut slot =
                            super::super::long_slot(start as u32, spelling.len() as u32);
                        if use_selfdesc {
                            slot[15] = LONG;
                        }
                        inline16.push(slot);
                        lens.push(LONG);
                        code
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);

        Some(cursors)
    }
}
