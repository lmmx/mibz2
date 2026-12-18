// Out-of-tree research prototypes for Neon 5 vs Carbon 5 (V2: cross-band memoized LONG flatten,
// zero-alloc cons arena in `edges`, fast-path 1-2B short flatten, per-node word caching).
// Safe Rust only (#![forbid(unsafe_code)] inherited from crate).

#[cfg(any(
    arm_c5a_cons,
    arm_c5a_cons_dedup,
    arm_c5b_implicit_gap,
    arm_c5b_implicit_gap_dedup,
    arm_n5_coord_lazy
))]
mod probe_arms {
    use super::*;

    const CONS_ID_BITS: u32 = 27;
    const CONS_ID_MASK: u32 = (1 << CONS_ID_BITS) - 1;
    const CONS_SAT: u32 = INLINE as u32; // 16 fits in 5 bits (0..=31)
    const SHORT_TABLE: usize = 2048; // 8 KiB L1-resident
    const LONG_TABLE: usize = 1024;  // 4 KiB L1-resident

    #[inline(always)]
    fn cons_atom(c: u8) -> u32 {
        (1 << CONS_ID_BITS) | (u32::from(c) + 1)
    }

    #[inline(always)]
    fn short_hash(arr: &[u8; INLINE], len: usize) -> usize {
        let lo = u64::from_le_bytes(arr[0..8].try_into().unwrap());
        let hi = u64::from_le_bytes(arr[8..16].try_into().unwrap());
        let h = lo
            .wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ hi.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ((h ^ (h >> 30)) as usize) & (SHORT_TABLE - 1)
    }

    /// Fast-path short cons flattener (height < INLINE = 16) from flat `u32` cons pairs in `edges`.
    #[inline(always)]
    fn flatten_short_slice(wid: u32, cons: &[u32]) -> ([u8; INLINE], usize) {
        let mut arr = [0u8; INLINE];
        if wid <= 256 {
            arr[0] = (wid - 1) as u8;
            return (arr, 1);
        }
        let c0 = (wid - 257) as usize * 2;
        let l0 = cons[c0];
        let r0 = cons[c0 + 1];
        if l0 <= 256 && r0 <= 256 {
            arr[0] = (l0 - 1) as u8;
            arr[1] = (r0 - 1) as u8;
            return (arr, 2);
        }
        let mut out_len = 0usize;
        let mut stk = [0u32; INLINE];
        stk[0] = r0;
        stk[1] = l0;
        let mut sp = 2usize;
        while sp > 0 {
            sp -= 1;
            let cur = stk[sp];
            if cur <= 256 {
                arr[out_len] = (cur - 1) as u8;
                out_len += 1;
            } else {
                let ci = (cur - 257) as usize * 2;
                stk[sp] = cons[ci + 1];
                stk[sp + 1] = cons[ci];
                sp += 2;
            }
        }
        (arr, out_len)
    }

    /// True cross-band memoized LONG cons DAG flattener.
    /// `memo[cid] = (start, len)` (with `len == 0` meaning unexpanded).
    /// Returns `already_memoized`: if true, `spelling` may be safely truncated back to `start` on
    /// `long_table` dedup hit; if false, only the appended trailing byte `a` may be popped so all
    /// newly recorded `memo` ranges remain valid for subsequent bands!
    fn flatten_long_memo(
        wid: u32,
        cons: &[u32],
        stack: &mut Vec<u32>,
        spelling: &mut Vec<u8>,
        memo: &mut [(u32, u32)],
    ) -> bool {
        if wid <= 256 {
            spelling.push((wid - 1) as u8);
            return true;
        }
        let root_cid = (wid - 257) as usize;
        let (ms, ml) = memo[root_cid];
        if ml != 0 {
            let s = ms as usize;
            spelling.extend_from_within(s..s + ml as usize);
            return true;
        }
        const CLOSE_BIT: u32 = 1 << 31;
        stack.clear();
        stack.push(wid);
        while let Some(top) = stack.pop() {
            if top & CLOSE_BIT != 0 {
                let cid = (top & !CLOSE_BIT) as usize;
                let start = stack.pop().unwrap() as usize;
                let len = (spelling.len() - start) as u32;
                memo[cid] = (start as u32, len);
                continue;
            }
            if top <= 256 {
                spelling.push((top - 1) as u8);
            } else {
                let cid = (top - 257) as usize;
                let (s, l) = memo[cid];
                if l != 0 {
                    let su = s as usize;
                    spelling.extend_from_within(su..su + l as usize);
                } else {
                    let ci = cid * 2;
                    stack.push(spelling.len() as u32);
                    stack.push(CLOSE_BIT | (cid as u32));
                    stack.push(cons[ci + 1]);
                    stack.push(cons[ci]);
                }
            }
        }
        false
    }

