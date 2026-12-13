//! Compact flat spelling (research feature `compact-flat`; investigation
//! `decoder-composition--compact-flat-production-port`, from `CompactFlat`, Rescue A of
//! `research/composition-probes/affix-flat-direct-chunk-nostitch`).
//!
//! The same elimination as [`super::Kernel::induced`], on the same node arena in `edges`,
//! except that a step spells its word at once: the two operands' bytes are copied, end to end,
//! onto a bounded transient tape (`FLAT_SPACE` bytes, kept in the endpoint's scratch), and the
//! node's word is a handle to that span. No rules, expansion stack or pair cache are made.
//! The bands are then read off the nodes exactly as before. A word shorter than `INLINE` goes
//! inline as before (zero-padded); a long word is copied into `spelling` in the stock
//! `long_slot` format, sharing one earlier copy when a one-probe table finds the same bytes
//! (long words only: short words are not deduplicated, so the code count can exceed the
//! shipped dictionary's). Nothing downstream changes: `lanes`, `emit` and the wiring read the
//! same `inline16`, `lens`, `spelling` and `bands`.
//!
//! **The fallback is exact and inside Open**: when a block's words would overflow the tape
//! the construction returns `None` before it writes any band, code or spelling, and the caller
//! runs the shipped construction for that block from the untouched strips. The tape never
//! decides admission, so a block Open admits still inverts through Open.
//!
//! Safe Rust only.

use super::super::{begin_inline, long_slot, long_word, Band, Counts, Kernel, Strip, INLINE, LONG};
#[cfg(test)]
use super::Clobber;
use super::{Links, Narrow, Wide, CERTIFIED_WIDTH};

/// The tape's bytes. A handle keeps a span's start in its low 19 bits
pub(in crate::open) const FLAT_SPACE: usize = 1 << 19;
const FLAT_BITS: u32 = 19;
const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
/// A span this long or longer keeps its length in the four bytes before it
const FLAT_ESC: usize = (u32::MAX >> FLAT_BITS) as usize;
/// The one-probe table of long words: 2,048 entries
const LONG_TABLE: usize = 2048;

/// The construction's scratch, kept across blocks: the tape (its first 256 bytes are the
/// identity, each byte's own one-byte span) and the long-word table
#[derive(Default)]
pub(in crate::open) struct FlatScratch {
    tape: Vec<u8>,
    long: Vec<u32>,
    /// (test only) a smaller tape limit, to force the fallback
    #[cfg(test)]
    pub(in crate::open) limit: Option<usize>,
    /// (test only) whether the last induced block was built flat (`Some(true)`) or fell back
    #[cfg(test)]
    pub(in crate::open) last: Option<bool>,
}

impl FlatScratch {
    /// (test only) the bytes it keeps
    #[cfg(test)]
    pub(in crate::open) fn scratch(&self) -> usize {
        self.tape.capacity() + 4 * self.long.capacity()
    }
}

/// A one-byte span: the identity byte at offset `c`, length 1
#[inline(always)]
fn atom(c: u8) -> u32 {
    (1 << FLAT_BITS) | u32::from(c)
}

struct Tape<'a> {
    v: &'a mut [u8],
    /// the bytes it may fill: `FLAT_SPACE` (less only in tests)
    space: usize,
    stop: usize,
    failed: bool,
    /// the joins spelled: the flat construction's rules (`Counts::rules`)
    joins: usize,
}

impl<'a> Tape<'a> {
    fn new(v: &'a mut Vec<u8>, space: usize) -> Self {
        debug_assert!(space <= FLAT_SPACE);
        if v.len() < FLAT_SPACE + 2 * INLINE {
            v.clear();
            v.reserve_exact(FLAT_SPACE + 2 * INLINE);
            v.resize(FLAT_SPACE + 2 * INLINE, 0);
            for (x, b) in v[..256].iter_mut().enumerate() {
                *b = x as u8;
            }
        }
        Self {
            v,
            space,
            stop: 256,
            failed: false,
            joins: 0,
        }
    }

