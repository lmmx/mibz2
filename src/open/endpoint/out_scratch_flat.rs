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
//! Safe Rust except the `Narrow` elimination without spirals (`eliminate_narrow`), whose
//! raw-pointer loop carries its own B5 safety argument.

#![allow(clippy::too_many_arguments)]

// The overlay this is ported from was appended to the end of `endpoint.rs`; importing the
// endpoint's scope keeps every name it used resolving to the same item
use super::*;

#[cfg(feature = "elim-pair33")]
mod pairs;
#[cfg(feature = "retained-ranks")]
mod retained;

/// Retained rows, the strips of each byte, and the strips themselves where the arena is built
/// from them with its RLE1 candidates
#[cfg(feature = "retained-ranks")]
type Retained<'a> = (u32, &'a [u32; 256], Option<&'a [u32]>);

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
    if inline16.len() >= 256 && lens.len() >= 256 {
        inline16.truncate(256);
        lens.truncate(256);
        if reserve > inline16.capacity() {
            inline16.reserve_exact(reserve - 256);
            lens.reserve_exact(reserve - 256);
        }
        return;
    }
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

#[inline(always)]
fn long_hash_tape_plus_byte(base: &[u8], last_byte: u8) -> u64 {
    // Hash `base || [last_byte]` directly from the tape without copying into `spelling`.
    // Requires `base.len() >= INLINE` (16), so `mid_i = (base.len() + 1) / 2 - 4` satisfies
    // `mid_i >= 4` and `mid_i + 8 <= base.len()`.
    let n = base.len() + 1;
    let low = u64::from_le_bytes(base[0..8].try_into().unwrap());
    let high = (u64::from_le_bytes(base[base.len() - 8..base.len()].try_into().unwrap()) >> 8)
        | ((last_byte as u64) << 56);
    let mid_i = n / 2 - 4;
    let middle = u64::from_le_bytes(base[mid_i..mid_i + 8].try_into().unwrap());
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

impl Kernel {
    /// Inline-Short No-Hash + LONG-Only Dedup (`IF_SH`) + optional zero-alloc `RankCode` (`RK_IF_SH`).
    pub(in crate::open) fn induced_inline_short(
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
            kernel_hit!(ElimSpiral);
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
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        self.rle_meta.reset();
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide>(
                ns,
                n,
                thin,
                stats,
                most,
                scratch_out,
                #[cfg(feature = "retained-ranks")]
                None,
            )
        } else {
            self.induced_out_scratch_flat_with::<Narrow>(
                ns,
                n,
                thin,
                stats,
                most,
                scratch_out,
                #[cfg(feature = "retained-ranks")]
                None,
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

    /// Direct retained-rank `Narrow` construction on `edges[0..3*ns]` (holding `[from, thin_before,
    /// (w << 8) | c]`). Returns `None` without modifying `edges[0..3*ns]` if the block requires
    /// `Wide` links or if `scratch_out` is too small / overflows the flat tape, so the caller can
    /// reconstruct classic `strips_raw` + `image_order` and fall back to `induced_inline_short`.
    #[cfg(feature = "retained-ranks")]
    pub(in crate::open) fn induced_rank_edges(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        thick: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        if self.wide(ns) {
            return None;
        }
        self.rle_meta.reset();
        let most = Self::nodes_most(ns);
        let res = self.induced_out_scratch_flat_with::<Narrow>(
            ns,
            n,
            thin,
            stats,
            most,
            scratch_out,
            Some((m, thick, None)),
        );
        if res.is_none() {
            self.rle_meta.reset();
            self.bands.clear();
            self.spelling.clear();
        }
        res
    }

    #[cfg(all(feature = "retained-ranks", target_arch = "x86_64"))]
    pub(in crate::open) fn induced_position_edges(
        &mut self,
        strips: &[u32],
        n: u32,
        m: u32,
        thin: &[u32; 256],
        thick: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let ns = strips.len() / 3;
        if self.wide(ns) {
            return None;
        }
        self.rle_meta.reset();
        let most = Self::nodes_most(ns);
        let res = self.induced_out_scratch_flat_with::<Narrow>(
            ns,
            n,
            thin,
            stats,
            most,
            scratch_out,
            Some((m, thick, Some(strips))),
        );
        if res.is_none() {
            self.rle_meta.reset();
            self.bands.clear();
            self.spelling.clear();
        }
        res
    }

    fn induced_out_scratch_flat_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
        #[cfg(feature = "retained-ranks")] rank: Option<Retained<'_>>,
    ) -> Option<[usize; 256]> {
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            #[cfg(feature = "elim-pair33")]
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            elim_avx2,
            ..
        } = self;
        let collect_meta = rle_meta.enabled;
        let nodes_words = L::STRIDE * most;
        #[cfg(feature = "retained-ranks")]
        let hdr_words = if rank.is_some() { 5 * ns } else { 4 * ns };
        #[cfg(not(feature = "retained-ranks"))]
        let hdr_words = 4 * ns;
        assert!(edges.len() >= hdr_words + nodes_words);
        #[cfg(feature = "atlas-elim-v6c")]
        assert!(255 <= tape.limit);
        let (hdr, arena) = edges.split_at_mut(hdr_words);
        let mut e = FlatSliceElim::<L> {
            a: arena,
            tape,
            nodes: 0,
            avx2: *elim_avx2,
            _links: std::marker::PhantomData,
        };
        let mut removed_mass = 0u32;
        #[cfg(feature = "retained-ranks")]
        let direct = rank.map(|(m, thick, borrowed)| {
            assert_eq!(L::STRIDE, 4);
            if let Some(strips) = borrowed {
                assert!(collect_meta);
                let (count, width, skip) = retained::position_nodes(
                    ns,
                    n,
                    m,
                    thin,
                    thick,
                    strips,
                    hdr,
                    e.a,
                    e.tape.limit,
                    rle_meta,
                );
                let result = (count, width);
                removed_mass = skip;
                return result;
            }
            let (strips_raw, image) = hdr.split_at_mut(3 * ns);
            retained::rank_nodes_from_edges(
                ns,
                n,
                m,
                thin,
                thick,
                strips_raw,
                image,
                e.a,
                e.tape.limit,
                #[cfg(feature = "program-ranks")]
                collect_meta
                    .then(|| retained::Starts::new(&rle_meta.first, &mut rle_meta.ret_start)),
            )
        });
        #[cfg(not(feature = "retained-ranks"))]
        let direct: Option<(u32, u32)> = None;
        let widest = if let Some((nodes, w)) = direct {
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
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
            widest
        };
        let (mut remaining, mut steps) = (n - removed_mass, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            kernel_hit!(ElimSpiral);
            e.eliminate::<true>(&mut remaining, &mut steps);
            stats.steps = steps;
            if e.tape.failed {
                return None;
            }
            e.assign_bottom(stats.retained as u32);
        } else {
            #[cfg(all(feature = "elim-pair33", target_endian = "little"))]
            let used_pairs = if L::STRIDE == Narrow::STRIDE && L::BOTTOM == Narrow::BOTTOM {
                debug_assert!(e.narrow_sound());
                endpoint.pairs.clear();
                #[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri)))]
                if crate::Kernels::detect().avx2 {
                    unsafe {
                        e.eliminate_narrow_pair33_bm8_avx2(
                            &mut endpoint.pairs,
                            &mut remaining,
                            &mut steps,
                        );
                    }
                } else {
                    unsafe {
                        e.eliminate_narrow_pair33::<16>(
                            &mut endpoint.pairs,
                            &mut remaining,
                            &mut steps,
                        );
                    }
                }
                #[cfg(not(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri))))]
                unsafe {
                    e.eliminate_narrow_pair33::<16>(
                        &mut endpoint.pairs,
                        &mut remaining,
                        &mut steps,
                    );
                }
                true
            } else {
                e.eliminate_plain(&mut remaining, &mut steps);
                false
            };
            #[cfg(not(all(feature = "elim-pair33", target_endian = "little")))]
            {
                e.eliminate_plain(&mut remaining, &mut steps);
            }
            stats.steps = steps;
            if e.tape.failed {
                return None;
            }
            #[cfg(all(feature = "elim-pair33", target_endian = "little"))]
            if used_pairs {
                #[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri)))]
                let copy32 = crate::Kernels::detect().avx2;
                #[cfg(not(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri))))]
                let copy32 = false;
                if copy32 {
                    e.assign_bottom_pairs::<32>(&mut endpoint.pairs, stats.retained as u32);
                } else {
                    e.assign_bottom_pairs::<16>(&mut endpoint.pairs, stats.retained as u32);
                }
                if e.tape.failed {
                    return None;
                }
            } else {
                e.assign_bottom(stats.retained as u32);
            }
            #[cfg(not(all(feature = "elim-pair33", target_endian = "little")))]
            e.assign_bottom(stats.retained as u32);
        }
        let live_nodes_words = L::STRIDE * e.nodes as usize;
        let tape = e.tape;
        // `hdr` (`edges[0..hdr_words]`) is dead now that nodes are built; reuse for 4 KiB LONG dedup!
        const LONG_TABLE: usize = 1024;
        let (header, arena) = edges.split_at_mut(hdr_words);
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

        let collect_flags = collect_meta && !rle_meta.positioned;
        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        if !collect_flags && !long_table.is_empty() {
            let mut extra_mass = 0usize;
            for a in 0..256 {
                cursors[a] = bands.len();
                let end = k + thin[a];
                while k < end {
                    let base = id as usize * L::STRIDE;
                    let node_width = live[base + L::STRIDE - 2];
                    let node_word = live[base + L::STRIDE - 1];
                    let width = (end - k).min(node_width - in_node);
                    assert!(width > 0);
                    let dst = live[base + L::BOTTOM] + in_node;
                    let code = if node_word == 0 {
                        a as u32
                    } else {
                        let (p, wlen) = tape.get(node_word);
                        extra_mass += (width as usize) * wlen;
                        if wlen < INLINE {
                            let mut arr = tape.short_array(p);
                            arr[wlen] = a as u8;
                            let code = lens.len() as u32;
                            inline16.push(arr);
                            lens.push((wlen + 1) as u8);
                            code
                        } else {
                            seal_long_word_into_dict(
                                tape.bytes(p, wlen),
                                a as u8,
                                long_table,
                                inline16,
                                lens,
                                spelling,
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
            if collect_meta {
                rle_meta.raw_mass += k as usize + extra_mass;
            }
        } else {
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
                        if collect_flags {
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
                                let flags = if collect_flags {
                                    super::super::interval_rle::scan_long_word_flags(bytes)
                                } else {
                                    0
                                };
                                let code = lens.len() as u32;
                                inline16.push(super::super::long_slot(
                                    start as u32,
                                    spelling.len() as u32,
                                ));
                                lens.push(LONG);
                                if !collect_meta {
                                    long_table[idx] = code;
                                } else if code < 65_536 {
                                    long_table[idx] = (u32::from(flags) << 16) | code;
                                }
                                (code, flags)
                            }
                        } else {
                            let flags = if collect_flags {
                                let bytes = &spelling[start..];
                                super::super::interval_rle::scan_long_word_flags(bytes)
                            } else {
                                0
                            };
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            (code, flags)
                        };
                        if collect_flags {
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
        }
        assert_eq!(id, 0);
        if collect_meta {
            rle_meta.valid = true;
        }

        Some(cursors)
    }

    /// Fused `elim -> seal + wire` (`D5` / `atlas-fused-seal-wire`): runs `FlatSliceElim::<Narrow>`
    /// in `endpoint.arena` (strictly disjoint from `self.edges`), then seals surviving nodes
    /// directly into `self.edges[..m]` via `outq::ReaderOf` without writing or reading `self.bands`.
    /// Returns `([0; 256], Some(band_count))` when fused wiring succeeded, or `(cursors, None)`
    /// when it fell back cleanly to unfused `seal` + `wire_fwd_edges` / `wire_xor_edges` or
    /// `induced_inline_short`.
    #[cfg(feature = "atlas-fused-seal-wire")]
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn induced_out_scratch_flat_fused<
        const CHUNK: usize,
        const STRIDE: usize,
    >(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        #[cfg(feature = "retained-ranks")] rank: Option<&[u32; 256]>,
        stats: &mut Counts,
        queues_out: &[u8],
        heads: &super::super::outq::Heads,
        scratch_out: &mut [u8],
    ) -> Option<([usize; 256], Option<usize>)> {
        self.rle_meta.reset();
        let most = Self::nodes_most(ns);
        let res = self.induced_out_scratch_flat_fused_narrow::<CHUNK, STRIDE>(
            ns,
            n,
            m,
            thin,
            #[cfg(feature = "retained-ranks")]
            rank,
            stats,
            most,
            queues_out,
            heads,
            scratch_out,
        );
        match res {
            Some(v) => Some(v),
            None => {
                self.rle_meta.reset();
                self.bands.clear();
                self.spelling.clear();
                #[cfg(feature = "retained-ranks")]
                if rank.is_some() {
                    return None;
                }
                Some((self.induced_inline_short(ns, n, thin, stats), None))
            }
        }
    }

    #[cfg(feature = "atlas-fused-seal-wire")]
    #[allow(clippy::too_many_arguments)]
    fn induced_out_scratch_flat_fused_narrow<const CHUNK: usize, const STRIDE: usize>(
        &mut self,
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        #[cfg(feature = "retained-ranks")] rank: Option<&[u32; 256]>,
        stats: &mut Counts,
        most: usize,
        queues_out: &[u8],
        heads: &super::super::outq::Heads,
        scratch_out: &mut [u8],
    ) -> Option<([usize; 256], Option<usize>)> {
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            spill,
            elim_avx2,
            ..
        } = self;
        let nodes_words = Narrow::STRIDE * most;
        #[cfg(feature = "retained-ranks")]
        let hdr_words = if rank.is_some() { 5 * ns } else { 4 * ns };
        #[cfg(not(feature = "retained-ranks"))]
        let hdr_words = 4 * ns;
        assert!(edges.len() >= hdr_words);
        if endpoint.arena.len() < nodes_words {
            endpoint.arena.resize(nodes_words, 0);
        }
        #[cfg(feature = "atlas-elim-v6c")]
        assert!(255 <= tape.limit);
        let mut e = FlatSliceElim::<Narrow> {
            a: &mut endpoint.arena[..nodes_words],
            tape,
            nodes: 0,
            avx2: *elim_avx2,
            _links: std::marker::PhantomData,
        };
        #[cfg(feature = "retained-ranks")]
        let direct = rank.map(|thick| {
            let (strips_raw, image) = edges[..hdr_words].split_at_mut(3 * ns);
            retained::rank_nodes_from_edges(
                ns,
                n,
                m,
                thin,
                thick,
                strips_raw,
                image,
                e.a,
                e.tape.limit,
                #[cfg(feature = "program-ranks")]
                None,
            )
        });
        #[cfg(not(feature = "retained-ranks"))]
        let direct: Option<(u32, u32)> = None;
        let widest = if let Some((nodes, w)) = direct {
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            let (strips_raw, image_order) = edges[..4 * ns].split_at(3 * ns);
            e.node(0, 0);
            let mut widest = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, flat_atom(s.byte));
                widest = widest.max(s.width);
            }
            let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
            let mut x = 0u32;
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
        };
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        let non_empty_live = if spirals {
            kernel_hit!(ElimSpiral);
            e.eliminate::<true>(&mut remaining, &mut steps);
            stats.steps = steps;
            if e.tape.failed {
                return None;
            }
            e.assign_bottom_counting(stats.retained as u32)
        } else {
            #[cfg(all(feature = "elim-pair33", target_endian = "little"))]
            {
                debug_assert!(e.narrow_sound());
                endpoint.pairs.clear();
                #[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri)))]
                let copy32 = crate::Kernels::detect().avx2;
                #[cfg(not(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri))))]
                let copy32 = false;
                if copy32 {
                    #[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri)))]
                    unsafe {
                        e.eliminate_narrow_pair33_bm8_avx2(
                            &mut endpoint.pairs,
                            &mut remaining,
                            &mut steps,
                        );
                    }
                } else {
                    unsafe {
                        e.eliminate_narrow_pair33::<16>(
                            &mut endpoint.pairs,
                            &mut remaining,
                            &mut steps,
                        );
                    }
                }
                stats.steps = steps;
                if e.tape.failed {
                    return None;
                }
                let count = if copy32 {
                    e.assign_bottom_counting_pairs::<32>(&mut endpoint.pairs, stats.retained as u32)
                } else {
                    e.assign_bottom_counting_pairs::<16>(&mut endpoint.pairs, stats.retained as u32)
                };
                if e.tape.failed {
                    return None;
                }
                count
            }
            #[cfg(not(all(feature = "elim-pair33", target_endian = "little")))]
            {
                e.eliminate_plain(&mut remaining, &mut steps);
                stats.steps = steps;
                if e.tape.failed {
                    return None;
                }
                e.assign_bottom_counting(stats.retained as u32)
            }
        };
        let live_nodes_words = Narrow::STRIDE * e.nodes as usize;
        let tape = e.tape;
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        // Conservative upper bound on dictionary length: 256 literals + each non-empty live node
        // + at most 255 byte-boundary splits (rounded up to 256).
        let max_words = 256 + non_empty_live + 256;
        let can_fuse = (max_words - 1) <= (u32::MAX >> bits) as usize
            && (m < 65_536 || super::super::lanes::fits(false, max_words, m, bits));

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let (live, tail) = endpoint.arena.split_at_mut(live_nodes_words);
        const LONG_TABLE: usize = 1024;
        let mut stack_lt = [0u32; LONG_TABLE];
        let long_table: &mut [u32] = if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut stack_lt[..]
        };

        if !can_fuse {
            // Unfused seal into `bands`, reading `live` directly from `endpoint.arena` (no re-elim).
            let mut cursors = [0; 256];
            let mut id = Narrow::next(live, 0, 0);
            let mut in_node = 0;
            let mut k = 0;
            for a in 0..256 {
                cursors[a] = bands.len();
                let end = k + thin[a];
                while k < end {
                    let node_width = live[id as usize * 4 + 2];
                    let node_word = live[id as usize * 4 + 3];
                    let width = (end - k).min(node_width - in_node);
                    assert!(width > 0);
                    let dst = live[id as usize * 4 + 1] + in_node;
                    let code = seal_word_into_dict(
                        node_word, a as u8, &tape, long_table, inline16, lens, spelling,
                    );
                    bands.push(Band::new(k + width, dst, code));
                    in_node += width;
                    k += width;
                    if in_node == node_width {
                        id = Narrow::next(live, id, 0);
                        in_node = 0;
                    }
                }
            }
            assert_eq!(id, 0);
            return Some((cursors, None));
        }

        if edges.len() < m as usize {
            edges.resize(m as usize, 0);
        }
        let m_usize = m as usize;
        let nbands = {
            #[cfg(all(target_arch = "x86_64", not(miri)))]
            if crate::Kernels::detect().avx2 {
                // SAFETY: `Kernels::detect().avx2` confirmed AVX2 on the running CPU.
                unsafe {
                    seal_fused_avx2::<CHUNK, STRIDE>(
                        live,
                        &tape,
                        thin,
                        queues_out,
                        spill,
                        heads,
                        bits,
                        long_table,
                        inline16,
                        lens,
                        spelling,
                        &mut edges[..m_usize],
                    )
                }
            } else {
                seal_fused_portable::<CHUNK, STRIDE>(
                    live,
                    &tape,
                    thin,
                    queues_out,
                    spill,
                    heads,
                    bits,
                    long_table,
                    inline16,
                    lens,
                    spelling,
                    &mut edges[..m_usize],
                )
            }
            #[cfg(not(all(target_arch = "x86_64", not(miri))))]
            seal_fused_portable::<CHUNK, STRIDE>(
                live,
                &tape,
                thin,
                queues_out,
                spill,
                heads,
                bits,
                long_table,
                inline16,
                lens,
                spelling,
                &mut edges[..m_usize],
            )
        };
        debug_assert!(lens.len() <= max_words);
        debug_assert!(lens.len() - 1 <= (u32::MAX >> bits) as usize);
        debug_assert!(m < 65_536 || super::super::lanes::fits(false, lens.len(), m, bits));
        Some(([0; 256], Some(nbands)))
    }
}

#[inline]
fn seal_long_word_into_dict(
    base: &[u8],
    ab: u8,
    long_table: &mut [u32],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let wlen = base.len();
    let idx = long_hash_tape_plus_byte(base, ab) as usize & (long_table.len() - 1);
    let old = long_table[idx] as usize;
    if old != 0 && lens[old] == LONG {
        let ow = super::super::long_word(&inline16[old], spelling);
        if ow.len() == wlen + 1 && ow[wlen] == ab && &ow[..wlen] == base {
            return old as u32;
        }
    }
    let start = spelling.len();
    spelling.extend_from_slice(base);
    spelling.push(ab);
    let code = lens.len() as u32;
    inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
    lens.push(LONG);
    long_table[idx] = code;
    code
}

/// Seal one node's word + terminating byte `a` into `(inline16, lens, spelling)` using
/// `node_word == 0` literal fast path and a cold out-of-line helper for long words.
#[cfg(feature = "atlas-fused-seal-wire")]
#[inline(always)]
fn seal_word_into_dict(
    node_word: u32,
    ab: u8,
    tape: &FlatSlice<'_>,
    long_table: &mut [u32],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> u32 {
    if node_word == 0 {
        return ab as u32;
    }
    let (p, wlen) = tape.get(node_word);
    if wlen == 0 {
        ab as u32
    } else if wlen < INLINE {
        let mut arr = tape.short_array(p);
        arr[wlen] = ab;
        let code = lens.len() as u32;
        inline16.push(arr);
        lens.push((wlen + 1) as u8);
        code
    } else {
        seal_long_word_into_dict(
            tape.bytes(p, wlen),
            ab,
            long_table,
            inline16,
            lens,
            spelling,
        )
    }
}

/// Fused seal + branchless AVX2 forward wiring (`D5` / `atlas-fused-seal-wire`).
///
/// # Safety (B5)
/// - Caller has verified `avx2` is available on the running x86-64 CPU.
/// - `ReaderOf::wire_with` guarantees `cur.len() >= 2 * span` before invoking `wire_band_avx2`.
/// - `dst + span <= edges.len()` is checked by `ReaderOf::wire_with`'s `&mut edges[dst..dst + span]`
///   and `wire_band_avx2` checks `dst + 16 <= edges_len` / `dst + 8 <= edges_len` before masked stores.
#[cfg(all(feature = "atlas-fused-seal-wire", target_arch = "x86_64", not(miri)))]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn seal_fused_avx2<const CHUNK: usize, const STRIDE: usize>(
    live: &[u32],
    tape: &FlatSlice<'_>,
    thin: &[u32; 256],
    queues_out: &[u8],
    spill: &super::super::outq::Spill,
    heads: &super::super::outq::Heads,
    bits: u32,
    long_table: &mut [u32],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
    edges: &mut [u32],
) -> usize {
    let edges_len = edges.len();
    let mut id = Narrow::next(live, 0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    let mut nbands = 0usize;
    for (a, &tc) in thin.iter().enumerate() {
        if tc == 0 {
            continue;
        }
        let mut queue =
            super::super::outq::ReaderOf::<CHUNK, STRIDE>::new(queues_out, spill, heads, a);
        let end = k + tc;
        while k < end {
            let node_width = live[id as usize * 4 + 2];
            let node_word = live[id as usize * 4 + 3];
            let width = (end - k).min(node_width - in_node);
            assert!(width > 0);
            let dst = (live[id as usize * 4 + 1] + in_node) as usize;
            let code = seal_word_into_dict(
                node_word, a as u8, tape, long_table, inline16, lens, spelling,
            );
            let wu = width as usize;
            queue.wire_with(edges, dst, wu, code << bits, |edges, cur, hi| {
                super::super::wire_band_avx2(edges, cur, dst, wu, hi, edges_len);
            });
            nbands += 1;
            in_node += width;
            k += width;
            if in_node == node_width {
                id = Narrow::next(live, id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    nbands
}

#[cfg(feature = "atlas-fused-seal-wire")]
#[inline(never)]
fn seal_fused_portable<const CHUNK: usize, const STRIDE: usize>(
    live: &[u32],
    tape: &FlatSlice<'_>,
    thin: &[u32; 256],
    queues_out: &[u8],
    spill: &super::super::outq::Spill,
    heads: &super::super::outq::Heads,
    bits: u32,
    long_table: &mut [u32],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
    edges: &mut [u32],
) -> usize {
    let mut id = Narrow::next(live, 0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    let mut nbands = 0usize;
    for (a, &tc) in thin.iter().enumerate() {
        if tc == 0 {
            continue;
        }
        let mut queue =
            super::super::outq::ReaderOf::<CHUNK, STRIDE>::new(queues_out, spill, heads, a);
        let end = k + tc;
        while k < end {
            let node_width = live[id as usize * 4 + 2];
            let node_word = live[id as usize * 4 + 3];
            let width = (end - k).min(node_width - in_node);
            assert!(width > 0);
            let dst = (live[id as usize * 4 + 1] + in_node) as usize;
            let code = seal_word_into_dict(
                node_word, a as u8, tape, long_table, inline16, lens, spelling,
            );
            let wu = width as usize;
            queue.wire(&mut edges[dst..dst + wu], code << bits);
            nbands += 1;
            in_node += width;
            k += width;
            if in_node == node_width {
                id = Narrow::next(live, id, 0);
                in_node = 0;
            }
        }
    }
    assert_eq!(id, 0);
    nbands
}

struct FlatSliceElim<'a, 'b, L: Links> {
    a: &'a mut [u32],
    tape: FlatSlice<'b>,
    nodes: u32,
    /// the caller's `Kernels::avx2` (`Kernel::elim_avx2`): permits the AVX2 elimination, which
    /// also needs the CPU's AVX2 (`Kernels::detect`)
    #[cfg_attr(
        not(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri))),
        allow(dead_code)
    )]
    avx2: bool,
    _links: std::marker::PhantomData<L>,
}

// Tests: which `Narrow` elimination `eliminate_plain` took on this thread, `[bm8, scalar]`
#[cfg(test)]
thread_local! {
    pub(crate) static ELIM_TAKEN: std::cell::Cell<[u32; 2]> = const { std::cell::Cell::new([0; 2]) };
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

    #[cfg(feature = "atlas-fused-seal-wire")]
    fn assign_bottom_counting(&mut self, rows: u32) -> usize {
        let mut first = L::next(self.a, 0, 1);
        let mut last = L::prev(self.a, 0, 1);
        let (mut lo, mut hi) = (0, rows);
        let mut non_empty = 0usize;
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            non_empty += usize::from(self.word(first) != 0);
            non_empty += usize::from(self.word(last) != 0);
            self.set_bottom(first, lo);
            self.set_bottom(last, hi);
            lo += width;
            if next == last {
                assert_eq!(lo, hi);
                return non_empty;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            non_empty += usize::from(self.word(first) != 0);
            self.set_bottom(first, lo);
            lo += self.width(first);
        }
        assert_eq!(lo, hi);
        non_empty
    }

    #[cfg(all(feature = "elim-pair33", target_endian = "little"))]
    #[inline(never)]
    fn assign_bottom_pairs<const COPY: usize>(&mut self, pairs: &mut [[u32; 2]], rows: u32) {
        let (mut first, mut last) = (L::next(self.a, 0, 1), L::prev(self.a, 0, 1));
        let (mut lo, mut hi) = (0, rows);
        let mut place = |this: &mut Self, id: u32, dst: u32| -> bool {
            this.set_bottom(id, dst);
            let h = this.word(id);
            if pairs::is_pair(h) {
                let flat = pairs::resolve_handle::<COPY>(&mut this.tape, pairs, h);
                if this.tape.failed {
                    return false;
                }
                this.set_word(id, flat);
            }
            true
        };
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            if !place(self, first, lo) || !place(self, last, hi) {
                return;
            }
            lo += width;
            if next == last {
                assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            if !place(self, first, lo) {
                return;
            }
            lo += self.width(first);
        }
        assert_eq!(lo, hi);
    }

    #[cfg(all(
        feature = "elim-pair33",
        feature = "atlas-fused-seal-wire",
        target_endian = "little"
    ))]
    #[inline(never)]
    fn assign_bottom_counting_pairs<const COPY: usize>(
        &mut self,
        pairs: &mut [[u32; 2]],
        rows: u32,
    ) -> usize {
        let (mut first, mut last) = (L::next(self.a, 0, 1), L::prev(self.a, 0, 1));
        let (mut lo, mut hi) = (0, rows);
        let mut non_empty = 0usize;
        let mut place = |this: &mut Self, id: u32, dst: u32| -> bool {
            this.set_bottom(id, dst);
            let h = this.word(id);
            if h != 0 {
                non_empty += 1;
                if pairs::is_pair(h) {
                    let flat = pairs::resolve_handle::<COPY>(&mut this.tape, pairs, h);
                    if this.tape.failed {
                        return false;
                    }
                    this.set_word(id, flat);
                }
            }
            true
        };
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            if !place(self, first, lo) || !place(self, last, hi) {
                return 0;
            }
            lo += width;
            if next == last {
                assert_eq!(lo, hi);
                return non_empty;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            if !place(self, first, lo) {
                return 0;
            }
            lo += self.width(first);
        }
        assert_eq!(lo, hi);
        non_empty
    }

    /// A new node, its links all to the sentinel until the lists are made (so that every link
    /// half names a node, invariant I of `eliminate_narrow`, whatever `a` held before)
    fn node(&mut self, width: u32, word: u32) -> u32 {
        let id = self.nodes;
        // I: a word starts within the tape (the construction's are atoms and nothing;
        // hoisted entry check `255 <= limit` under `atlas-elim-v6c`, Lean `v6c_atom_word_in_limit`).
        #[cfg(not(feature = "atlas-elim-v6c"))]
        assert!((word & FLAT_MASK) as usize <= self.tape.limit);
        #[cfg(feature = "atlas-elim-v6c")]
        debug_assert!((word & FLAT_MASK) as usize <= self.tape.limit);
        self.nodes += 1;
        let at = id as usize * L::STRIDE;
        // the link words, stored directly: the slice `fill` compiled to a libc `memset` call per
        // node (v6-in-context); STRIDE is 4 or 6, two or four link words
        const { assert!(L::STRIDE == 4 || L::STRIDE == 6) };
        self.a[at] = 0;
        self.a[at + 1] = 0;
        if L::STRIDE == 6 {
            self.a[at + 2] = 0;
            self.a[at + 3] = 0;
        }
        self.set_width(id, width);
        self.set_word(id, word);
        id
    }

    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        let (head, tail) = list;
        // I: links name nodes (Lean `v6c_append_lt_nodes` / `v6c_fresh_node_bounds`)
        #[cfg(not(feature = "atlas-elim-v6c"))]
        assert!(id < self.nodes && *tail < self.nodes);
        #[cfg(feature = "atlas-elim-v6c")]
        debug_assert!(id < self.nodes && *tail < self.nodes);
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
            // I: links name nodes
            #[cfg(not(feature = "atlas-elim-v6c"))]
            assert!(head < self.nodes && tail < self.nodes);
            #[cfg(feature = "atlas-elim-v6c")]
            debug_assert!(head < self.nodes && tail < self.nodes);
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

    /// The elimination without spirals: on `Narrow` links (little-endian), the register-chain
    /// kernel [`Self::eliminate_narrow`]; otherwise the general loop
    #[inline(always)]
    fn eliminate_plain(&mut self, remaining: &mut u32, steps: &mut usize) {
        #[cfg(target_endian = "little")]
        if L::STRIDE == Narrow::STRIDE && L::BOTTOM == Narrow::BOTTOM {
            debug_assert!(self.narrow_sound());
            // SAFETY: invariant I holds. On the `retained-ranks` path it is established by
            // `retained::rank_nodes_from_edges` or, with an RLE1 edit to place, by
            // `retained::position_nodes`, that is `project_gaps` or, if it declines,
            // `recover_positions`. In all of them the words are 0 or flat atoms, whose offsets
            // `0..=255` are at most `limit` (asserted), and `4 * nodes <= a.len()` (asserted).
            // `rank_nodes_from_edges` and `recover_positions` write every node whole, number them
            // `1..nodes` as they go, close both rings explicitly, and assert that every image
            // strip id is in `1..=domain_end`.
            // `project_gaps` numbers the strips `1..=ns` and writes each one's node whole, so no half
            // is left from an earlier block, and asserts that every id in the image records is in
            // `1..=ns`. It writes each gap's node whole, numbered from `ns + 1` to `last`, asserted
            // below `most`. The links are 0, such a number or a strip's, and `nodes` is `last + 1`.
            // On the classic path, `node`, `append_to` and `close` establish I as they build the
            // arena (every link half is written 0 or a checked node id; every word is checked
            // against `limit`), and nothing else writes the arena before the elimination:
            // `eliminate` and `power` keep it (links from links, words from `put`), and
            // `set_bottom`, the only write that breaks it, runs after.
            // `self.avx2` is the caller's `Kernels::avx2` (so `Kernels::scalar()` takes the scalar
            // kernel); the CPU check below is what makes the AVX2 kernel sound
            #[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri)))]
            if self.avx2 && crate::Kernels::detect().avx2 {
                kernel_hit!(ElimBm8);
                #[cfg(test)]
                ELIM_TAKEN.with(|t| t.set([t.get()[0] + 1, t.get()[1]]));
                return unsafe { self.eliminate_narrow_bm8_avx2(remaining, steps) };
            }
            kernel_hit!(ElimNarrow);
            #[cfg(test)]
            ELIM_TAKEN.with(|t| t.set([t.get()[0], t.get()[1] + 1]));
            return unsafe { self.eliminate_narrow(remaining, steps) };
        }
        kernel_hit!(ElimGeneral);
        self.eliminate::<false>(remaining, steps)
    }

    /// Invariant I of [`Self::eliminate_narrow`]'s safety argument, checked in one pass over
    /// the nodes (debug builds and tests; the construction establishes it): every link half
    /// names a node and every word starts at or below the tape's `limit`, with the arena and
    /// tape bounds.
    #[cfg(target_endian = "little")]
    fn narrow_sound(&self) -> bool {
        let nodes = self.nodes as usize;
        let limit = self.tape.limit;
        if nodes == 0
            || nodes > NARROW_NODES
            || 4 * nodes > self.a.len()
            || limit + 32 > self.tape.v.len()
            || self.tape.stop > limit
        {
            return false;
        }
        // One node is one 4-lane vector: lanes 0 and 1 (the two sides' links) check both
        // halves against the last node, lane 3 (the word) its start against `limit`, lane 2
        // (the width) nothing. Every value compared is below 2^19, so as an `i32` it is
        // nonnegative, and a bound of `i32::MAX` passes everything.
        let (last, limit) = (nodes as i32 - 1, limit as i32);
        const MAX: i32 = i32::MAX;
        let low_mask = [0xFFFF, 0xFFFF, 0, FLAT_MASK as i32];
        let low_bound = [last, last, MAX, limit];
        let high_bound = [last, last, MAX, MAX];
        let mut over = [0i32; 4];
        for node in self.a[..4 * nodes].chunks_exact(4) {
            for lane in 0..4 {
                let w = node[lane] as i32;
                let (low, high) = (w & low_mask[lane], ((w as u32) >> 16) as i32);
                over[lane] |= i32::from(low > low_bound[lane]) | i32::from(high > high_bound[lane]);
            }
        }
        over == [0; 4]
    }

    /// `eliminate::<false>` on `Narrow` links, with its loop-carried state kept out of memory
    /// (`elimination-chain` V6, `docs/journal/2026-12-19-elimination-chain.md`): the result is
    /// the general loop's, link for link on the live lists, width and word for every live node,
    /// byte for byte on the tape.
    ///
    /// What changes is the critical path between steps:
    /// - the two live tails `x` and `y`, their widths and their words are held in registers;
    ///   the sentinel's two tail links (`prev(0, side)`) and the surviving tail's shrinking
    ///   width are written once, when the loop ends, not stored and reloaded every step;
    /// - a link is read and written as the 16-bit half it is, so a `next` store never feeds a
    ///   wider load of the same word through store forwarding;
    /// - an equal-width step puts `x` straight into `y`'s place on side 0 (`insert` then `cut`
    ///   in the general loop);
    /// - `FlatSlice::put`'s long-word and tape-full path is outlined, cold, by value
    ///   ([`put_cold`]), so the tape's state stays in registers too.
    ///
    /// # Safety (B5)
    ///
    /// The caller guarantees invariant **I** on the arena and tape ([`Self::narrow_sound`]
    /// checks it; `node`, `append_to` and `close` establish it), and the loop keeps it; every
    /// access is in bounds under I:
    /// - **I, arena:** `1 <= nodes <= 2^16`, `4 * nodes <= a.len()`, and every link half
    ///   (`prev` and `next`, both sides) of every node below `nodes` names a node below
    ///   `nodes`. The loop dereferences only node 0 and ids it read from link halves, so
    ///   every access is to node `id < nodes`, whose four `u32`s `a[4 * id..4 * id + 4]` are
    ///   in bounds; a link half is one of the two `u16`s of such an (aligned) `u32`. The loop
    ///   writes into link halves only 0 and ids it read from link halves, so I holds after
    ///   every write.
    /// - **I, tape:** `stop <= limit`, `limit + 32 <= v.len()`, and every node's word starts
    ///   at or below `limit` (`word & FLAT_MASK <= limit`). The inline join runs only when both
    ///   words are at most `INLINE` (16) bytes and the joined word ends at or below `limit`:
    ///   it reads 16 bytes at `pa, pb <= limit` (ending at most `limit + 16`), writes 16 bytes
    ///   at `p = stop` and at `p + m` (ending at most `limit + 16`), and leaves
    ///   `stop = p + m + n <= limit`. Its word starts at `p <= limit`. Every other join is the
    ///   safe `FlatSlice::put` ([`put_cold`]), whose word is one of its two inputs, 0, or
    ///   starts at its `stop` before the join, at most `limit`, and whose `stop` stays at most
    ///   `limit`. So the words the loop writes, and `stop`, keep I.
    /// - **Aliasing.** `a` and `v` are raw pointers taken from the two uniquely borrowed
    ///   slices `self.a` and `self.tape.v`, which are disjoint and are not touched again until
    ///   the loop is done; `put_cold` makes its slice from `v` for the length of one call.
    ///   The 16-byte tape copies are unaligned reads and writes.
    ///
    /// Malformed inputs keep their behaviour: the loop panics where the general loop's
    /// `assert!(w > 0 && w <= left)` does ([`step_out_of_range`]).
    #[cfg(target_endian = "little")]
    #[inline(never)]
    unsafe fn eliminate_narrow(&mut self, remaining: &mut u32, steps: &mut usize) {
        // I, rechecked where it costs nothing
        assert!(L::STRIDE == 4 && L::BOTTOM == 1);
        let nodes = self.nodes as usize;
        assert!((1..=NARROW_NODES).contains(&nodes) && 4 * nodes <= self.a.len());
        let len = self.tape.v.len();
        let limit = self.tape.limit;
        let mut stop = self.tape.stop;
        let mut failed = self.tape.failed;
        assert!(limit + 32 <= len && stop <= limit);
        let (mut left, mut taken) = (*remaining, *steps);
        let a = NarrowArena(self.a.as_mut_ptr());
        let v = self.tape.v.as_mut_ptr();
        // SAFETY (every `unsafe` below): every id is node 0 or read from a link half, so
        // below `nodes` by I, as the safety argument says
        let mut x = unsafe { a.prev(0, 0) };
        let mut y = unsafe { a.prev(0, 1) };
        let (mut aw, mut bw) = unsafe { (a.width(x), a.width(y)) };
        let (mut wx, mut wy) = unsafe { (a.word(x), a.word(y)) };
        while left != 0 && !failed {
            let w = aw.min(bw);
            if w.wrapping_sub(1) >= left {
                // `w == 0 || w > left`: the general loop's assertion fails here; leave with
                // rows left and the tape whole, for the panic after the loop
                break;
            }
            left -= w;
            taken += 1;
            if x == y {
                unsafe {
                    let (px, py) = (a.prev(x, 0), a.prev(x, 1));
                    a.set_next(px, 0, 0);
                    a.set_next(py, 1, 0);
                    (x, y) = (px, py);
                    (aw, bw) = (a.width(x), a.width(y));
                    (wx, wy) = (a.word(x), a.word(y));
                }
                continue;
            }
            // `self.tape.put(wx, wy)`, its inline case here and the rest in `put_cold`
            let word = if wx == 0 {
                wy
            } else if wy == 0 {
                wx
            } else {
                let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
                let p = stop;
                let end = p + m + n;
                if m <= INLINE && n <= INLINE && end <= limit {
                    let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                    // SAFETY: the tape bounds of the safety argument (`pa, pb <= limit` by I)
                    unsafe {
                        let u = std::ptr::read_unaligned(v.add(pa) as *const [u8; INLINE]);
                        let t = std::ptr::read_unaligned(v.add(pb) as *const [u8; INLINE]);
                        std::ptr::write_unaligned(v.add(p) as *mut [u8; INLINE], u);
                        std::ptr::write_unaligned(v.add(p + m) as *mut [u8; INLINE], t);
                    }
                    stop = end;
                    (((m + n) as u32) << 19) | (p as u32)
                } else {
                    // SAFETY: `v` and `len` are the uniquely borrowed tape's, unused meanwhile
                    let (word, s, f) = unsafe { put_cold(v, len, limit, stop, wx, wy) };
                    (stop, failed) = (s, f);
                    word
                }
            };
            if aw < bw {
                // `pop_tail(x, 0); insert(y, x, 0); set_width(y, bw - w)`
                unsafe {
                    let px = a.prev(x, 0);
                    a.set_next(px, 0, 0);
                    let ny = a.next(y, 0);
                    a.set_prev(x, 0, y);
                    a.set_next(x, 0, ny);
                    a.set_next(y, 0, x);
                    if ny != 0 {
                        a.set_prev(ny, 0, x);
                    }
                    a.set_width(x, aw);
                    a.set_word(x, word);
                    bw -= aw;
                    if ny == 0 {
                        // `x` went back to the tail of side 0
                        wx = word;
                    } else {
                        x = px;
                        (aw, wx) = (a.width(x), a.word(x));
                    }
                }
            } else if aw > bw {
                // `pop_tail(y, 1); insert(x, y, 1); set_width(x, aw - w)`
                unsafe {
                    let py = a.prev(y, 1);
                    a.set_next(py, 1, 0);
                    let nx = a.next(x, 1);
                    a.set_prev(y, 1, x);
                    a.set_next(y, 1, nx);
                    a.set_next(x, 1, y);
                    if nx != 0 {
                        a.set_prev(nx, 1, y);
                    }
                    a.set_width(y, bw);
                    a.set_word(y, word);
                    aw -= bw;
                    if nx == 0 {
                        wy = word;
                    } else {
                        y = py;
                        (bw, wy) = (a.width(y), a.word(y));
                    }
                }
            } else {
                // `pop_tail(x, 0); insert(y, x, 0); cut(y, 0); pop_tail(y, 1)`: `x` takes
                // `y`'s place on side 0, and `y` leaves both lists
                unsafe {
                    let px = a.prev(x, 0);
                    a.set_next(px, 0, 0);
                    let (py0, ny0) = (a.prev(y, 0), a.next(y, 0));
                    a.set_prev(x, 0, py0);
                    a.set_next(x, 0, ny0);
                    a.set_next(py0, 0, x);
                    if ny0 != 0 {
                        a.set_prev(ny0, 0, x);
                    }
                    let py1 = a.prev(y, 1);
                    a.set_next(py1, 1, 0);
                    a.set_width(x, aw);
                    a.set_word(x, word);
                    if ny0 == 0 {
                        wx = word;
                    } else {
                        x = px;
                        (aw, wx) = (a.width(x), a.word(x));
                    }
                    y = py1;
                    (bw, wy) = (a.width(y), a.word(y));
                }
            }
        }
        // the sentinel's tails and the tails' widths, held in registers until now
        unsafe {
            a.set_prev(0, 0, x);
            a.set_prev(0, 1, y);
            if x != 0 {
                a.set_width(x, aw);
            }
            if y != 0 {
                a.set_width(y, bw);
            }
        }
        // the loop ends with no rows left or a failed tape, unless a step was empty or too wide
        if left != 0 && !failed {
            step_out_of_range();
        }
        (self.tape.stop, self.tape.failed) = (stop, failed);
        (*remaining, *steps) = (left, taken);
    }

    /// `D1` (`atlas-elim-bm8`): AVX2 32-byte inline tape join, non-overlapping AVX2 cold copy
    /// ([`put_cold_bm8`]), and unconditional sentinel `prev` writes (matching `eliminate::<false>`).
    ///
    /// # Safety (B5)
    ///
    /// - Caller guarantees AVX2 is available on the executing x86-64 CPU and invariant **I** holds
    ///   ([`Self::narrow_sound`]; `node`, `append_to`, and `close` establish it).
    /// - **Inline 32-byte tape join** (proved in `LeanBwt.HillClimbCounts.bm8_inline32_bounds`):
    ///   runs only when `m <= 32 && n <= 32 && end <= limit` where `end = p + m + n` and `p = stop`.
    ///   By **I**, `pa, pb <= limit` and `limit + 32 <= len`, so both 32-byte unaligned loads
    ///   (`pa..pa + 32`, `pb..pb + 32`) stay `<= len`. Since `p <= p + m <= end <= limit`, both
    ///   32-byte unaligned stores (`p..p + 32`, `p + m..p + m + 32`) stay `<= limit + 32 <= len`.
    ///   Both loads complete before either store, so source and destination may overlap arbitrarily.
    ///   Leaves `stop = end <= limit` and writes word start `p <= limit`, preserving **I**.
    /// - **Cold join** delegates to [`put_cold_bm8`], which checks `pa + m <= p` and `pb + n <= p`
    ///   (strictly disjoint) and `p <= FLAT_MASK` before calling [`copy_avx2_no_memmove`], falling
    ///   back to safe [`put_cold`] on any violation.
    /// - **Sentinel `prev` stores:** slot 0 is always in bounds (`1 <= nodes <= NARROW_NODES`).
    ///   Writing `a.set_prev(ny, 0, x)` / `a.set_prev(nx, 1, y)` / `a.set_prev(ny0, 0, x)` when the
    ///   neighbor is 0 matches `eliminate::<false>`'s `insert()` and is overwritten at loop exit by
    ///   `a.set_prev(0, 0, x); a.set_prev(0, 1, y);`.
    /// - Malformed inputs keep exact parity: panics via [`step_out_of_range`] where the general
    ///   loop's `assert!(w > 0 && w <= left)` fails.
    #[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri)))]
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    unsafe fn eliminate_narrow_bm8_avx2(&mut self, remaining: &mut u32, steps: &mut usize) {
        use std::arch::x86_64::*;
        assert!(L::STRIDE == 4 && L::BOTTOM == 1);
        let nodes = self.nodes as usize;
        assert!((1..=NARROW_NODES).contains(&nodes) && 4 * nodes <= self.a.len());
        let len = self.tape.v.len();
        let limit = self.tape.limit;
        let mut stop = self.tape.stop;
        let mut failed = self.tape.failed;
        assert!(limit + 32 <= len && stop <= limit);
        let (mut left, mut taken) = (*remaining, *steps);
        let a = NarrowArena(self.a.as_mut_ptr());
        let v = self.tape.v.as_mut_ptr();
        let mut x = a.prev(0, 0);
        let mut y = a.prev(0, 1);
        let (mut aw, mut bw) = (a.width(x), a.width(y));
        let (mut wx, mut wy) = (a.word(x), a.word(y));
        while left != 0 && !failed {
            let w = aw.min(bw);
            if w.wrapping_sub(1) >= left {
                break;
            }
            left -= w;
            taken += 1;
            if x == y {
                let (px, py) = (a.prev(x, 0), a.prev(x, 1));
                a.set_next(px, 0, 0);
                a.set_next(py, 1, 0);
                (x, y) = (px, py);
                (aw, bw) = (a.width(x), a.width(y));
                (wx, wy) = (a.word(x), a.word(y));
                continue;
            }
            let word = if wx == 0 {
                wy
            } else if wy == 0 {
                wx
            } else {
                let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
                let p = stop;
                let end = p + m + n;
                if m <= 32 && n <= 32 && end <= limit {
                    let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                    let u = _mm256_loadu_si256(v.add(pa) as *const __m256i);
                    let t = _mm256_loadu_si256(v.add(pb) as *const __m256i);
                    _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                    _mm256_storeu_si256(v.add(p + m) as *mut __m256i, t);
                    stop = end;
                    (((m + n) as u32) << 19) | (p as u32)
                } else {
                    let (word, s, f) = put_cold_bm8(v, len, limit, stop, wx, wy);
                    (stop, failed) = (s, f);
                    word
                }
            };
            if aw < bw {
                let px = a.prev(x, 0);
                a.set_next(px, 0, 0);
                let ny = a.next(y, 0);
                a.set_prev(x, 0, y);
                a.set_next(x, 0, ny);
                a.set_next(y, 0, x);
                a.set_prev(ny, 0, x);
                a.set_width(x, aw);
                a.set_word(x, word);
                bw -= aw;
                if ny == 0 {
                    wx = word;
                } else {
                    x = px;
                    (aw, wx) = (a.width(x), a.word(x));
                }
            } else if aw > bw {
                let py = a.prev(y, 1);
                a.set_next(py, 1, 0);
                let nx = a.next(x, 1);
                a.set_prev(y, 1, x);
                a.set_next(y, 1, nx);
                a.set_next(x, 1, y);
                a.set_prev(nx, 1, y);
                a.set_width(y, bw);
                a.set_word(y, word);
                aw -= bw;
                if nx == 0 {
                    wy = word;
                } else {
                    y = py;
                    (bw, wy) = (a.width(y), a.word(y));
                }
            } else {
                let px = a.prev(x, 0);
                a.set_next(px, 0, 0);
                let (py0, ny0) = (a.prev(y, 0), a.next(y, 0));
                a.set_prev(x, 0, py0);
                a.set_next(x, 0, ny0);
                a.set_next(py0, 0, x);
                a.set_prev(ny0, 0, x);
                let py1 = a.prev(y, 1);
                a.set_next(py1, 1, 0);
                a.set_width(x, aw);
                a.set_word(x, word);
                if ny0 == 0 {
                    wx = word;
                } else {
                    x = px;
                    (aw, wx) = (a.width(x), a.word(x));
                }
                y = py1;
                (bw, wy) = (a.width(y), a.word(y));
            }
        }
        a.set_prev(0, 0, x);
        a.set_prev(0, 1, y);
        if x != 0 {
            a.set_width(x, aw);
        }
        if y != 0 {
            a.set_width(y, bw);
        }
        if left != 0 && !failed {
            step_out_of_range();
        }
        (self.tape.stop, self.tape.failed) = (stop, failed);
        (*remaining, *steps) = (left, taken);
    }
}

/// The `Narrow` arena behind a raw pointer: node `id` is the four `u32`s at `4 * id`, side
/// `side`'s links the `u16` halves of word `4 * id + side` (`prev` the low half, at the lower
/// address on a little-endian target), then the width and the word. Every method requires
/// `4 * id + 4 <= ` the arena's length, in `u32`s, and that nothing else accesses the arena
/// meanwhile.
#[cfg(target_endian = "little")]
#[derive(Clone, Copy)]
struct NarrowArena(*mut u32);

#[cfg(target_endian = "little")]
impl NarrowArena {
    #[inline(always)]
    unsafe fn half(self, id: u32, side: usize, high: usize) -> *mut u16 {
        (self.0.add(id as usize * 4 + side) as *mut u16).add(high)
    }
    #[inline(always)]
    unsafe fn prev(self, id: u32, side: usize) -> u32 {
        u32::from(*self.half(id, side, 0))
    }
    #[inline(always)]
    unsafe fn next(self, id: u32, side: usize) -> u32 {
        u32::from(*self.half(id, side, 1))
    }
    #[inline(always)]
    unsafe fn set_prev(self, id: u32, side: usize, to: u32) {
        *self.half(id, side, 0) = to as u16;
    }
    #[inline(always)]
    unsafe fn set_next(self, id: u32, side: usize, to: u32) {
        *self.half(id, side, 1) = to as u16;
    }
    #[inline(always)]
    unsafe fn width(self, id: u32) -> u32 {
        *self.0.add(id as usize * 4 + 2)
    }
    #[inline(always)]
    unsafe fn set_width(self, id: u32, w: u32) {
        *self.0.add(id as usize * 4 + 2) = w;
    }
    #[inline(always)]
    unsafe fn word(self, id: u32) -> u32 {
        *self.0.add(id as usize * 4 + 3)
    }
    #[inline(always)]
    unsafe fn set_word(self, id: u32, w: u32) {
        *self.0.add(id as usize * 4 + 3) = w;
    }
}

impl<'a, 'b, L: Links> FlatSliceElim<'a, 'b, L> {
    /// `elim-pair33` (`P33`): `Narrow` register-chain elimination with bounded 33-byte flat-pair
    /// deferral. Nonempty joins with `m + n >= 33` defer an 8-byte `[wx, wy]` descriptor into
    /// `pairs`; joins with `m + n <= 32` copy inline using 16-byte loads/stores (`COPY = 16`).
    /// All deferred pairs resolve once in [`Self::assign_bottom_pairs`] before sealing.
    ///
    /// # Safety (B5)
    /// - Caller guarantees Invariant **I** on `self.a` and `self.tape` ([`Self::narrow_sound`]),
    ///   and that `pairs` starts empty.
    /// - Arena accesses dereference only node 0 or ids read from link halves (`< nodes`).
    /// - Tape inline reads/writes run only when `m > 0 && n > 0 && m <= COPY && n <= COPY &&
    ///   m + n < pairs::PAIR_CUT && stop + m + n <= limit`. Since `limit + 32 <= v.len()`,
    ///   `pa + COPY <= len`, `pb + COPY <= len`, and `stop + m + COPY <= limit + 31 < len`.
    /// - All pair handles (`1 <= h <= pairs.len() < FLAT_SPACE`, `h >> 19 == 0`) route through
    ///   [`put_pair_cold`], which runs `#![forbid(unsafe_code)]` [`pairs::join_pair`] and sets
    ///   `failed = true` on tape or pair-table exhaustion.
    /// - Malformed inputs preserve exact panic parity via [`step_out_of_range`].
    #[cfg(all(feature = "elim-pair33", target_endian = "little"))]
    #[inline(never)]
    unsafe fn eliminate_narrow_pair33<const COPY: usize>(
        &mut self,
        pairs: &mut Vec<[u32; 2]>,
        remaining: &mut u32,
        steps: &mut usize,
    ) {
        assert!(L::STRIDE == 4 && L::BOTTOM == 1);
        let nodes = self.nodes as usize;
        assert!((1..=NARROW_NODES).contains(&nodes) && 4 * nodes <= self.a.len());
        let len = self.tape.v.len();
        let limit = self.tape.limit;
        let mut stop = self.tape.stop;
        let mut failed = self.tape.failed;
        assert!(limit + 32 <= len && stop <= limit);
        let (mut left, mut taken) = (*remaining, *steps);
        let a = NarrowArena(self.a.as_mut_ptr());
        let v = self.tape.v.as_mut_ptr();
        let mut x = a.prev(0, 0);
        let mut y = a.prev(0, 1);
        let (mut aw, mut bw) = (a.width(x), a.width(y));
        let (mut wx, mut wy) = (a.word(x), a.word(y));
        while left != 0 && !failed {
            let w = aw.min(bw);
            if w.wrapping_sub(1) >= left {
                break;
            }
            left -= w;
            taken += 1;
            if x == y {
                let (px, py) = (a.prev(x, 0), a.prev(x, 1));
                a.set_next(px, 0, 0);
                a.set_next(py, 1, 0);
                (x, y) = (px, py);
                (aw, bw) = (a.width(x), a.width(y));
                (wx, wy) = (a.word(x), a.word(y));
                continue;
            }
            let word = if wx == 0 {
                wy
            } else if wy == 0 {
                wx
            } else {
                let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
                let p = stop;
                let end = p + m + n;
                if m != 0
                    && n != 0
                    && m + n < pairs::PAIR_CUT
                    && m <= COPY
                    && n <= COPY
                    && end <= limit
                {
                    let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                    let u = std::ptr::read_unaligned(v.add(pa) as *const [u8; COPY]);
                    let t = std::ptr::read_unaligned(v.add(pb) as *const [u8; COPY]);
                    std::ptr::write_unaligned(v.add(p) as *mut [u8; COPY], u);
                    std::ptr::write_unaligned(v.add(p + m) as *mut [u8; COPY], t);
                    stop = end;
                    (((m + n) as u32) << 19) | (p as u32)
                } else {
                    let (word, s, f) = put_pair_cold::<COPY>(v, len, limit, stop, pairs, wx, wy);
                    (stop, failed) = (s, f);
                    word
                }
            };
            if aw < bw {
                let px = a.prev(x, 0);
                a.set_next(px, 0, 0);
                let ny = a.next(y, 0);
                a.set_prev(x, 0, y);
                a.set_next(x, 0, ny);
                a.set_next(y, 0, x);
                if ny != 0 {
                    a.set_prev(ny, 0, x);
                }
                a.set_width(x, aw);
                a.set_word(x, word);
                bw -= aw;
                if ny == 0 {
                    wx = word;
                } else {
                    x = px;
                    (aw, wx) = (a.width(x), a.word(x));
                }
            } else if aw > bw {
                let py = a.prev(y, 1);
                a.set_next(py, 1, 0);
                let nx = a.next(x, 1);
                a.set_prev(y, 1, x);
                a.set_next(y, 1, nx);
                a.set_next(x, 1, y);
                if nx != 0 {
                    a.set_prev(nx, 1, y);
                }
                a.set_width(y, bw);
                a.set_word(y, word);
                aw -= bw;
                if nx == 0 {
                    wy = word;
                } else {
                    y = py;
                    (bw, wy) = (a.width(y), a.word(y));
                }
            } else {
                let px = a.prev(x, 0);
                a.set_next(px, 0, 0);
                let (py0, ny0) = (a.prev(y, 0), a.next(y, 0));
                a.set_prev(x, 0, py0);
                a.set_next(x, 0, ny0);
                a.set_next(py0, 0, x);
                if ny0 != 0 {
                    a.set_prev(ny0, 0, x);
                }
                let py1 = a.prev(y, 1);
                a.set_next(py1, 1, 0);
                a.set_width(x, aw);
                a.set_word(x, word);
                if ny0 == 0 {
                    wx = word;
                } else {
                    x = px;
                    (aw, wx) = (a.width(x), a.word(x));
                }
                y = py1;
                (bw, wy) = (a.width(y), a.word(y));
            }
        }
        a.set_prev(0, 0, x);
        a.set_prev(0, 1, y);
        if x != 0 {
            a.set_width(x, aw);
        }
        if y != 0 {
            a.set_width(y, bw);
        }
        if left != 0 && !failed {
            step_out_of_range();
        }
        (self.tape.stop, self.tape.failed) = (stop, failed);
        (*remaining, *steps) = (left, taken);
    }

    /// Merged `H33` (`atlas-elim-bm8` + `elim-pair33`): AVX2 32-byte inline tape join for
    /// `m + n < 33`, bounded 33-byte flat-pair deferral for `m + n >= 33`, and unconditional
    /// sentinel `prev` writes matching [`Self::eliminate_narrow_bm8_avx2`].
    ///
    /// # Safety (B5)
    /// - Caller guarantees AVX2 is available, Invariant **I** holds on `self.a` and `self.tape`
    ///   ([`Self::narrow_sound`]), and `pairs` starts empty.
    /// - Inline AVX2 loads/stores run only when `m > 0 && n > 0 && m + n < pairs::PAIR_CUT &&
    ///   stop + m + n <= limit`; since `limit + 32 <= len`, `pa + 32 <= len`, `pb + 32 <= len`,
    ///   and `stop + m + 32 <= limit + 31 < len`.
    /// - All pair handles and overflowed joins route through [`put_pair_cold_bm8_avx2`] (which
    ///   calls safe [`pairs::join_pair`] with `COPY = 32`).
    /// - Malformed inputs preserve exact panic parity via [`step_out_of_range`].
    #[cfg(all(
        feature = "elim-pair33",
        feature = "atlas-elim-bm8",
        target_arch = "x86_64",
        not(miri)
    ))]
    #[target_feature(enable = "avx2")]
    #[inline(never)]
    unsafe fn eliminate_narrow_pair33_bm8_avx2(
        &mut self,
        pairs: &mut Vec<[u32; 2]>,
        remaining: &mut u32,
        steps: &mut usize,
    ) {
        use std::arch::x86_64::*;
        assert!(L::STRIDE == 4 && L::BOTTOM == 1);
        let nodes = self.nodes as usize;
        assert!((1..=NARROW_NODES).contains(&nodes) && 4 * nodes <= self.a.len());
        let len = self.tape.v.len();
        let limit = self.tape.limit;
        let mut stop = self.tape.stop;
        let mut failed = self.tape.failed;
        assert!(limit + 32 <= len && stop <= limit);
        let (mut left, mut taken) = (*remaining, *steps);
        let a = NarrowArena(self.a.as_mut_ptr());
        let v = self.tape.v.as_mut_ptr();
        let mut x = a.prev(0, 0);
        let mut y = a.prev(0, 1);
        let (mut aw, mut bw) = (a.width(x), a.width(y));
        let (mut wx, mut wy) = (a.word(x), a.word(y));
        while left != 0 && !failed {
            let w = aw.min(bw);
            if w.wrapping_sub(1) >= left {
                break;
            }
            left -= w;
            taken += 1;
            if x == y {
                let (px, py) = (a.prev(x, 0), a.prev(x, 1));
                a.set_next(px, 0, 0);
                a.set_next(py, 1, 0);
                (x, y) = (px, py);
                (aw, bw) = (a.width(x), a.width(y));
                (wx, wy) = (a.word(x), a.word(y));
                continue;
            }
            let word = if wx == 0 {
                wy
            } else if wy == 0 {
                wx
            } else {
                let (m, n) = ((wx >> 19) as usize, (wy >> 19) as usize);
                let p = stop;
                let end = p + m + n;
                if m != 0 && n != 0 && m + n < pairs::PAIR_CUT && end <= limit {
                    let (pa, pb) = ((wx & FLAT_MASK) as usize, (wy & FLAT_MASK) as usize);
                    let u = _mm256_loadu_si256(v.add(pa) as *const __m256i);
                    let t = _mm256_loadu_si256(v.add(pb) as *const __m256i);
                    _mm256_storeu_si256(v.add(p) as *mut __m256i, u);
                    _mm256_storeu_si256(v.add(p + m) as *mut __m256i, t);
                    stop = end;
                    (((m + n) as u32) << 19) | (p as u32)
                } else {
                    let (word, s, f) = put_pair_cold_bm8_avx2(v, len, limit, stop, pairs, wx, wy);
                    (stop, failed) = (s, f);
                    word
                }
            };
            if aw < bw {
                let px = a.prev(x, 0);
                a.set_next(px, 0, 0);
                let ny = a.next(y, 0);
                a.set_prev(x, 0, y);
                a.set_next(x, 0, ny);
                a.set_next(y, 0, x);
                if ny != 0 {
                    a.set_prev(ny, 0, x);
                }
                a.set_width(x, aw);
                a.set_word(x, word);
                bw -= aw;
                if ny == 0 {
                    wx = word;
                } else {
                    x = px;
                    (aw, wx) = (a.width(x), a.word(x));
                }
            } else if aw > bw {
                let py = a.prev(y, 1);
                a.set_next(py, 1, 0);
                let nx = a.next(x, 1);
                a.set_prev(y, 1, x);
                a.set_next(y, 1, nx);
                a.set_next(x, 1, y);
                if nx != 0 {
                    a.set_prev(nx, 1, y);
                }
                a.set_width(y, bw);
                a.set_word(y, word);
                aw -= bw;
                if nx == 0 {
                    wy = word;
                } else {
                    y = py;
                    (bw, wy) = (a.width(y), a.word(y));
                }
            } else {
                let px = a.prev(x, 0);
                a.set_next(px, 0, 0);
                let (py0, ny0) = (a.prev(y, 0), a.next(y, 0));
                a.set_prev(x, 0, py0);
                a.set_next(x, 0, ny0);
                a.set_next(py0, 0, x);
                if ny0 != 0 {
                    a.set_prev(ny0, 0, x);
                }
                let py1 = a.prev(y, 1);
                a.set_next(py1, 1, 0);
                a.set_width(x, aw);
                a.set_word(x, word);
                if ny0 == 0 {
                    wx = word;
                } else {
                    x = px;
                    (aw, wx) = (a.width(x), a.word(x));
                }
                y = py1;
                (bw, wy) = (a.width(y), a.word(y));
            }
        }
        a.set_prev(0, 0, x);
        a.set_prev(0, 1, y);
        if x != 0 {
            a.set_width(x, aw);
        }
        if y != 0 {
            a.set_width(y, bw);
        }
        if left != 0 && !failed {
            step_out_of_range();
        }
        (self.tape.stop, self.tape.failed) = (stop, failed);
        (*remaining, *steps) = (left, taken);
    }
}