    #[inline(always)]
    fn seal_short_word<const DEDUP_SHORT: bool>(
        mut arr: [u8; INLINE],
        wlen: usize,
        ab: u8,
        dst: u32,
        width: u32,
        collect_meta: bool,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        short_table: &mut [u32],
        rle_meta: &mut crate::open::interval_rle::RleMeta,
    ) -> u32 {
        arr[wlen] = ab;
        let full_len = wlen + 1;
        if DEDUP_SHORT {
            let h = short_hash(&arr, full_len);
            let old = short_table[h] as usize;
            if old != 0 && lens[old] as usize == full_len && inline16[old] == arr {
                let code = old as u32;
                if collect_meta {
                    if arr[wlen - 1] == ab {
                        let mut max_j = 2u8;
                        if wlen >= 2 && arr[wlen - 2] == ab {
                            max_j = 3;
                            if wlen >= 3 && arr[wlen - 3] == ab {
                                max_j = 4;
                            }
                        }
                        rle_meta
                            .suffix_bands
                            .push(crate::open::interval_rle::SuffixBand {
                                dst,
                                span: width,
                                a: ab,
                                max_j,
                            });
                    }
                    if wlen >= 4
                        && crate::open::interval_rle::swar_u128_has_interior_quartet(
                            arr, full_len,
                        )
                    {
                        rle_meta
                            .interior_bands
                            .push(crate::open::interval_rle::InteriorBand {
                                dst,
                                span: width,
                                code,
                            });
                    }
                }
                return code;
            }
            let code = lens.len() as u32;
            inline16.push(arr);
            lens.push(full_len as u8);
            short_table[h] = code;
            if collect_meta {
                if arr[wlen - 1] == ab {
                    let mut max_j = 2u8;
                    if wlen >= 2 && arr[wlen - 2] == ab {
                        max_j = 3;
                        if wlen >= 3 && arr[wlen - 3] == ab {
                            max_j = 4;
                        }
                    }
                    rle_meta
                        .suffix_bands
                        .push(crate::open::interval_rle::SuffixBand {
                            dst,
                            span: width,
                            a: ab,
                            max_j,
                        });
                }
                if wlen >= 4
                    && crate::open::interval_rle::swar_u128_has_interior_quartet(arr, full_len)
                {
                    rle_meta
                        .interior_bands
                        .push(crate::open::interval_rle::InteriorBand {
                            dst,
                            span: width,
                            code,
                        });
                }
            }
            code
        } else {
            let code = lens.len() as u32;
            if collect_meta {
                if arr[wlen - 1] == ab {
                    let mut max_j = 2u8;
                    if wlen >= 2 && arr[wlen - 2] == ab {
                        max_j = 3;
                        if wlen >= 3 && arr[wlen - 3] == ab {
                            max_j = 4;
                        }
                    }
                    rle_meta
                        .suffix_bands
                        .push(crate::open::interval_rle::SuffixBand {
                            dst,
                            span: width,
                            a: ab,
                            max_j,
                        });
                }
                if wlen >= 4
                    && crate::open::interval_rle::swar_u128_has_interior_quartet(arr, full_len)
                {
                    rle_meta
                        .interior_bands
                        .push(crate::open::interval_rle::InteriorBand {
                            dst,
                            span: width,
                            code,
                        });
                }
            }
            inline16.push(arr);
            lens.push(full_len as u8);
            code
        }
    }

    #[inline(always)]
    fn seal_long_from_spelling(
        start: usize,
        ab: u8,
        dst: u32,
        width: u32,
        can_truncate: bool,
        collect_meta: bool,
        spelling: &mut Vec<u8>,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        long_table: &mut [u32],
        rle_meta: &mut crate::open::interval_rle::RleMeta,
    ) -> u32 {
        spelling.push(ab);
        let (code, long_flags) = if !long_table.is_empty() {
            let bytes = &spelling[start..];
            let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
            let old_raw = long_table[idx];
            let old = if collect_meta {
                (old_raw & 0xFFFF) as usize
            } else {
                old_raw as usize
            };
            if old != 0
                && lens[old] == LONG
                && crate::open::long_word(&inline16[old], spelling) == bytes
            {
                if can_truncate {
                    spelling.truncate(start);
                } else {
                    spelling.pop();
                }
                (old as u32, (old_raw >> 16) as u8)
            } else {
                let flags = if collect_meta {
                    crate::open::interval_rle::scan_long_word_flags(bytes)
                } else {
                    0
                };
                let code = lens.len() as u32;
                inline16.push(crate::open::long_slot(start as u32, spelling.len() as u32));
                lens.push(LONG);
                if !collect_meta {
                    long_table[idx] = code;
                } else if code < 65_536 {
                    long_table[idx] = (u32::from(flags) << 16) | code;
                }
                (code, flags)
            }
        } else {
            let flags = if collect_meta {
                let bytes = &spelling[start..];
                crate::open::interval_rle::scan_long_word_flags(bytes)
            } else {
                0
            };
            let code = lens.len() as u32;
            inline16.push(crate::open::long_slot(start as u32, spelling.len() as u32));
            lens.push(LONG);
            (code, flags)
        };
        if collect_meta {
            let suff = long_flags & 7;
            if suff >= 2 {
                rle_meta
                    .suffix_bands
                    .push(crate::open::interval_rle::SuffixBand {
                        dst,
                        span: width,
                        a: ab,
                        max_j: suff,
                    });
            }
            if (long_flags >> 3) != 0 {
                rle_meta
                    .interior_bands
                    .push(crate::open::interval_rle::InteriorBand {
                        dst,
                        span: width,
                        code,
                    });
            }
        }
        code
    }

