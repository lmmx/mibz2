//! Out-scratch flat spelling (research feature `out-scratch-flat`; investigation
//! `decoder-composition--osf-production-port`, from `OutScratchFlat` in
//! `research/composition-probes/out-tail-packed-tour-inline-flat`, #3200).
//!
//! The elimination of [`super::Kernel::induced`] on the same node arena in `edges`, except that
//! a step spells its word at once onto a flat tape, and the tape is the dead tail of the block's
//! own output buffer (past the queues `outq` filled), so it costs no allocation and no memset.
//! The bands are then read off the nodes: a word shorter than `INLINE` is sealed inline, a long
//! word is copied into `spelling` in the stock `long_slot` format, sharing an earlier copy when
//! a 1,024-entry table in dead `edges` finds the same bytes (long words only).
//!
//! **The fallback is exact and inside Open.** When the tail is too small to hold a tape, or a
//! block's words overflow it, the construction returns `None` before it writes any band, code or
//! spelling, and the caller builds the block with `induced_inline_short`: the stock elimination
//! and rules, short words inline without hashing, long words deduplicated the same way. Either
//! construction yields the same block bytes; the dictionaries may number codes differently.
//!
//! Safe Rust only.

#![allow(clippy::too_many_arguments)]

// The overlay this is ported from was appended to the end of `endpoint.rs`; importing the
// endpoint's scope keeps every name it used resolving to the same item
use super::*;

const FLAT_SPACE: usize = 1 << 19; // 512 KiB
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
const FLAT_ESC: usize = 8191;

#[inline(always)]
fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

/// Slice-backed immediate flat-tape arena using dead `out[outq_end..]` during `induced()`.
/// Eliminates the permanent 512 KiB `self.spelling` allocation and avoids any 512 KiB zero-fill:
/// only `v[..256]` is initialized; `seal_compact` emits short words directly into `inline16` and
/// copies/dedups only the ~6% `LONG` words into L2-resident `self.spelling`.
struct FlatSlice<'a> {
    v: &'a mut [u8],
    limit: usize,
    stop: usize,
    failed: bool,
}