#[cfg(all(feature = "elim-pair33", target_endian = "little"))]
#[cold]
#[inline(never)]
unsafe fn put_pair_cold<const COPY: usize>(
    v: *mut u8,
    len: usize,
    limit: usize,
    stop: usize,
    pairs: &mut Vec<[u32; 2]>,
    wx: u32,
    wy: u32,
) -> (u32, usize, bool) {
    let mut tape = FlatSlice {
        v: std::slice::from_raw_parts_mut(v, len),
        limit,
        stop,
        failed: false,
    };
    let word = pairs::join_pair::<COPY>(&mut tape, pairs, wx, wy);
    (word, tape.stop, tape.failed)
}

#[cfg(all(
    feature = "elim-pair33",
    feature = "atlas-elim-bm8",
    target_arch = "x86_64",
    not(miri)
))]
#[target_feature(enable = "avx2")]
#[cold]
#[inline(never)]
unsafe fn put_pair_cold_bm8_avx2(
    v: *mut u8,
    len: usize,
    limit: usize,
    stop: usize,
    pairs: &mut Vec<[u32; 2]>,
    wx: u32,
    wy: u32,
) -> (u32, usize, bool) {
    let mut tape = FlatSlice {
        v: std::slice::from_raw_parts_mut(v, len),
        limit,
        stop,
        failed: false,
    };
    let word = pairs::join_pair::<32>(&mut tape, pairs, wx, wy);
    (word, tape.stop, tape.failed)
}

