// Appended to `src/open/endpoint.rs` inside the scratch build directory ONLY.
// `#![forbid(unsafe_code)]` — provides:
// 1. `Flat` & `induced_flat_ref` (PR #3072 reference Flat on 512 KiB tape)
// 2. `induced_reclaim_flat_legacy` (`SLF_Pool`: FlatElim on disjoint-lifetime `tm_scratch` +
//    459-probe LONG-prefix-only dedup into compact L2-resident `spelling`, writing legacy `inline16`/`lens`)
// 3. `induced_reclaim_flat_action` (`SLF_Action`, `SLF_Col4`, `SLF_Regen`: same `Reclaim-Flat`
//    emitting directly into Action-Partitioned `ActionDict`: `[0..256)` literals,
//    `[256..long_base)` short_slots/short_lens, `[long_base..)` prefix-shared `LongSpan`)
// 4. `induced_nsd_action` (`NSD_Action`: stock `Elim` DAG skipping short-word dedup while keeping
//    LONG-only `contents` dedup, emitting directly into `ActionDict`).

const FLAT_SPACE: usize = 1 << 19; // 512 KiB
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;
pub(super) const TEMP_LONG_BIT: u32 = 1 << 23;

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

#[inline(always)]
fn long_prefix_hash(bytes: &[u8]) -> usize {
    let n = bytes.len();
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(n - 8);
    let mid = part(n / 2 - 4);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h ^ (h >> 30)) as usize) & 1023
}

struct FlatTape<'a> {
    v: &'a mut [u8],
    stop: usize,
    failed: bool,
}

