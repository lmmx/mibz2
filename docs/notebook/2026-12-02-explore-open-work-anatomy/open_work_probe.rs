#![forbid(unsafe_code)]
//! Cold work-anatomy ablation probe for OpenCells' top two instruction sinks:
//!   Track A: Walk::run::<4> (src/open/lanes.rs) — W0..W4
//!   Track B: induced_with::<Narrow> (src/open/endpoint.rs) — E0..E3
//!
//! 100% safe Rust, zero src/ edits, verified byte-exact against mibz2::decode on every block.
//! Modes:
//!   verify <bz2>                  - verify 100% byte-exact parity across all variants + print block stats
//!   bench-walk <bz2> [reps]       - interleaved CLOCK_THREAD_CPUTIME_ID for W0..W4 (warm & L3-cold)
//!   bench-end <bz2> [reps]        - interleaved CLOCK_THREAD_CPUTIME_ID for E0..E3 (warm & L3-cold)
//!   cg-walk <bz2> <W0|W1|W2|W3|W4> - run a single walk variant once for deterministic callgrind Ir
//!   cg-end  <bz2> <E0|E1|E2|E3>    - run a single endpoint variant once for deterministic callgrind Ir

use mibz2::stream::{Event, Scanner, SliceSource};

const INLINE: usize = 16;
const LONG: u8 = u8::MAX;
const LIMIT: u32 = 16;
const ANCHORS: usize = 16;
const TAG: u32 = 1 << 31;
const SLAB: usize = 4 * 1024;
const LANES: usize = 4;
const MAX_TAILS: usize = ANCHORS * SLAB;
const RULE: usize = 4;
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;
const CERTIFIED_WIDTH: u32 = 32_768;
const SPIRAL_RULES: usize = 2 * 20 + 1;

// Timing uses std::time::Instant (nanosecond monotonic clock; /proc/thread-self/schedstat
// is quantized to 4 ms jiffies on this VM kernel).

#[derive(Clone, Copy, Default)]
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}

impl Strip {
    #[inline(always)]
    fn pack(self) -> [u32; 3] {
        [self.from, self.to, (self.width << 8) | u32::from(self.byte)]
    }
    #[inline(always)]
    fn unpack(w: &[u32]) -> Strip {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xff) as u8,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Band {
    end: u32,
    dst: u32,
    code: u32,
}

#[allow(dead_code)]
#[derive(Default, Clone, Copy)]
struct Counts {
    words: usize,
    copies: usize,
    traced: usize,
    thick_area: usize,
    unit_work: usize,
    longest: usize,
    open_nodes: usize,
    steps: usize,
    rules: usize,
    retained: usize,
}

#[inline(always)]
fn starts(c: [u32; 256]) -> [u32; 256] {
    let mut s = [0u32; 256];
    let mut sum = 0u32;
    for a in 0..256 {
        s[a] = sum;
        sum += c[a];
    }
    s
}

#[inline(always)]
fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

#[inline(always)]
fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

fn literal(byte: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(byte) + 1)
}

/// Pure-safe MTF + RLE2 into maximal (byte, pos, width) runs from Symbols.
fn mtf_maximal_runs(b: &mibz2::block::Symbols) -> (Vec<(u8, u32, u32)>, usize) {
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut runs: Vec<(u8, u32, u32)> = Vec::new();
    let mut pos = 0u32;
    let (mut run, mut weight) = (0u32, 1u32);
    let push_run = |runs: &mut Vec<(u8, u32, u32)>, pos: &mut u32, c: u8, w: u32| {
        if let Some(last) = runs.last_mut() {
            if last.0 == c {
                last.2 += w;
                *pos += w;
                return;
            }
        }
        runs.push((c, *pos, w));
        *pos += w;
    };
    for &s in &b.syms {
        if s <= 1 {
            run += (u32::from(s) + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            let c = b.seq_to_unseq[list[0] as usize];
            push_run(&mut runs, &mut pos, c, run);
            run = 0;
            weight = 1;
        }
        if s == b.eob {
            break;
        }
        let nn = (s - 1) as usize;
        let v = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = v;
        let c = b.seq_to_unseq[v as usize];
        push_run(&mut runs, &mut pos, c, 1);
    }
    (runs, pos as usize)
}

#[inline(always)]
fn split_run(
    c: u8,
    pos: u32,
    width: u32,
    p: u32,
    limit: u32,
    mut visit: impl FnMut(u8, u32, u32, bool),
) {
    let end = pos + width;
    if width > limit && (pos..end).contains(&p) {
        if pos < p {
            visit(c, pos, p - pos, false);
        }
        visit(c, p, 1, true);
        if p + 1 < end {
            visit(c, p + 1, end - p - 1, false);
        }
    } else {
        visit(c, pos, width, width <= limit);
    }
}

/// Complete extracted OpenCells block ready for Track A (walk) & Track B (endpoint).
#[allow(dead_code)]
struct OpenBlock {
    n: usize,
    m: u32,
    mark: u32,
    bits: u32,
    ns: usize,
    strips_packed: Vec<u32>,
    image_order: Vec<u32>,
    thin: [u32; 256],
    // Walk inputs:
    edges: Vec<u32>,
    edges_p2: Vec<u32>,
    spelling: Vec<u8>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    // Padded power-of-2 lens/inline for W2:
    inline16_p2: Vec<[u8; INLINE]>,
    lens_p2: Vec<u8>,
    code_mask: u32,
    // Unified 16-byte Entry16 table (bytes 0..15 + byte 15 = len or LONG) for W3:
    // len == 16 words are moved into spelling_u15 & marked LONG in byte 15.
    spelling_u15: Vec<u8>,
    entries_u15_p2: Vec<[u8; INLINE]>,
    len16_words: usize,
    expected_bwt: Vec<u8>,
    crc: u32,
    expected_decoded: Vec<u8>,
}

// ============================================================================
// TRACK B: ENDPOINT ELIMINATION VARIANTS (E0..E3)
// ============================================================================

struct ElimE0<'a> {
    a: &'a mut [u32],
    base: usize,
    top: usize,
    nodes: u32,
}