/// The general loop's step assertion, failed: a step wider than the rows left, or empty.
///
/// `eliminate_narrow` panics on exactly the eliminations the general loop's
/// `assert!(w > 0 && w <= left)` panics on, at the same step and with its message, but keeps
/// the panic out of its loop: the step whose assertion fails is not taken, and the loop
/// breaks with rows left and the tape whole, which the general loop's own exits (no rows
/// left, or a failed tape) never leave. The panic follows the loop.
#[cold]
#[inline(never)]
fn step_out_of_range() -> ! {
    panic!("assertion failed: w > 0 && w <= left")
}

/// `FlatSlice::put` on the tape `v[..len]` at `stop`, for the cases the inline join leaves
/// (a word longer than `INLINE`, or a tape too full for the inline copy's bounds): the
/// joined word, the new `stop`, and whether the tape failed. By value, so the caller's tape
/// state never has its address taken.
///
/// # Safety
///
/// `v[..len]` is a live, initialized byte slice that nothing else accesses during the call.
#[cold]
#[inline(never)]
unsafe fn put_cold(
    v: *mut u8,
    len: usize,
    limit: usize,
    stop: usize,
    x: u32,
    y: u32,
) -> (u32, usize, bool) {
    let mut tape = FlatSlice {
        v: std::slice::from_raw_parts_mut(v, len),
        limit,
        stop,
        failed: false,
    };
    let word = tape.put(x, y);
    (word, tape.stop, tape.failed)
}

