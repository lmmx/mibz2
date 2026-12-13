// Appended to `src/open/endpoint.rs` inside the isolated scratch build tree ONLY.
// Strictly `#![forbid(unsafe_code)]`.
//
// Provides:
// 1. `Kernel::induced_split_flat`: Dual-domain SplitFlat induction:
//    - Short words (`len < 16`) stay as `u128` shift-OR payloads in the `edges` rule arena
//      (never writing to `ws` or `spelling`).
//    - Long words (`len >= 16`) concatenate directly into the shared bounded `ws: Vec<u8>`
//      scratch tape (reused in Phase D by `PriorityRingTour`), with zero binary DAG and
//      zero DFS expansion stack.
//    - At seal time: ONLY `LONG` bands (`25%` of bands, `81.3%` of output bytes) run
//      `contents` dedup and compact contiguously into `self.spelling` (`~43.5 KiB` live,
//      L2-resident, with trailing byte included so Phase 2 uses `FLAT_LONG = false`).
//    - Short bands (`75%` of bands) support compile-time `SHORT_DEDUP`:
//        0 = no short dedup (zero hash/probe on short bands)
//        1 = fast 1-probe `len <= 4` dedup (3-op integer hash, zero `spelling_hash`)
//        2 = fast 1-probe all-short (`< 16`) `u128` dedup
// 2. `Kernel::induced_ref_flat`: Reference PR #3070/#3072 512 KiB flat tape (for apples-to-apples FT baseline).

const SF_LONG_BIT: u32 = 1 << 31;
const SF_LONG_SPACE: usize = 1 << 19; // 512 KiB max 19-bit offset
const SF_LONG_MASK: u32 = (SF_LONG_SPACE as u32) - 1;
const SF_LONG_ESC: usize = 4095; // 12-bit escape in bits 19..31
const SF_SHORT_LEN_SHIFT: u32 = 24;
const SF_SHORT_ID_MASK: u32 = 0x00FF_FFFF;

#[inline(always)]
fn sf_atom(c: u8) -> u32 {
    (1u32 << SF_SHORT_LEN_SHIFT) | (u32::from(c) + 1)
}

struct SplitFlatElim<'a, L: Links> {
    a: &'a mut [u32],
    base: usize,
    top: usize,
    nodes: u32,
    ws: &'a mut [u8],
    ws_stop: usize,
    ws_cap: usize,
    ws_failed: bool,
    _links: std::marker::PhantomData<L>,
}