impl ElimE0<'_> {
    #[inline(always)]
    fn prev(&self, id: u32, side: usize) -> u32 {
        self.a[id as usize * 4 + side] & 0xFFFF
    }
    #[inline(always)]
    fn next(&self, id: u32, side: usize) -> u32 {
        self.a[id as usize * 4 + side] >> 16
    }
    #[inline(always)]
    fn set_prev(&mut self, id: u32, side: usize, to: u32) {
        let w = &mut self.a[id as usize * 4 + side];
        *w = (*w & 0xFFFF_0000) | to;
    }
    #[inline(always)]
    fn set_next(&mut self, id: u32, side: usize, to: u32) {
        let w = &mut self.a[id as usize * 4 + side];
        *w = (*w & 0xFFFF) | (to << 16);
    }
    #[inline(always)]
    fn width(&self, id: u32) -> u32 {
        self.a[id as usize * 4 + 2]
    }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) {
        self.a[id as usize * 4 + 2] = w;
    }
    #[inline(always)]
    fn word(&self, id: u32) -> u32 {
        self.a[id as usize * 4 + 3]
    }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u32) {
        self.a[id as usize * 4 + 3] = w;
    }
    #[inline(always)]
    fn bottom(&self, id: u32) -> u32 {
        self.a[id as usize * 4 + 1]
    }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) {
        self.a[id as usize * 4 + 1] = x;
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
            self.set_next(*tail, side, id);
        }
        self.set_prev(id, side, *tail);
        *tail = id;
    }
    fn close(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0;
        for (head, tail) in [first, second] {
            if tail == 0 {
                continue;
            }
            self.set_next(prev, side, head);
            self.set_prev(head, side, prev);
            prev = tail;
        }
        self.set_next(prev, side, 0);
        self.set_prev(0, side, prev);
    }
    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let (p, n) = (self.prev(id, side), self.next(id, side));
        self.set_next(p, side, n);
        self.set_prev(n, side, p);
    }
    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let prev = self.prev(id, side);
        self.set_next(prev, side, 0);
        self.set_prev(0, side, prev);
    }
    #[inline(always)]
    fn insert(&mut self, at: u32, id: u32, side: usize) {
        let next = self.next(at, side);
        self.set_prev(id, side, at);
        self.set_next(id, side, next);
        self.set_next(at, side, id);
        self.set_prev(next, side, id);
    }
    #[inline(always)]
    fn rule(&self, w: u32) -> usize {
        self.base + (w - 257) as usize * RULE
    }
    #[inline(always)]
    fn len(&self, w: u32) -> u32 {
        if w <= 256 {
            u32::from(w != 0)
        } else {
            let r = self.rule(w);
            let tag = self.a[r + 3];
            if tag >> 28 == 0 {
                tag >> 24
            } else {
                self.a[r + 2]
            }
        }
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
            | (u128::from(self.a[r + 3] & 0x00ff_ffff) << 96)
    }
    #[inline(always)]
    fn join(&mut self, left: u32, right: u32) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let id = ((self.top - self.base) / RULE) as u32 + 257;
        let (left_len, right_len) = (left >> ID_BITS, right >> ID_BITS);
        let (left, right) = (left & ID_MASK, right & ID_MASK);
        let len = if left_len < SATURATED && right_len < SATURATED {
            left_len + right_len
        } else {
            self.len(left) + self.len(right)
        };
        let rule = if len < INLINE as u32 {
            let bytes = self.short_payload(left)
                | (self.short_payload(right) << (8 * left_len))
                | (u128::from(len) << 120);
            [
                bytes as u32,
                (bytes >> 32) as u32,
                (bytes >> 64) as u32,
                (bytes >> 96) as u32,
            ]
        } else {
            [left, right, len, u32::MAX]
        };
        self.a[self.top..self.top + RULE].copy_from_slice(&rule);
        self.top += RULE;
        (len.min(SATURATED) << ID_BITS) | id
    }
    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
        loop {
            if e & 1 == 1 {
                acc = self.join(acc, base);
            }
            e >>= 1;
            if e == 0 {
                break acc;
            }
            base = self.join(base, base);
        }
    }
    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) -> bool {
        let (mut left, mut taken) = (*remaining, *steps);
        let room = if SPIRALS { SPIRAL_RULES * RULE } else { RULE };
        let done = loop {
            if left == 0 {
                break true;
            }
            if self.top + room > self.a.len() {
                break false;
            }
            let (x, y) = (self.prev(0, 0), self.prev(0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && self.prev(y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power(self.word(x), q);
                    let word = self.join(head, self.word(y));
                    self.set_word(y, word);
                    self.set_width(x, aw - q * bw);
                    left -= q * bw;
                    taken += q as usize;
                    continue;
                }
                if aw < bw && self.prev(x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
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
    fn assign_bottom(&mut self, rows: u32) {
        let mut first = self.next(0, 1);
        let mut last = self.prev(0, 1);
        let (mut lo, mut hi) = (0, rows);
        while first != last {
            let next = self.next(first, 1);
            let prev = self.prev(last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            self.set_bottom(first, lo);
            self.set_bottom(last, hi);
            lo += width;
            if next == last {
                return;
            }
            first = next;
            last = prev;
        }
        if first != 0 {
            self.set_bottom(first, lo);
        }
    }
    fn inline_word(
        &mut self,
        word: u32,
        byte: u8,
        stack: &mut Vec<u32>,
        spelling: &mut Vec<u8>,
    ) -> ([u8; INLINE], u8) {
        let id = word & ID_MASK;
        let height = (word >> ID_BITS) as usize;
        if height < INLINE {
            let mut bytes = self.short_payload(id).to_le_bytes();
            bytes[height] = byte;
            (bytes, (height + 1) as u8)
        } else {
            let start = spelling.len() as u32;
            self.append(id, stack, spelling);
            spelling.push(byte);
            (long_slot(start, spelling.len() as u32), LONG)
        }
    }
    fn append(&mut self, word: u32, stack: &mut Vec<u32>, dest: &mut Vec<u8>) {
        stack.clear();
        stack.push(word);
        while let Some(id) = stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let r = self.rule(id);
                let tag = self.a[r + 3];
                if tag >> 28 == 0 {
                    let bytes = self.short_payload(id).to_le_bytes();
                    dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                    continue;
                }
                let rule = &mut self.a[r..r + RULE];
                if tag == u32::MAX {
                    rule[3] = 0x8000_0000 | dest.len() as u32;
                    stack.push(rule[1]);
                    stack.push(rule[0]);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    dest.extend_from_within(start..start + rule[2] as usize);
                }
            }
        }
    }
}

fn spelling_hash(entry: &[u8; INLINE], len: u8, bytes: &[u8]) -> u64 {
    let (low, high, middle) = if len == LONG {
        let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
        (part(0), part(bytes.len() - 8), part(bytes.len() / 2 - 4))
    } else {
        let value = u128::from_le_bytes(*entry);
        (value as u64, (value >> 64) as u64, 0)
    };
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

struct EndpointScratch {
    arena: Vec<u32>,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    stack: Vec<u32>,
    // E2/E3 SoA unpacked u16 link arrays (same 8 B/node as Narrow's 2 u32s, 0 bitmask RMW!)
    prev0: Vec<u16>,
    next0: Vec<u16>,
    prev1: Vec<u16>,
    next1: Vec<u16>,
    width: Vec<u32>,
    word: Vec<u32>,
    rules: Vec<[u32; 4]>,
    // Generation-tagged caches for E3 (0 memset per block!)
    gen_tag: u32,
    pair_gen: Vec<u32>,
    pair_key: Vec<u32>,
    pair_val: Vec<u32>,
    cont_gen: Vec<u32>,
    cont_val: Vec<u32>,
}

impl Default for EndpointScratch {
    fn default() -> Self {
        Self {
            arena: Vec::new(),
            bands: Vec::new(),
            spelling: Vec::new(),
            inline16: Vec::new(),
            lens: Vec::new(),
            stack: Vec::new(),
            prev0: Vec::new(),
            next0: Vec::new(),
            prev1: Vec::new(),
            next1: Vec::new(),
            width: Vec::new(),
            word: Vec::new(),
            rules: Vec::new(),
            gen_tag: 1,
            pair_gen: vec![0; 1024],
            pair_key: vec![0; 1024],
            pair_val: vec![0; 1024],
            cont_gen: vec![0; 4096],
            cont_val: vec![0; 4096],
        }
    }
}

fn begin_inline(words: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    if inline16.len() < 256 {
        inline16.clear();
        inline16.extend((0..=255u8).map(|c| {
            let mut v = [0; INLINE];
            v[0] = c;
            v
        }));
        lens.clear();
        lens.resize(256, 1);
    }
    inline16.truncate(256);
    lens.truncate(256);
    inline16.reserve_exact(words);
    lens.reserve_exact(words);
}

/// E0 (WITH_STATS=true: verbatim shipped) / E1 (WITH_STATS=false: census-gated stats)
#[inline(never)]
fn run_endpoint_e01<const WITH_STATS: bool>(
    blk: &OpenBlock,
    sc: &mut EndpointScratch,
    stats: &mut Counts,
) -> [usize; 256] {
    let ns = blk.ns;
    let n = blk.n as u32;
    let most = 3 * ns + 3;
    let need = 4 * ns + (4 + RULE) * most;
    if sc.arena.len() < need {
        sc.arena.resize(need, 0);
    }
    sc.arena[..3 * ns].copy_from_slice(&blk.strips_packed);
    sc.arena[3 * ns..4 * ns].copy_from_slice(&blk.image_order);
    let (hdr, arena) = sc.arena.split_at_mut(4 * ns);
    let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
    let mut e = ElimE0 {
        a: arena,
        base: 0,
        top: 0,
        nodes: 0,
    };
    e.node(0, 0);
    let mut widest = 0u32;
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
    if WITH_STATS {
        stats.open_nodes = e.nodes as usize - 1;
    }
    for side in 0..2 {
        e.close(side, terminals[side], order[side]);
    }
    e.base = 4 * e.nodes as usize;
    e.top = e.base;
    let (mut remaining, mut steps) = (n, 0);
    let spirals = widest > CERTIFIED_WIDTH;
    while !if spirals {
        e.eliminate::<true>(&mut remaining, &mut steps)
    } else {
        e.eliminate::<false>(&mut remaining, &mut steps)
    } {
        let (base, top, nodes) = (e.base, e.top, e.nodes);
        let grow_to = (4 * ns + top + RULE).max(2 * sc.arena.len());
        sc.arena.resize(grow_to, 0);
        e = ElimE0 {
            a: &mut sc.arena[4 * ns..],
            base,
            top,
            nodes,
        };
    }
    if WITH_STATS {
        stats.steps = steps;
        stats.rules = (e.top - e.base) / RULE;
    }
    e.assign_bottom(blk.m);
    const PAIR_WORDS: usize = 2 * 1024;
    const CACHE_WORDS: usize = PAIR_WORDS + 4096;
    let (base, top, nodes) = (e.base, e.top, e.nodes);
    let (header, arena) = sc.arena.split_at_mut(4 * ns);
    let (live, tail) = arena.split_at_mut(top);
    let cache = if header.len() >= CACHE_WORDS {
        header
    } else {
        tail
    };
    let (pairs, contents) = if cache.len() >= CACHE_WORDS {
        cache[..CACHE_WORDS].fill(0);
        cache[..CACHE_WORDS].split_at_mut(PAIR_WORDS)
    } else {
        (&mut [][..], &mut [][..])
    };
    let mut e = ElimE0 {
        a: live,
        base,
        top,
        nodes,
    };
    sc.bands.clear();
    sc.spelling.clear();
    begin_inline(1536, &mut sc.inline16, &mut sc.lens);
    let mut cursors = [0usize; 256];
    let mut id = e.next(0, 0);
    let mut in_node = 0u32;
    let mut k = 0u32;
    for a in 0..256 {
        cursors[a] = sc.bands.len();
        let end = k + blk.thin[a];
        while k < end {
            let node_width = e.width(id);
            let node_word = e.word(id);
            let width = (end - k).min(node_width - in_node);
            let dst = e.bottom(id) + in_node;
            if WITH_STATS && node_word != 0 {
                let grade = node_word >> ID_BITS;
                let height = if grade == SATURATED {
                    e.len(node_word & ID_MASK)
                } else {
                    grade
                } as usize;
                stats.words += 1;
                stats.copies += width as usize;
                stats.traced += height;
                stats.thick_area += width as usize * height;
                stats.unit_work += usize::from(width == 1) * height;
                stats.longest = stats.longest.max(height);
            }
            let code = if node_word == 0 {
                a as u32
            } else {
                let wid = node_word & ID_MASK;
                let key = (wid << 8) | (a as u32);
                let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                if !pairs.is_empty() && pairs[slot] == key {
                    pairs[slot + 1]
                } else {
                    let start = sc.spelling.len();
                    let memoized =
                        node_word >> ID_BITS >= INLINE as u32 && e.a[e.rule(wid) + 3] != u32::MAX;
                    let (entry, len) =
                        e.inline_word(node_word, a as u8, &mut sc.stack, &mut sc.spelling);
                    let code = if contents.is_empty() {
                        let c = sc.lens.len() as u32;
                        sc.inline16.push(entry);
                        sc.lens.push(len);
                        c
                    } else {
                        let bytes = if len == LONG {
                            &sc.spelling[start..]
                        } else {
                            &entry[..len as usize]
                        };
                        let index =
                            spelling_hash(&entry, len, bytes) as usize & (contents.len() - 1);
                        let old = contents[index] as usize;
                        let same = old != 0
                            && sc.lens[old] == len
                            && if len == LONG {
                                long_word(&sc.inline16[old], &sc.spelling) == bytes
                            } else {
                                sc.inline16[old] == entry
                            };
                        if same {
                            if len == LONG {
                                if memoized {
                                    sc.spelling.truncate(start);
                                } else {
                                    sc.spelling.pop();
                                }
                            }
                            old as u32
                        } else {
                            let c = sc.lens.len() as u32;
                            sc.inline16.push(entry);
                            sc.lens.push(len);
                            contents[index] = c;
                            c
                        }
                    };
                    if !pairs.is_empty() {
                        pairs[slot] = key;
                        pairs[slot + 1] = code;
                    }
                    code
                }
            };
            sc.bands.push(Band {
                end: k + width,
                dst,
                code,
            });
            in_node += width;
            k += width;
            if in_node == node_width {
                id = e.next(id, 0);
                in_node = 0;
            }
        }
    }
    cursors
}

/// E2 (GEN_CACHE=false) / E3 (GEN_CACHE=true):
/// Safe unpacked u16 SoA links (zero bit-masking RMW, power-of-2 padded node arrays -> 0 bounds
/// checks via & mask in safe Rust!) + structured `[u32; 4]` rules + census-gated stats.
#[inline(never)]
fn run_endpoint_e23<const GEN_CACHE: bool>(
    blk: &OpenBlock,
    sc: &mut EndpointScratch,
) -> [usize; 256] {
    let ns = blk.ns;
    let n = blk.n as u32;
    let most = 3 * ns + 3;
    let p2 = most.next_power_of_two();
    let nmask = p2 - 1;
    if sc.prev0.len() < p2 {
        sc.prev0.resize(p2, 0);
        sc.next0.resize(p2, 0);
        sc.prev1.resize(p2, 0);
        sc.next1.resize(p2, 0);
        sc.width.resize(p2, 0);
        sc.word.resize(p2, 0);
    }
    let prev0 = &mut sc.prev0[..p2];
    let next0 = &mut sc.next0[..p2];
    let prev1 = &mut sc.prev1[..p2];
    let next1 = &mut sc.next1[..p2];
    let widths = &mut sc.width[..p2];
    let words = &mut sc.word[..p2];
    let mut nodes = 1u32;
    widths[0] = 0;
    words[0] = 0;
    let mut widest = 0u32;
    for i in 0..ns {
        let s = Strip::unpack(&blk.strips_packed[3 * i..3 * i + 3]);
        let id = nodes as usize & nmask;
        nodes += 1;
        widths[id] = s.width;
        words[id] = literal(s.byte);
        widest = widest.max(s.width);
    }
    let (mut t0h, mut t0t, mut o0h, mut o0t) = (0u16, 0u16, 0u16, 0u16);
    let (mut t1h, mut t1t, mut o1h, mut o1t) = (0u16, 0u16, 0u16, 0u16);
    let mut x = 0u32;
    for i in 0..ns {
        let s = Strip::unpack(&blk.strips_packed[3 * i..3 * i + 3]);
        if x < s.from {
            widest = widest.max(s.from - x);
            let id = nodes as u16;
            nodes += 1;
            let iu = id as usize & nmask;
            widths[iu] = s.from - x;
            words[iu] = 0;
            // append to o0
            if o0t == 0 { o0h = id; } else { next0[o0t as usize & nmask] = id; }
            prev0[iu] = o0t;
            o0t = id;
            // append to t1
            if t1t == 0 { t1h = id; } else { next1[t1t as usize & nmask] = id; }
            prev1[iu] = t1t;
            t1t = id;
        }
        let id = (i + 1) as u16;
        let iu = id as usize & nmask;
        if o0t == 0 { o0h = id; } else { next0[o0t as usize & nmask] = id; }
        prev0[iu] = o0t;
        o0t = id;
        x = s.from + s.width;
    }
    if x < n {
        widest = widest.max(n - x);
        let id = nodes as u16;
        nodes += 1;
        let iu = id as usize & nmask;
        widths[iu] = n - x;
        words[iu] = 0;
        if o0t == 0 { o0h = id; } else { next0[o0t as usize & nmask] = id; }
        prev0[iu] = o0t;
        o0t = id;
        if t1t == 0 { t1h = id; } else { next1[t1t as usize & nmask] = id; }
        prev1[iu] = t1t;
        t1t = id;
    }
    x = 0;
    for &i in &blk.image_order {
        let idx = i as usize;
        let s = Strip::unpack(&blk.strips_packed[3 * idx..3 * idx + 3]);
        if x < s.to {
            widest = widest.max(s.to - x);
            let id = nodes as u16;
            nodes += 1;
            let iu = id as usize & nmask;
            widths[iu] = s.to - x;
            words[iu] = 0;
            if o1t == 0 { o1h = id; } else { next1[o1t as usize & nmask] = id; }
            prev1[iu] = o1t;
            o1t = id;
            if t0t == 0 { t0h = id; } else { next0[t0t as usize & nmask] = id; }
            prev0[iu] = t0t;
            t0t = id;
        }
        let id = (i + 1) as u16;
        let iu = id as usize & nmask;
        if o1t == 0 { o1h = id; } else { next1[o1t as usize & nmask] = id; }
        prev1[iu] = o1t;
        o1t = id;
        x = s.to + s.width;
    }
    if x < n {
        widest = widest.max(n - x);
        let id = nodes as u16;
        nodes += 1;
        let iu = id as usize & nmask;
        widths[iu] = n - x;
        words[iu] = 0;
        if o1t == 0 { o1h = id; } else { next1[o1t as usize & nmask] = id; }
        prev1[iu] = o1t;
        o1t = id;
        if t0t == 0 { t0h = id; } else { next0[t0t as usize & nmask] = id; }
        prev0[iu] = t0t;
        t0t = id;
    }
    // close side 0: t0 then o0
    {
        let mut p = 0u16;
        for (h, t) in [(t0h, t0t), (o0h, o0t)] {
            if t == 0 { continue; }
            next0[p as usize & nmask] = h;
            prev0[h as usize & nmask] = p;
            p = t;
        }
        next0[p as usize & nmask] = 0;
        prev0[0] = p;
    }
    // close side 1: t1 then o1
    {
        let mut p = 0u16;
        for (h, t) in [(t1h, t1t), (o1h, o1t)] {
            if t == 0 { continue; }
            next1[p as usize & nmask] = h;
            prev1[h as usize & nmask] = p;
            p = t;
        }
        next1[p as usize & nmask] = 0;
        prev1[0] = p;
    }

    sc.rules.clear();
    sc.rules.reserve(nodes as usize * 2);

    #[inline(always)]
    fn rlen(rules: &[[u32; 4]], w: u32) -> u32 {
        if w <= 256 {
            u32::from(w != 0)
        } else {
            let r = &rules[(w - 257) as usize];
            let tag = r[3];
            if tag >> 28 == 0 { tag >> 24 } else { r[2] }
        }
    }
    #[inline(always)]
    fn spayload(rules: &[[u32; 4]], id: u32) -> u128 {
        if id <= 256 {
            return u128::from(id - 1);
        }
        let r = &rules[(id - 257) as usize];
        u128::from(r[0])
            | (u128::from(r[1]) << 32)
            | (u128::from(r[2]) << 64)
            | (u128::from(r[3] & 0x00ff_ffff) << 96)
    }
    #[inline(always)]
    fn join_r(rules: &mut Vec<[u32; 4]>, left: u32, right: u32) -> u32 {
        if left == 0 { return right; }
        if right == 0 { return left; }
        let id = rules.len() as u32 + 257;
        let (ll, rl) = (left >> ID_BITS, right >> ID_BITS);
        let (l, r) = (left & ID_MASK, right & ID_MASK);
        let len = if ll < SATURATED && rl < SATURATED { ll + rl } else { rlen(rules, l) + rlen(rules, r) };
        let rule = if len < INLINE as u32 {
            let bytes = spayload(rules, l) | (spayload(rules, r) << (8 * ll)) | (u128::from(len) << 120);
            [bytes as u32, (bytes >> 32) as u32, (bytes >> 64) as u32, (bytes >> 96) as u32]
        } else {
            [l, r, len, u32::MAX]
        };
        rules.push(rule);
        (len.min(SATURATED) << ID_BITS) | id
    }
    fn power_r(rules: &mut Vec<[u32; 4]>, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
        loop {
            if e & 1 == 1 { acc = join_r(rules, acc, base); }
            e >>= 1;
            if e == 0 { break acc; }
            base = join_r(rules, base, base);
        }
    }

    let spirals = widest > CERTIFIED_WIDTH;
    let mut left = n;
    let rules = &mut sc.rules;
    while left > 0 {
        let x = prev0[0];
        let y = prev1[0];
        let xu = x as usize & nmask;
        let yu = y as usize & nmask;
        let aw = widths[xu];
        let bw = widths[yu];
        if spirals && x != y {
            if aw > bw && prev1[yu] == x && (aw - 1) / bw >= 2 {
                let q = (aw - 1) / bw;
                let head = power_r(rules, words[xu], q);
                words[yu] = join_r(rules, head, words[yu]);
                widths[xu] = aw - q * bw;
                left -= q * bw;
                continue;
            }
            if aw < bw && prev0[xu] == y && (bw - 1) / aw >= 2 {
                let q = (bw - 1) / aw;
                let tail = power_r(rules, words[yu], q);
                words[xu] = join_r(rules, words[xu], tail);
                widths[yu] = bw - q * aw;
                left -= q * aw;
                continue;
            }
        }
        let w = aw.min(bw);
        left -= w;
        if x == y {
            let p0 = prev0[xu];
            next0[p0 as usize & nmask] = 0;
            prev0[0] = p0;
            let p1 = prev1[yu];
            next1[p1 as usize & nmask] = 0;
            prev1[0] = p1;
            continue;
        }
        let nw = join_r(rules, words[xu], words[yu]);
        if aw <= bw {
            // pop_tail(x, 0)
            let px = prev0[xu];
            next0[px as usize & nmask] = 0;
            prev0[0] = px;
            // insert(y, x, 0)
            let ny = next0[yu];
            prev0[xu] = y;
            next0[xu] = ny;
            next0[yu] = x;
            prev0[ny as usize & nmask] = x;
            words[xu] = nw;
            if aw == bw {
                // cut(y, 0)
                let py0 = prev0[yu];
                let ny0 = next0[yu];
                next0[py0 as usize & nmask] = ny0;
                prev0[ny0 as usize & nmask] = py0;
                // pop_tail(y, 1)
                let py1 = prev1[yu];
                next1[py1 as usize & nmask] = 0;
                prev1[0] = py1;
            } else {
                widths[yu] = bw - w;
            }
        } else {
            // pop_tail(y, 1)
            let py = prev1[yu];
            next1[py as usize & nmask] = 0;
            prev1[0] = py;
            // insert(x, y, 1)
            let nx = next1[xu];
            prev1[yu] = x;
            next1[yu] = nx;
            next1[xu] = y;
            prev1[nx as usize & nmask] = y;
            words[yu] = nw;
            widths[xu] = aw - w;
        }
    }

    // assign_bottom into sc.arena[..p2] (reusing arena as bottom coords)
    if sc.arena.len() < p2 + 6144 {
        sc.arena.resize(p2 + 6144, 0);
    }
    let (bottoms, cache) = sc.arena.split_at_mut(p2);
    {
        let mut first = next1[0];
        let mut last = prev1[0];
        let (mut lo, mut hi) = (0u32, blk.m);
        while first != last {
            let fu = first as usize & nmask;
            let lu = last as usize & nmask;
            let nxt = next1[fu];
            let prv = prev1[lu];
            let w = widths[fu];
            hi -= widths[lu];
            bottoms[fu] = lo;
            bottoms[lu] = hi;
            lo += w;
            if nxt == last {
                break;
            }
            first = nxt;
            last = prv;
        }
        if first == last && first != 0 {
            bottoms[first as usize & nmask] = lo;
        }
    }

    // Dictionary + bands
    sc.bands.clear();
    sc.spelling.clear();
    begin_inline(1536, &mut sc.inline16, &mut sc.lens);
    let cur_gen = if GEN_CACHE {
        sc.gen_tag = sc.gen_tag.wrapping_add(1);
        if sc.gen_tag == 0 {
            sc.pair_gen.fill(0);
            sc.cont_gen.fill(0);
            sc.gen_tag = 1;
        }
        sc.gen_tag
    } else {
        cache[..6144].fill(0);
        0
    };
    let (pairs, contents) = cache[..6144].split_at_mut(2048);

    fn append_r(rules: &mut [[u32; 4]], word: u32, stack: &mut Vec<u32>, dest: &mut Vec<u8>) {
        stack.clear();
        stack.push(word);
        while let Some(id) = stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let r = &mut rules[(id - 257) as usize];
                let tag = r[3];
                if tag >> 28 == 0 {
                    let bytes = (u128::from(r[0])
                        | (u128::from(r[1]) << 32)
                        | (u128::from(r[2]) << 64)
                        | (u128::from(tag & 0x00ff_ffff) << 96))
                        .to_le_bytes();
                    dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                    continue;
                }
                if tag == u32::MAX {
                    r[3] = 0x8000_0000 | dest.len() as u32;
                    stack.push(r[1]);
                    stack.push(r[0]);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    dest.extend_from_within(start..start + r[2] as usize);
                }
            }
        }
    }

    let mut cursors = [0usize; 256];
    let mut id = next0[0];
    let mut in_node = 0u32;
    let mut k = 0u32;
    for a in 0..256 {
        cursors[a] = sc.bands.len();
        let end = k + blk.thin[a];
        while k < end {
            let iu = id as usize & nmask;
            let node_width = widths[iu];
            let node_word = words[iu];
            let width = (end - k).min(node_width - in_node);
            let dst = bottoms[iu] + in_node;
            let code = if node_word == 0 {
                a as u32
            } else {
                let wid = node_word & ID_MASK;
                let key = (wid << 8) | (a as u32);
                let pslot = (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
                let hit = if GEN_CACHE {
                    sc.pair_gen[pslot] == cur_gen && sc.pair_key[pslot] == key
                } else {
                    pairs[2 * pslot] == key
                };
                if hit {
                    if GEN_CACHE { sc.pair_val[pslot] } else { pairs[2 * pslot + 1] }
                } else {
                    let start = sc.spelling.len();
                    let height = (node_word >> ID_BITS) as usize;
                    let memoized = height >= INLINE && rules[(wid - 257) as usize][3] != u32::MAX;
                    let (entry, len) = if height < INLINE {
                        let mut bytes = spayload(rules, wid).to_le_bytes();
                        bytes[height] = a as u8;
                        (bytes, (height + 1) as u8)
                    } else {
                        let st = sc.spelling.len() as u32;
                        append_r(rules, wid, &mut sc.stack, &mut sc.spelling);
                        sc.spelling.push(a as u8);
                        (long_slot(st, sc.spelling.len() as u32), LONG)
                    };
                    let bytes = if len == LONG { &sc.spelling[start..] } else { &entry[..len as usize] };
                    let index = spelling_hash(&entry, len, bytes) as usize & 4095;
                    let old = if GEN_CACHE {
                        if sc.cont_gen[index] == cur_gen { sc.cont_val[index] as usize } else { 0 }
                    } else {
                        contents[index] as usize
                    };
                    let same = old != 0
                        && sc.lens[old] == len
                        && if len == LONG {
                            long_word(&sc.inline16[old], &sc.spelling) == bytes
                        } else {
                            sc.inline16[old] == entry
                        };
                    let code = if same {
                        if len == LONG {
                            if memoized { sc.spelling.truncate(start); } else { sc.spelling.pop(); }
                        }
                        old as u32
                    } else {
                        let c = sc.lens.len() as u32;
                        sc.inline16.push(entry);
                        sc.lens.push(len);
                        if GEN_CACHE {
                            sc.cont_gen[index] = cur_gen;
                            sc.cont_val[index] = c;
                        } else {
                            contents[index] = c;
                        }
                        c
                    };
                    if GEN_CACHE {
                        sc.pair_gen[pslot] = cur_gen;
                        sc.pair_key[pslot] = key;
                        sc.pair_val[pslot] = code;
                    } else {
                        pairs[2 * pslot] = key;
                        pairs[2 * pslot + 1] = code;
                    }
                    code
                }
            };
            sc.bands.push(Band { end: k + width, dst, code });
            in_node += width;
            k += width;
            if in_node == node_width {
                id = next0[iu];
                in_node = 0;
            }
        }
    }
    cursors
}

// ============================================================================
// TRACK A: WALK::RUN<4> VARIANTS (W0..W4) — 100% #![forbid(unsafe_code)]
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
enum WalkMode {
    W0Shipped,
    W1Inline16Long,
    W2HoistedNoBc,
    W3UnifiedEntry16,
    W4ColdOutlineLong,
    W5ZeroBcMemcpy,
}

struct Arena {
    slabs: Vec<Box<[u8; SLAB]>>,
    chunk_seg: Vec<u8>,
    tails: Vec<u8>,
    order: Vec<u16>,
    visited: Vec<bool>,
}

impl Default for Arena {
    fn default() -> Self {
        Self {
            slabs: Vec::new(),
            chunk_seg: Vec::new(),
            tails: Vec::new(),
            order: Vec::new(),
            visited: Vec::new(),
        }
    }
}

impl Arena {
    fn reset(&mut self) {
        self.chunk_seg.clear();
        self.tails.clear();
        self.order.clear();
        self.visited.clear();
    }
    fn take_slab(&mut self) -> Box<[u8; SLAB]> {
        match self.slabs.pop() {
            Some(b) => b,
            None => vec![0u8; SLAB].into_boxed_slice().try_into().unwrap(),
        }
    }
    fn return_slab(&mut self, slab: Box<[u8; SLAB]>) {
        self.slabs.push(slab);
    }
    fn push_tail(&mut self, bytes: &[u8]) -> Option<(u32, u16)> {
        let len = bytes.len();
        if len == 0 {
            return Some((0, 0));
        }
        let start = self.tails.len();
        let need = start.checked_add(len)?;
        if need > MAX_TAILS {
            return None;
        }
        self.tails.extend_from_slice(bytes);
        Some((start as u32, len as u16))
    }
}

struct Lane {
    slab: Box<[u8; SLAB]>,
    j: u32,
    off: u16,
    seg: u8,
}

struct WalkCtx<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    code_mask: u32,
    arena: &'a mut Arena,
    out: &'a mut Vec<u8>,
    n: usize,
    steps: usize,
    m: usize,
    anchors: [u32; ANCHORS],
    ends: [u32; ANCHORS],
    tail_span: [(u32, u16); ANCHORS],
    next: usize,
    bad: bool,
    unified15: bool,
}

/// Safe 16B-chunk + overlapping-tail copy for LONG words (wlen >= 16, o + wlen <= SLAB).
/// Emits pure movups loops with ZERO call memcpy@GLIBC!
#[inline(always)]
fn copy_long_inline16(slab: &mut [u8; SLAB], o: usize, word: &[u8]) {
    let wlen = word.len();
    let dst = &mut slab[o..o + wlen];
    let mut k = 0usize;
    while k + 16 < wlen {
        let chunk: [u8; 16] = word[k..k + 16].try_into().unwrap();
        dst[k..k + 16].copy_from_slice(&chunk);
        k += 16;
    }
    let tail: [u8; 16] = word[wlen - 16..wlen].try_into().unwrap();
    dst[wlen - 16..wlen].copy_from_slice(&tail);
}

#[cold]
#[inline(never)]
fn copy_long_cold(slab: &mut [u8; SLAB], o: usize, slot: &[u8; INLINE], spelling: &[u8]) -> Option<usize> {
    let word = long_word(slot, spelling);
    let wlen = word.len();
    if wlen <= SLAB - o {
        slab[o..o + wlen].copy_from_slice(word);
        Some(o + wlen)
    } else {
        None
    }
}

impl WalkCtx<'_> {
    #[cold]
    #[inline(never)]
    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }
    #[inline(always)]
    fn word_emit(&mut self, lane: &mut Lane, edge: u32) {
        let code = (edge >> self.bits) as usize;
        lane.j = edge & self.mask;
        let len = if self.unified15 {
            self.inline[code][15]
        } else {
            self.lens[code]
        };
        let o = usize::from(lane.off);
        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }
    }
    #[cold]
    #[inline(never)]
    fn spill_word(&mut self, lane: &mut Lane, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }
    fn start(&mut self, lane: &mut Lane) -> bool {
        loop {
            if self.next == ANCHORS || self.bad || self.steps >= self.m {
                self.bad |= self.next < ANCHORS;
                return false;
            }
            lane.seg = self.next as u8;
            lane.off = 0;
            self.next += 1;
            let edge = self.edges[self.anchors[usize::from(lane.seg)] as usize] & !TAG;
            self.word_emit(lane, edge);
            self.steps += 1;
            if !self.hit(lane) {
                return !self.bad;
            }
        }
    }
    #[inline(always)]
    fn hit(&mut self, lane: &mut Lane) -> bool {
        if self.edges[lane.j as usize] & TAG == 0 {
            return false;
        }
        let seg = usize::from(lane.seg);
        self.ends[seg] = lane.j;
        let off = usize::from(lane.off);
        if off == SLAB {
            self.flush_full_chunk(lane);
        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }
        true
    }

    // ---- W0: Verbatim shipped Walk::run<K> ----
    #[inline(never)]
    fn run_w0<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o = off[i];
                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], code, len);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad { return false; }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }

    // ---- W1: ONLY replace LONG copy_from_slice with zero-call copy_long_inline16 ----
    #[inline(never)]
    fn run_w1<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let nw = self.lens.len().min(self.inline.len());
        let lens = &self.lens[..nw];
        let inline = &self.inline[..nw];
        let spelling = self.spelling;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[j[i] as usize]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = (e[i] >> bits) as usize;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o = off[i];
                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen >= 16 && wlen <= SLAB - o {
                        copy_long_inline16(&mut lanes[i].slab, o, word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad { break 'walk; }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], code, len);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad { break 'walk; }
                }
            }
        }
        self.steps += K * done;
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad { return false; }
        hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)
    }

    // ---- W2: W1 + hoisted slab slices + safe power-of-2 padded edges & code_mask (0 hot bounds checks!) ----
    #[inline(never)]
    fn run_w2_4(&mut self, lanes: &mut [Lane]) -> bool {
        let edges = self.edges;
        let lens = self.lens;
        let inline = self.inline;
        let spelling = self.spelling;
        let (bits, mask, cmask) = (self.bits, self.mask, self.code_mask);
        assert!(edges.len() > mask as usize);
        assert!(lens.len() > cmask as usize && inline.len() > cmask as usize);
        let mut j0 = lanes[0].j & mask;
        let mut j1 = lanes[1].j & mask;
        let mut j2 = lanes[2].j & mask;
        let mut j3 = lanes[3].j & mask;
        let mut o0 = usize::from(lanes[0].off);
        let mut o1 = usize::from(lanes[1].off);
        let mut o2 = usize::from(lanes[2].off);
        let mut o3 = usize::from(lanes[3].off);
        let iters = (self.m - self.steps) / 4;
        let mut done = 0usize;
        let mut hit = false;
        let (l01, l23) = lanes.split_at_mut(2);
        let (l0, l1) = l01.split_at_mut(1);
        let (l2, l3) = l23.split_at_mut(1);
        let (l0, l1, l2, l3) = (&mut l0[0], &mut l1[0], &mut l2[0], &mut l3[0]);
        while done < iters {
            let e0 = edges[(j0 & mask) as usize];
            let e1 = edges[(j1 & mask) as usize];
            let e2 = edges[(j2 & mask) as usize];
            let e3 = edges[(j3 & mask) as usize];
            if ((e0 | e1 | e2 | e3) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            let c0 = ((e0 >> bits) & cmask) as usize;
            let c1 = ((e1 >> bits) & cmask) as usize;
            let c2 = ((e2 >> bits) & cmask) as usize;
            let c3 = ((e3 >> bits) & cmask) as usize;
            j0 = e0 & mask;
            j1 = e1 & mask;
            j2 = e2 & mask;
            j3 = e3 & mask;

            macro_rules! step_lane {
                ($lane:expr, $o:expr, $c:expr, $j:expr) => {{
                    let len = lens[$c];
                    if len != LONG && $o <= SLAB - INLINE {
                        $lane.slab[$o..$o + INLINE].copy_from_slice(&inline[$c]);
                        $o += usize::from(len);
                    } else if len == LONG {
                        let word = long_word(&inline[$c], spelling);
                        let wlen = word.len();
                        if wlen >= 16 && wlen <= SLAB - $o {
                            copy_long_inline16(&mut $lane.slab, $o, word);
                            $o += wlen;
                        } else {
                            $lane.j = $j;
                            $lane.off = $o as u16;
                            self.spill_word($lane, $c, len);
                            $o = usize::from($lane.off);
                            if self.bad { break; }
                        }
                    } else {
                        $lane.j = $j;
                        $lane.off = $o as u16;
                        self.spill_word($lane, $c, len);
                        $o = usize::from($lane.off);
                        if self.bad { break; }
                    }
                }};
            }
            step_lane!(l0, o0, c0, j0);
            step_lane!(l1, o1, c1, j1);
            step_lane!(l2, o2, c2, j2);
            step_lane!(l3, o3, c3, j3);
        }
        self.steps += 4 * done;
        l0.j = j0; l0.off = o0 as u16;
        l1.j = j1; l1.off = o1 as u16;
        l2.j = j2; l2.off = o2 as u16;
        l3.j = j3; l3.off = o3 as u16;
        if self.bad { return false; }
        hit || ((edges[j0 as usize] | edges[j1 as usize] | edges[j2 as usize] | edges[j3 as usize]) & TAG) != 0
    }

    // ---- W3: W2 + unified 16-byte Entry16 (byte 15 = len, 0 separate lens array!) ----
    #[inline(never)]
    fn run_w3_4(&mut self, lanes: &mut [Lane]) -> bool {
        let edges = self.edges;
        let inline = self.inline;
        let spelling = self.spelling;
        let (bits, mask, cmask) = (self.bits, self.mask, self.code_mask);
        assert!(edges.len() > mask as usize);
        assert!(inline.len() > cmask as usize);
        let mut j0 = lanes[0].j & mask;
        let mut j1 = lanes[1].j & mask;
        let mut j2 = lanes[2].j & mask;
        let mut j3 = lanes[3].j & mask;
        let mut o0 = usize::from(lanes[0].off);
        let mut o1 = usize::from(lanes[1].off);
        let mut o2 = usize::from(lanes[2].off);
        let mut o3 = usize::from(lanes[3].off);
        let iters = (self.m - self.steps) / 4;
        let mut done = 0usize;
        let mut hit = false;
        let (l01, l23) = lanes.split_at_mut(2);
        let (l0, l1) = l01.split_at_mut(1);
        let (l2, l3) = l23.split_at_mut(1);
        let (l0, l1, l2, l3) = (&mut l0[0], &mut l1[0], &mut l2[0], &mut l3[0]);
        while done < iters {
            let e0 = edges[(j0 & mask) as usize];
            let e1 = edges[(j1 & mask) as usize];
            let e2 = edges[(j2 & mask) as usize];
            let e3 = edges[(j3 & mask) as usize];
            if ((e0 | e1 | e2 | e3) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            let c0 = ((e0 >> bits) & cmask) as usize;
            let c1 = ((e1 >> bits) & cmask) as usize;
            let c2 = ((e2 >> bits) & cmask) as usize;
            let c3 = ((e3 >> bits) & cmask) as usize;
            j0 = e0 & mask;
            j1 = e1 & mask;
            j2 = e2 & mask;
            j3 = e3 & mask;

            macro_rules! step_u15 {
                ($lane:expr, $o:expr, $c:expr, $j:expr) => {{
                    let entry = inline[$c];
                    let len = entry[15];
                    if len != LONG && $o <= SLAB - INLINE {
                        $lane.slab[$o..$o + INLINE].copy_from_slice(&entry);
                        $o += usize::from(len);
                    } else if len == LONG {
                        let word = long_word(&entry, spelling);
                        let wlen = word.len();
                        if wlen >= 16 && wlen <= SLAB - $o {
                            copy_long_inline16(&mut $lane.slab, $o, word);
                            $o += wlen;
                        } else {
                            $lane.j = $j;
                            $lane.off = $o as u16;
                            self.spill_word($lane, $c, len);
                            $o = usize::from($lane.off);
                            if self.bad { break; }
                        }
                    } else {
                        $lane.j = $j;
                        $lane.off = $o as u16;
                        self.spill_word($lane, $c, len);
                        $o = usize::from($lane.off);
                        if self.bad { break; }
                    }
                }};
            }
            step_u15!(l0, o0, c0, j0);
            step_u15!(l1, o1, c1, j1);
            step_u15!(l2, o2, c2, j2);
            step_u15!(l3, o3, c3, j3);
        }
        self.steps += 4 * done;
        l0.j = j0; l0.off = o0 as u16;
        l1.j = j1; l1.off = o1 as u16;
        l2.j = j2; l2.off = o2 as u16;
        l3.j = j3; l3.off = o3 as u16;
        if self.bad { return false; }
        hit || ((edges[j0 as usize] | edges[j1 as usize] | edges[j2 as usize] | edges[j3 as usize]) & TAG) != 0
    }

    // ---- W4: W2 + #[cold] outlined copy_long_cold (tests outline vs inline 16B loop) ----
    #[inline(never)]
    fn run_w4_4(&mut self, lanes: &mut [Lane]) -> bool {
        let edges = self.edges;
        let lens = self.lens;
        let inline = self.inline;
        let spelling = self.spelling;
        let (bits, mask, cmask) = (self.bits, self.mask, self.code_mask);
        assert!(edges.len() > mask as usize);
        assert!(lens.len() > cmask as usize && inline.len() > cmask as usize);
        let mut j0 = lanes[0].j & mask;
        let mut j1 = lanes[1].j & mask;
        let mut j2 = lanes[2].j & mask;
        let mut j3 = lanes[3].j & mask;
        let mut o0 = usize::from(lanes[0].off);
        let mut o1 = usize::from(lanes[1].off);
        let mut o2 = usize::from(lanes[2].off);
        let mut o3 = usize::from(lanes[3].off);
        let iters = (self.m - self.steps) / 4;
        let mut done = 0usize;
        let mut hit = false;
        let (l01, l23) = lanes.split_at_mut(2);
        let (l0, l1) = l01.split_at_mut(1);
        let (l2, l3) = l23.split_at_mut(1);
        let (l0, l1, l2, l3) = (&mut l0[0], &mut l1[0], &mut l2[0], &mut l3[0]);
        while done < iters {
            let e0 = edges[(j0 & mask) as usize];
            let e1 = edges[(j1 & mask) as usize];
            let e2 = edges[(j2 & mask) as usize];
            let e3 = edges[(j3 & mask) as usize];
            if ((e0 | e1 | e2 | e3) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            let c0 = ((e0 >> bits) & cmask) as usize;
            let c1 = ((e1 >> bits) & cmask) as usize;
            let c2 = ((e2 >> bits) & cmask) as usize;
            let c3 = ((e3 >> bits) & cmask) as usize;
            j0 = e0 & mask;
            j1 = e1 & mask;
            j2 = e2 & mask;
            j3 = e3 & mask;

            macro_rules! step_cold {
                ($lane:expr, $o:expr, $c:expr, $j:expr) => {{
                    let len = lens[$c];
                    if len != LONG && $o <= SLAB - INLINE {
                        $lane.slab[$o..$o + INLINE].copy_from_slice(&inline[$c]);
                        $o += usize::from(len);
                    } else if len == LONG {
                        if let Some(next_o) = copy_long_cold(&mut $lane.slab, $o, &inline[$c], spelling) {
                            $o = next_o;
                        } else {
                            $lane.j = $j;
                            $lane.off = $o as u16;
                            self.spill_word($lane, $c, len);
                            $o = usize::from($lane.off);
                            if self.bad { break; }
                        }
                    } else {
                        $lane.j = $j;
                        $lane.off = $o as u16;
                        self.spill_word($lane, $c, len);
                        $o = usize::from($lane.off);
                        if self.bad { break; }
                    }
                }};
            }
            step_cold!(l0, o0, c0, j0);
            step_cold!(l1, o1, c1, j1);
            step_cold!(l2, o2, c2, j2);
            step_cold!(l3, o3, c3, j3);
        }
        self.steps += 4 * done;
        l0.j = j0; l0.off = o0 as u16;
        l1.j = j1; l1.off = o1 as u16;
        l2.j = j2; l2.off = o2 as u16;
        l3.j = j3; l3.off = o3 as u16;
        if self.bad { return false; }
        hit || ((edges[j0 as usize] | edges[j1 as usize] | edges[j2 as usize] | edges[j3 as usize]) & TAG) != 0
    }

    // ---- W5: Shipped W0 structure + usize power-of-2 bitmasks (zero hot bounds checks, keeps memcpy for LONG) ----
    #[inline(never)]
    fn run_w5<const K: usize>(&mut self, lanes: &mut [Lane]) -> bool {
        let lanes = &mut lanes[..K];
        let edges = self.edges;
        let lens = self.lens;
        let inline = self.inline;
        let spelling = self.spelling;
        assert!(edges.len().is_power_of_two() && lens.len().is_power_of_two() && inline.len() >= lens.len());
        let emask = edges.len() - 1;
        let cmask = lens.len() - 1;
        let (bits, mask) = (self.bits, self.mask);
        let mut j: [u32; K] = std::array::from_fn(|i| lanes[i].j);
        let mut off: [usize; K] = std::array::from_fn(|i| usize::from(lanes[i].off));
        let iters = (self.m - self.steps) / K;
        let mut done = 0;
        let mut hit = false;
        'walk: while done < iters {
            let e: [u32; K] = std::array::from_fn(|i| edges[(j[i] as usize) & emask]);
            if (e.iter().fold(0, |a, &b| a | b) as i32) < 0 {
                hit = true;
                break;
            }
            done += 1;
            for i in 0..K {
                let code = ((e[i] >> bits) as usize) & cmask;
                j[i] = e[i] & mask;
                let len = lens[code];
                let o = off[i];
                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {
                    lanes[i].j = j[i];
                    lanes[i].off = o as u16;
                    self.spill_word(&mut lanes[i], code, len);
                    off[i] = usize::from(lanes[i].off);
                    if self.bad {
                        break 'walk;
                    }
                }
            }
        }
        self.steps += K * done;
        for i in 0..K {
            lanes[i].j = j[i];
            lanes[i].off = off[i] as u16;
        }
        if self.bad {
            return false;
        }
        hit || (0..K).any(|i| edges[(j[i] as usize) & emask] & TAG != 0)
    }
}

fn walk_block(blk: &OpenBlock, mode: WalkMode, edges_scratch: &mut Vec<u32>, arena: &mut Arena, out: &mut Vec<u8>) {
    let m = blk.m as usize;
    let use_p2 = matches!(mode, WalkMode::W2HoistedNoBc | WalkMode::W3UnifiedEntry16 | WalkMode::W4ColdOutlineLong | WalkMode::W5ZeroBcMemcpy);
    edges_scratch.clear();
    if use_p2 {
        edges_scratch.extend_from_slice(&blk.edges_p2);
    } else {
        edges_scratch.extend_from_slice(&blk.edges);
    }
    let anchors: [u32; ANCHORS] = std::array::from_fn(|k| {
        let a = blk.mark as u64 + (k as u64 * m as u64) / ANCHORS as u64;
        (a % m as u64) as u32
    });
    for &a in &anchors {
        edges_scratch[a as usize] |= TAG;
    }
    arena.reset();
    out.clear();
    if out.capacity() < blk.n {
        out.reserve_exact(blk.n);
    }
    let (spelling, inline, lens, unified15) = match mode {
        WalkMode::W3UnifiedEntry16 => (&blk.spelling_u15[..], &blk.entries_u15_p2[..], &[][..], true),
        WalkMode::W2HoistedNoBc | WalkMode::W4ColdOutlineLong | WalkMode::W5ZeroBcMemcpy => {
            (&blk.spelling[..], &blk.inline16_p2[..], &blk.lens_p2[..], false)
        }
        _ => (&blk.spelling[..], &blk.inline16[..], &blk.lens[..], false),
    };
    let mut w = WalkCtx {
        edges: edges_scratch,
        spelling,
        inline,
        lens,
        bits: blk.bits,
        mask: (1 << blk.bits) - 1,
        code_mask: blk.code_mask,
        arena,
        out,
        n: blk.n,
        steps: 0,
        m,
        anchors,
        ends: [u32::MAX; ANCHORS],
        tail_span: [(0, 0); ANCHORS],
        next: 0,
        bad: false,
        unified15,
    };
    let mut lanes: Vec<Lane> = Vec::with_capacity(LANES);
    for _ in 0..LANES {
        let slab = w.arena.take_slab();
        let mut lane = Lane { slab, j: 0, off: 0, seg: 0 };
        if w.start(&mut lane) {
            lanes.push(lane);
        } else {
            w.arena.return_slab(lane.slab);
        }
    }
    while !lanes.is_empty() && !w.bad {
        let ok = match (lanes.len(), mode) {
            (4, WalkMode::W0Shipped) => w.run_w0::<4>(&mut lanes),
            (4, WalkMode::W1Inline16Long) => w.run_w1::<4>(&mut lanes),
            (4, WalkMode::W2HoistedNoBc) => w.run_w2_4(&mut lanes),
            (4, WalkMode::W3UnifiedEntry16) => w.run_w3_4(&mut lanes),
            (4, WalkMode::W4ColdOutlineLong) => w.run_w4_4(&mut lanes),
            (4, WalkMode::W5ZeroBcMemcpy) => w.run_w5::<4>(&mut lanes),
            (3, WalkMode::W3UnifiedEntry16) => {
                // small tail: run W1/W0? Use unified-safe fallback 1-by-1
                let mut ok = true;
                let iters = (w.m - w.steps) / 3;
                't3: for _ in 0..iters {
                    let e0 = w.edges[lanes[0].j as usize];
                    let e1 = w.edges[lanes[1].j as usize];
                    let e2 = w.edges[lanes[2].j as usize];
                    if ((e0 | e1 | e2) as i32) < 0 { break 't3; }
                    w.steps += 3;
                    w.word_emit(&mut lanes[0], e0);
                    w.word_emit(&mut lanes[1], e1);
                    w.word_emit(&mut lanes[2], e2);
                    if w.bad { ok = false; break 't3; }
                }
                ok
            }
            (2, WalkMode::W3UnifiedEntry16) => {
                let mut ok = true;
                let iters = (w.m - w.steps) / 2;
                't2: for _ in 0..iters {
                    let e0 = w.edges[lanes[0].j as usize];
                    let e1 = w.edges[lanes[1].j as usize];
                    if ((e0 | e1) as i32) < 0 { break 't2; }
                    w.steps += 2;
                    w.word_emit(&mut lanes[0], e0);
                    w.word_emit(&mut lanes[1], e1);
                    if w.bad { ok = false; break 't2; }
                }
                ok
            }
            (1, WalkMode::W3UnifiedEntry16) => {
                let mut ok = true;
                while w.steps < w.m {
                    let e0 = w.edges[lanes[0].j as usize];
                    if (e0 as i32) < 0 { break; }
                    w.steps += 1;
                    w.word_emit(&mut lanes[0], e0);
                    if w.bad { ok = false; break; }
                }
                ok
            }
            (3, _) => w.run_w0::<3>(&mut lanes),
            (2, _) => w.run_w0::<2>(&mut lanes),
            _ => w.run_w0::<1>(&mut lanes),
        };
        if !ok {
            w.bad = true;
            break;
        }
        let mut i = 0;
        while i < lanes.len() {
            if w.hit(&mut lanes[i]) && !w.start(&mut lanes[i]) {
                let retired = lanes.swap_remove(i);
                w.arena.return_slab(retired.slab);
                continue;
            }
            i += 1;
        }
    }
    for lane in lanes {
        w.arena.return_slab(lane.slab);
    }
    let (bad, ends, tail_span) = (w.bad, w.ends, w.tail_span);
    assert!(!bad, "walk failed");
    // Stitch (verbatim src/open/lanes.rs:412-519)
    let mut cycle_segs = [0u8; ANCHORS];
    let mut num_cycle = 0usize;
    let mut in_cycle = [false; ANCHORS];
    let mut seg = 0usize;
    for _ in 0..ANCHORS {
        if in_cycle[seg] { break; }
        in_cycle[seg] = true;
        cycle_segs[num_cycle] = seg as u8;
        num_cycle += 1;
        if ends[seg] == blk.mark { break; }
        match anchors.iter().position(|&a| a == ends[seg]) {
            Some(next) => seg = next,
            None => break,
        }
    }
    let f = arena.chunk_seg.len();
    let mut seg_chunks = [0usize; ANCHORS];
    arena.order.clear();
    arena.order.reserve(f);
    for &s in &cycle_segs[..num_cycle] {
        let mut count = 0usize;
        for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
            if owner == s {
                arena.order.push(chunk_id as u16);
                count += 1;
            }
        }
        seg_chunks[usize::from(s)] = count;
    }
    let on_cycle_chunks = arena.order.len();
    for (chunk_id, &owner) in arena.chunk_seg.iter().enumerate() {
        if !in_cycle[usize::from(owner)] {
            arena.order.push(chunk_id as u16);
        }
    }
    if f > 1 {
        arena.visited.clear();
        arena.visited.resize(f, false);
        let tmp = arena.slabs[0].as_mut_slice();
        for start in 0..f {
            if arena.visited[start] || usize::from(arena.order[start]) == start {
                arena.visited[start] = true;
                continue;
            }
            tmp.copy_from_slice(&out[start * SLAB..(start + 1) * SLAB]);
            let mut cur = start;
            loop {
                arena.visited[cur] = true;
                let next = usize::from(arena.order[cur]);
                if next == start {
                    out[cur * SLAB..(cur + 1) * SLAB].copy_from_slice(tmp);
                    break;
                }
                out.copy_within(next * SLAB..(next + 1) * SLAB, cur * SLAB);
                cur = next;
            }
        }
    }
    let mut cycle_bytes = on_cycle_chunks * SLAB;
    for &s in &cycle_segs[..num_cycle] {
        cycle_bytes += usize::from(tail_span[usize::from(s)].1);
    }
    let mut src = on_cycle_chunks * SLAB;
    out.truncate(src);
    out.resize(cycle_bytes, 0);
    let mut dst = cycle_bytes;
    for &s in cycle_segs[..num_cycle].iter().rev() {
        let (t_off, t_len_u16) = tail_span[usize::from(s)];
        let t_len = usize::from(t_len_u16);
        if t_len > 0 {
            dst -= t_len;
            let t_start = t_off as usize;
            out[dst..dst + t_len].copy_from_slice(&arena.tails[t_start..t_start + t_len]);
        }
        let full_bytes = seg_chunks[usize::from(s)] * SLAB;
        if full_bytes > 0 {
            src -= full_bytes;
            dst -= full_bytes;
            if dst != src {
                out.copy_within(src..src + full_bytes, dst);
            }
        }
    }
    let period = out.len();
    if period < blk.n {
        out.resize(blk.n, 0);
        for i in period..blk.n {
            out[i] = out[i - period];
        }
    }
}

fn unrle_reference(inv: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(inv.len() + 64);
    let mut i = 0;
    let mut run = 0usize;
    let mut last = 0u8;
    while i < inv.len() {
        let b = inv[i];
        i += 1;
        out.push(b);
        if run > 0 && b == last {
            run += 1;
            if run == 4 {
                let extra = inv[i] as usize;
                i += 1;
                for _ in 0..extra {
                    out.push(b);
                }
                run = 0;
            }
        } else {
            last = b;
            run = 1;
        }
    }
    out
}

fn extract_blocks(path: &str) -> Vec<OpenBlock> {
    let data = std::fs::read(path).unwrap();
    let k = mibz2::Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut dec_scratch = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
    let mut ep = EndpointScratch::default();
    let mut blocks = Vec::new();
    loop {
        let ev = sc.next(std::mem::take(&mut syms)).unwrap();
        let Event::Block { symbols: b, .. } = ev else { break };
        if !mibz2::runs::takes_runs(&b) {
            syms = b.syms;
            continue;
        }
        let (runs, n) = mtf_maximal_runs(&b);
        if n < 64 * 1024 {
            syms = b.syms;
            continue;
        }
        let mut dec_out = Vec::new();
        mibz2::decode_block(&b, k, &mut dec_scratch, &mut dec_out).unwrap();
        let p = b.orig_ptr;

        // Pass 1 (identical to src/open.rs)
        let mut thin = [0u32; 256];
        let mut thick = [0u32; 256];
        let mut thick_rows = [0u32; 256];
        let mut strips = Vec::new();
        let mut m = 0u32;
        let mut mark = 0u32;
        for &(c, pos, width) in &runs {
            split_run(c, pos, width, p, LIMIT, |c, x, w, keep| {
                let a = usize::from(c);
                if keep {
                    if p.wrapping_sub(x) < w {
                        mark = m + (p - x);
                    }
                    thin[a] += w;
                    m += w;
                } else {
                    strips.push(Strip {
                        from: x,
                        to: thin[a] + thick_rows[a],
                        width: w,
                        byte: c,
                    });
                    thick[a] += 1;
                    thick_rows[a] += w;
                }
            });
        }
        let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
        let first = starts(all);
        let mut write = starts(thick);
        let ns = strips.len();
        let mut strips_packed = vec![0u32; 3 * ns];
        let mut image_order = vec![0u32; ns];
        for (i, s) in strips.iter_mut().enumerate() {
            let a = usize::from(s.byte);
            s.to += first[a];
            strips_packed[3 * i..3 * i + 3].copy_from_slice(&s.pack());
            image_order[write[a] as usize] = i as u32;
            write[a] += 1;
        }
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let mut blk = OpenBlock {
            n,
            m,
            mark,
            bits,
            ns,
            strips_packed,
            image_order,
            thin,
            edges: Vec::new(),
            edges_p2: Vec::new(),
            spelling: Vec::new(),
            inline16: Vec::new(),
            lens: Vec::new(),
            inline16_p2: Vec::new(),
            lens_p2: Vec::new(),
            code_mask: 0,
            spelling_u15: Vec::new(),
            entries_u15_p2: Vec::new(),
            len16_words: 0,
            expected_bwt: Vec::new(),
            crc: b.crc,
            expected_decoded: dec_out,
        };
        let mut st = Counts::default();
        let mut cursors = run_endpoint_e01::<true>(&blk, &mut ep, &mut st);
        // Wire forward edges from runs & bands (exact same semantics as wire_fwd_edges)
        let mut edges = vec![0u32; m as usize];
        let mut stream = starts(thin);
        let mut j = 0usize;
        for &(c, pos, width) in &runs {
            split_run(c, pos, width, p, LIMIT, |c, _, w, keep| {
                if !keep {
                    return;
                }
                let a = usize::from(c);
                let mut z = stream[a];
                let end = z + w;
                while z < end {
                    let ci = cursors[a];
                    let band = ep.bands[ci];
                    let bend = band.end;
                    let bstart = if ci == 0 { 0 } else { ep.bands[ci - 1].end };
                    let span = (end.min(bend) - z) as usize;
                    let dest = (band.dst + (z - bstart)) as usize;
                    let pack = band.code << bits;
                    for t in 0..span {
                        edges[dest + t] = pack | (j + t) as u32;
                    }
                    j += span;
                    z += span as u32;
                    if z == bend {
                        cursors[a] = ci + 1;
                    }
                }
                stream[a] = end;
            });
        }
        assert_eq!(j, m as usize);
        let nw = ep.lens.len();
        let cp2 = nw.next_power_of_two();
        let mut edges_p2 = edges.clone();
        edges_p2.resize(1usize << bits, 0);
        let mut inline16_p2 = ep.inline16.clone();
        inline16_p2.resize(cp2, [0; INLINE]);
        let mut lens_p2 = ep.lens.clone();
        lens_p2.resize(cp2, 0);

        // Build unified 16-byte Entry16 table (bytes 0..15 + len in byte 15; len==16 promoted to LONG)
        let mut spelling_u15 = ep.spelling.clone();
        let mut entries_u15_p2 = vec![[0u8; INLINE]; cp2];
        let mut len16_words = 0usize;
        for code in 0..nw {
            let l = ep.lens[code];
            if l == LONG {
                let mut e = ep.inline16[code];
                e[15] = LONG;
                entries_u15_p2[code] = e;
            } else if l == 16 {
                len16_words += 1;
                let start = spelling_u15.len() as u32;
                spelling_u15.extend_from_slice(&ep.inline16[code]);
                let mut e = long_slot(start, spelling_u15.len() as u32);
                e[15] = LONG;
                entries_u15_p2[code] = e;
            } else {
                let mut e = ep.inline16[code];
                e[15] = l;
                entries_u15_p2[code] = e;
            }
        }
        blk.edges = edges;
        blk.edges_p2 = edges_p2;
        blk.spelling = ep.spelling.clone();
        blk.inline16 = ep.inline16.clone();
        blk.lens = ep.lens.clone();
        blk.inline16_p2 = inline16_p2;
        blk.lens_p2 = lens_p2;
        blk.code_mask = (cp2 - 1) as u32;
        blk.spelling_u15 = spelling_u15;
        blk.entries_u15_p2 = entries_u15_p2;
        blk.len16_words = len16_words;

        // Verify W0 produces exact expected_decoded!
        let mut arena = Arena::default();
        let mut ebuf = Vec::new();
        let mut bwt_out = Vec::new();
        walk_block(&blk, WalkMode::W0Shipped, &mut ebuf, &mut arena, &mut bwt_out);
        let dec = unrle_reference(&bwt_out);
        assert_eq!(dec, blk.expected_decoded, "W0 mismatch vs mibz2::decode_block!");
        blk.expected_bwt = bwt_out;
        blocks.push(blk);
        syms = b.syms;
    }
    blocks
}

fn thrash_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    std::hint::black_box(acc);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: {} <verify|bench-walk|bench-end|cg-walk|cg-end> <file.bz2> [arg]", args[0]);
        std::process::exit(2);
    }
    let mode = &args[1];
    let blocks = extract_blocks(&args[2]);
    let total_m: usize = blocks.iter().map(|b| b.m as usize).sum();
    let total_n: usize = blocks.iter().map(|b| b.n).sum();
    let total_ns: usize = blocks.iter().map(|b| b.ns).sum();
    let total_words: usize = blocks.iter().map(|b| b.lens.len() - 256).sum();
    let total_len16: usize = blocks.iter().map(|b| b.len16_words).sum();

    match mode.as_str() {
        "verify" => {
            println!("blocks={} total_n={} total_m={} m/n={:.4} total_ns={} words={} len16_words={}",
                blocks.len(), total_n, total_m, total_m as f64 / total_n as f64, total_ns, total_words, total_len16);
            // Verify all 5 walk modes byte-exact
            let mut arena = Arena::default();
            let mut ebuf = Vec::new();
            let mut out = Vec::new();
            for wm in [WalkMode::W0Shipped, WalkMode::W1Inline16Long, WalkMode::W2HoistedNoBc, WalkMode::W3UnifiedEntry16, WalkMode::W4ColdOutlineLong, WalkMode::W5ZeroBcMemcpy] {
                for (bi, blk) in blocks.iter().enumerate() {
                    walk_block(blk, wm, &mut ebuf, &mut arena, &mut out);
                    assert_eq!(out, blk.expected_bwt, "walk mismatch blk={bi}");
                }
            }
            // Verify all 4 endpoint modes band-exact & spelling-exact
            let mut sc0 = EndpointScratch::default();
            let mut sc1 = EndpointScratch::default();
            let mut sc2 = EndpointScratch::default();
            let mut sc3 = EndpointScratch::default();
            let mut st0 = Counts::default();
            let mut st1 = Counts::default();
            for (bi, blk) in blocks.iter().enumerate() {
                let c0 = run_endpoint_e01::<true>(blk, &mut sc0, &mut st0);
                let c1 = run_endpoint_e01::<false>(blk, &mut sc1, &mut st1);
                let c2 = run_endpoint_e23::<false>(blk, &mut sc2);
                let c3 = run_endpoint_e23::<true>(blk, &mut sc3);
                assert_eq!(c0, c1, "E1 cursor mismatch blk={bi}");
                assert_eq!(c0, c2, "E2 cursor mismatch blk={bi}");
                assert_eq!(c0, c3, "E3 cursor mismatch blk={bi}");
                assert_eq!(sc0.bands, sc1.bands, "E1 bands mismatch blk={bi}");
                assert_eq!(sc0.bands, sc2.bands, "E2 bands mismatch blk={bi}");
                assert_eq!(sc0.bands, sc3.bands, "E3 bands mismatch blk={bi}");
                assert_eq!(sc0.inline16, sc2.inline16, "E2 inline mismatch blk={bi}");
                assert_eq!(sc0.spelling, sc2.spelling, "E2 spelling mismatch blk={bi}");
                assert_eq!(sc0.inline16, sc3.inline16, "E3 inline mismatch blk={bi}");
                assert_eq!(sc0.spelling, sc3.spelling, "E3 spelling mismatch blk={bi}");
            }
            println!("VERIFY PASS: 6/6 walk modes + 4/4 endpoint modes 100% exact across {} blocks ({} bytes, {} steps)",
                blocks.len(), total_n, total_m);
        }
        "cg-walk" => {
            let wm = match args[3].as_str() {
                "W0" => WalkMode::W0Shipped,
                "W1" => WalkMode::W1Inline16Long,
                "W2" => WalkMode::W2HoistedNoBc,
                "W3" => WalkMode::W3UnifiedEntry16,
                "W4" => WalkMode::W4ColdOutlineLong,
                "W5" => WalkMode::W5ZeroBcMemcpy,
                x => panic!("unknown walk mode {x}"),
            };
            let mut arena = Arena::default();
            let mut ebuf = Vec::new();
            let mut out = Vec::new();
            for blk in &blocks {
                walk_block(blk, wm, &mut ebuf, &mut arena, &mut out);
                std::hint::black_box(&out);
            }
            println!("cg-walk {} done ({} blocks)", args[3], blocks.len());
        }
        "cg-end" => {
            let mut sc = EndpointScratch::default();
            let mut st = Counts::default();
            for blk in &blocks {
                let c = match args[3].as_str() {
                    "E0" => run_endpoint_e01::<true>(blk, &mut sc, &mut st),
                    "E1" => run_endpoint_e01::<false>(blk, &mut sc, &mut st),
                    "E2" => run_endpoint_e23::<false>(blk, &mut sc),
                    "E3" => run_endpoint_e23::<true>(blk, &mut sc),
                    x => panic!("unknown endpoint mode {x}"),
                };
                std::hint::black_box((c, sc.bands.len(), st.words));
            }
            println!("cg-end {} done ({} blocks)", args[3], blocks.len());
        }
        "bench-walk" => {
            let reps: usize = args.get(3).map_or(11, |s| s.parse().unwrap());
            let modes = [
                ("W0", WalkMode::W0Shipped),
                ("W1", WalkMode::W1Inline16Long),
                ("W2", WalkMode::W2HoistedNoBc),
                ("W3", WalkMode::W3UnifiedEntry16),
                ("W4", WalkMode::W4ColdOutlineLong),
                ("W5", WalkMode::W5ZeroBcMemcpy),
            ];
            let mut thrash = vec![0u8; 64 * 1024 * 1024];
            for &(regime, cold) in &[("WARM", false), ("COLD64M", true)] {
                let mut res: Vec<Vec<f64>> = vec![Vec::new(); modes.len()];
                let mut arena = Arena::default();
                let mut ebuf = Vec::new();
                let mut out = Vec::new();
                let inner = if cold { 1 } else { 3 };
                for r in 0..reps {
                    for off in 0..modes.len() {
                        let idx = (r + off) % modes.len();
                        if cold { thrash_l3(&mut thrash); }
                        let t0 = std::time::Instant::now();
                        for _ in 0..inner {
                            for blk in &blocks {
                                walk_block(blk, modes[idx].1, &mut ebuf, &mut arena, &mut out);
                                std::hint::black_box(&out);
                            }
                        }
                        let dt_ms = t0.elapsed().as_nanos() as f64 / (1e6 * inner as f64);
                        res[idx].push(dt_ms);
                    }
                }
                let mut w0_sorted = res[0].clone();
                w0_sorted.sort_by(|a, b| a.total_cmp(b));
                let w0_med = w0_sorted[w0_sorted.len() / 2];
                println!("=== WALK {regime} (n={reps}, blocks={}, m={}) ===", blocks.len(), total_m);
                for (idx, (name, _)) in modes.iter().enumerate() {
                    let mut s = res[idx].clone();
                    s.sort_by(|a, b| a.total_cmp(b));
                    let med = s[s.len() / 2];
                    let min = s[0];
                    let max = s[s.len() - 1];
                    let mut ratios: Vec<f64> = (0..reps).map(|r| res[idx][r] / res[0][r]).collect();
                    ratios.sort_by(|a, b| a.total_cmp(b));
                    let rmed = ratios[reps / 2];
                    let rmin = ratios[0];
                    let rmax = ratios[reps - 1];
                    println!("  {name}: med={med:7.3} ms [{min:7.3}, {max:7.3}]  vs_W0={rmed:.4}x [{rmin:.4}, {rmax:.4}]  med_ratio={:.4}x",
                        med / w0_med);
                }
            }
        }
        "bench-end" => {
            let reps: usize = args.get(3).map_or(11, |s| s.parse().unwrap());
            let names = ["E0", "E1", "E2", "E3"];
            let mut thrash = vec![0u8; 64 * 1024 * 1024];
            for &(regime, cold) in &[("WARM", false), ("COLD64M", true)] {
                let mut res: Vec<Vec<f64>> = vec![Vec::new(); names.len()];
                let mut sc = EndpointScratch::default();
                let mut st = Counts::default();
                let inner = if cold { 1 } else { 8 };
                for r in 0..reps {
                    for off in 0..names.len() {
                        let idx = (r + off) % names.len();
                        if cold { thrash_l3(&mut thrash); }
                        let t0 = std::time::Instant::now();
                        for _ in 0..inner {
                            for blk in &blocks {
                                let c = match idx {
                                    0 => run_endpoint_e01::<true>(blk, &mut sc, &mut st),
                                    1 => run_endpoint_e01::<false>(blk, &mut sc, &mut st),
                                    2 => run_endpoint_e23::<false>(blk, &mut sc),
                                    _ => run_endpoint_e23::<true>(blk, &mut sc),
                                };
                                std::hint::black_box((c, sc.bands.len(), st.words));
                            }
                        }
                        let dt_ms = t0.elapsed().as_nanos() as f64 / (1e6 * inner as f64);
                        res[idx].push(dt_ms);
                    }
                }
                let mut e0_sorted = res[0].clone();
                e0_sorted.sort_by(|a, b| a.total_cmp(b));
                let e0_med = e0_sorted[e0_sorted.len() / 2];
                println!("=== ENDPOINT {regime} (n={reps}, blocks={}, ns={}) ===", blocks.len(), total_ns);
                for (idx, name) in names.iter().enumerate() {
                    let mut s = res[idx].clone();
                    s.sort_by(|a, b| a.total_cmp(b));
                    let med = s[s.len() / 2];
                    let min = s[0];
                    let max = s[s.len() - 1];
                    let mut ratios: Vec<f64> = (0..reps).map(|r| res[idx][r] / res[0][r]).collect();
                    ratios.sort_by(|a, b| a.total_cmp(b));
                    let rmed = ratios[reps / 2];
                    let rmin = ratios[0];
                    let rmax = ratios[reps - 1];
                    println!("  {name}: med={med:7.3} ms [{min:7.3}, {max:7.3}]  vs_E0={rmed:.4}x [{rmin:.4}, {rmax:.4}]  med_ratio={:.4}x",
                        med / e0_med);
                }
            }
        }
        _ => panic!("unknown mode {mode}"),
    }
}