/// Non-overlapping AVX2 byte copy used by [`put_cold_bm8`].
///
/// # Safety (B5)
/// - Caller guarantees AVX2 is available on the executing CPU.
/// - Caller guarantees `src[..len]` and `dst[..len]` are disjoint and initialized, and when
///   `len <= 32`, `src[..32]` and `dst[..32]` are both within the same live initialized allocation.
#[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri)))]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn copy_avx2_no_memmove(dst: *mut u8, src: *const u8, len: usize) {
    use std::arch::x86_64::*;
    if len <= 32 {
        let u = _mm256_loadu_si256(src as *const __m256i);
        _mm256_storeu_si256(dst as *mut __m256i, u);
    } else {
        let mut i = 0usize;
        while i + 32 <= len {
            let u = _mm256_loadu_si256(src.add(i) as *const __m256i);
            _mm256_storeu_si256(dst.add(i) as *mut __m256i, u);
            i += 32;
        }
        let u = _mm256_loadu_si256(src.add(len - 32) as *const __m256i);
        _mm256_storeu_si256(dst.add(len - 32) as *mut __m256i, u);
    }
}

/// Cold BM8 tape join for `eliminate_narrow_bm8_avx2`: uses [`copy_avx2_no_memmove`] after
/// verifying disjoint source/dest bounds and delegates anything unexpected to safe [`put_cold`].
///
/// # Safety (B5)
/// - Caller guarantees AVX2 is available, `v[..len]` is live/initialized and uniquely accessed,
///   and `limit + 32 <= len && stop <= limit`.
#[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri)))]
#[target_feature(enable = "avx2")]
#[cold]
#[inline(never)]
unsafe fn put_cold_bm8(
    v: *mut u8,
    len: usize,
    limit: usize,
    stop: usize,
    wx: u32,
    wy: u32,
) -> (u32, usize, bool) {
    let mut m = (wx >> 19) as usize;
    let pa = (wx & FLAT_MASK) as usize;
    if m >= FLAT_ESC {
        if pa < 4 || pa > len {
            return put_cold(v, len, limit, stop, wx, wy);
        }
        m = u32::from_le_bytes((v.add(pa - 4) as *const [u8; 4]).read_unaligned()) as usize;
    }
    let mut n = (wy >> 19) as usize;
    let pb = (wy & FLAT_MASK) as usize;
    if n >= FLAT_ESC {
        if pb < 4 || pb > len {
            return put_cold(v, len, limit, stop, wx, wy);
        }
        n = u32::from_le_bytes((v.add(pb - 4) as *const [u8; 4]).read_unaligned()) as usize;
    }
    let Some(total) = m.checked_add(n) else {
        return put_cold(v, len, limit, stop, wx, wy);
    };
    let prefix = if total >= FLAT_ESC { 4 } else { 0 };
    let Some(p) = stop.checked_add(prefix) else {
        return (0, stop, true);
    };
    let Some(end) = p.checked_add(total) else {
        return (0, stop, true);
    };
    if end > limit {
        return (0, stop, true);
    }
    if pa > limit
        || pb > limit
        || !matches!(pa.checked_add(m), Some(e) if e <= p)
        || !matches!(pb.checked_add(n), Some(e) if e <= p)
        || p > FLAT_MASK as usize
    {
        return put_cold(v, len, limit, stop, wx, wy);
    }
    if prefix != 0 {
        (v.add(p - 4) as *mut u32).write_unaligned((total as u32).to_le());
    }
    copy_avx2_no_memmove(v.add(p), v.add(pa), m);
    copy_avx2_no_memmove(v.add(p + m), v.add(pb), n);
    (
        ((total.min(FLAT_ESC) as u32) << 19) | (p as u32),
        end,
        false,
    )
}