    // =========================================================================
    // ARM C5a V2: Uniform Untagged 8-Byte Cons-Cell Elimination in `edges`
    // + True Cross-Band Memoized LONG Flatten + Fast-Path Short Flatten
    // =========================================================================

    struct ConsElim<'a, L: Links> {
        a: &'a mut [u32],
        base: usize,
        top: usize,
        nodes: u32,
        _links: std::marker::PhantomData<L>,
    }

    impl<'a, L: Links> ConsElim<'a, L> {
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

        #[inline(always)]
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
        fn put_cons(&mut self, x: u32, y: u32) -> u32 {
            if x == 0 {
                return y;
            }
            if y == 0 {
                return x;
            }
            let idx = ((self.top - self.base) >> 1) as u32;
            let p = self.top;
            self.a[p] = x & CONS_ID_MASK;
            self.a[p + 1] = y & CONS_ID_MASK;
            self.top = p + 2;
            let h = ((x >> CONS_ID_BITS) + (y >> CONS_ID_BITS)).min(CONS_SAT);
            (h << CONS_ID_BITS) | (257 + idx)
        }

        fn power(&mut self, word: u32, q: u32) -> u32 {
            let (mut acc, mut base, mut e) = (0, word, q);
            loop {
                if e & 1 == 1 {
                    acc = self.put_cons(acc, base);
                }
                e >>= 1;
                if e == 0 {
                    break acc;
                }
                base = self.put_cons(base, base);
            }
        }

        fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) -> bool {
            let (mut left, mut taken) = (*remaining, *steps);
            let limit = self.a.len();
            let guard = if SPIRALS { 2 * SPIRAL_RULES } else { 2 };
            while left != 0 {
                if self.top + guard > limit {
                    (*remaining, *steps) = (left, taken);
                    return false;
                }
                let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                if SPIRALS && x != y {
                    if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                        let q = (aw - 1) / bw;
                        let head = self.power(self.word(x), q);
                        let word = self.put_cons(head, self.word(y));
                        self.set_word(y, word);
                        self.set_width(x, aw - q * bw);
                        left -= q * bw;
                        taken += q as usize;
                        continue;
                    }
                    if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                        let q = (bw - 1) / aw;
                        let tail = self.power(self.word(y), q);
                        let word = self.put_cons(self.word(x), tail);
                        self.set_word(x, word);
                        self.set_width(y, bw - q * aw);
                        left -= q * aw;
                        taken += q as usize;
                        continue;
                    }
                }
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    self.pop_tail(x, 0);
                    self.pop_tail(x, 1);
                    continue;
                }
                let word = self.put_cons(self.word(x), self.word(y));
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
            true
        }
    }

    pub(super) fn run_c5a_cons<const DEDUP_SHORT: bool>(
        k: &mut Kernel,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> [usize; 256] {
        k.rle_meta.reset();
        let most = Kernel::nodes_most(ns);
        if k.wide(ns) {
            run_c5a_cons_with::<Wide, DEDUP_SHORT>(k, ns, n, thin, stats, most)
        } else {
            run_c5a_cons_with::<Narrow, DEDUP_SHORT>(k, ns, n, thin, stats, most)
        }
    }

    fn run_c5a_cons_with<L: Links, const DEDUP_SHORT: bool>(
        kernel: &mut Kernel,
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
            rle_meta,
            ..
        } = kernel;
        let collect_meta = rle_meta.enabled;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = ConsElim::<L> {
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
            e.node(s.width, cons_atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0u32;
        let mut cum_ret = 0u32;
        let mut fb = 0usize;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                if collect_meta {
                    while fb < 256 && rle_meta.first[fb] <= x {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && rle_meta.first[fb] < s.from {
                        rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                        fb += 1;
                    }
                    cum_ret += s.from - x;
                }
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            if collect_meta {
                while fb < 256 && rle_meta.first[fb] <= x {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
                while fb < 256 && rle_meta.first[fb] < n {
                    rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                    fb += 1;
                }
                cum_ret += n - x;
            }
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        if collect_meta {
            while fb <= 256 {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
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
            grow(edges, 4 * ns + top + 2 * SPIRAL_RULES);
            e = ConsElim {
                a: &mut edges[4 * ns..],
                base,
                top,
                nodes,
                _links: std::marker::PhantomData,
            };
        }
        stats.steps = steps;
        let num_cons = (e.top - e.base) / 2;
        stats.rules = num_cons;
        e.assign_bottom(stats.retained as u32);
        let (base, top) = (e.base, e.top);

        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, rest) = arena.split_at_mut(base);
        let (cons_words, tail) = rest.split_at_mut(top - base);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };
        let mut short_table_arr = if DEDUP_SHORT {
            [0u32; SHORT_TABLE]
        } else {
            [0u32; SHORT_TABLE]
        };
        let mut memo = vec![(0u32, 0u32); num_cons];
        let stack = &mut endpoint.stack;

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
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
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let code = if node_word == 0 {
                    if collect_meta {
                        rle_meta.raw_mass += width as usize;
                    }
                    a as u32
                } else {
                    let wid = node_word & CONS_ID_MASK;
                    let height = (node_word >> CONS_ID_BITS) as usize;
                    if height < INLINE {
                        let (arr, wlen) = flatten_short_slice(wid, cons_words);
                        if collect_meta {
                            rle_meta.raw_mass += (width as usize) * (wlen + 1);
                        }
                        seal_short_word::<DEDUP_SHORT>(
                            arr,
                            wlen,
                            a as u8,
                            dst,
                            width,
                            collect_meta,
                            inline16,
                            lens,
                            &mut short_table_arr,
                            rle_meta,
                        )
                    } else {
                        let start = spelling.len();
                        let already = flatten_long_memo(wid, cons_words, stack, spelling, &mut memo);
                        let wlen = spelling.len() - start;
                        if collect_meta {
                            rle_meta.raw_mass += (width as usize) * (wlen + 1);
                        }
                        seal_long_from_spelling(
                            start,
                            a as u8,
                            dst,
                            width,
                            already,
                            collect_meta,
                            spelling,
                            inline16,
                            lens,
                            long_table,
                            rle_meta,
                        )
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
        if collect_meta {
            rle_meta.valid = true;
        }
        cursors
    }

    // =========================================================================
    // ARM C5b V2: Implicit-Gap + Uniform Untagged Cons-Cell + Cross-Band Memo
    // =========================================================================

    #[derive(Clone, Copy)]
    struct IgNode {
        prev0: u32,
        next0: u32,
        prev1: u32,
        next1: u32,
        width: u32,
        word: u32,
        gap0: u32,
        gap1: u32,
        coord: u32,
        state: u32,
    }

    const IG_LIVE: u32 = 0;
    const IG_DONE_BOT: u32 = 1;
    const IG_DONE_TOP: u32 = 2;

    #[derive(Clone, Copy)]
    struct DoneBand {
        top: u32,
        bottom: u32,
        width: u32,
        word: u32,
    }

    pub(super) fn run_c5b_implicit_gap<const DEDUP_SHORT: bool>(
        kernel: &mut Kernel,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> [usize; 256] {
        kernel.rle_meta.reset();
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = kernel;
        let collect_meta = rle_meta.enabled;
        let (hdr, _rest) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);

        let mut widest = 0u32;
        let mut nodes = Vec::with_capacity(ns * 2 + 16);
        nodes.push(IgNode {
            prev0: 0,
            next0: 0,
            prev1: 0,
            next1: 0,
            width: 0,
            word: 0,
            gap0: 0,
            gap1: 0,
            coord: 0,
            state: IG_LIVE,
        });

        let mut x = 0u32;
        let mut cum_ret = 0u32;
        let mut fb = 0usize;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            widest = widest.max(s.width);
            let g = s.from - x;
            if g > 0 {
                if collect_meta {
                    while fb < 256 && rle_meta.first[fb] <= x {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && rle_meta.first[fb] < s.from {
                        rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                        fb += 1;
                    }
                    cum_ret += g;
                }
                widest = widest.max(g);
            }
            nodes[i].gap0 = g;
            let id = (i + 1) as u32;
            nodes.push(IgNode {
                prev0: i as u32,
                next0: 0,
                prev1: 0,
                next1: 0,
                width: s.width,
                word: cons_atom(s.byte),
                gap0: 0,
                gap1: 0,
                coord: 0,
                state: IG_LIVE,
            });
            nodes[i].next0 = id;
            x = s.from + s.width;
        }
        let tail_g0 = n - x;
        if tail_g0 > 0 {
            if collect_meta {
                while fb < 256 && rle_meta.first[fb] <= x {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
                while fb < 256 && rle_meta.first[fb] < n {
                    rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                    fb += 1;
                }
                cum_ret += tail_g0;
            }
            widest = widest.max(tail_g0);
        }
        nodes[ns].gap0 = tail_g0;
        nodes[0].prev0 = ns as u32;
        if collect_meta {
            while fb <= 256 {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
        }

        let mut prev1 = 0u32;
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            let g = s.to - x;
            widest = widest.max(g);
            nodes[prev1 as usize].gap1 = g;
            let id = i + 1;
            nodes[prev1 as usize].next1 = id;
            nodes[id as usize].prev1 = prev1;
            prev1 = id;
            x = s.to + s.width;
        }
        let tail_g1 = n - x;
        widest = widest.max(tail_g1);
        nodes[prev1 as usize].gap1 = tail_g1;
        nodes[prev1 as usize].next1 = 0;
        nodes[0].prev1 = prev1;

        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            return run_c5a_cons::<DEDUP_SHORT>(kernel, ns, n, thin, stats);
        }

        stats.open_nodes = ns;
        let mut cons: Vec<u32> = Vec::with_capacity(ns.saturating_mul(6).max(512));
        let mut done: Vec<DoneBand> = Vec::with_capacity(ns.saturating_mul(2).max(256));

        #[inline(always)]
        fn put_c(cons: &mut Vec<u32>, x: u32, y: u32) -> u32 {
            if x == 0 {
                return y;
            }
            if y == 0 {
                return x;
            }
            let idx = (cons.len() >> 1) as u32;
            cons.push(x & CONS_ID_MASK);
            cons.push(y & CONS_ID_MASK);
            let h = ((x >> CONS_ID_BITS) + (y >> CONS_ID_BITS)).min(CONS_SAT);
            (h << CONS_ID_BITS) | (257 + idx)
        }

        #[inline(always)]
        fn pop_tail0(nodes: &mut [IgNode], id: u32) {
            let p = nodes[id as usize].prev0;
            nodes[p as usize].next0 = 0;
            nodes[0].prev0 = p;
        }
        #[inline(always)]
        fn pop_tail1(nodes: &mut [IgNode], id: u32) {
            let p = nodes[id as usize].prev1;
            nodes[p as usize].next1 = 0;
            nodes[0].prev1 = p;
        }
        #[inline(always)]
        fn cut0(nodes: &mut [IgNode], id: u32) {
            let p = nodes[id as usize].prev0;
            let nx = nodes[id as usize].next0;
            nodes[p as usize].next0 = nx;
            nodes[nx as usize].prev0 = p;
        }
        #[inline(always)]
        fn insert0(nodes: &mut [IgNode], at: u32, id: u32) {
            let nx = nodes[at as usize].next0;
            nodes[id as usize].prev0 = at;
            nodes[id as usize].next0 = nx;
            nodes[at as usize].next0 = id;
            nodes[nx as usize].prev0 = id;
        }
        #[inline(always)]
        fn insert1(nodes: &mut [IgNode], at: u32, id: u32) {
            let nx = nodes[at as usize].next1;
            nodes[id as usize].prev1 = at;
            nodes[id as usize].next1 = nx;
            nodes[at as usize].next1 = id;
            nodes[nx as usize].prev1 = id;
        }

        let mut left = n;
        let mut dom_rem = stats.retained as u32;
        let mut img_rem = stats.retained as u32;
        let mut steps = 0usize;

        while left > 0 {
            let x = nodes[0].prev0;
            let y = nodes[0].prev1;
            let g0 = nodes[x as usize].gap0;
            let g1 = nodes[y as usize].gap1;
            steps += 1;

            if g0 > 0 && g1 > 0 {
                let w = g0.min(g1);
                nodes[x as usize].gap0 = g0 - w;
                nodes[y as usize].gap1 = g1 - w;
                dom_rem -= w;
                img_rem -= w;
                left -= w;
                done.push(DoneBand {
                    top: img_rem,
                    bottom: dom_rem,
                    width: w,
                    word: 0,
                });
            } else if g0 == 0 && g1 > 0 {
                let aw = nodes[x as usize].width;
                let w = aw.min(g1);
                nodes[y as usize].gap1 = g1 - w;
                img_rem -= w;
                left -= w;
                if nodes[x as usize].state == IG_DONE_BOT {
                    let bot = nodes[x as usize].coord + (aw - w);
                    done.push(DoneBand {
                        top: img_rem,
                        bottom: bot,
                        width: w,
                        word: nodes[x as usize].word,
                    });
                    if w == aw {
                        pop_tail0(&mut nodes, x);
                    } else {
                        nodes[x as usize].width = aw - w;
                    }
                } else if w == aw {
                    pop_tail0(&mut nodes, x);
                    nodes[x as usize].state = IG_DONE_TOP;
                    nodes[x as usize].coord = img_rem;
                } else {
                    nodes[x as usize].width = aw - w;
                    let z = nodes.len() as u32;
                    let x_word = nodes[x as usize].word;
                    let x_gap1 = nodes[x as usize].gap1;
                    nodes[x as usize].gap1 = 0;
                    nodes.push(IgNode {
                        prev0: 0,
                        next0: 0,
                        prev1: 0,
                        next1: 0,
                        width: w,
                        word: x_word,
                        gap0: 0,
                        gap1: x_gap1,
                        coord: img_rem,
                        state: IG_DONE_TOP,
                    });
                    insert1(&mut nodes, x, z);
                }
            } else if g0 > 0 && g1 == 0 {
                let bw = nodes[y as usize].width;
                let w = g0.min(bw);
                nodes[x as usize].gap0 = g0 - w;
                dom_rem -= w;
                left -= w;
                if nodes[y as usize].state == IG_DONE_TOP {
                    let top = nodes[y as usize].coord + (bw - w);
                    done.push(DoneBand {
                        top,
                        bottom: dom_rem,
                        width: w,
                        word: nodes[y as usize].word,
                    });
                    if w == bw {
                        pop_tail1(&mut nodes, y);
                    } else {
                        nodes[y as usize].width = bw - w;
                    }
                } else if w == bw {
                    pop_tail1(&mut nodes, y);
                    nodes[y as usize].state = IG_DONE_BOT;
                    nodes[y as usize].coord = dom_rem;
                } else {
                    nodes[y as usize].width = bw - w;
                    let z = nodes.len() as u32;
                    let y_word = nodes[y as usize].word;
                    let y_gap0 = nodes[y as usize].gap0;
                    nodes[y as usize].gap0 = 0;
                    nodes.push(IgNode {
                        prev0: 0,
                        next0: 0,
                        prev1: 0,
                        next1: 0,
                        width: w,
                        word: y_word,
                        gap0: y_gap0,
                        gap1: 0,
                        coord: dom_rem,
                        state: IG_DONE_BOT,
                    });
                    insert0(&mut nodes, y, z);
                }
            } else {
                let aw = nodes[x as usize].width;
                let bw = nodes[y as usize].width;
                let w = aw.min(bw);
                left -= w;
                if x == y {
                    pop_tail0(&mut nodes, x);
                    pop_tail1(&mut nodes, x);
                    continue;
                }
                let word = put_c(&mut cons, nodes[x as usize].word, nodes[y as usize].word);
                let sx = nodes[x as usize].state;
                let sy = nodes[y as usize].state;
                if sx == IG_DONE_BOT && sy == IG_DONE_TOP {
                    let top = nodes[y as usize].coord + (bw - w);
                    let bot = nodes[x as usize].coord + (aw - w);
                    done.push(DoneBand {
                        top,
                        bottom: bot,
                        width: w,
                        word,
                    });
                    if aw <= bw {
                        pop_tail0(&mut nodes, x);
                        if aw == bw {
                            pop_tail1(&mut nodes, y);
                        } else {
                            nodes[y as usize].width = bw - w;
                        }
                    } else {
                        pop_tail1(&mut nodes, y);
                        nodes[x as usize].width = aw - w;
                    }
                } else if aw <= bw {
                    pop_tail0(&mut nodes, x);
                    nodes[x as usize].word = word;
                    if sy == IG_LIVE {
                        insert0(&mut nodes, y, x);
                        let yg0 = nodes[y as usize].gap0;
                        nodes[y as usize].gap0 = 0;
                        nodes[x as usize].gap0 = yg0;
                        if aw == bw {
                            cut0(&mut nodes, y);
                            pop_tail1(&mut nodes, y);
                        } else {
                            nodes[y as usize].width = bw - w;
                        }
                    } else {
                        let top = nodes[y as usize].coord + (bw - aw);
                        nodes[x as usize].state = IG_DONE_TOP;
                        nodes[x as usize].coord = top;
                        if aw == bw {
                            pop_tail1(&mut nodes, y);
                        } else {
                            nodes[y as usize].width = bw - w;
                        }
                    }
                } else {
                    pop_tail1(&mut nodes, y);
                    nodes[y as usize].word = word;
                    if sx == IG_LIVE {
                        insert1(&mut nodes, x, y);
                        let xg1 = nodes[x as usize].gap1;
                        nodes[x as usize].gap1 = 0;
                        nodes[y as usize].gap1 = xg1;
                        nodes[x as usize].width = aw - w;
                    } else {
                        let bot = nodes[x as usize].coord + (aw - bw);
                        nodes[y as usize].state = IG_DONE_BOT;
                        nodes[y as usize].coord = bot;
                        nodes[x as usize].width = aw - w;
                    }
                }
            }
        }
        assert_eq!(dom_rem, 0);
        assert_eq!(img_rem, 0);
        stats.steps = steps;
        let num_cons = cons.len() / 2;
        stats.rules = num_cons;

        done.sort_unstable_by_key(|b| b.top);

        let long_table = if edges.len() >= LONG_TABLE {
            edges[..LONG_TABLE].fill(0);
            &mut edges[..LONG_TABLE]
        } else {
            &mut [][..]
        };
        let mut short_table_arr = [0u32; SHORT_TABLE];
        let mut memo = vec![(0u32, 0u32); num_cons];
        let stack = &mut endpoint.stack;

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut bi = 0usize;
        let mut in_band = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let db = done[bi];
                let width = (end - k).min(db.width - in_band);
                let dst = db.bottom + in_band;
                let node_word = db.word;
                let code = if node_word == 0 {
                    if collect_meta {
                        rle_meta.raw_mass += width as usize;
                    }
                    a as u32
                } else {
                    let wid = node_word & CONS_ID_MASK;
                    let height = (node_word >> CONS_ID_BITS) as usize;
                    if height < INLINE {
                        let (arr, wlen) = flatten_short_slice(wid, &cons);
                        if collect_meta {
                            rle_meta.raw_mass += (width as usize) * (wlen + 1);
                        }
                        seal_short_word::<DEDUP_SHORT>(
                            arr,
                            wlen,
                            a as u8,
                            dst,
                            width,
                            collect_meta,
                            inline16,
                            lens,
                            &mut short_table_arr,
                            rle_meta,
                        )
                    } else {
                        let start = spelling.len();
                        let already = flatten_long_memo(wid, &cons, stack, spelling, &mut memo);
                        let wlen = spelling.len() - start;
                        if collect_meta {
                            rle_meta.raw_mass += (width as usize) * (wlen + 1);
                        }
                        seal_long_from_spelling(
                            start,
                            a as u8,
                            dst,
                            width,
                            already,
                            collect_meta,
                            spelling,
                            inline16,
                            lens,
                            long_table,
                            rle_meta,
                        )
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_band += width;
                k += width;
                if in_band == db.width {
                    bi += 1;
                    in_band = 0;
                }
            }
        }
        assert_eq!(bi, done.len());
        if collect_meta {
            rle_meta.valid = true;
        }
        cursors
    }

    // =========================================================================
    // ARM N5 V2: Coordinate-Only 12-Byte Strip Elimination + Lazy Word Build + Short Dedup
    // (Caches traced prefix per surviving node `id` so nodes spanning byte buckets aren't re-traced)
    // =========================================================================

    trait CoordLinks {
        const STRIDE: usize;
        const BOTTOM: usize;
        fn prev(a: &[u32], id: u32, side: usize) -> u32;
        fn next(a: &[u32], id: u32, side: usize) -> u32;
        fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32);
        fn set_next(a: &mut [u32], id: u32, side: usize, to: u32);
    }

    struct NarrowCoord;
    struct WideCoord;

    impl CoordLinks for NarrowCoord {
        const STRIDE: usize = 3;
        const BOTTOM: usize = 1;
        #[inline(always)]
        fn prev(a: &[u32], id: u32, side: usize) -> u32 {
            a[id as usize * 3 + side] & 0xFFFF
        }
        #[inline(always)]
        fn next(a: &[u32], id: u32, side: usize) -> u32 {
            a[id as usize * 3 + side] >> 16
        }
        #[inline(always)]
        fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
            let w = &mut a[id as usize * 3 + side];
            *w = (*w & 0xFFFF_0000) | to;
        }
        #[inline(always)]
        fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
            let w = &mut a[id as usize * 3 + side];
            *w = (*w & 0xFFFF) | (to << 16);
        }
    }

    impl CoordLinks for WideCoord {
        const STRIDE: usize = 5;
        const BOTTOM: usize = 2;
        #[inline(always)]
        fn prev(a: &[u32], id: u32, side: usize) -> u32 {
            a[id as usize * 5 + 2 * side]
        }
        #[inline(always)]
        fn next(a: &[u32], id: u32, side: usize) -> u32 {
            a[id as usize * 5 + 2 * side + 1]
        }
        #[inline(always)]
        fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
            a[id as usize * 5 + 2 * side] = to;
        }
        #[inline(always)]
        fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
            a[id as usize * 5 + 2 * side + 1] = to;
        }
    }

    struct CoordElim<'a, L: CoordLinks> {
        a: &'a mut [u32],
        nodes: u32,
        _links: std::marker::PhantomData<L>,
    }

    impl<'a, L: CoordLinks> CoordElim<'a, L> {
        #[inline(always)]
        fn width(&self, id: u32) -> u32 {
            self.a[id as usize * L::STRIDE + L::STRIDE - 1]
        }
        #[inline(always)]
        fn set_width(&mut self, id: u32, w: u32) {
            self.a[id as usize * L::STRIDE + L::STRIDE - 1] = w;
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

        #[inline(always)]
        fn node(&mut self, width: u32) -> u32 {
            let id = self.nodes;
            self.nodes += 1;
            self.set_width(id, width);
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

        fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
            let (mut left, mut taken) = (*remaining, *steps);
            while left != 0 {
                let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
                let (aw, bw) = (self.width(x), self.width(y));
                if SPIRALS && x != y {
                    if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                        let q = (aw - 1) / bw;
                        self.set_width(x, aw - q * bw);
                        left -= q * bw;
                        taken += q as usize;
                        continue;
                    }
                    if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                        let q = (bw - 1) / aw;
                        self.set_width(y, bw - q * aw);
                        left -= q * aw;
                        taken += q as usize;
                        continue;
                    }
                }
                let w = aw.min(bw);
                left -= w;
                taken += 1;
                if x == y {
                    self.pop_tail(x, 0);
                    self.pop_tail(x, 1);
                    continue;
                }
                if aw <= bw {
                    self.pop_tail(x, 0);
                    self.insert(y, x, 0);
                    if aw == bw {
                        self.cut(y, 0);
                        self.pop_tail(y, 1);
                    } else {
                        self.set_width(y, bw - w);
                    }
                } else {
                    self.pop_tail(y, 1);
                    self.insert(x, y, 1);
                    self.set_width(x, aw - w);
                }
            }
            (*remaining, *steps) = (left, taken);
        }
    }

    pub(super) fn run_n5_coord_lazy(
        k: &mut Kernel,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> [usize; 256] {
        k.rle_meta.reset();
        let most = Kernel::nodes_most(ns);
        if k.wide(ns) {
            run_n5_coord_lazy_with::<WideCoord>(k, ns, n, thin, stats, most)
        } else {
            run_n5_coord_lazy_with::<NarrowCoord>(k, ns, n, thin, stats, most)
        }
    }

    fn run_n5_coord_lazy_with<L: CoordLinks>(
        kernel: &mut Kernel,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> [usize; 256] {
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            tiles,
            directory,
            ..
        } = kernel;
        let collect_meta = rle_meta.enabled;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = CoordElim::<L> {
            a: arena,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width);
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0u32;
        let mut cum_ret = 0u32;
        let mut fb = 0usize;
        tiles.clear();
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                if collect_meta {
                    while fb < 256 && rle_meta.first[fb] <= x {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && rle_meta.first[fb] < s.from {
                        rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                        fb += 1;
                    }
                    cum_ret += s.from - x;
                }
                tiles.push(crate::open::Tile {
                    end: s.from,
                    delta: 0,
                    symbol: crate::open::TERMINAL,
                });
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            tiles.push(crate::open::Tile {
                end: s.from + s.width,
                delta: s.to.wrapping_sub(s.from),
                symbol: u16::from(s.byte),
            });
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            if collect_meta {
                while fb < 256 && rle_meta.first[fb] <= x {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
                while fb < 256 && rle_meta.first[fb] < n {
                    rle_meta.ret_start[fb] = cum_ret + (rle_meta.first[fb] - x);
                    fb += 1;
                }
                cum_ret += n - x;
            }
            tiles.push(crate::open::Tile {
                end: n,
                delta: 0,
                symbol: crate::open::TERMINAL,
            });
            widest = widest.max(n - x);
            let id = e.node(n - x);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        if collect_meta {
            while fb <= 256 {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x);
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
        e.assign_bottom(stats.retained as u32);
        let live_nodes_words = L::STRIDE * e.nodes as usize;

        directory.clear();
        let mut ti = 0usize;
        for px in (0..n).step_by(crate::open::PAGE) {
            while tiles[ti].end <= px {
                ti += 1;
            }
            directory.push(ti as u32);
        }

        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let (live, _tail) = arena.split_at_mut(live_nodes_words);
        let mut long_table_arr = [0u32; LONG_TABLE];
        let mut short_table_arr = [0u32; SHORT_TABLE];

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;

        let mut img_si = 0usize;
        let mut img_x = 0u32;
        let mut img_gap_end = 0u32;
        let advance_img_gap = |img_si: &mut usize, img_x: &mut u32, img_gap_end: &mut u32| {
            while *img_x >= *img_gap_end {
                if *img_si < ns {
                    let idx = image_order[*img_si] as usize;
                    let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                    if *img_x < s.to {
                        *img_gap_end = s.to;
                        break;
                    }
                    *img_x = s.to + s.width;
                    *img_si += 1;
                } else {
                    *img_gap_end = n;
                    break;
                }
            }
        };

        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                advance_img_gap(&mut img_si, &mut img_x, &mut img_gap_end);
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k)
                    .min(node_width - in_node)
                    .min(img_gap_end - img_x);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;

                let start = spelling.len();
                let mut cur = img_x;
                loop {
                    let mut q = directory[cur as usize / crate::open::PAGE] as usize;
                    while cur >= tiles[q].end {
                        q += 1;
                    }
                    let t = tiles[q];
                    if t.symbol == crate::open::TERMINAL {
                        break;
                    }
                    spelling.push(t.symbol as u8);
                    cur = cur.wrapping_add(t.delta);
                }
                let wlen = spelling.len() - start;
                if wlen > 0 {
                    spelling[start..].reverse();
                }
                if collect_meta {
                    rle_meta.raw_mass += (width as usize) * (wlen + 1);
                }
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < INLINE {
                    let mut arr = [0u8; INLINE];
                    arr[..wlen].copy_from_slice(&spelling[start..]);
                    spelling.truncate(start);
                    seal_short_word::<true>(
                        arr,
                        wlen,
                        a as u8,
                        dst,
                        width,
                        collect_meta,
                        inline16,
                        lens,
                        &mut short_table_arr,
                        rle_meta,
                    )
                } else {
                    seal_long_from_spelling(
                        start,
                        a as u8,
                        dst,
                        width,
                        true,
                        collect_meta,
                        spelling,
                        inline16,
                        lens,
                        &mut long_table_arr,
                        rle_meta,
                    )
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                img_x += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        if collect_meta {
            rle_meta.valid = true;
        }
        cursors
    }
}