    /// A handle's start and length (0 is the empty word)
    #[inline(always)]
    fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> FLAT_BITS) as usize;
        if n >= FLAT_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }

    /// The handle of `x` then `y`, spelled at the tape's stop, or 0 with `failed` set when the
    /// tape is full (the block then takes the shipped construction)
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
        let stop = self.stop + prefix + len;
        // `p < FLAT_SPACE` keeps the start inside the handle's 19 bits; the short copies below
        // write at most `2 * INLINE` bytes from `p`, inside the tape's slack
        if stop > self.space {
            self.failed = true;
            return 0;
        }
        let p = self.stop + prefix;
        self.stop = stop;
        self.joins += 1;
        if prefix != 0 {
            self.v[p - 4..p].copy_from_slice(&(len as u32).to_le_bytes());
        }
        // both operands end at or before the old stop, below `p`: the copies never overlap
        // their sources
        if m <= INLINE && n <= INLINE {
            let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
            let w: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
            self.v[p..p + INLINE].copy_from_slice(&u);
            self.v[p + m..p + m + INLINE].copy_from_slice(&w);
        } else {
            self.v.copy_within(a..a + m, p);
            self.v.copy_within(b..b + n, p + m);
        }
        ((len.min(FLAT_ESC) as u32) << FLAT_BITS) | (p as u32)
    }
}