/// B5 evidence for `eliminate_narrow` (`elimination-chain-production`): the general loop
/// `eliminate::<false>` is the oracle, on random pairs of lists over random nodes with words
/// of every length the tape holds (inline, long, escaped), on tapes from roomy to too full,
/// and on malformed arenas.
#[cfg(all(test, target_endian = "little"))]
mod narrow_tests {
    use super::*;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n.max(1)
        }
        fn shuffle(&mut self, v: &mut [u32]) {
            for i in (1..v.len()).rev() {
                v.swap(i, self.below(i as u64 + 1) as usize);
            }
        }
    }

    /// An elimination's starting state: the arena (with stale words past the nodes, as in
    /// `edges`), the tape, the node count and the rows
    struct Case {
        arena: Vec<u32>,
        tape: Vec<u8>,
        limit: usize,
        stop: usize,
        nodes: u32,
        rows: u32,
    }

    /// `k` nodes with widths up to `wmax`, both sides in random orders, and words made by
    /// the safe `put`: atoms, nothing, or joins up to the escape length
    fn case(g: &mut Rng, k: u32, wmax: u64, tape_len: usize, long: bool) -> Case {
        let mut tape = vec![0u8; tape_len];
        let mut t = FlatSlice::create(&mut tape).unwrap();
        let mut pool: Vec<u32> = (0..8).map(|_| flat_atom(g.below(256) as u8)).collect();
        if long {
            // a word doubled through 16 bytes, past it, and past `FLAT_ESC` while the tape
            // holds it, then random joins of joins
            let mut w = pool[0];
            for _ in 0..14 {
                w = t.put(w, w);
                if t.failed {
                    t.failed = false;
                    break;
                }
                pool.push(w);
            }
            for _ in 0..16 {
                let (i, j) = (g.below(pool.len() as u64), g.below(pool.len() as u64));
                let w = t.put(pool[i as usize], pool[j as usize]);
                if t.failed {
                    t.failed = false;
                    break;
                }
                pool.push(w);
            }
        }
        let (limit, stop) = (t.limit, t.stop);
        let nodes = k + 1;
        let mut arena: Vec<u32> = (0..4 * nodes as usize + 64)
            .map(|_| g.next() as u32)
            .collect();
        let mut rows = 0;
        let mut e = FlatSliceElim::<Narrow> {
            a: &mut arena,
            tape: t,
            nodes: 0,
            avx2: true,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        for _ in 0..k {
            let width = 1 + g.below(wmax) as u32;
            rows += width;
            let word = match g.below(4) {
                0 => 0,
                _ => pool[g.below(pool.len() as u64) as usize],
            };
            e.node(width, word);
        }
        for side in 0..2 {
            let mut order: Vec<u32> = (1..nodes).collect();
            g.shuffle(&mut order);
            let mut list = (0, 0);
            for id in order {
                e.append_to(&mut list, id, side);
            }
            e.close(side, list, (0, 0));
        }
        Case {
            arena,
            tape,
            limit,
            stop,
            nodes,
            rows,
        }
    }

    /// Run one kernel on a copy of `c`: rows left, steps, tape failure, the tape's stop and
    /// bytes, and the arena
    fn run(c: &Case, rows: u32, narrow: bool) -> (u32, usize, bool, usize, Vec<u8>, Vec<u32>) {
        let mut arena = c.arena.clone();
        let mut tape = c.tape.clone();
        let mut e = FlatSliceElim::<Narrow> {
            a: &mut arena,
            tape: FlatSlice {
                v: &mut tape,
                limit: c.limit,
                stop: c.stop,
                failed: false,
            },
            nodes: c.nodes,
            avx2: true,
            _links: std::marker::PhantomData,
        };
        let (mut left, mut steps) = (rows, 0);
        if narrow {
            // the shipped dispatch, its check included
            e.eliminate_plain(&mut left, &mut steps);
        } else {
            e.eliminate::<false>(&mut left, &mut steps);
        }
        let (failed, stop) = (e.tape.failed, e.tape.stop);
        (left, steps, failed, stop, tape, arena)
    }

    /// Whether `c` passes the check that sends it to `eliminate_narrow`
    fn sound(c: &Case) -> bool {
        let (mut arena, mut tape) = (c.arena.clone(), c.tape.clone());
        FlatSliceElim::<Narrow> {
            a: &mut arena,
            tape: FlatSlice {
                v: &mut tape,
                limit: c.limit,
                stop: c.stop,
                failed: false,
            },
            nodes: c.nodes,
            avx2: true,
            _links: std::marker::PhantomData,
        }
        .narrow_sound()
    }

    /// Everything the construction reads after the elimination: each side's live list both
    /// ways, with the sentinel, and every live node's width and word
    fn live(a: &[u32]) -> Vec<(usize, u32, u32, u32, u32, u32)> {
        let mut out = Vec::new();
        for side in 0..2 {
            let mut id = 0;
            loop {
                let (p, n) = (Narrow::prev(a, id, side), Narrow::next(a, id, side));
                let (w, word) = (a[id as usize * 4 + 2], a[id as usize * 4 + 3]);
                out.push((side, id, p, n, w, word));
                assert_eq!(Narrow::prev(a, n, side), id, "side {side} link {id} -> {n}");
                id = n;
                if id == 0 {
                    break;
                }
                assert!(out.len() <= a.len(), "side {side} does not close");
            }
        }
        out
    }

    /// Whether the tape failed
    fn same(c: &Case, rows: u32) -> bool {
        let (l0, s0, f0, stop0, t0, a0) = run(c, rows, false);
        let (l1, s1, f1, stop1, t1, a1) = run(c, rows, true);
        assert_eq!((l0, s0, f0, stop0), (l1, s1, f1, stop1));
        assert_eq!(t0[..stop0], t1[..stop1]);
        assert_eq!(live(&a0), live(&a1));
        f0
    }

    fn cases(seed: u64, count: usize, kmax: u64) {
        let mut g = Rng(seed);
        let mut seen = [0usize; 2];
        for i in 0..count {
            let k = 1 + g.below(kmax) as u32;
            // rows stay below 2^32, as a block's do
            let wmax = [1, 2, 3, 7, 40, 1 << 20][g.below(6) as usize].min(u64::from(u32::MAX / k));
            // roomy, tight (the slow path's tape-full case), and minimal tapes
            let tape_len =
                [1 << 16, 4096 + 32 + g.below(600) as usize, 4096 + 32][g.below(3) as usize];
            let c = case(&mut g, k, wmax, tape_len, i % 4 != 0);
            assert!(
                sound(&c),
                "a well-formed case takes the register-chain kernel"
            );
            let escaped =
                (0..c.nodes as usize).any(|id| c.arena[id * 4 + 3] >> 19 >= FLAT_ESC as u32);
            seen[0] += usize::from(escaped);
            seen[1] += usize::from(same(&c, c.rows));
        }
        // the escaped words and the tapes that fill were both exercised
        assert!(seen[0] > 0 && seen[1] > 0 && seen[1] < count, "{seen:?}");
    }

    /// Small enough for Miri: every branch (equal, either side wider, a node at both tails),
    /// inline, long and escaped joins, and a tape that fills
    #[test]
    fn miri_eliminate_narrow_matches_the_general_loop() {
        let (count, kmax) = if cfg!(miri) { (60, 12) } else { (4000, 40) };
        cases(0x9E37_79B9_7F4A_7C15, count, kmax);
    }

    /// A differential fuzz at the sizes of real blocks
    #[test]
    fn eliminate_narrow_matches_the_general_loop_at_block_sizes() {
        if cfg!(miri) {
            return;
        }
        cases(20261219, 400, 9000);
    }

    /// More rows than the nodes hold: both kernels refuse at the same assertion
    #[test]
    fn miri_eliminate_narrow_refuses_rows_the_lists_lack() {
        let mut g = Rng(7);
        for k in [1, 2, 5] {
            let c = case(&mut g, k, 3, 1 << 13, false);
            for kernel in [false, true] {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(&c, c.rows + 1, kernel)
                }));
                assert!(r.is_err(), "k {k}, narrow {kernel}");
            }
        }
    }

    /// The check of invariant I (`narrow_sound`, asserted before every register-chain
    /// elimination in debug builds) refuses an arena with a link naming no node, in either
    /// half of either side, or a word past the tape's limit
    #[test]
    fn miri_narrow_sound_refuses_an_arena_outside_i() {
        let mut g = Rng(11);
        for trial in 0..32u32 {
            let mut c = case(&mut g, 6, 3, 1 << 13, false);
            assert!(sound(&c));
            let id = g.below(u64::from(c.nodes)) as usize;
            if trial % 4 == 3 {
                // the first just past the limit
                let past = if trial == 3 { 0 } else { g.below(64) as u32 };
                c.arena[id * 4 + 3] = (1 << 19) | (c.limit as u32 + 1 + past);
            } else {
                let side = g.below(2) as usize;
                // the first few name the first id past the last node
                let bad = if trial < 8 {
                    c.nodes
                } else {
                    c.nodes + g.below(u64::from(u16::MAX) - u64::from(c.nodes)) as u32
                };
                let w = &mut c.arena[id * 4 + side];
                *w = if trial % 2 == 0 {
                    (*w & 0xFFFF_0000) | bad
                } else {
                    (*w & 0xFFFF) | (bad << 16)
                };
            }
            assert!(!sound(&c), "trial {trial}");
        }
        // and a tape whose stop is past its limit
        let mut c = case(&mut g, 6, 3, 1 << 13, false);
        assert!(sound(&c));
        c.stop = c.limit + 1;
        assert!(!sound(&c));
    }

    /// The shipped dispatch sends `Narrow` links to the register-chain kernel: in a debug
    /// build its check refuses an arena outside I, which the general loop never checks
    #[cfg(debug_assertions)]
    #[test]
    fn miri_eliminate_plain_takes_the_register_chain_kernel() {
        let mut c = case(&mut Rng(5), 4, 3, 1 << 13, false);
        c.arena[4 + 3] = (1 << 19) | (c.limit as u32 + 1);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&c, c.rows, true)));
        let msg = r
            .expect_err("the check refuses")
            .downcast::<&str>()
            .map(|m| m.to_string());
        assert!(msg.is_ok_and(|m| m.contains("narrow_sound")));
    }

    /// The construction cannot write a link naming no node, or a word past the tape, and a
    /// node's links start at the sentinel whatever the arena held
    #[test]
    fn miri_construction_keeps_invariant_i() {
        let mut arena = vec![u32::MAX; 64];
        let mut tape = vec![0u8; 4096 + 32];
        let mut e = FlatSliceElim::<Narrow> {
            a: &mut arena,
            tape: FlatSlice::create(&mut tape).unwrap(),
            nodes: 0,
            avx2: true,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let id = e.node(3, flat_atom(7));
        assert_eq!((e.a[0], e.a[1], e.a[4], e.a[5]), (0, 0, 0, 0));
        let refused = |f: &mut dyn FnMut()| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err()
        };
        assert!(refused(&mut || {
            e.append_to(&mut (0, 0), id + 1, 0);
        }));
        assert!(refused(&mut || {
            e.append_to(&mut (id, id + 5), id, 0);
        }));
        assert!(refused(&mut || e.close(1, (9, 9), (0, 0))));
        assert!(refused(&mut || {
            e.node(1, (1 << 19) | 5000);
        }));
        // Wide (STRIDE == 6): all four link words zeroed on dirty arena memory
        let mut wide_arena = vec![u32::MAX; 64];
        let mut wide_tape = vec![0u8; 4096 + 32];
        let mut w = FlatSliceElim::<Wide> {
            a: &mut wide_arena,
            tape: FlatSlice::create(&mut wide_tape).unwrap(),
            nodes: 0,
            avx2: true,
            _links: std::marker::PhantomData,
        };
        w.node(0, 0);
        w.node(5, flat_atom(9));
        assert_eq!(&w.a[0..4], &[0, 0, 0, 0]);
        assert_eq!(&w.a[6..10], &[0, 0, 0, 0]);
    }

    #[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64"))]
    #[test]
    fn atlas_elim_bm8_tight_tape_and_widths() {
        if cfg!(miri) || !crate::Kernels::detect().avx2 {
            return;
        }
        let mut g = Rng(0xB8D1_2026_1220);
        // Exercise every word width pair across m, n in 1..=64 (including m=32, n=1..32 and
        // m=33..64 cold AVX2 paths), plus FLAT_ESC words and tight tapes (stop within 0..64 B).
        let mut tape_base = vec![0u8; 64 * 1024 + 32];
        let mut t = FlatSlice::create(&mut tape_base).unwrap();
        let mut words = Vec::with_capacity(64);
        for len in 1..=64usize {
            let start = t.stop;
            for j in 0..len {
                t.v[start + j] = (g.next() as u8).wrapping_add(j as u8);
            }
            t.stop = start + len;
            words.push(((len as u32) << 19) | (start as u32));
        }
        // Build one escaped word (> FLAT_ESC)
        let mut big = words[63];
        for _ in 0..8 {
            big = t.put(big, big);
            assert!(!t.failed);
        }
        assert!(big >> 19 >= FLAT_ESC as u32);
        let limit = t.limit;
        let base_stop = t.stop;

        for slack in [0usize, 1, 15, 31, 32, 33, 63, 64, 512, 10_000] {
            for &m in &[1usize, 16, 17, 31, 32, 33, 64] {
                for &n in &[1usize, 16, 31, 32, 33, 64] {
                    let mut c_tape = tape_base.clone();
                    let cur_limit = (base_stop + slack).min(limit);
                    let mut arena = vec![0u32; 4 * 4];
                    let mut e = FlatSliceElim::<Narrow> {
                        a: &mut arena,
                        tape: FlatSlice {
                            v: &mut c_tape,
                            limit: cur_limit,
                            stop: base_stop,
                            failed: false,
                        },
                        nodes: 0,
                        avx2: true,
                        _links: std::marker::PhantomData,
                    };
                    e.node(0, 0);
                    e.node(1, words[m - 1]);
                    e.node(1, words[n - 1]);
                    let (mut l0, mut l1) = ((0, 0), (0, 0));
                    e.append_to(&mut l0, 1, 0);
                    e.append_to(&mut l0, 2, 0);
                    e.close(0, l0, (0, 0));
                    e.append_to(&mut l1, 2, 1);
                    e.append_to(&mut l1, 1, 1);
                    e.close(1, l1, (0, 0));
                    let c = Case {
                        arena,
                        tape: c_tape,
                        limit: cur_limit,
                        stop: base_stop,
                        nodes: 3,
                        rows: 2,
                    };
                    assert!(sound(&c));
                    same(&c, 2);
                }
            }
        }
        // Check FLAT_ESC join via put_cold_bm8 both fitting and overflowing
        for slack in [0usize, 100, 20_000] {
            let cur_limit = (base_stop + slack).min(limit);
            let mut arena = vec![0u32; 4 * 4];
            let mut c_tape = tape_base.clone();
            let mut e = FlatSliceElim::<Narrow> {
                a: &mut arena,
                tape: FlatSlice {
                    v: &mut c_tape,
                    limit: cur_limit,
                    stop: base_stop,
                    failed: false,
                },
                nodes: 0,
                avx2: true,
                _links: std::marker::PhantomData,
            };
            e.node(0, 0);
            e.node(1, big);
            e.node(1, words[10]);
            let (mut l0, mut l1) = ((0, 0), (0, 0));
            e.append_to(&mut l0, 1, 0);
            e.append_to(&mut l0, 2, 0);
            e.close(0, l0, (0, 0));
            e.append_to(&mut l1, 2, 1);
            e.append_to(&mut l1, 1, 1);
            e.close(1, l1, (0, 0));
            let c = Case {
                arena,
                tape: c_tape,
                limit: cur_limit,
                stop: base_stop,
                nodes: 3,
                rows: 2,
            };
            assert!(sound(&c));
            same(&c, 2);
        }
    }
}

