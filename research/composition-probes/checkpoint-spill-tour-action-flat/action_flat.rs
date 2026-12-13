// Action-split excursion-deduplicated selective-LONG spelling (`SplitFlat` and `SplitDAG`)
// plus baseline naive `Flat` (`FLAT_SPACE = 512 KiB`) for matched comparison.
//
// Appended to `src/open/endpoint.rs` inside the isolated scratch build tree ONLY.
// `#![forbid(unsafe_code)]`; repository `src/` is never modified.

pub(super) const FLAT_SPACE: usize = 1 << 19; // 512 KiB
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

struct FlatTape<'a> {
    v: &'a mut Vec<u8>,
    stop: usize,
    failed: bool,
}

impl<'a> FlatTape<'a> {
    /// Fixed 512 KiB pre-allocated tape (reproduces PR #3070/#3072 naive `Flat` baseline).
    fn create_fixed(v: &'a mut Vec<u8>) -> Self {
        if v.len() < FLAT_SPACE + 32 {
            v.resize(FLAT_SPACE + 32, 0);
            for (x, b) in v[..256].iter_mut().enumerate() {
                *b = x as u8;
            }
        }
        Self {
            v,
            stop: 256,
            failed: false,
        }
    }

    /// Dynamically-grown scratch tape (grows in 64 KiB steps up to `FLAT_SPACE + 32`),
    /// avoiding blind 512 KiB allocation on blocks whose elimination tape is smaller.
    fn create_dynamic(v: &'a mut Vec<u8>) -> Self {
        const INIT: usize = 64 * 1024 + 32;
        if v.len() < INIT {
            v.resize(INIT, 0);
            for (x, b) in v[..256].iter_mut().enumerate() {
                *b = x as u8;
            }
        }
        Self {
            v,
            stop: 256,
            failed: false,
        }
    }