/// The elimination's arena view with the tape: the shipped node layout (`L::STRIDE` words,
/// the width then the word last), where a word is a tape handle
struct Flat<'a, L: Links> {
    a: &'a mut [u32],
    tape: Tape<'a>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<L: Links> Flat<'_, L> {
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

    /// As the shipped `assign_bottom`: each node's bottom coordinate, from both ends of the
    /// side-1 list, into its `L::BOTTOM` word
    fn assign_bottom(&mut self, rows: u32) {
        let mut first = L::next(self.a, 0, 1);
        let mut last = L::prev(self.a, 0, 1);
        let (mut lo, mut hi) = (0, rows);
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            self.a[first as usize * L::STRIDE + L::BOTTOM] = lo;
            self.a[last as usize * L::STRIDE + L::BOTTOM] = hi;
            lo += width;
            if next == last {
                assert_eq!(lo, hi);
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.a[first as usize * L::STRIDE + L::BOTTOM] = lo;
            lo += self.width(first);
        }
        assert_eq!(lo, hi);
    }

    /// `word` repeated `q` times, by squaring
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

    /// The shipped elimination's steps (`Elim::eliminate`), each spelling its word on the tape;
    /// stops early, with `tape.failed`, when the tape is full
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

/// The long-word table's slot for a word: its first, middle and last eight bytes, its length
/// and its retained byte. A collision only evicts; sharing requires equal bytes
#[inline(always)]
fn long_hash(bytes: &[u8], tail: u8) -> usize {
    let n = bytes.len();
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let h = part(0).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ part(n - 8)
            .rotate_left(29)
            .wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ part((n >> 1) - 4).wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ ((n as u64) << 8 | u64::from(tail)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((h ^ (h >> 30)) as usize) & (LONG_TABLE - 1)
}

impl Kernel {
    /// The induced construction with compact flat spelling, or `None`, having written no
    /// band, code or spelling, when the block's words overflow the tape
    pub(in crate::open) fn induced_flat(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
    ) -> Option<[usize; 256]> {
        let most = Self::nodes_most(ns);
        if self.wide(ns) {
            self.induced_flat_with::<Wide>(ns, n, thin, stats, most)
        } else {
            self.induced_flat_with::<Narrow>(ns, n, thin, stats, most)
        }
    }

    fn induced_flat_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
    ) -> Option<[usize; 256]> {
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
        #[cfg(test)]
        let space = endpoint.flat.limit.unwrap_or(FLAT_SPACE);
        #[cfg(not(test))]
        let space = FLAT_SPACE;
        #[cfg(test)]
        if endpoint.clobber == Clobber::OrderBeforeNodes {
            image_order.fill(0xA5A5_A5A5);
        }
        let mut e = Flat::<L> {
            a: arena,
            tape: Tape::new(&mut endpoint.flat.tape, space),
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, atom(s.byte));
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
        #[cfg(test)]
        let spirals = endpoint.spirals.unwrap_or(widest > CERTIFIED_WIDTH);
        #[cfg(not(test))]
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        if e.tape.failed {
            // nothing but the arena (rebuilt from the strips) and the tape is written
            #[cfg(test)]
            {
                endpoint.flat.last = Some(false);
            }
            return None;
        }
        #[cfg(test)]
        {
            endpoint.flat.last = Some(true);
        }
        // the image order is dead only from here: the fallback above reads it again
        #[cfg(test)]
        if endpoint.clobber == Clobber::OrderAfterNodes {
            image_order.fill(0xA5A5_A5A5);
        }
        stats.steps = steps;
        stats.rules = e.tape.joins;
        let nodes = e.nodes as usize;
        e.assign_bottom(stats.retained as u32);
        #[cfg(test)]
        if endpoint.clobber == Clobber::ArenaBeforeBands {
            e.a[..L::STRIDE * nodes].fill(0xA5A5_A5A5);
        }
        let _ = nodes;
        let arena: &[u32] = e.a;
        let tape: &[u8] = e.tape.v;

        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);
        let table = &mut endpoint.flat.long;
        if table.len() != LONG_TABLE {
            table.clear();
            table.resize(LONG_TABLE, 0);
        } else {
            table.fill(0);
        }

        let mut cursors = [0usize; 256];
        let mut id = L::next(arena, 0, 0);
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            let byte = a as u8;
            while k < end {
                let o = id as usize * L::STRIDE;
                let node_width = arena[o + L::STRIDE - 2];
                let width = (end - k).min(node_width - in_node);
                // as the shipped loop: every band takes a row, so the loop always ends
                assert!(width > 0);
                let dst = arena[o + L::BOTTOM] + in_node;
                let w = arena[o + L::STRIDE - 1];
                let p = (w & FLAT_MASK) as usize;
                let rn = (w >> FLAT_BITS) as usize;
                let height = if rn >= FLAT_ESC {
                    u32::from_le_bytes(tape[p - 4..p].try_into().unwrap()) as usize
                } else {
                    rn
                };
                let code = if height == 0 {
                    u32::from(byte)
                } else {
                    stats.words += 1;
                    stats.copies += width as usize;
                    stats.traced += height;
                    stats.thick_area += width as usize * height;
                    stats.unit_work += usize::from(width == 1) * height;
                    stats.longest = stats.longest.max(height);
                    if height < INLINE {
                        // the word then its retained byte, zero-padded as the shipped entries
                        let raw = u128::from_le_bytes(tape[p..p + INLINE].try_into().unwrap());
                        let mask = (1u128 << (8 * height)) - 1;
                        let entry =
                            ((raw & mask) | (u128::from(byte) << (8 * height))).to_le_bytes();
                        let c = lens.len() as u32;
                        inline16.push(entry);
                        lens.push((height + 1) as u8);
                        c
                    } else {
                        let raw = &tape[p..p + height];
                        let h = long_hash(raw, byte);
                        let old = table[h] as usize;
                        let same = old != 0 && {
                            let prev = long_word(&inline16[old], spelling);
                            prev.len() == height + 1
                                && prev[height] == byte
                                && &prev[..height] == raw
                        };
                        if same {
                            old as u32
                        } else {
                            let start = spelling.len() as u32;
                            spelling.extend_from_slice(raw);
                            spelling.push(byte);
                            let c = lens.len() as u32;
                            inline16.push(long_slot(start, spelling.len() as u32));
                            lens.push(LONG);
                            table[h] = c;
                            c
                        }
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(arena, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        Some(cursors)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::b5::{plain, runs_column, Lcg};
    use super::super::super::dense::dense_column;
    use super::super::super::{long_word, Kernel, LIMIT, LONG};
    use crate::runs::Runs;

    /// Each band's rows and its spelled word (the word then its retained byte), whatever its
    /// code: the flat and the shipped constructions number codes differently (no short-word
    /// sharing) but must spell every band alike
    fn spelled(k: &Kernel) -> Vec<(u32, u32, Vec<u8>)> {
        k.bands
            .iter()
            .map(|b| {
                let c = b.code() as usize;
                let word = if c < 256 {
                    vec![c as u8]
                } else if k.lens[c] == LONG {
                    long_word(&k.inline16[c], &k.spelling).to_vec()
                } else {
                    k.inline16[c][..usize::from(k.lens[c])].to_vec()
                };
                (b.end(), b.dst(), word)
            })
            .collect()
    }

    fn run(k: &mut Kernel, l: &[u8], p: u32) -> Vec<u8> {
        run_counted(k, l, p).0
    }

    /// The output and the joins spelled (0: a block whose words need no join never overflows)
    fn run_counted(k: &mut Kernel, l: &[u8], p: u32) -> (Vec<u8>, usize) {
        let r = Runs::of_column(l);
        let mut out = Vec::new();
        let s = k.run::<true, true>(r.records(), l.len(), p, LIMIT, &mut out);
        (out, s.rules)
    }

    fn columns() -> Vec<Vec<u8>> {
        let mut g = Lcg(0x666c_6174);
        vec![
            runs_column(&mut g, 200_000, 60, 12),
            runs_column(&mut g, 120_000, 6, 18),
            runs_column(&mut g, 70_000, 256, 400),
            dense_column(&mut g, 300_000, 40),
            (0..100_000u32).map(|i| (i % 2) as u8).collect(),
        ]
    }

    /// On ordinary columns the flat construction is taken, spells every band as the shipped
    /// construction does, and the output is the plain inverse's
    #[test]
    fn flat_spells_every_band_as_shipped() {
        for l in columns() {
            for p in [0, l.len() as u32 / 3, l.len() as u32 - 1] {
                let want = plain(&l, p);
                let mut flat = Kernel::default();
                assert!(run(&mut flat, &l, p) == want, "flat n {} p {p}", l.len());
                if flat.endpoint.flat.last.is_none() {
                    // not induced (no thick strips): nothing to compare
                    continue;
                }
                assert_eq!(flat.endpoint.flat.last, Some(true), "n {}", l.len());
                let mut shipped = Kernel::default();
                shipped.endpoint.flat.limit = Some(0);
                let (out, joins) = run_counted(&mut shipped, &l, p);
                assert!(out == want, "shipped n {} p {p}", l.len());
                if shipped.endpoint.flat.last == Some(true) {
                    // no join to spell, so no overflow and nothing to compare
                    assert_eq!(joins, 0);
                    continue;
                }
                assert!(
                    spelled(&flat) == spelled(&shipped),
                    "bands n {} p {p}",
                    l.len()
                );
                // long words only are shared: never more codes than the shipped words allow
                assert!(flat.lens.len() >= shipped.lens.len());
            }
        }
    }

    /// A tape too small for the block falls back, before writing anything, to the shipped
    /// construction, exactly; the same kernel then builds flat again
    #[test]
    fn overflow_falls_back_exactly_and_recovers() {
        let mut k = Kernel::default();
        for l in columns() {
            let p = l.len() as u32 / 2;
            let want = plain(&l, p);
            for limit in [Some(256), Some(4096), Some(40_000), None] {
                k.endpoint.flat.limit = limit;
                assert!(run(&mut k, &l, p) == want, "n {} limit {limit:?}", l.len());
            }
            k.endpoint.flat.limit = Some(256);
            let (_, joins) = run_counted(&mut k, &l, p);
            if k.endpoint.flat.last == Some(true) {
                assert_eq!(joins, 0, "n {}", l.len());
            }
            k.endpoint.flat.limit = None;
        }
    }

    /// Long words repeated across bands share one copy in `spelling`
    #[test]
    fn long_words_are_shared() {
        let mut g = Lcg(0x6c6f_6e67);
        let l = runs_column(&mut g, 200_000, 4, 40);
        let mut k = Kernel::default();
        assert!(run(&mut k, &l, 7) == plain(&l, 7));
        let longs = k.lens[256..].iter().filter(|&&x| x == LONG).count();
        let long_bands = k
            .bands
            .iter()
            .filter(|b| b.code() >= 256 && k.lens[b.code() as usize] == LONG)
            .count();
        assert!(
            longs > 0 && longs < long_bands,
            "{longs} codes, {long_bands} bands"
        );
    }
}