#[cfg(all(test, feature = "atlas-fused-seal-wire"))]
mod fused_seal_wire_tests {
    use super::*;
    use crate::open::{outq, starts, wire_fwd_edges};

    #[test]
    fn long_hash_tape_plus_byte_matches_long_hash() {
        let mut g = 0xD5_2026_1220_CAFEu64;
        let mut next = || {
            g ^= g << 13;
            g ^= g >> 7;
            g ^= g << 17;
            g as u8
        };
        for len in 16..=256usize {
            let mut buf: Vec<u8> = (0..len + 1).map(|_| next()).collect();
            for &last in &[0u8, 1, 127, 128, 255] {
                buf[len] = last;
                assert_eq!(
                    long_hash_tape_plus_byte(&buf[..len], last),
                    long_hash(&buf),
                    "len={len} last={last}"
                );
            }
        }
    }

    #[test]
    fn fused_seal_wire_matches_unfused_exact_state() {
        let mut x = 0xF05E_D520_2612_2001u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let pattern: Vec<u8> = (0..32).map(|i| (i % 6) as u8).collect();
        let mut inputs = Vec::new();
        let mut b1 = Vec::with_capacity(12_000);
        for _ in 0..(12_000 / pattern.len()) {
            b1.extend_from_slice(&pattern);
        }
        inputs.push(b1);
        let b2: Vec<u8> = (0..8_000).map(|_| (next() % 5) as u8).collect();
        inputs.push(b2);
        let mut b3 = Vec::with_capacity(20_000);
        for i in 0..20_000 {
            b3.push(((i / 21) % 7) as u8);
        }
        inputs.push(b3);

        let build_pass =
            |k: &mut Kernel, out: &mut [u8], recs: &[u16], n: usize, p: u32, limit: u32| {
                let mut pass = k.begin(out, n as u32, usize::MAX);
                let mut thin = [0u32; 256];
                let mut thick = [0u32; 256];
                let mut thick_rows = [0u32; 256];
                let mut pos = 0u32;
                let mut m = 0u32;
                let mut mark = u32::MAX;
                let mut mark_b = 0u8;
                let mut runs = 0usize;
                for &rec in recs {
                    let c = (rec >> 8) as u8;
                    let w = u32::from(rec & 0xff);
                    let a = usize::from(c);
                    runs += 1;
                    if w <= limit {
                        if pos <= p && p < pos + w {
                            mark = m + (p - pos);
                            mark_b = c;
                        }
                        pass.queues.push(a, m, w, &thin);
                        thin[a] += w;
                        m += w;
                    } else {
                        if pos <= p && p < pos + w {
                            mark = m;
                            mark_b = c;
                        }
                        let off = pass.ns * 3;
                        if pass.edges.len() < off + 3 {
                            pass.edges.resize(off + 3, 0);
                        }
                        pass.edges[off] = pos;
                        pass.edges[off + 1] = thick_rows[a];
                        pass.edges[off + 2] = (w << 8) | u32::from(c);
                        pass.ns += 1;
                        thick[a] += 1;
                        thick_rows[a] += w;
                    }
                    pos += w;
                }
                let heads = pass.queues.heads();
                let ns = pass.ns;
                (ns, m, thin, thick, thick_rows, runs, mark, mark_b, heads)
            };

        let mut engaged = 0usize;
        for (bi, plain) in inputs.iter().enumerate() {
            let n = plain.len();
            let mut col = Vec::with_capacity(n);
            let mut i = 0;
            while i < n {
                let c = plain[i];
                let w = if (i % 53) < 12 {
                    19
                } else {
                    1 + (next() % 4) as usize
                };
                let take = w.min(n - i);
                col.extend(std::iter::repeat(c).take(take));
                i += take;
            }
            let mut recs = Vec::new();
            let mut r = 0;
            while r < col.len() {
                let c = col[r];
                let mut e = r + 1;
                while e < col.len() && col[e] == c && (e - r) < 255 {
                    e += 1;
                }
                recs.push((u16::from(c) << 8) | ((e - r) as u16));
                r = e;
            }
            let p = (n / 3) as u32;
            let limit = 16u32;

            let mut k_ref = Kernel::default();
            let mut k_fused = Kernel::default();
            let mut out_ref = vec![0u8; (n * 3).max(65_536)];
            let mut out_q_fused = vec![0u8; (n * 3).max(65_536)];

            let (ns_r, m_r, thin_r, _thick_r, thick_rows_r, _runs_r, mark_r, _mark_b_r, heads_r) =
                build_pass(&mut k_ref, &mut out_ref, &recs, n, p, limit);
            let _ = build_pass(&mut k_fused, &mut out_q_fused, &recs, n, p, limit);
            if mark_r == u32::MAX || m_r == 0 || ns_r == 0 {
                continue;
            }
            let all: [u32; 256] = std::array::from_fn(|a| thin_r[a] + thick_rows_r[a]);
            let first = starts(all);
            let mut write = [0u32; 256];
            for i in 0..ns_r {
                let a = usize::from((k_ref.edges[3 * i + 2] & 0xff) as u8);
                write[a] += 1;
            }
            let mut write_starts = starts(write);
            let need = k_ref.arena_words(ns_r, m_r as usize);
            k_ref.edges.resize(need, 0);
            for i in 0..ns_r {
                let byte = (k_ref.edges[3 * i + 2] & 0xff) as u8;
                let a = usize::from(byte);
                k_ref.edges[3 * i + 1] += first[a];
                k_ref.edges[3 * ns_r + write_starts[a] as usize] = i as u32;
                write_starts[a] += 1;
            }
            k_fused.edges = k_ref.edges.clone();
            let mut s_ref = Counts {
                retained: m_r as usize,
                thick: ns_r,
                ..Counts::default()
            };
            let mut s_fused = s_ref;
            let free_off = heads_r.free_offset(outq::STRIDE);

            // Unfused reference
            let cursors = k_ref.induced_out_scratch_flat(
                ns_r,
                n as u32,
                &thin_r,
                &mut s_ref,
                &mut out_ref[free_off..],
            );
            let bits = (u32::BITS - (m_r - 1).leading_zeros()).max(1);
            let wide = k_ref.lens.len() - 1 > (u32::MAX >> bits) as usize;
            if k_ref.edges.len() < m_r as usize {
                k_ref.edges.resize(m_r as usize, 0);
            }
            wire_fwd_edges::<{ outq::CHUNK }, { outq::STRIDE }, _>(
                &out_ref[..],
                &k_ref.spill,
                &heads_r,
                &k_ref.bands,
                &cursors,
                bits,
                wide,
                &mut k_ref.edges,
                &mut k_ref.extra,
                &mut k_ref.rle_meta,
            );

            // Fused D5
            let (queues_out, scratch_out) = out_q_fused.split_at_mut(free_off);
            let (_fc, fb) = k_fused
                .induced_out_scratch_flat_fused::<{ outq::CHUNK }, { outq::STRIDE }>(
                    ns_r,
                    n as u32,
                    m_r,
                    &thin_r,
                    #[cfg(feature = "retained-ranks")]
                    None,
                    &mut s_fused,
                    queues_out,
                    &heads_r,
                    scratch_out,
                )
                .expect("rank=None always returns Some");
            if fb.is_some() {
                engaged += 1;
                assert_eq!(fb, Some(k_ref.bands.len()), "bi={bi} bands count");
                assert!(
                    k_fused.bands.is_empty(),
                    "bi={bi} fused must not write bands"
                );
            }
            assert_eq!(k_fused.inline16, k_ref.inline16, "bi={bi} inline16");
            assert_eq!(k_fused.lens, k_ref.lens, "bi={bi} lens");
            assert_eq!(k_fused.spelling, k_ref.spelling, "bi={bi} spelling");
            assert_eq!(
                &k_fused.edges[..m_r as usize],
                &k_ref.edges[..m_r as usize],
                "bi={bi} edges"
            );
        }
        assert!(engaged > 0, "expected at least one fused seal+wire block");
    }
}