    #[cold]
    #[inline(never)]
    fn grow_to(&mut self, need_stop: usize) -> bool {
        if need_stop > FLAT_SPACE {
            self.failed = true;
            return false;
        }
        let need_len = need_stop + 32;
        if self.v.len() < need_len {
            let cur = self.v.len().saturating_sub(32);
            let next = (cur * 2).max(need_stop).min(FLAT_SPACE);
            self.v.resize(next + 32, 0);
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
        if stop + 32 > self.v.len() && !self.grow_to(stop) {
            return 0;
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
    fn seal_naive(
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
fn long_exc_hash(bytes: &[u8]) -> u64 {
    let n = bytes.len();
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let h = part(0).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ part(n - 8).rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ part(n / 2 - 4).wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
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
}

/// Action-split dictionary for `SplitFlat` (zero short-word content hashing; `pairs`-only
/// short dedup; suffix-separated `LONG` excursion dedup compacted into L2-resident `spelling`).
struct SplitFlatDict<'a, const USE_PAIRS: bool> {
    pairs: &'a mut [u32],      // 1024 x (key, code), key = ((p+1)<<8)|c
    long_exc: &'a mut [u32],   // 1024 x (start, end) in compact `spelling`
    long_pair: &'a mut [u32],  // 1024 x (lp_key, code), lp_key = ((c_start+1)<<8)|c
    inline16: &'a mut Vec<[u8; INLINE]>,
    lens: &'a mut Vec<u8>,
    spelling: &'a mut Vec<u8>,
}

impl<const USE_PAIRS: bool> SplitFlatDict<'_, USE_PAIRS> {
    #[inline(always)]
    fn seal(&mut self, scratch: &[u8], x: u32, c: u8) -> u32 {
        if x == 0 {
            return u32::from(c);
        }
        let p = (x & FLAT_MASK) as usize;
        let pair_slot = if USE_PAIRS && !self.pairs.is_empty() {
            let key = (((p as u32) + 1) << 8) | u32::from(c);
            let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
            if self.pairs[slot] == key {
                return self.pairs[slot + 1];
            }
            Some((slot, key))
        } else {
            None
        };
        let raw_n = (x >> 19) as usize;
        let n = if raw_n >= FLAT_ESC {
            u32::from_le_bytes(scratch[p - 4..p].try_into().unwrap()) as usize
        } else {
            raw_n
        };
        if n == 0 {
            return u32::from(c);
        }
        let code = if n < INLINE {
            let code = self.lens.len() as u32;
            let mut arr: [u8; INLINE] = scratch[p..p + INLINE].try_into().unwrap();
            arr[n] = c;
            self.inline16.push(arr);
            self.lens.push((n + 1) as u8);
            code
        } else {
            let exc = &scratch[p..p + n];
            let (c_start, c_end) = if !self.long_exc.is_empty() {
                let idx = 2 * ((long_exc_hash(exc) as usize) & ((self.long_exc.len() / 2) - 1));
                let old_s = self.long_exc[idx];
                let old_e = self.long_exc[idx + 1];
                if old_e > old_s
                    && (old_e - old_s) as usize == n
                    && &self.spelling[old_s as usize..old_e as usize] == exc
                {
                    (old_s, old_e)
                } else {
                    let s = self.spelling.len() as u32;
                    self.spelling.extend_from_slice(exc);
                    let e = self.spelling.len() as u32;
                    self.long_exc[idx] = s;
                    self.long_exc[idx + 1] = e;
                    (s, e)
                }
            } else {
                let s = self.spelling.len() as u32;
                self.spelling.extend_from_slice(exc);
                (s, self.spelling.len() as u32)
            };
            if !self.long_pair.is_empty() {
                let lp_key = ((c_start + 1) << 8) | u32::from(c);
                let lp_slot = 2 * (lp_key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                if self.long_pair[lp_slot] == lp_key {
                    let code = self.long_pair[lp_slot + 1];
                    if let Some((slot, key)) = pair_slot {
                        self.pairs[slot] = key;
                        self.pairs[slot + 1] = code;
                    }
                    return code;
                }
                let code = self.lens.len() as u32;
                let mut arr = super::long_slot(c_start, c_end);
                arr[8] = c;
                self.inline16.push(arr);
                self.lens.push(LONG);
                self.long_pair[lp_slot] = lp_key;
                self.long_pair[lp_slot + 1] = code;
                code
            } else {
                let code = self.lens.len() as u32;
                let mut arr = super::long_slot(c_start, c_end);
                arr[8] = c;
                self.inline16.push(arr);
                self.lens.push(LONG);
                code
            }
        };
        if let Some((slot, key)) = pair_slot {
            self.pairs[slot] = key;
            self.pairs[slot + 1] = code;
        }
        code
    }
}

/// Action-split dictionary for `SplitDAG` (reuses stock `edges` DAG, zero flat scratch tape,
/// suffix-separated `LONG` excursion sharing via `rule[3]` memo + excursion-byte dedup,
/// `pairs`-only short dedup with zero short content hashing).
struct SplitDagDict<'a> {
    pairs: &'a mut [u32],      // 1024 x (key, code)
    long_exc: &'a mut [u32],   // 1024 x (start, end)
    long_pair: &'a mut [u32],  // 1024 x (lp_key, code)
    inline16: &'a mut Vec<[u8; INLINE]>,
    lens: &'a mut Vec<u8>,
    spelling: &'a mut Vec<u8>,
    stack: &'a mut Vec<u32>,
}

impl SplitDagDict<'_> {
    /// Expand a `LONG` rule `root_id` into `dest`, returning whether any *child* rule
    /// wrote a fresh memo offset inside `start..end` (if false, `dest` can be truncated on dedup).
    fn append_excursion<L: Links>(
        e: &mut Elim<L>,
        root_id: u32,
        stack: &mut Vec<u32>,
        dest: &mut Vec<u8>,
    ) -> bool {
        let mut child_memoed = false;
        stack.clear();
        let root_r = e.rule(root_id);
        let root_start = dest.len() as u32;
        e.a[root_r + 3] = 0x8000_0000 | root_start;
        stack.push(e.a[root_r + 1]);
        stack.push(e.a[root_r]);
        while let Some(id) = stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let r = e.rule(id);
                let tag = e.a[r + 3];
                if tag >> 28 == 0 {
                    let bytes = e.short_payload(id).to_le_bytes();
                    dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                    continue;
                }
                let rule = &mut e.a[r..r + RULE];
                if tag == u32::MAX {
                    rule[3] = 0x8000_0000 | dest.len() as u32;
                    child_memoed = true;
                    stack.push(rule[1]);
                    stack.push(rule[0]);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    dest.extend_from_within(start..start + rule[2] as usize);
                }
            }
        }
        child_memoed
    }