impl<'a> FlatTape<'a> {
    fn create(v: &'a mut Vec<u8>) -> Self {
        if v.len() < FLAT_SPACE + 32 {
            v.resize(FLAT_SPACE + 32, 0);
        }
        // Always refresh the 256 literal atoms (4 cache lines, ~10 ns) so `v` can be
        // safely time-multiplexed with `SlabPool` across disjoint lifetimes.
        for (x, b) in v[..256].iter_mut().enumerate() {
            *b = x as u8;
        }
        Self {
            v,
            stop: 256,
            failed: false,
        }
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
    fn fail(&mut self) -> u32 {
        self.failed = true;
        0
    }

    #[inline(always)]
    fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;
        let prefix = if len >= FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > FLAT_SPACE {
            return self.fail();
        }
        let p = self.stop + prefix;
        self.stop = stop;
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
    fn seal_ref(&self, x: u32, c: u8, slots: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) -> u32 {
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

    /// Seal into legacy `inline16`/`lens` while compacting & deduplicating LONG prefixes into
    /// separate L2-resident `spelling` (discarding all dead intermediate & short bytes in `self.v`).
    #[inline(always)]
    fn seal_reclaim_legacy(
        &self,
        x: u32,
        c: u8,
        slots: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
        long_dedup: &mut [u32; 1024],
    ) -> u32 {
        let (p, n) = self.get(x);
        if n == 0 {
            return u32::from(c);
        }
        if n < INLINE {
            let code = lens.len();
            let mut arr: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            arr[n] = c;
            slots.push(arr);
            lens.push((n + 1) as u8);
            return code as u32;
        }
        let pref = &self.v[p..p + n];
        let h = long_prefix_hash(pref);
        let old = long_dedup[h] as usize;
        if old != 0 {
            let old_slot = slots[old];
            let old_start = u32::from_le_bytes(old_slot[0..4].try_into().unwrap()) as usize;
            let old_end = u32::from_le_bytes(old_slot[4..8].try_into().unwrap()) as usize;
            if &spelling[old_start..old_end] == pref {
                if old_slot[8] == c {
                    return old as u32;
                }
                let code = lens.len();
                let mut arr = super::long_slot(old_start as u32, old_end as u32);
                arr[8] = c;
                slots.push(arr);
                lens.push(LONG);
                return code as u32;
            }
        }
        let start = spelling.len() as u32;
        spelling.extend_from_slice(pref);
        let end = spelling.len() as u32;
        let code = lens.len();
        let mut arr = super::long_slot(start, end);
        arr[8] = c;
        slots.push(arr);
        lens.push(LONG);
        long_dedup[h] = code as u32;
        code as u32
    }

    /// Seal directly into Action-Partitioned `ActionDict`:
    /// - `n == 0` -> literal `0..256` (ZERO slot!)
    /// - `1 <= n < 16` -> short `256 + short_idx` (ZERO dedup, ZERO `LONG` check!)
    /// - `n >= 16` -> `TEMP_LONG_BIT | long_idx` (459-probe LONG-prefix dedup into L2-resident `spelling`!)
    #[inline(always)]
    fn seal_reclaim_action(
        &self,
        x: u32,
        c: u8,
        dict: &mut super::tour_engines::ActionDict,
        spelling: &mut Vec<u8>,
        long_dedup: &mut [u32; 1024],
    ) -> u32 {
        let (p, n) = self.get(x);
        if n == 0 {
            return u32::from(c);
        }
        if n < INLINE {
            let idx = dict.short_lens.len();
            let mut arr: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            arr[n] = c;
            dict.short_slots.push(arr);
            dict.short_lens.push((n + 1) as u8);
            return (256 + idx) as u32;
        }
        let pref = &self.v[p..p + n];
        let h = long_prefix_hash(pref);
        let old = long_dedup[h];
        if old != 0 {
            let old_idx = (old - 1) as usize;
            let sp = dict.long_spans[old_idx];
            if &spelling[sp.start as usize..sp.end as usize] == pref {
                if sp.extra == c {
                    return TEMP_LONG_BIT | (old_idx as u32);
                }
                let lidx = dict.long_spans.len() as u32;
                dict.long_spans.push(super::tour_engines::LongSpan {
                    start: sp.start,
                    end: sp.end,
                    extra: c,
                });
                return TEMP_LONG_BIT | lidx;
            }
        }
        let start = spelling.len() as u32;
        spelling.extend_from_slice(pref);
        let end = spelling.len() as u32;
        let lidx = dict.long_spans.len() as u32;
        dict.long_spans.push(super::tour_engines::LongSpan {
            start,
            end,
            extra: c,
        });
        long_dedup[h] = lidx + 1;
        TEMP_LONG_BIT | lidx
    }
}

struct FlatElim<'a, L: Links> {
    a: &'a mut [u32],
    tape: FlatTape<'a>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, L: Links> FlatElim<'a, L> {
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

    fn setup_and_eliminate(
        &mut self,
        strips_raw: &[u32],
        image_order: &[u32],
        ns: usize,
        n: u32,
        stats: &mut Counts,
    ) -> bool {
        self.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            self.node(s.width, flat_atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = self.node(s.from - x, 0);
                self.append_to(&mut order[0], id, 0);
                self.append_to(&mut terminals[1], id, 1);
            }
            self.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = self.node(n - x, 0);
            self.append_to(&mut order[0], id, 0);
            self.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = self.node(s.to - x, 0);
                self.append_to(&mut order[1], id, 1);
                self.append_to(&mut terminals[0], id, 0);
            }
            self.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = self.node(n - x, 0);
            self.append_to(&mut order[1], id, 1);
            self.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = self.nodes as usize - 1;
        for side in 0..2 {
            self.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            self.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            self.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        !self.tape.failed
    }
}

impl Kernel {
    pub(super) fn arena_words_flat(&self, ns: usize, m: usize) -> usize {
        let stride = if self.wide(ns) {
            Wide::STRIDE
        } else {
            Narrow::STRIDE
        };
        (4 * ns + stride * Self::nodes_most(ns)).max(m)
    }

    /// Reference PR #3072 Flat induction (no dedup, writes straight into `self.spelling` 512 KiB).
    #[allow(dead_code)]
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

    #[allow(dead_code)]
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
        let mut e = FlatElim::<L> {
            a: arena,
            tape: FlatTape::create(spelling),
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        if !e.setup_and_eliminate(strips_raw, image_order, ns, n, stats) {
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
                let code = e.tape.seal_ref(node_word, a as u8, inline16, lens);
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

    /// `Reclaim-Flat` emitting legacy `inline16`/`lens` + compact L2-resident `spelling` (`SLF_Pool`).
    #[allow(dead_code)]
    pub(super) fn induced_reclaim_flat_legacy(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_reclaim_flat_legacy_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_reclaim_flat_legacy_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    #[allow(dead_code)]
    fn induced_reclaim_flat_legacy_with<L: Links>(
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
            tour,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = FlatElim::<L> {
            a: arena,
            tape: FlatTape::create(&mut tour.tm_scratch),
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        if !e.setup_and_eliminate(strips_raw, image_order, ns, n, stats) {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        spelling.clear();
        if n >= 65_536 {
            spelling.reserve_exact(48 * 1024);
        }
        let mut long_dedup = [0u32; 1024];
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
                let code = e.tape.seal_reclaim_legacy(
                    node_word,
                    a as u8,
                    inline16,
                    lens,
                    spelling,
                    &mut long_dedup,
                );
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
        Some((cursors, spelling.len()))
    }

    /// `Reclaim-Flat` emitting Action-Partitioned `ActionDict` (`SLF_Action`, `SLF_Col4`, `SLF_Regen`).
    #[allow(dead_code)]
    pub(super) fn induced_reclaim_flat_action(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_reclaim_flat_action_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_reclaim_flat_action_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    #[allow(dead_code)]
    fn induced_reclaim_flat_action_with<L: Links>(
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
            tour,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = FlatElim::<L> {
            a: arena,
            tape: FlatTape::create(&mut tour.tm_scratch),
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        if !e.setup_and_eliminate(strips_raw, image_order, ns, n, stats) {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        tour.dict.reset(n >= 65_536);
        spelling.clear();
        if n >= 65_536 {
            spelling.reserve_exact(48 * 1024);
        }
        let mut long_dedup = [0u32; 1024];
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
                let code = e.tape.seal_reclaim_action(
                    node_word,
                    a as u8,
                    &mut tour.dict,
                    spelling,
                    &mut long_dedup,
                );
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
        // Finalize monotonic action partition: [0..256) lit, [256..long_base) short, [long_base..) long.
        let long_base = (256 + tour.dict.short_lens.len()) as u32;
        tour.dict.long_base = long_base as usize;
        for b in bands.iter_mut() {
            let c = b.code();
            if c & TEMP_LONG_BIT != 0 {
                *b = Band::new(b.end(), b.dst(), long_base + (c & (TEMP_LONG_BIT - 1)));
            }
        }
        Some((cursors, spelling.len()))
    }

    /// `NSD-Open` (`NSD_Action`): Stock `Elim` DAG skipping short-word dedup, keeping LONG-only
    /// `contents` dedup, emitting directly into Action-Partitioned `ActionDict`.
    #[allow(dead_code)]
    pub(super) fn induced_nsd_action(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> ([usize; 256], usize) {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_nsd_action_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_nsd_action_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    #[allow(dead_code)]
    fn induced_nsd_action_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> ([usize; 256], usize) {
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            tour,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = Elim::<L> {
            a: arena,
            base: 0,
            top: 0,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, literal(s.byte));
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
        e.base = L::STRIDE * e.nodes as usize;
        e.top = e.base;
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        while !if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps)
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps)
        } {
            let (base, top, nodes) = (e.base, e.top, e.nodes);
            grow(edges, 4 * ns + top + RULE);
            e = Elim {
                a: &mut edges[4 * ns..],
                base,
                top,
                nodes,
                _links: std::marker::PhantomData,
            };
        }
        stats.steps = steps;
        stats.rules = (e.top - e.base) / RULE;
        e.assign_bottom(stats.retained as u32);
        tour.dict.reset(n >= 65_536);
        spelling.clear();
        if n >= 65_536 {
            spelling.reserve_exact(48 * 1024);
        }
        let mut long_dedup = [0u32; 1024];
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
                let code = if node_word == 0 {
                    a as u32
                } else {
                    let rule_id = node_word & ID_MASK;
                    let height = (node_word >> ID_BITS) as usize;
                    if height < INLINE {
                        // NO short-word dedup! Direct u128 payload -> short_slots.
                        let idx = tour.dict.short_lens.len();
                        let mut bytes = e.short_payload(rule_id).to_le_bytes();
                        bytes[height] = a as u8;
                        tour.dict.short_slots.push(bytes);
                        tour.dict.short_lens.push((height + 1) as u8);
                        (256 + idx) as u32
                    } else {
                        // LONG word: expand prefix via Elim DAG, deduplicate prefix in L1d 1024-slot table.
                        let start = spelling.len();
                        let memoized = e.a[e.rule(rule_id) + 3] != u32::MAX;
                        e.append(rule_id, &mut endpoint.stack, spelling);
                        let end_pos = spelling.len();
                        let pref = &spelling[start..end_pos];
                        let h = long_prefix_hash(pref);
                        let old = long_dedup[h];
                        let mut matched: Option<usize> = None;
                        if old != 0 {
                            let old_idx = (old - 1) as usize;
                            let sp = tour.dict.long_spans[old_idx];
                            if &spelling[sp.start as usize..sp.end as usize] == pref {
                                matched = Some(old_idx);
                            }
                        }
                        if let Some(old_idx) = matched {
                            if memoized {
                                spelling.truncate(start);
                            }
                            let sp = tour.dict.long_spans[old_idx];
                            if sp.extra == a as u8 {
                                TEMP_LONG_BIT | (old_idx as u32)
                            } else {
                                let lidx = tour.dict.long_spans.len() as u32;
                                tour.dict.long_spans.push(super::tour_engines::LongSpan {
                                    start: sp.start,
                                    end: sp.end,
                                    extra: a as u8,
                                });
                                TEMP_LONG_BIT | lidx
                            }
                        } else {
                            let lidx = tour.dict.long_spans.len() as u32;
                            tour.dict.long_spans.push(super::tour_engines::LongSpan {
                                start: start as u32,
                                end: end_pos as u32,
                                extra: a as u8,
                            });
                            long_dedup[h] = lidx + 1;
                            TEMP_LONG_BIT | lidx
                        }
                    }
                };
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
        let long_base = (256 + tour.dict.short_lens.len()) as u32;
        tour.dict.long_base = long_base as usize;
        for b in bands.iter_mut() {
            let c = b.code();
            if c & TEMP_LONG_BIT != 0 {
                *b = Band::new(b.end(), b.dst(), long_base + (c & (TEMP_LONG_BIT - 1)));
            }
        }
        (cursors, spelling.len())
    }
}