#[cfg(all(test, feature = "elim-pair33", target_endian = "little"))]
mod elim_pair33_tests {
    use super::*;

    #[test]
    fn pair33_join_discharge_alias_and_overflow() {
        let mut buf = vec![0u8; 4200];
        let mut tape = FlatSlice::create(&mut buf).unwrap();
        // Seed two 20-byte words on tape (each >= 17 so sum >= 33 triggers pair deferral).
        let w_a = tape.put(flat_atom(b'A'), flat_atom(b'B'));
        let mut a20 = w_a;
        let mut b20 = flat_atom(b'X');
        for _ in 0..9 {
            a20 = tape.put(a20, w_a);
        }
        for _ in 0..19 {
            b20 = tape.put(b20, flat_atom(b'Y'));
        }
        let (sa, na) = tape.get(a20);
        let (sb, nb) = tape.get(b20);
        let expect_ab = [tape.v[sa..sa + na].to_vec(), tape.v[sb..sb + nb].to_vec()].concat();

        let mut pairs = Vec::new();
        let h = pairs::join_pair::<16>(&mut tape, &mut pairs, a20, b20);
        assert!(pairs::is_pair(h) && pairs.len() == 1);
        // Second nonempty join with a pair discharges up to four spans.
        let c5 = pairs::join_pair::<16>(&mut tape, &mut pairs, h, flat_atom(b'Z'));
        assert!(!pairs::is_pair(c5) && !tape.failed);
        let (sc, nc) = tape.get(c5);
        let mut expect_abz = expect_ab.clone();
        expect_abz.push(b'Z');
        assert_eq!(&tape.v[sc..sc + nc], &expect_abz[..]);

        // Resolve original pair twice (alias caching returns identical handle).
        let r1 = pairs::resolve_handle::<16>(&mut tape, &mut pairs, h);
        let r2 = pairs::resolve_handle::<16>(&mut tape, &mut pairs, h);
        assert_eq!(r1, r2);
        let (sr, nr) = tape.get(r1);
        assert_eq!(&tape.v[sr..sr + nr], &expect_ab[..]);

        // BM8 COPY=32 resolution produces identical bytes.
        let mut pairs32 = Vec::new();
        let h32 = pairs::join_pair::<32>(&mut tape, &mut pairs32, a20, b20);
        assert!(pairs::is_pair(h32));
        let r32 = pairs::resolve_handle::<32>(&mut tape, &mut pairs32, h32);
        assert!(!tape.failed);
        let (sr32, nr32) = tape.get(r32);
        assert_eq!(&tape.v[sr32..sr32 + nr32], &expect_ab[..]);

        // Tight tape overflow must fail cleanly (no panic).
        let mut tiny = vec![0u8; 4200];
        let mut tt = FlatSlice::create(&mut tiny).unwrap();
        let w1 = tt.put(flat_atom(b'1'), flat_atom(b'2'));
        let mut long1 = w1;
        for _ in 0..8 {
            long1 = tt.put(long1, w1);
        }
        assert!(!tt.failed);
        let mut tp = Vec::new();
        let hp = pairs::join_pair::<16>(&mut tt, &mut tp, long1, long1);
        assert!(pairs::is_pair(hp));
        // Push tape right up to its limit so resolving fails cleanly.
        tt.stop = tt.limit - 4;
        let _ = pairs::resolve_handle::<16>(&mut tt, &mut tp, hp);
        assert!(tt.failed, "tight tape resolve must set failed=true");
    }