    #[inline(always)]
    fn code<L: Links>(&mut self, e: &mut Elim<L>, handle: u32, byte: u8) -> u32 {
        if handle == 0 {
            return u32::from(byte);
        }
        let id = handle & ID_MASK;
        let key = (id << 8) | u32::from(byte);
        let pair_slot = if !self.pairs.is_empty() {
            let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
            if self.pairs[slot] == key {
                return self.pairs[slot + 1];
            }
            Some(slot)
        } else {
            None
        };
        let height = (handle >> ID_BITS) as usize;
        let code = if height < INLINE {
            let mut bytes = e.short_payload(id).to_le_bytes();
            bytes[height] = byte;
            let code = self.lens.len() as u32;
            self.inline16.push(bytes);
            self.lens.push((height + 1) as u8);
            code
        } else {
            let r = e.rule(id);
            let tag = e.a[r + 3];
            let exc_len = e.a[r + 2];
            let (c_start, c_end) = if tag != u32::MAX {
                let s = tag & 0x7fff_ffff;
                (s, s + exc_len)
            } else {
                let start = self.spelling.len() as u32;
                let child_memoed = Self::append_excursion(e, id, self.stack, self.spelling);
                let end = self.spelling.len() as u32;
                debug_assert_eq!(end - start, exc_len);
                if !self.long_exc.is_empty() {
                    let exc = &self.spelling[start as usize..end as usize];
                    let idx =
                        2 * ((long_exc_hash(exc) as usize) & ((self.long_exc.len() / 2) - 1));
                    let old_s = self.long_exc[idx];
                    let old_e = self.long_exc[idx + 1];
                    if old_e > old_s
                        && (old_e - old_s) == exc_len
                        && &self.spelling[old_s as usize..old_e as usize] == exc
                    {
                        e.a[r + 3] = 0x8000_0000 | old_s;
                        if !child_memoed {
                            self.spelling.truncate(start as usize);
                        }
                        (old_s, old_e)
                    } else {
                        self.long_exc[idx] = start;
                        self.long_exc[idx + 1] = end;
                        (start, end)
                    }
                } else {
                    (start, end)
                }
            };
            if !self.long_pair.is_empty() {
                let lp_key = ((c_start + 1) << 8) | u32::from(byte);
                let lp_slot = 2 * (lp_key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                if self.long_pair[lp_slot] == lp_key {
                    let code = self.long_pair[lp_slot + 1];
                    if let Some(slot) = pair_slot {
                        self.pairs[slot] = key;
                        self.pairs[slot + 1] = code;
                    }
                    return code;
                }
                let code = self.lens.len() as u32;
                let mut arr = super::long_slot(c_start, c_end);
                arr[8] = byte;
                self.inline16.push(arr);
                self.lens.push(LONG);
                self.long_pair[lp_slot] = lp_key;
                self.long_pair[lp_slot + 1] = code;
                code
            } else {
                let code = self.lens.len() as u32;
                let mut arr = super::long_slot(c_start, c_end);
                arr[8] = byte;
                self.inline16.push(arr);
                self.lens.push(LONG);
                code
            }
        };
        if let Some(slot) = pair_slot {
            self.pairs[slot] = key;
            self.pairs[slot + 1] = code;
        }
        code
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

    /// Naive `Flat` (512 KiB fixed tape inside `self.spelling`, no dedup) — PR #3070/#3072 baseline.
    pub(super) fn induced_flat_naive(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_flat_naive_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_flat_naive_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    fn induced_flat_naive_with<L: Links>(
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
            tape: FlatTape::create_fixed(spelling),
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        let widest = init_flat_nodes(&mut e, ns, n, strips_raw, image_order, stats);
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
                let code = e.tape.seal_naive(node_word, a as u8, inline16, lens);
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

    /// `SplitFlat`: immediate flat elimination into dynamically-grown `flat_scratch`,
    /// compacted + suffix-separated `LONG` excursion dedup into L2-resident `self.spelling`,
    /// and optional 3-instruction `pairs`-only dedup on short words.
    pub(super) fn induced_split_flat<const USE_PAIRS: bool>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_split_flat_with::<Wide, USE_PAIRS>(ns, n, thin, stats, most)
        } else {
            self.induced_split_flat_with::<Narrow, USE_PAIRS>(ns, n, thin, stats, most)
        }
    }

    fn induced_split_flat_with<L: Links, const USE_PAIRS: bool>(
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
            flat_scratch,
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
            tape: FlatTape::create_dynamic(flat_scratch),
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        let widest = init_flat_nodes(&mut e, ns, n, strips_raw, image_order, stats);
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
        let live_nodes_words = L::STRIDE * e.nodes as usize;
        let scratch_stop = e.tape.stop;

        // Reclaim dead header or unused edges tail for zero-alloc caches (6144 words = 24 KiB).
        const PAIR_W: usize = 2048;
        const EXC_W: usize = 2048;
        const LP_W: usize = 2048;
        const TOTAL_W: usize = PAIR_W + EXC_W + LP_W;
        let (header, arena_full) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena_full.split_at_mut(live_nodes_words);
        let cache = if header.len() >= TOTAL_W {
            header
        } else if tail.len() >= TOTAL_W {
            tail
        } else {
            &mut [][..]
        };
        let (pairs, long_exc, long_pair) = if cache.len() >= TOTAL_W {
            cache[..TOTAL_W].fill(0);
            let (p, rest) = cache[..TOTAL_W].split_at_mut(PAIR_W);
            let (le, lp) = rest.split_at_mut(EXC_W);
            (p, le, lp)
        } else {
            (&mut [][..], &mut [][..], &mut [][..])
        };

        spelling.clear();
        if n >= 65_536 && spelling.capacity() < 48 * 1024 {
            spelling.reserve_exact(48 * 1024 - spelling.len());
        }
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut dict = SplitFlatDict::<USE_PAIRS> {
            pairs,
            long_exc,
            long_pair,
            inline16,
            lens,
            spelling,
        };
        let scratch_slice = &flat_scratch[..];
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let base_idx = id as usize * L::STRIDE;
                let node_width = live[base_idx + L::STRIDE - 2];
                let node_word = live[base_idx + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[base_idx + L::BOTTOM] + in_node;
                let code = dict.seal(scratch_slice, node_word, a as u8);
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
        Some((cursors, scratch_stop))
    }

    /// `SplitDAG`: stock `edges`-resident DAG (0 B extra flat scratch), suffix-separated
    /// `LONG` excursion sharing via `rule[3]` + excursion-byte dedup, `pairs`-only short dedup.
    pub(super) fn induced_split_dag(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_split_dag_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_split_dag_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    fn induced_split_dag_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> [usize; 256] {
        let Kernel {
            endpoint,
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

        const PAIR_W: usize = 2048;
        const EXC_W: usize = 2048;
        const LP_W: usize = 2048;
        const TOTAL_W: usize = PAIR_W + EXC_W + LP_W;
        let (base, top, nodes) = (e.base, e.top, e.nodes);
        let (header, arena_full) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena_full.split_at_mut(top);
        let cache = if header.len() >= TOTAL_W {
            header
        } else if tail.len() >= TOTAL_W {
            tail
        } else {
            &mut [][..]
        };
        let (pairs, long_exc, long_pair) = if cache.len() >= TOTAL_W {
            cache[..TOTAL_W].fill(0);
            let (p, rest) = cache[..TOTAL_W].split_at_mut(PAIR_W);
            let (le, lp) = rest.split_at_mut(EXC_W);
            (p, le, lp)
        } else {
            (&mut [][..], &mut [][..], &mut [][..])
        };
        let mut e = Elim::<L> {
            a: live,
            base,
            top,
            nodes,
            _links: std::marker::PhantomData,
        };
        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let mut dict = SplitDagDict {
            pairs,
            long_exc,
            long_pair,
            inline16,
            lens,
            spelling,
            stack: &mut endpoint.stack,
        };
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
                let code = dict.code(&mut e, node_word, a as u8);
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
        cursors
    }
}

fn init_flat_nodes<L: Links>(
    e: &mut FlatElim<'_, L>,
    ns: usize,
    n: u32,
    strips_raw: &[u32],
    image_order: &[u32],
    stats: &mut Counts,
) -> u32 {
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
    widest
}