impl<'a> FlatSlice<'a> {
    fn create(v: &'a mut [u8]) -> Option<Self> {
        let limit = v.len().saturating_sub(32).min(FLAT_SPACE);
        if limit < 4096 {
            return None;
        }
        for (x, b) in v[..256].iter_mut().enumerate() {
            *b = x as u8;
        }
        Some(Self {
            v,
            limit,
            stop: 256,
            failed: false,
        })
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
        if stop > self.limit {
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
    fn bytes(&self, p: usize, n: usize) -> &[u8] {
        &self.v[p..p + n]
    }

    #[inline(always)]
    fn short_array(&self, p: usize) -> [u8; INLINE] {
        self.v[p..p + INLINE].try_into().unwrap()
    }
}

#[inline]
fn begin_inline_reset(reserve: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    inline16.clear();
    lens.clear();
    if reserve > inline16.capacity() {
        inline16.reserve_exact(reserve);
        lens.reserve_exact(reserve);
    }
    inline16.resize(256, [0; INLINE]);
    for (b, slot) in inline16.iter_mut().enumerate() {
        slot[0] = b as u8;
    }
    lens.resize(256, 1);
}

#[inline(always)]
fn long_hash(bytes: &[u8]) -> u64 {
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(bytes.len() - 8);
    let middle = part(bytes.len() / 2 - 4);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

impl Kernel {
    /// Inline-Short No-Hash + LONG-Only Dedup (`IF_SH`) + optional zero-alloc `RankCode` (`RK_IF_SH`).
    pub(super) fn induced_inline_short(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_inline_short_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_inline_short_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    fn induced_inline_short_with<L: Links>(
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

        // Compact 1024-entry (4 KiB) LONG-only dedup table in dead edges header/tail
        // (6x smaller than stock's 24 KiB pairs+contents memset!)
        const LONG_TABLE: usize = 1024;
        let (base, top, nodes) = (e.base, e.top, e.nodes);
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(top);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };
        let mut e = Elim::<L> {
            a: live,
            base,
            top,
            nodes,
            _links: std::marker::PhantomData,
        };
        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);

        let stack = &mut endpoint.stack;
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
                    let wid = node_word & ID_MASK;
                    let height = (node_word >> ID_BITS) as usize;
                    if height < INLINE {
                        // FAST PATH (~94% of bands): zero pairs/contents hash, zero spelling writes!
                        let mut bytes = e.short_payload(wid).to_le_bytes();
                        bytes[height] = a as u8;
                        let code = lens.len() as u32;
                        inline16.push(bytes);
                        lens.push((height + 1) as u8);
                        code
                    } else {
                        // LONG PATH (~6% of bands): keep 43.5 KiB L2-resident LONG dedup!
                        let start = spelling.len();
                        let memoized = e.a[e.rule(wid) + 3] != u32::MAX;
                        e.append(wid, stack, spelling);
                        spelling.push(a as u8);
                        if !long_table.is_empty() {
                            let bytes = &spelling[start..];
                            let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                            let old = long_table[idx] as usize;
                            if old != 0
                                && lens[old] == LONG
                                && super::super::long_word(&inline16[old], spelling) == bytes
                            {
                                if memoized {
                                    spelling.truncate(start);
                                } else {
                                    spelling.pop();
                                }
                                old as u32
                            } else {
                                let code = lens.len() as u32;
                                inline16.push(super::super::long_slot(
                                    start as u32,
                                    spelling.len() as u32,
                                ));
                                lens.push(LONG);
                                long_table[idx] = code;
                                code
                            }
                        } else {
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            code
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

        cursors
    }

    /// Out-Scratch FlatElim (`OSF` / `RK_OSF`): runs `FlatSliceElim` directly inside dead
    /// `out[outq_end..]` (zero permanent 512 KiB `self.spelling` allocation, zero 512 KiB memset),
    /// then seals short words directly into `inline16` and copies+dedups only surviving `LONG`
    /// words into compact L2-resident `self.spelling` (`FLAT_LONG = false`, `+0 KiB` RSS).
    /// Cleanly falls back to `induced_inline_short` if `out[outq_end..]` is too small.
    pub(in crate::open) fn induced_out_scratch_flat(
        &mut self,
        ns: usize,
        n: u32,
        first: &[u32; 256],
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        self.rle_meta.reset();
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide>(ns, n, first, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with::<Narrow>(
                ns,
                n,
                first,
                thin,
                stats,
                most,
                scratch_out,
            )
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.rle_meta.reset();
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }

    fn induced_out_scratch_flat_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        first: &[u32; 256],
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = FlatSliceElim::<L> {
            a: arena,
            tape,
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
        let mut x = 0u32;
        let mut cum_ret = 0u32;
        let mut fb = 0usize;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                if collect_meta {
                    while fb < 256 && first[fb] <= x {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && first[fb] < s.from {
                        rle_meta.ret_start[fb] = cum_ret + (first[fb] - x);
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
                while fb < 256 && first[fb] <= x {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
                while fb < 256 && first[fb] < n {
                    rle_meta.ret_start[fb] = cum_ret + (first[fb] - x);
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
        let tape = e.tape;
        // `hdr` (`edges[0..4*ns]`) is dead now that nodes are built; reuse for 4 KiB LONG dedup!
        const LONG_TABLE: usize = 1024;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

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
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let (p, wlen) = tape.get(node_word);
                if collect_meta {
                    rle_meta.raw_mass += (width as usize) * (wlen + 1);
                }
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < INLINE {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    let code = lens.len() as u32;
                    if collect_meta {
                        let ab = a as u8;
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
                                .push(super::super::interval_rle::SuffixBand {
                                    dst,
                                    span: width,
                                    a: ab,
                                    max_j,
                                });
                        }
                        if wlen >= 4
                            && super::super::interval_rle::swar_u128_has_interior_quartet(
                                arr,
                                wlen + 1,
                            )
                        {
                            rle_meta.interior_bands.push(
                                super::super::interval_rle::InteriorBand {
                                    dst,
                                    span: width,
                                    code,
                                },
                            );
                        }
                    }
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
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
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            (old as u32, (old_raw >> 16) as u8)
                        } else {
                            let flags = if collect_meta {
                                super::super::interval_rle::scan_long_word_flags(bytes)
                            } else {
                                0
                            };
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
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
                            super::super::interval_rle::scan_long_word_flags(bytes)
                        } else {
                            0
                        };
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        (code, flags)
                    };
                    if collect_meta {
                        let suff = long_flags & 7;
                        if suff >= 2 {
                            rle_meta
                                .suffix_bands
                                .push(super::super::interval_rle::SuffixBand {
                                    dst,
                                    span: width,
                                    a: a as u8,
                                    max_j: suff,
                                });
                        }
                        if (long_flags >> 3) != 0 {
                            rle_meta.interior_bands.push(
                                super::super::interval_rle::InteriorBand {
                                    dst,
                                    span: width,
                                    code,
                                },
                            );
                        }
                    }
                    code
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

        Some(cursors)
    }
}

struct FlatSliceElim<'a, 'b, L: Links> {
    a: &'a mut [u32],
    tape: FlatSlice<'b>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, 'b, L: Links> FlatSliceElim<'a, 'b, L> {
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