    #[test]
    fn pair33_matches_plain_on_synthetic_arena() {
        let mut rng = 0x517c_c1b7_2722_0a95u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        for trial in 0..64 {
            let k = 4 + (next() as usize % 20);
            let nodes = k + 1;
            let mut order0: Vec<u32> = (1..=k as u32).collect();
            let mut order1: Vec<u32> = (1..=k as u32).collect();
            for i in (1..k).rev() {
                order0.swap(i, next() as usize % (i + 1));
                order1.swap(i, next() as usize % (i + 1));
            }
            let mut arena_ref = vec![0u32; 4 * nodes];
            let mut tape_ref = vec![0u8; 1 << 16];
            let mut t_seed = FlatSlice::create(&mut tape_ref).unwrap();
            let mut rows = 0u32;
            // Seed a few 10..20B words on tape so joins cross PAIR_CUT (33B) frequently.
            let mut pool = vec![0u32, flat_atom(b'a'), flat_atom(b'b'), flat_atom(b'c')];
            let mut long_w = t_seed.put(flat_atom(b'x'), flat_atom(b'y'));
            for _ in 0..4 {
                long_w = t_seed.put(long_w, long_w);
                pool.push(long_w);
            }
            for id in 1..=k as u32 {
                let w = if id <= k as u32 / 2 {
                    1
                } else {
                    2 + (next() as u32 % 8)
                };
                rows += w;
                arena_ref[4 * id as usize + 2] = w;
                arena_ref[4 * id as usize + 3] = pool[next() as usize % pool.len()];
            }
            for (side, ord) in [(0usize, &order0), (1usize, &order1)] {
                let mut prev = 0u32;
                for &id in ord {
                    Narrow::set_next(&mut arena_ref, prev, side, id);
                    Narrow::set_prev(&mut arena_ref, id, side, prev);
                    prev = id;
                }
                Narrow::set_next(&mut arena_ref, prev, side, 0);
                Narrow::set_prev(&mut arena_ref, 0, side, prev);
            }
            // Place a wide guard node at the head of both lists so `rows - 1` or peeling down to
            // the live `retained` sum from a clone of `e_ref` leaves real live deferred pairs.
            let (stop_seed, limit_seed) = (t_seed.stop, t_seed.limit);
            let mut arena_p16 = arena_ref.clone();
            let mut arena_p32 = arena_ref.clone();
            let mut tape_p16 = tape_ref.clone();
            let mut tape_p32 = tape_ref.clone();

            // Compute a valid step-exact `rem_init` leaving > 0 live rows by peeling ~half the
            // total mass using unit-safe `w` steps on a throwaway copy.
            let rem_init;
            {
                let mut scratch_a = arena_ref.clone();
                let mut scratch_t = tape_ref.clone();
                let mut es = FlatSliceElim::<Narrow> {
                    a: &mut scratch_a,
                    tape: FlatSlice {
                        v: &mut scratch_t,
                        limit: limit_seed,
                        stop: stop_seed,
                        failed: false,
                    },
                    nodes: nodes as u32,
                    avx2: true,
                    _links: std::marker::PhantomData,
                };
                let mut left = rows;
                let target_keep = (rows / 3).max(1);
                while left > target_keep {
                    let x = Narrow::prev(es.a, 0, 0);
                    let y = Narrow::prev(es.a, 0, 1);
                    let w = es.width(x).min(es.width(y));
                    if w == 0 || left.saturating_sub(w) < target_keep / 2 {
                        break;
                    }
                    let mut step_rem = w;
                    let mut st = 0;
                    es.eliminate::<false>(&mut step_rem, &mut st);
                    left -= w;
                }
                rem_init = rows - left;
            }
            let retained = rows - rem_init;
            let (mut rem0, mut st0) = (rem_init, 0);
            let mut e_ref = FlatSliceElim::<Narrow> {
                a: &mut arena_ref,
                tape: FlatSlice {
                    v: &mut tape_ref,
                    limit: limit_seed,
                    stop: stop_seed,
                    failed: false,
                },
                nodes: nodes as u32,
                avx2: true,
                _links: std::marker::PhantomData,
            };
            e_ref.eliminate::<false>(&mut rem0, &mut st0);
            assert!(!e_ref.tape.failed);
            e_ref.assign_bottom(retained);

            let (mut rem1, mut st1) = (rem_init, 0);
            let mut pairs16 = Vec::new();
            let mut e_p16 = FlatSliceElim::<Narrow> {
                a: &mut arena_p16,
                tape: FlatSlice {
                    v: &mut tape_p16,
                    limit: limit_seed,
                    stop: stop_seed,
                    failed: false,
                },
                nodes: nodes as u32,
                avx2: true,
                _links: std::marker::PhantomData,
            };
            unsafe {
                e_p16.eliminate_narrow_pair33::<16>(&mut pairs16, &mut rem1, &mut st1);
            }
            assert!(!e_p16.tape.failed);
            e_p16.assign_bottom_pairs::<16>(&mut pairs16, retained);
            assert!(!e_p16.tape.failed);

            assert_eq!((rem1, st1), (rem0, st0), "trial {trial} steps/rem");
            // Check every live bottom node has identical width, bottom pos, and spelled bytes!
            let mut cur = Narrow::next(e_ref.a, 0, 1);
            let mut cur16 = Narrow::next(e_p16.a, 0, 1);
            while cur != 0 || cur16 != 0 {
                assert_eq!(cur, cur16, "trial {trial} node id");
                assert_eq!(e_ref.width(cur), e_p16.width(cur16));
                assert_eq!(
                    Narrow::prev(e_ref.a, cur, 1),
                    Narrow::prev(e_p16.a, cur16, 1)
                );
                let (sa, na) = e_ref.tape.get(e_ref.word(cur));
                let (sb, nb) = e_p16.tape.get(e_p16.word(cur16));
                assert_eq!(
                    &e_ref.tape.v[sa..sa + na],
                    &e_p16.tape.v[sb..sb + nb],
                    "trial {trial} word bytes node {cur}"
                );
                cur = Narrow::next(e_ref.a, cur, 1);
                cur16 = Narrow::next(e_p16.a, cur16, 1);
            }

            #[cfg(all(feature = "atlas-elim-bm8", target_arch = "x86_64", not(miri)))]
            if crate::Kernels::detect().avx2() {
                let (mut rem2, mut st2) = (rem_init, 0);
                let mut pairs32 = Vec::new();
                let mut e_p32 = FlatSliceElim::<Narrow> {
                    a: &mut arena_p32,
                    tape: FlatSlice {
                        v: &mut tape_p32,
                        limit: limit_seed,
                        stop: stop_seed,
                        failed: false,
                    },
                    nodes: nodes as u32,
                    avx2: true,
                    _links: std::marker::PhantomData,
                };
                unsafe {
                    e_p32.eliminate_narrow_pair33_bm8_avx2(&mut pairs32, &mut rem2, &mut st2);
                }
                assert!(!e_p32.tape.failed);
                e_p32.assign_bottom_pairs::<32>(&mut pairs32, retained);
                assert!(!e_p32.tape.failed);
                assert_eq!((rem2, st2), (rem0, st0), "trial {trial} H33 steps/rem");
                let mut cur = Narrow::next(e_ref.a, 0, 1);
                let mut cur32 = Narrow::next(e_p32.a, 0, 1);
                while cur != 0 || cur32 != 0 {
                    assert_eq!(cur, cur32);
                    let (sa, na) = e_ref.tape.get(e_ref.word(cur));
                    let (sb, nb) = e_p32.tape.get(e_p32.word(cur32));
                    assert_eq!(&e_ref.tape.v[sa..sa + na], &e_p32.tape.v[sb..sb + nb]);
                    cur = Narrow::next(e_ref.a, cur, 1);
                    cur32 = Narrow::next(e_p32.a, cur32, 1);
                }
            }
            let _ = (&mut arena_p32, &mut tape_p32);
        }
    }
}

/// B5 note N1 (release-0-5-35): the caller's `Kernels` choose the `Narrow` elimination.
/// `Kernels::scalar()` (`avx2 = false`) must take the scalar register-chain kernel even on an
/// AVX2 CPU, so default-feature CI on AVX2 runners exercises it natively; detected kernels take
/// `atlas-elim-bm8` where it is built and the CPU has AVX2. Both decode exactly.
#[cfg(all(test, target_endian = "little"))]
mod kernels_choose_the_elimination {
    use super::ELIM_TAKEN;
    use crate::open::b5::{plain, runs_column, Lcg};
    use crate::open::{Cap, Kernel, LIMIT};
    use crate::runs::Runs;

    fn decode(avx2: bool, l: &[u8], p: u32) -> (Vec<u8>, [u32; 2]) {
        ELIM_TAKEN.with(|t| t.set([0, 0]));
        let r = Runs::of_column(l);
        let (mut k, mut out) = (Kernel::default(), Vec::new());
        k.try_run_with::<true, true>(
            r.records(),
            false,
            l.len(),
            p,
            LIMIT,
            Cap::NONE,
            &mut out,
            avx2,
        )
        .expect("no cap");
        (out[..l.len()].to_vec(), ELIM_TAKEN.with(|t| t.get()))
    }

    #[test]
    fn scalar_kernels_take_the_scalar_elimination() {
        let detected = crate::Kernels::detect().avx2;
        let bm8 = cfg!(all(
            feature = "atlas-elim-bm8",
            target_arch = "x86_64",
            not(miri)
        )) && detected;
        let mut g = Lcg(0x5eed_0535);
        let mut scalar = 0;
        // mean run lengths past `LIMIT` (16), so blocks have thick strips to eliminate
        for (n, alphabet, mean) in [(20_000, 4, 24), (120_000, 16, 20), (300_000, 64, 12)] {
            let l = runs_column(&mut g, n, alphabet, mean);
            let p = g.below(n as u32);
            let want = plain(&l, p);
            let (s, taken) = decode(false, &l, p);
            assert_eq!(s, want, "scalar kernels decode exactly");
            assert_eq!(taken[0], 0, "Kernels::scalar() took the AVX2 elimination");
            scalar += taken[1];
            let (v, taken) = decode(detected, &l, p);
            assert_eq!(v, want, "detected kernels decode exactly");
            // (a block whose rank construction falls back takes the stock elimination: neither)
            if bm8 && taken != [0, 0] {
                assert!(
                    taken[0] > 0 && taken[1] == 0,
                    "detected AVX2 kernels did not take bm8: {taken:?}"
                );
            }
        }
        // `a6b-endpoint-redesign` (research, never default) constructs every narrow block with
        // `induced_redesigned`, which has no Narrow elimination to choose
        if !cfg!(feature = "a6b-endpoint-redesign") {
            assert!(scalar > 0, "no case reached the Narrow elimination");
        }
    }
}