impl<L: Links> SplitFlatElim<'_, L> {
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

    #[inline(always)]
    fn rule(&self, id: u32) -> usize {
        self.base + (id - 257) as usize * RULE
    }

    #[inline(always)]
    fn short_payload(&self, id: u32) -> u128 {
        if id <= 256 {
            return u128::from(id - 1);
        }
        let r = self.rule(id);
        u128::from(self.a[r])
            | (u128::from(self.a[r + 1]) << 32)
            | (u128::from(self.a[r + 2]) << 64)
            | (u128::from(self.a[r + 3]) << 96)
    }

    #[inline(always)]
    fn long_span(&self, h: u32) -> (usize, usize) {
        let p = (h & SF_LONG_MASK) as usize;
        let raw_len = ((h >> 19) & 0xFFF) as usize;
        if raw_len >= SF_LONG_ESC {
            let big = u32::from_le_bytes(self.ws[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, raw_len)
        }
    }

    #[inline(always)]
    fn word_len(&self, h: u32) -> usize {
        if h == 0 {
            0
        } else if (h & SF_LONG_BIT) == 0 {
            (h >> SF_SHORT_LEN_SHIFT) as usize
        } else {
            self.long_span(h).1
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
        // Fast path: both SHORT
        if ((left | right) & SF_LONG_BIT) == 0 {
            let m = (left >> SF_SHORT_LEN_SHIFT) as usize;
            let n = (right >> SF_SHORT_LEN_SHIFT) as usize;
            let len = m + n;
            let lp = self.short_payload(left & SF_SHORT_ID_MASK);
            let rp = self.short_payload(right & SF_SHORT_ID_MASK);
            if len < INLINE {
                let bytes = lp | (rp << (8 * m));
                let id = ((self.top - self.base) / RULE) as u32 + 257;
                self.a[self.top] = bytes as u32;
                self.a[self.top + 1] = (bytes >> 32) as u32;
                self.a[self.top + 2] = (bytes >> 64) as u32;
                self.a[self.top + 3] = (bytes >> 96) as u32;
                self.top += RULE;
                return ((len as u32) << SF_SHORT_LEN_SHIFT) | id;
            }
            // Crossing 16-byte threshold: promote directly to flat LONG scratch tape in `ws`
            let next_stop = self.ws_stop + len;
            if next_stop > self.ws_cap {
                self.ws_failed = true;
                return 0;
            }
            let p = self.ws_stop;
            self.ws_stop = next_stop;
            let lb = lp.to_le_bytes();
            let rb = rp.to_le_bytes();
            self.ws[p..p + m].copy_from_slice(&lb[..m]);
            self.ws[p + m..p + len].copy_from_slice(&rb[..n]);
            return SF_LONG_BIT | ((len as u32) << 19) | (p as u32);
        }

        // At least one side is LONG: direct flat concatenation into `ws` (zero DAG, zero DFS!)
        let m = self.word_len(left);
        let n = self.word_len(right);
        let len = m + n;
        let prefix = if len >= SF_LONG_ESC { 4 } else { 0 };
        let next_stop = self.ws_stop + len + prefix;
        if next_stop > self.ws_cap {
            self.ws_failed = true;
            return 0;
        }
        let p = self.ws_stop + prefix;
        self.ws_stop = next_stop;
        if prefix != 0 {
            self.ws[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        if (left & SF_LONG_BIT) == 0 {
            let lb = self.short_payload(left & SF_SHORT_ID_MASK).to_le_bytes();
            self.ws[p..p + m].copy_from_slice(&lb[..m]);
        } else {
            let (ax, _) = self.long_span(left);
            self.ws.copy_within(ax..ax + m, p);
        }
        if (right & SF_LONG_BIT) == 0 {
            let rb = self.short_payload(right & SF_SHORT_ID_MASK).to_le_bytes();
            self.ws[p + m..p + len].copy_from_slice(&rb[..n]);
        } else {
            let (ay, _) = self.long_span(right);
            self.ws.copy_within(ay..ay + n, p + m);
        }
        SF_LONG_BIT | ((len.min(SF_LONG_ESC) as u32) << 19) | (p as u32)
    }

    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.join(acc, base);
            }
            e >>= 1;
            if e == 0 || self.ws_failed {
                break acc;
            }
            base = self.join(base, base);
            if self.ws_failed {
                break 0;
            }
        }
    }

    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) -> bool {
        let (mut left, mut taken) = (*remaining, *steps);
        let room = if SPIRALS { SPIRAL_RULES * RULE } else { RULE };
        let done = loop {
            if left == 0 || self.ws_failed {
                break true;
            }
            if self.top + room > self.a.len() {
                break false;
            }
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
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
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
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
}

#[inline(always)]
fn sf_long_hash(bytes: &[u8], trailing: u8) -> u64 {
    let n = bytes.len();
    let total = (n + 1) as u64;
    let low = u64::from_le_bytes(bytes[..8].try_into().unwrap());
    let mid = u64::from_le_bytes(bytes[n / 2 - 4..n / 2 + 4].try_into().unwrap());
    let last7 = &bytes[n - 7..n];
    let high = u64::from_le_bytes([
        last7[0], last7[1], last7[2], last7[3], last7[4], last7[5], last7[6], trailing,
    ]);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ total.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

impl Kernel {
    pub(super) fn induced_split_flat<const SHORT_DEDUP: u8>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        ws_cap: usize,
    ) -> Option<([usize; 256], usize, usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_split_flat_with::<Wide, SHORT_DEDUP>(ns, n, thin, stats, most, ws_cap)
        } else {
            self.induced_split_flat_with::<Narrow, SHORT_DEDUP>(ns, n, thin, stats, most, ws_cap)
        }
    }

    fn induced_split_flat_with<L: Links, const SHORT_DEDUP: u8>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        ws_cap: usize,
    ) -> Option<([usize; 256], usize, usize)> {
        let ws_cap = ws_cap.min(SF_LONG_SPACE);
        self.tour.ensure_ws(ws_cap);

        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            tour,
            ..
        } = self;

        let base = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + base);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = SplitFlatElim::<L> {
            a: arena,
            base,
            top: base,
            nodes: 0,
            ws: &mut tour.ws[..ws_cap],
            ws_stop: 0,
            ws_cap,
            ws_failed: false,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, sf_atom(s.byte));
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
        let spiral = widest > CERTIFIED_WIDTH;
        stats.spirals = spiral;
        let (mut top, nodes) = (e.top, e.nodes);
        let mut ws_stop = e.ws_stop;
        let mut ws_failed = e.ws_failed;

        loop {
            let done = {
                let mut e = SplitFlatElim::<L> {
                    a: &mut edges[4 * ns..],
                    base,
                    top,
                    nodes,
                    ws: &mut tour.ws[..ws_cap],
                    ws_stop,
                    ws_cap,
                    ws_failed,
                    _links: std::marker::PhantomData,
                };
                let d = if spiral {
                    e.eliminate::<true>(&mut remaining, &mut steps)
                } else {
                    e.eliminate::<false>(&mut remaining, &mut steps)
                };
                top = e.top;
                ws_stop = e.ws_stop;
                ws_failed = e.ws_failed;
                d
            };
            if ws_failed {
                // `edges[..4*ns]` (strips_raw + image_order) is UNTOUCHED — exact fallback!
                return None;
            }
            if done {
                break;
            }
            let room = if spiral { SPIRAL_RULES * RULE } else { RULE };
            grow(edges, 4 * ns + top + room);
        }

        {
            let mut e = SplitFlatElim::<L> {
                a: &mut edges[4 * ns..],
                base,
                top,
                nodes,
                ws: &mut tour.ws[..ws_cap],
                ws_stop,
                ws_cap,
                ws_failed: false,
                _links: std::marker::PhantomData,
            };
            e.assign_bottom(stats.retained as u32);
        }

        stats.steps = steps;
        stats.rules = (top - base) / RULE;

        // Reuse dead `edges[..4*ns]` (or tail) for zero-heap seal hash tables!
        const LONG_TAB: usize = 2048;
        const SHORT_TAB: usize = 4096;
        const NEED_TAB: usize = LONG_TAB + SHORT_TAB;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(top);
        let cache = if header.len() >= NEED_TAB {
            header
        } else {
            tail
        };
        let (long_tab, short_tab) = if cache.len() >= NEED_TAB {
            if SHORT_DEDUP == 0 {
                cache[..LONG_TAB].fill(0);
                (&mut cache[..LONG_TAB], &mut [][..])
            } else {
                cache[..NEED_TAB].fill(0);
                cache[..NEED_TAB].split_at_mut(LONG_TAB)
            }
        } else {
            (&mut [][..], &mut [][..])
        };

        let e = SplitFlatElim::<L> {
            a: live,
            base,
            top,
            nodes,
            ws: &mut tour.ws[..ws_cap],
            ws_stop,
            ws_cap,
            ws_failed: false,
            _links: std::marker::PhantomData,
        };

        spelling.clear();
        if n >= 65_536 && spelling.capacity() < 48 * 1024 {
            spelling.reserve_exact(48 * 1024 - spelling.len());
        }
        begin_inline(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);

        let mut cursors = [0; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        let mut long_codes = 0usize;

        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            let byte = a as u8;
            while k < end {
                let node_width = e.width(id);
                let node_word = e.word(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;

                let code = if node_word == 0 {
                    u32::from(byte)
                } else if (node_word & SF_LONG_BIT) == 0 {
                    // SHORT band (len < 16)
                    let slen = (node_word >> SF_SHORT_LEN_SHIFT) as usize;
                    let mut arr = e.short_payload(node_word & SF_SHORT_ID_MASK).to_le_bytes();
                    arr[slen] = byte;
                    let wlen = (slen + 1) as u8;
                    if SHORT_DEDUP == 1 && wlen <= 4 && !short_tab.is_empty() {
                        let v = u32::from_le_bytes([arr[0], arr[1], arr[2], arr[3]]);
                        let idx = (((v ^ (u32::from(wlen).wrapping_mul(0x9E37_79B9)))
                            .wrapping_mul(0xBF58_476D))
                            >> 20) as usize;
                        let old = short_tab[idx] as usize;
                        if old != 0 && lens[old] == wlen && inline16[old][..4] == arr[..4] {
                            old as u32
                        } else {
                            let c = lens.len() as u32;
                            inline16.push(arr);
                            lens.push(wlen);
                            short_tab[idx] = c;
                            c
                        }
                    } else if SHORT_DEDUP == 2 && !short_tab.is_empty() {
                        let u = u128::from_le_bytes(arr);
                        let lo = u as u64;
                        let hi = (u >> 64) as u64;
                        let h = lo
                            .wrapping_mul(0xBF58_476D_1CE4_E5B9)
                            ^ hi.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
                            ^ u64::from(wlen).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                        let idx = ((h ^ (h >> 30)) as usize) & (SHORT_TAB - 1);
                        let old = short_tab[idx] as usize;
                        if old != 0 && lens[old] == wlen && inline16[old] == arr {
                            old as u32
                        } else {
                            let c = lens.len() as u32;
                            inline16.push(arr);
                            lens.push(wlen);
                            short_tab[idx] = c;
                            c
                        }
                    } else {
                        let c = lens.len() as u32;
                        inline16.push(arr);
                        lens.push(wlen);
                        c
                    }
                } else {
                    // LONG band (len >= 16): deduplicate & compact into L2-resident `spelling`!
                    let (p, llen) = e.long_span(node_word);
                    let bytes = &e.ws[p..p + llen];
                    if !long_tab.is_empty() {
                        let idx = (sf_long_hash(bytes, byte) as usize) & (LONG_TAB - 1);
                        let old = long_tab[idx] as usize;
                        if old != 0 && lens[old] == LONG {
                            let existing = super::long_word(&inline16[old], spelling);
                            if existing.len() == llen + 1
                                && existing[llen] == byte
                                && &existing[..llen] == bytes
                            {
                                old as u32
                            } else {
                                let start = spelling.len() as u32;
                                spelling.extend_from_slice(bytes);
                                spelling.push(byte);
                                let c = lens.len() as u32;
                                inline16.push(super::long_slot(start, spelling.len() as u32));
                                lens.push(LONG);
                                long_tab[idx] = c;
                                long_codes += 1;
                                c
                            }
                        } else {
                            let start = spelling.len() as u32;
                            spelling.extend_from_slice(bytes);
                            spelling.push(byte);
                            let c = lens.len() as u32;
                            inline16.push(super::long_slot(start, spelling.len() as u32));
                            lens.push(LONG);
                            long_tab[idx] = c;
                            long_codes += 1;
                            c
                        }
                    } else {
                        let start = spelling.len() as u32;
                        spelling.extend_from_slice(bytes);
                        spelling.push(byte);
                        let c = lens.len() as u32;
                        inline16.push(super::long_slot(start, spelling.len() as u32));
                        lens.push(LONG);
                        long_codes += 1;
                        c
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
        Some((cursors, long_codes, ws_stop))
    }
}

// ============================================================================
// Reference PR #3070/#3072 512 KiB Naive Flat (for exact FT baseline)
// ============================================================================

const REF_FLAT_SPACE: usize = 1 << 19;
const REF_FLAT_MASK: u32 = (REF_FLAT_SPACE as u32) - 1;
const REF_FLAT_ESC: usize = 8191;

#[inline(always)]
fn ref_flat_atom(c: u8) -> u32 {
    (REF_FLAT_SPACE as u32) | u32::from(c)
}

struct RefFlat<'a> {
    v: &'a mut [u8],
    stop: usize,
    failed: bool,
}

impl<'a> RefFlat<'a> {
    fn create(v: &'a mut Vec<u8>) -> Self {
        if v.len() < REF_FLAT_SPACE + 32 {
            v.resize(REF_FLAT_SPACE + 32, 0);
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

    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & REF_FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= REF_FLAT_ESC {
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
        let prefix = if len >= REF_FLAT_ESC { 4 } else { 0 };
        let stop = self.stop + len + prefix;
        if stop > REF_FLAT_SPACE {
            self.failed = true;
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
        ((len.min(REF_FLAT_ESC) as u32) << 19) | (p as u32)
    }

    #[inline(always)]
    fn seal(
        &self,
        x: u32,
        c: u8,
        slots: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
    ) -> (u32, bool) {
        let (p, n) = self.get(x);
        if n == 0 {
            return (u32::from(c), false);
        }
        let code = lens.len();
        if n < INLINE {
            let mut arr: [u8; INLINE] = self.v[p..p + INLINE].try_into().unwrap();
            arr[n] = c;
            slots.push(arr);
            lens.push((n + 1) as u8);
            (code as u32, false)
        } else {
            let mut arr = super::long_slot(p as u32, (p + n) as u32);
            arr[8] = c;
            slots.push(arr);
            lens.push(LONG);
            (code as u32, true)
        }
    }
}

struct RefFlatElim<'a, L: Links> {
    a: &'a mut [u32],
    tape: RefFlat<'a>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<L: Links> RefFlatElim<'_, L> {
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

impl Kernel {
    pub(super) fn arena_words_ref_flat(&self, ns: usize, m: usize) -> usize {
        let stride = if self.wide(ns) {
            Wide::STRIDE
        } else {
            Narrow::STRIDE
        };
        (4 * ns + stride * Self::nodes_most(ns)).max(m)
    }

    pub(super) fn induced_ref_flat(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<([usize; 256], usize, usize)> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_ref_flat_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_ref_flat_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    fn induced_ref_flat_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> Option<([usize; 256], usize, usize)> {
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
            tape: RefFlat::create(spelling),
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, ref_flat_atom(s.byte));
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
        let spiral = widest > CERTIFIED_WIDTH;
        stats.spirals = spiral;
        if spiral {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        stats.steps = steps;
        stats.rules = 0;

        begin_inline(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut id = L::next(e.a, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        let mut long_codes = 0usize;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = e.width(id);
                let node_word = e.word(id);
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = e.bottom(id) + in_node;
                let (code, is_long) = e.tape.seal(node_word, a as u8, inline16, lens);
                if is_long {
                    long_codes += 1;
                }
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
        Some((cursors, long_codes, e.tape.stop))
    }
}
