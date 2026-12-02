//! `v5` Multi-Sentinel K-Lane SoA Endpoint Induction for `top_3gram_flat_c32_1lane`.
//!
//! Standalone `#![forbid(unsafe_code)]` implementation testing:
//!   - M1: L2-resident unpacked SoA topology (`links0: Vec<[u16; 2]>`, `links1: Vec<[u16; 2]>`,
//!     `widths: Vec<u16>`, separated `words: Vec<u64>`) via Width Monotonicity (Theorem 2).
//!   - M2: Exact Multi-Sentinel K-Lane Round-Robin Elimination (Theorem 1) for K in {1, 2, 4, 8}.
//!   - M3: Direct handle-keyed materialisation (`u64` inline cache + `[u64; 2]` short-rule cache)
//!     and fast zero-binary-search BnB discovery.

use crate::constructors::{
    passes_density_guard, AnchorGeom, ConstructScratch, ConstructStats, Discovery, FlatSpanMap,
    PhaseTimings, INLINE32, MAX_BLOCK_N,
};
use crate::open_core::maximal;
use std::time::Instant;

const NARROW_LIMIT: usize = 1 << 16;
const CERTIFIED_WIDTH: u32 = 32_768;

// 64-bit word handle encoding (identical to v4b/v4d):
//   bit 63 == 0: inline word of length 0..=7 bytes:
//                bits 56..63 = len (0..=7), bits 0..56 = little-endian payload bytes.
//   bit 63 == 1: arena rule (len >= 8):
//                bits 0..28  = rule_id (into short_rules for len<=15, long_rules for len>=16),
//                bits 28..63 = exact byte length.
const TAG_RULE: u64 = 1u64 << 63;
const ID_BITS: u32 = 28;
const ID_MASK: u64 = (1u64 << ID_BITS) - 1;
const LEN_SHIFT: u32 = 28;
const LEN_MASK: u64 = (1u64 << 35) - 1;
const INLINE_PAYLOAD_MASK: u64 = (1u64 << 56) - 1;

const INLINE_SLOTS: usize = 8192;
const SHORT_SLOTS: usize = 4096;
const PAIR_SLOTS: usize = 2048;
const CONTENT_SLOTS: usize = 8192;

#[inline(always)]
fn literal(byte: u8) -> u64 {
    (1u64 << 56) | u64::from(byte)
}

#[inline(always)]
fn handle_len(h: u64) -> u32 {
    if (h & TAG_RULE) == 0 {
        (h >> 56) as u32
    } else {
        ((h >> LEN_SHIFT) & LEN_MASK) as u32
    }
}

#[inline(always)]
fn inline_u128(short_rules: &[[u64; 2]], h: u64) -> u128 {
    if (h & TAG_RULE) == 0 {
        u128::from(h & INLINE_PAYLOAD_MASK)
    } else {
        let r = short_rules[(h & ID_MASK) as usize];
        u128::from(r[0]) | (u128::from(r[1]) << 64)
    }
}

#[inline(always)]
fn join7_split(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    left: u64,
    right: u64,
) -> u64 {
    if (left & TAG_RULE) == 0 && (right & TAG_RULE) == 0 {
        let ll = (left >> 56) as u32;
        let rl = (right >> 56) as u32;
        let len = ll + rl;
        if len <= 7 {
            let lp = left & INLINE_PAYLOAD_MASK;
            let rp = right & INLINE_PAYLOAD_MASK;
            return (u64::from(len) << 56) | lp | (rp << (8 * ll));
        }
        let lp = u128::from(left & INLINE_PAYLOAD_MASK);
        let rp = u128::from(right & INLINE_PAYLOAD_MASK);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        return TAG_RULE | (u64::from(len) << LEN_SHIFT) | id;
    }
    if left == 0 {
        return right;
    }
    if right == 0 {
        return left;
    }
    let ll = handle_len(left);
    let rl = handle_len(right);
    let len = ll + rl;
    if len <= 15 {
        let lp = inline_u128(short_rules, left);
        let rp = inline_u128(short_rules, right);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        TAG_RULE | (u64::from(len) << LEN_SHIFT) | id
    } else {
        let id = long_rules.len() as u64;
        long_rules.push([left, right]);
        TAG_RULE | (u64::from(len) << LEN_SHIFT) | id
    }
}

fn power7_split(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    word: u64,
    q: u32,
) -> u64 {
    let (mut acc, mut base, mut e) = (0u64, word, q);
    loop {
        if (e & 1) == 1 {
            acc = if acc == 0 {
                base
            } else {
                join7_split(short_rules, long_rules, acc, base)
            };
        }
        e >>= 1;
        if e == 0 {
            break acc;
        }
        base = join7_split(short_rules, long_rules, base, base);
    }
}

/// Index trait for narrow (`u16`) and wide (`u32`) SoA topology.
trait SoaIdx: Copy + Default {
    fn to_usize(self) -> usize;
    fn from_usize(v: usize) -> Self;
    fn to_u32(self) -> u32;
    fn from_u32(v: u32) -> Self;
}

impl SoaIdx for u16 {
    #[inline(always)]
    fn to_usize(self) -> usize {
        usize::from(self)
    }
    #[inline(always)]
    fn from_usize(v: usize) -> Self {
        v as u16
    }
    #[inline(always)]
    fn to_u32(self) -> u32 {
        u32::from(self)
    }
    #[inline(always)]
    fn from_u32(v: u32) -> Self {
        v as u16
    }
}

impl SoaIdx for u32 {
    #[inline(always)]
    fn to_usize(self) -> usize {
        self as usize
    }
    #[inline(always)]
    fn from_usize(v: usize) -> Self {
        v as u32
    }
    #[inline(always)]
    fn to_u32(self) -> u32 {
        self
    }
    #[inline(always)]
    fn from_u32(v: u32) -> Self {
        v
    }
}

#[derive(Default, Clone, Copy)]
#[allow(dead_code)]
pub struct V5Detail {
    pub initial_nodes: u64,
    pub steps: u64,
    pub spirals: u64,
    pub rules: u64,
    pub surviving_nodes: u64,
    pub elim_ns: u64,
    pub mat_ns: u64,
    pub peak_scratch_cap_bytes: usize,
}

#[derive(Default)]
pub struct V5Scratch {
    // Phase-1 BnB discovery scratch
    pub two_grams_packed: Vec<Vec<u32>>,
    pub bnb_touched: Vec<u8>,
    pub run_pos: Vec<u32>,
    pub run_byte: Vec<u8>,
    // Narrow L2-resident SoA topology (10 B/node topology + 8 B/node separated words)
    pub links0_u16: Vec<[u16; 2]>,
    pub links1_u16: Vec<[u16; 2]>,
    pub widths_u16: Vec<u16>,
    // Wide fallback SoA topology
    pub links0_u32: Vec<[u32; 2]>,
    pub links1_u32: Vec<[u32; 2]>,
    pub widths_u32: Vec<u32>,
    // Separated word handles (8 B/node)
    pub words: Vec<u64>,
    // Surviving bottoms (4 B/node, reused across blocks)
    pub bottom: Vec<u32>,
    // Side-0 segment list for multi-sentinel linking (<= 272 entries)
    pub f_segs: Vec<(u8, u8, u16, u32, u32)>,
    // Rule arenas
    pub short_rules: Vec<[u64; 2]>,
    pub long_rules: Vec<[u64; 2]>,
    // Fast direct handle-keyed materialisation caches
    pub inline_keys: Vec<u64>,
    pub inline_codes: Vec<u32>,
    pub short_keys: Vec<[u64; 2]>,
    pub short_lens: Vec<u8>,
    pub short_codes: Vec<u32>,
    pub memo: Vec<u32>,
    pub stack: Vec<u64>,
    pub tmp_word: Vec<u8>,
    pub rel_memos: Vec<(u32, u32)>,
    pub pairs: Vec<u32>,
    pub contents: Vec<u32>,
    pub last_detail: V5Detail,
}

impl V5Scratch {
    pub fn ensure_init(&mut self) {
        if self.two_grams_packed.len() < 256 {
            self.two_grams_packed.resize_with(256, Vec::new);
        }
        if self.inline_keys.len() < INLINE_SLOTS {
            self.inline_keys.resize(INLINE_SLOTS, 0);
            self.inline_codes.resize(INLINE_SLOTS, 0);
        }
        if self.short_keys.len() < SHORT_SLOTS {
            self.short_keys.resize(SHORT_SLOTS, [0, 0]);
            self.short_lens.resize(SHORT_SLOTS, 0);
            self.short_codes.resize(SHORT_SLOTS, 0);
        }
        if self.pairs.len() < 2 * PAIR_SLOTS {
            self.pairs.resize(2 * PAIR_SLOTS, 0);
        }
        if self.contents.len() < CONTENT_SLOTS {
            self.contents.resize(CONTENT_SLOTS, 0);
        }
    }

    fn phase1_bytes(&self) -> usize {
        let tg: usize = self.two_grams_packed.iter().map(|v| v.len() * 4).sum();
        self.run_pos.len() * 4 + self.run_byte.len() + tg
    }
}

// ---------------------------------------------------------------------------
// Phase 1: Fast Zero-Binary-Search BnB O(r) Top-3-Gram Discovery
// ---------------------------------------------------------------------------

/// Computes exact `(l3, r3)` bit-identically to `discover_top_3gram_from_runs` /
/// `discover_top_3gram_bnb`, eliminating binary searches in Pass 1c via `bkt_first_run[256]`.
pub fn discover_top_3gram_v5(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5Scratch,
) -> Result<Option<(Discovery, u32)>, &'static str> {
    if n == 0 || n > MAX_BLOCK_N {
        return Err("invalid block length n");
    }
    if orig_ptr as usize >= n {
        return Err("orig_ptr out of range");
    }

    scratch.ensure_init();

    // Pass 1a: merge maximal L-runs, count bytes, track max_run_width
    scratch.run_pos.clear();
    scratch.run_byte.clear();
    let est_r = records.len().min(n);
    if scratch.run_pos.capacity() < est_r + 1 {
        scratch.run_pos.reserve(est_r + 1 - scratch.run_pos.len());
    }
    if scratch.run_byte.capacity() < est_r {
        scratch.run_byte.reserve(est_r - scratch.run_byte.len());
    }
    let mut counts = [0u32; 256];
    let mut total_pos = 0u32;
    let mut widest = 0u32;
    maximal(records, |c, pos, width| {
        scratch.run_pos.push(pos);
        scratch.run_byte.push(c);
        counts[usize::from(c)] += width;
        if width > widest {
            widest = width;
        }
        total_pos = pos + width;
    });
    if total_pos as usize != n {
        return Err("records total width != n");
    }
    scratch.run_pos.push(total_pos);
    let r = scratch.run_byte.len();

    let min_req = if enforce_guard {
        (n as u32).div_ceil(200)
    } else {
        0
    };

    let mut starts = [0u32; 256];
    let mut acc = 0u32;
    let mut max_count = 0u32;
    for c in 0..256 {
        starts[c] = acc;
        let cnt = counts[c];
        acc += cnt;
        if cnt > max_count {
            max_count = cnt;
        }
    }
    if enforce_guard && max_count < min_req {
        return Ok(None);
    }

    // Pass 1b: collect packed 2-gram entries `(c2 << 20) | len2` per c1, plus `bkt_first_run[c2]`
    let tg = &mut scratch.two_grams_packed;
    for v in tg.iter_mut() {
        v.clear();
    }
    let touched = &mut scratch.bnb_touched;
    touched.clear();
    let mut in_bkt = [0u32; 256];
    let mut max_2gram = [0u32; 256];
    let mut bkt_first_run = [0u32; 256];
    let mut global_max_2gram = 0u32;
    let mut j = 0usize;
    let mut y = 0u32;
    let run_pos = &scratch.run_pos;
    let run_byte = &scratch.run_byte;

    for c2 in 0..256 {
        bkt_first_run[c2] = j as u32;
        let c2_end = starts[c2] + counts[c2];
        while y < c2_end {
            let r_end = run_pos[j + 1];
            let step_end = r_end.min(c2_end);
            let ov = step_end - y;
            let c1 = usize::from(run_byte[j]);
            if in_bkt[c1] == 0 {
                touched.push(c1 as u8);
            }
            in_bkt[c1] += ov;
            y = step_end;
            if y == r_end {
                j += 1;
            }
        }
        let c2_tag = (c2 as u32) << 20;
        for &c1b in touched.iter() {
            let c1 = usize::from(c1b);
            let len2 = in_bkt[c1];
            in_bkt[c1] = 0;
            tg[c1].push(c2_tag | len2);
            if len2 > max_2gram[c1] {
                max_2gram[c1] = len2;
                if len2 > global_max_2gram {
                    global_max_2gram = len2;
                }
            }
        }
        touched.clear();
    }

    if enforce_guard && global_max_2gram < min_req {
        return Ok(None);
    }

    // Pass 1c: Branch-and-bound over c1 sorted by descending max_2gram[c1]
    // Using bkt_first_run[c1] eliminates binary searches and advances a single run cursor
    // across c1's F-bucket while tracking prefix counts of candidate c0s!
    let mut cand_c1 = [0u8; 256];
    let mut ncand = 0usize;
    for (c1, &m2) in max_2gram.iter().enumerate() {
        if m2 >= min_req && m2 > 0 {
            cand_c1[ncand] = c1 as u8;
            ncand += 1;
        }
    }
    cand_c1[..ncand].sort_unstable_by(|&a, &b| {
        max_2gram[usize::from(b)]
            .cmp(&max_2gram[usize::from(a)])
            .then_with(|| a.cmp(&b))
    });

    let mut best_len = min_req;
    let mut best_lo = u32::MAX;
    let mut found_any = false;

    for &c1b in &cand_c1[..ncand] {
        let c1 = usize::from(c1b);
        if found_any && max_2gram[c1] < best_len {
            break;
        }
        let c1_start = starts[c1];
        let mut y_cur = c1_start;
        let mut rj = bkt_first_run[c1] as usize;
        let tg_len = tg[c1].len();
        for ti in 0..tg_len {
            let len2 = tg[c1][ti] & 0xF_FFFF;
            let end2 = y_cur + len2;
            if len2 >= best_len {
                // Advance rj monotonically to contain y_cur (no binary search!)
                while rj + 1 < r && run_pos[rj + 1] <= y_cur {
                    rj += 1;
                }
                let mut yy = y_cur;
                while yy < end2 {
                    let r_end = run_pos[rj + 1];
                    let step_end = r_end.min(end2);
                    let ov = step_end - yy;
                    let c0 = usize::from(run_byte[rj]);
                    if in_bkt[c0] == 0 {
                        touched.push(c0 as u8);
                    }
                    in_bkt[c0] += ov;
                    yy = step_end;
                    if yy == r_end {
                        rj += 1;
                    }
                }
                for &c0b in touched.iter() {
                    let c0 = usize::from(c0b);
                    let len3 = in_bkt[c0];
                    in_bkt[c0] = 0;
                    if len3 >= best_len {
                        let mut lo3 = starts[c0];
                        for &e in &tg[c0] {
                            let ec = (e >> 20) as usize;
                            if ec >= c1 {
                                break;
                            }
                            lo3 += e & 0xF_FFFF;
                        }
                        if y_cur > c1_start {
                            let mut pj = bkt_first_run[c1] as usize;
                            let mut py = c1_start;
                            while py < y_cur {
                                let r_end = run_pos[pj + 1];
                                let step_end = r_end.min(y_cur);
                                if run_byte[pj] == c0b {
                                    lo3 += step_end - py;
                                }
                                py = step_end;
                                if py == r_end {
                                    pj += 1;
                                }
                            }
                        }
                        if !found_any || len3 > best_len || (len3 == best_len && lo3 < best_lo) {
                            found_any = true;
                            best_len = len3;
                            best_lo = lo3;
                        }
                    }
                }
                touched.clear();
            }
            y_cur = end2;
        }
    }

    if !found_any {
        return Ok(None);
    }

    Ok(Some((
        Discovery {
            l3: best_lo,
            r3: best_lo + best_len,
            starts,
            r,
        },
        widest,
    )))
}

// ---------------------------------------------------------------------------
// Phase 2 & 3: L2-Resident SoA Multi-Sentinel K-Lane Elimination
// ---------------------------------------------------------------------------

#[inline(always)]
fn tau_inv_b(p: u32, m: u32, geom: AnchorGeom) -> u32 {
    let d = p - m;
    if !geom.orig_outside {
        if d < geom.l3 {
            d
        } else {
            d + m
        }
    } else {
        let (a0, b0, a1) = if geom.orig_ptr < geom.l3 {
            (geom.orig_ptr, geom.orig_ptr + 1, geom.l3)
        } else {
            (geom.l3, geom.r3, geom.orig_ptr)
        };
        let s0 = a0;
        let s1 = s0 + (a1 - b0);
        if d < s0 {
            d
        } else if d < s1 {
            d + (b0 - a0)
        } else {
            d + m
        }
    }
}

#[inline(always)]
fn region_of(x: u32, geom: AnchorGeom, q_cuts: &[u32]) -> usize {
    if geom.is_anchor(x) {
        return 0;
    }
    let mut reg = 1usize;
    for &q in q_cuts {
        if x >= q {
            reg += 1;
        } else {
            break;
        }
    }
    reg
}

#[inline(always)]
fn cut_side<I: SoaIdx>(links: &mut [[I; 2]], id: usize) {
    let [p, n] = links[id];
    links[p.to_usize()][1] = n;
    links[n.to_usize()][0] = p;
}

#[inline(always)]
fn insert_after_side<I: SoaIdx>(links: &mut [[I; 2]], at: usize, id: usize) {
    let n = links[at][1];
    let at_i = I::from_usize(at);
    let id_i = I::from_usize(id);
    links[id] = [at_i, n];
    links[at][1] = id_i;
    links[n.to_usize()][0] = id_i;
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn step_sentinel<I: SoaIdx, W: SoaIdx, const SPIRALS: bool>(
    s: usize,
    rem: &mut u32,
    links0: &mut [[I; 2]],
    links1: &mut [[I; 2]],
    widths: &mut [W],
    words: &mut [u64],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    steps: &mut u64,
    spirals: &mut u64,
) {
    let x = links0[s][0].to_usize();
    let y = links1[s][0].to_usize();
    let aw = widths[x].to_u32();
    let bw = widths[y].to_u32();

    if SPIRALS && x != y {
        if aw > bw && links1[y][0].to_usize() == x && aw > 2 * bw {
            let q = (aw - 1) / bw;
            let tail = power7_split(short_rules, long_rules, words[x], q);
            words[y] = join7_split(short_rules, long_rules, words[y], tail);
            widths[x] = W::from_u32(aw - q * bw);
            *rem -= q * bw;
            *steps += 1;
            *spirals += 1;
            return;
        }
        if aw < bw && links0[x][0].to_usize() == y && bw > 2 * aw {
            let q = (bw - 1) / aw;
            let head = power7_split(short_rules, long_rules, words[y], q);
            words[x] = join7_split(short_rules, long_rules, head, words[x]);
            widths[y] = W::from_u32(bw - q * aw);
            *rem -= q * aw;
            *steps += 1;
            *spirals += 1;
            return;
        }
    }

    let w = aw.min(bw);
    *rem -= w;
    *steps += 1;

    if x == y {
        let p0 = links0[x][0];
        links0[p0.to_usize()][1] = I::from_usize(s);
        links0[s][0] = p0;
        let p1 = links1[x][0];
        links1[p1.to_usize()][1] = I::from_usize(s);
        links1[s][0] = p1;
        return;
    }

    let word = join7_split(short_rules, long_rules, words[y], words[x]);
    if aw <= bw {
        // pop x from before s on Side 0
        let px0 = links0[x][0];
        links0[px0.to_usize()][1] = I::from_usize(s);
        links0[s][0] = px0;
        // insert x after y on Side 0
        insert_after_side(links0, y, x);
        words[x] = word;
        if aw == bw {
            cut_side(links0, y);
            let py1 = links1[y][0];
            links1[py1.to_usize()][1] = I::from_usize(s);
            links1[s][0] = py1;
        } else {
            widths[y] = W::from_u32(bw - w);
        }
    } else {
        // pop y from before s on Side 1
        let py1 = links1[y][0];
        links1[py1.to_usize()][1] = I::from_usize(s);
        links1[s][0] = py1;
        // insert y after x on Side 1
        insert_after_side(links1, x, y);
        words[y] = word;
        widths[x] = W::from_u32(aw - w);
    }
}

fn eliminate_k1<I: SoaIdx, W: SoaIdx, const SPIRALS: bool>(
    links0: &mut [[I; 2]],
    links1: &mut [[I; 2]],
    widths: &mut [W],
    words: &mut [u64],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    mut left: u32,
) -> (u64, u64) {
    let mut steps = 0u64;
    let mut spirals = 0u64;
    while left > 0 {
        step_sentinel::<I, W, SPIRALS>(
            0,
            &mut left,
            links0,
            links1,
            widths,
            words,
            short_rules,
            long_rules,
            &mut steps,
            &mut spirals,
        );
    }
    (steps, spirals)
}

#[allow(clippy::too_many_arguments)]
fn eliminate_multisentinel<I: SoaIdx, W: SoaIdx, const K: usize, const SPIRALS: bool>(
    links0: &mut [[I; 2]],
    links1: &mut [[I; 2]],
    widths: &mut [W],
    words: &mut [u64],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    mut rem: [u32; K],
) -> (u64, u64) {
    // Lane j in 0..K eliminates region (s_j, s_{j+1}) at sentinel sent[j],
    // where s_0 = 1, s_1 = 2, ..., s_{K-1} = K, s_K = 0.
    let mut sent = [0usize; K];
    for (j, slot) in sent.iter_mut().enumerate().take(K - 1) {
        *slot = j + 2;
    }
    sent[K - 1] = 0;

    let mut steps = 0u64;
    let mut spirals = 0u64;

    // Fast unrolled round-robin loop while all K lanes are active
    loop {
        if rem.contains(&0) {
            break;
        }
        for j in 0..K {
            step_sentinel::<I, W, SPIRALS>(
                sent[j],
                &mut rem[j],
                links0,
                links1,
                widths,
                words,
                short_rules,
                long_rules,
                &mut steps,
                &mut spirals,
            );
        }
    }

    // Drain remaining active lanes, retiring finished sentinels immediately
    let mut alive = [true; K];
    for j in 0..K {
        if rem[j] == 0 {
            alive[j] = false;
            if sent[j] != 0 {
                cut_side(links0, sent[j]);
                cut_side(links1, sent[j]);
            }
        }
    }
    loop {
        let mut any = false;
        for j in 0..K {
            if alive[j] {
                any = true;
                step_sentinel::<I, W, SPIRALS>(
                    sent[j],
                    &mut rem[j],
                    links0,
                    links1,
                    widths,
                    words,
                    short_rules,
                    long_rules,
                    &mut steps,
                    &mut spirals,
                );
                if rem[j] == 0 {
                    alive[j] = false;
                    if sent[j] != 0 {
                        cut_side(links0, sent[j]);
                        cut_side(links1, sent[j]);
                    }
                }
            }
        }
        if !any {
            break;
        }
    }

    // Remove sentinel s_0 (node 1)
    cut_side(links0, 1);
    cut_side(links1, 1);

    (steps, spirals)
}

fn assign_bottom_soa<I: SoaIdx, W: SoaIdx>(
    links1: &[[I; 2]],
    widths: &[W],
    bottom: &mut [u32],
    rows: u32,
) {
    let mut first = links1[0][1].to_usize();
    let mut last = links1[0][0].to_usize();
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let next = links1[first][1].to_usize();
        let prev = links1[last][0].to_usize();
        let wf = widths[first].to_u32();
        hi -= widths[last].to_u32();
        bottom[first] = lo;
        bottom[last] = hi;
        lo += wf;
        if next == last {
            debug_assert_eq!(lo, hi);
            return;
        }
        first = next;
        last = prev;
    }
    if first != 0 {
        bottom[first] = lo;
        lo += widths[first].to_u32();
    }
    debug_assert_eq!(lo, hi);
}

// ---------------------------------------------------------------------------
// Phase 4: Direct Handle-Keyed Materialisation
// ---------------------------------------------------------------------------

#[inline(always)]
fn hash_bytes_long(bytes: &[u8]) -> usize {
    let len = bytes.len();
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(len - 8);
    let mid = part(len / 2 - 4);
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ mid.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (h ^ (h >> 30)) as usize
}

#[allow(clippy::too_many_arguments)]
fn expand7_split_to_tmp(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    memo: &[u32],
    spelling: &[u8],
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
) {
    tmp_word.clear();
    rel_memos.clear();
    stack.clear();
    stack.push(handle);
    while let Some(h) = stack.pop() {
        if (h & TAG_RULE) == 0 {
            let len = (h >> 56) as usize;
            let buf = h.to_le_bytes();
            tmp_word.extend_from_slice(&buf[..len]);
        } else {
            let id = (h & ID_MASK) as usize;
            let len = ((h >> LEN_SHIFT) & LEN_MASK) as usize;
            if len <= 15 {
                let r = short_rules[id];
                let b0 = r[0].to_le_bytes();
                let b1 = r[1].to_le_bytes();
                tmp_word.extend_from_slice(&b0);
                tmp_word.extend_from_slice(&b1[..len - 8]);
            } else {
                let m = memo[id];
                if m != u32::MAX {
                    let s = m as usize;
                    tmp_word.extend_from_slice(&spelling[s..s + len]);
                } else {
                    rel_memos.push((id as u32, tmp_word.len() as u32));
                    let r = long_rules[id];
                    stack.push(r[1]);
                    stack.push(r[0]);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn intern_v5(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    inline_keys: &mut [u64],
    inline_codes: &mut [u32],
    short_keys: &mut [[u64; 2]],
    short_lens: &mut [u8],
    short_codes: &mut [u32],
    memo: &mut [u32],
    pairs: &mut [u32],
    contents: &mut [u32],
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    rep: &mut FlatSpanMap,
) -> u32 {
    // Fast path 1: len <= 7 inline u64 handle (ZERO spelling/spans reads on hit!)
    if (handle & TAG_RULE) == 0 {
        let slot =
            ((handle.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 51) as usize & (INLINE_SLOTS - 1);
        if inline_keys[slot] == handle {
            return inline_codes[slot];
        }
        let len = (handle >> 56) as usize;
        let buf = handle.to_le_bytes();
        let start = rep.spelling.len() as u32;
        rep.spelling.extend_from_slice(&buf[..len]);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        inline_keys[slot] = handle;
        inline_codes[slot] = c;
        return c;
    }

    let id = (handle & ID_MASK) as u32;
    let len = ((handle >> LEN_SHIFT) & LEN_MASK) as usize;

    // Fast path 2: 8..=15 byte short_rule (direct [u64; 2] compare, ZERO spelling reads on hit!)
    if len <= 15 {
        let r = short_rules[id as usize];
        let h = r[0].wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ r[1].rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let slot = ((h ^ (h >> 30)) as usize) & (SHORT_SLOTS - 1);
        if short_lens[slot] == len as u8 && short_keys[slot] == r {
            return short_codes[slot];
        }
        let start = rep.spelling.len() as u32;
        let b0 = r[0].to_le_bytes();
        let b1 = r[1].to_le_bytes();
        rep.spelling.extend_from_slice(&b0);
        rep.spelling.extend_from_slice(&b1[..len - 8]);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        short_keys[slot] = r;
        short_lens[slot] = len as u8;
        short_codes[slot] = c;
        return c;
    }

    // Long rule (len >= 16)
    let pkey = id + 1;
    let pslot = 2 * ((pkey.wrapping_mul(0x9e37_79b9) >> 21) as usize & (PAIR_SLOTS - 1));
    if pairs[pslot] == pkey {
        return pairs[pslot + 1];
    }

    let m = memo[id as usize];
    let code = if m != u32::MAX {
        let start = m as usize;
        let bytes = &rep.spelling[start..start + len];
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        let found = if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32 as usize;
            ol == len && &rep.spelling[os..os + ol] == bytes
        } else {
            false
        };
        if found {
            prev - 1
        } else {
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(m));
            contents[cslot] = c + 1;
            c
        }
    } else {
        expand7_split_to_tmp(
            handle,
            short_rules,
            long_rules,
            memo,
            &rep.spelling,
            stack,
            tmp_word,
            rel_memos,
        );
        let bytes = tmp_word.as_slice();
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        let mut hit_start: Option<(u32, u32)> = None;
        if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32;
            if ol == len && &rep.spelling[os as usize..os as usize + ol] == bytes {
                hit_start = Some((prev - 1, os));
            }
        }
        let (c, base_start) = if let Some((old_code, old_start)) = hit_start {
            (old_code, old_start)
        } else {
            let start = rep.spelling.len() as u32;
            rep.spelling.extend_from_slice(bytes);
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(start));
            contents[cslot] = c + 1;
            (c, start)
        };
        for &(sub_id, rel_off) in rel_memos.iter() {
            memo[sub_id as usize] = base_start + rel_off;
        }
        c
    };

    pairs[pslot] = pkey;
    pairs[pslot + 1] = code;
    code
}

// ---------------------------------------------------------------------------
// Unified SoA Multi-Sentinel Builder + Runner (K = 1, 2, 4, 8)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn run_v5_soa<I: SoaIdx, W: SoaIdx, const K: usize>(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    widest_in: u32,
    links0: &mut Vec<[I; 2]>,
    links1: &mut Vec<[I; 2]>,
    widths: &mut Vec<W>,
    words: &mut Vec<u64>,
    bottom: &mut Vec<u32>,
    f_segs: &mut Vec<(u8, u8, u16, u32, u32)>,
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    inline_keys: &mut [u64],
    inline_codes: &mut [u32],
    short_keys: &mut [[u64; 2]],
    short_lens: &mut [u8],
    short_codes: &mut [u32],
    memo: &mut Vec<u32>,
    stack: &mut Vec<u64>,
    tmp_word: &mut Vec<u8>,
    rel_memos: &mut Vec<(u32, u32)>,
    pairs: &mut [u32],
    contents: &mut [u32],
    rep: &mut FlatSpanMap,
    table_ns: &mut u64,
    prop_ns: &mut u64,
) -> V5Detail {
    let t_tbl0 = Instant::now();
    let r = run_byte.len();
    let m = geom.m as u32;
    let b_len = n - m;

    // Effective K: use K only when K >= 2 and b_len >= K
    let use_ms = K >= 2 && b_len >= K as u32;
    let num_sentinels = if use_ms { K + 1 } else { 1 };

    // Build interior sentinel ambient coords q_1..q_{K-1} (strictly increasing in B)
    let mut q_cuts = [u32::MAX; 8];
    let mut nq = 0usize;
    let mut rem_k = [0u32; K];
    if use_ms {
        let mut prev_p = m;
        for (lane, slot) in rem_k.iter_mut().enumerate().take(K - 1) {
            let p = m + ((b_len as u64 * (lane as u64 + 1)) / K as u64) as u32;
            *slot = p - prev_p;
            prev_p = p;
            q_cuts[nq] = tau_inv_b(p, m, geom);
            nq += 1;
        }
        rem_k[K - 1] = n - prev_p;
    }

    // Collect all sorted deduplicated cuts in (0, n)
    let mut cuts = [u32::MAX; 16];
    let mut ncuts = 0usize;
    let mut push_cut = |x: u32| {
        if x > 0 && x < n && !cuts[..ncuts].contains(&x) {
            cuts[ncuts] = x;
            ncuts += 1;
        }
    };
    push_cut(geom.l3);
    push_cut(geom.r3);
    if geom.orig_outside {
        push_cut(geom.orig_ptr);
        push_cut(geom.orig_ptr + 1);
    }
    for &q in &q_cuts[..nq] {
        push_cut(q);
    }
    cuts[..ncuts].sort_unstable();
    cuts[ncuts] = u32::MAX;

    let mut bkt_end = [n; 256];
    bkt_end[..255].copy_from_slice(&starts[1..256]);
    let mut next_t_cut = [u32::MAX; 256];
    for &p in &cuts[..ncuts] {
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        if p > starts[c] && p < bkt_end[c] && p < next_t_cut[c] {
            next_t_cut[c] = p;
        }
    }

    let max_nodes = num_sentinels + r + 2 * ncuts + 2;
    links0.clear();
    links1.clear();
    widths.clear();
    words.clear();
    links0.reserve(max_nodes);
    links1.reserve(max_nodes);
    widths.reserve(max_nodes);
    words.reserve(max_nodes);
    for _ in 0..num_sentinels {
        links0.push([I::default(), I::default()]);
        links1.push([I::default(), I::default()]);
        widths.push(W::default());
        words.push(0);
    }

    let mut cur_f = *starts;
    let mut cut_idx = 0usize;
    let mut next_u_cut = cuts[0];

    if !use_ms {
        // K == 1 fast path: identical structure to v4d, but L2-resident unpacked SoA!
        let mut f_a = [(0u32, 0u32); 256];
        let mut f_b = [(0u32, 0u32); 256];
        let mut a_ranges = [(0u32, 0u32); 3];
        let mut na_ranges = 0usize;
        let mut b_ranges = [(0u32, 0u32); 4];
        let mut nb_ranges = 0usize;

        let mut emit_k1 = |links0: &mut Vec<[I; 2]>,
                           links1: &mut Vec<[I; 2]>,
                           widths: &mut Vec<W>,
                           words: &mut Vec<u64>,
                           w: u32,
                           lit: u64,
                           ci: usize,
                           in_a_f: bool,
                           in_a_l: bool| {
            let id = links0.len() as u32;
            let list0 = if in_a_f { &mut f_a[ci] } else { &mut f_b[ci] };
            let prev0 = list0.1;
            links0.push([I::from_u32(prev0), I::default()]);
            links1.push([I::from_u32(id - 1), I::from_u32(id + 1)]);
            widths.push(W::from_u32(w));
            words.push(lit);
            if prev0 == 0 {
                list0.0 = id;
            } else {
                links0[prev0 as usize][1] = I::from_u32(id);
            }
            list0.1 = id;

            if in_a_l {
                if na_ranges > 0 && a_ranges[na_ranges - 1].1 + 1 == id {
                    a_ranges[na_ranges - 1].1 = id;
                } else {
                    a_ranges[na_ranges] = (id, id);
                    na_ranges += 1;
                }
            } else if nb_ranges > 0 && b_ranges[nb_ranges - 1].1 + 1 == id {
                b_ranges[nb_ranges - 1].1 = id;
            } else {
                b_ranges[nb_ranges] = (id, id);
                nb_ranges += 1;
            }
        };

        for j in 0..r {
            let u = run_pos[j];
            let u_end = run_pos[j + 1];
            let w = u_end - u;
            let c = run_byte[j];
            let ci = usize::from(c);
            let t = cur_f[ci];
            let t_end = t + w;
            cur_f[ci] = t_end;
            let lit = literal(c);

            while next_u_cut <= u {
                cut_idx += 1;
                next_u_cut = cuts[cut_idx];
            }

            if u_end <= next_u_cut && t_end <= next_t_cut[ci] {
                emit_k1(
                    links0,
                    links1,
                    widths,
                    words,
                    w,
                    lit,
                    ci,
                    geom.is_anchor(t),
                    geom.is_anchor(u),
                );
            } else {
                let mut offs = [0u32; 16];
                let mut noffs = 2usize;
                offs[0] = 0;
                offs[1] = w;
                for &p in &cuts[..ncuts] {
                    if p > t && p < t_end {
                        offs[noffs] = p - t;
                        noffs += 1;
                    }
                    if p > u && p < u_end {
                        offs[noffs] = p - u;
                        noffs += 1;
                    }
                }
                if noffs == 2 {
                    emit_k1(
                        links0,
                        links1,
                        widths,
                        words,
                        w,
                        lit,
                        ci,
                        geom.is_anchor(t),
                        geom.is_anchor(u),
                    );
                } else {
                    offs[..noffs].sort_unstable();
                    let mut prev_o = 0u32;
                    for &o in &offs[1..noffs] {
                        if o == prev_o {
                            continue;
                        }
                        let sw = o - prev_o;
                        let st = t + prev_o;
                        let su = u + prev_o;
                        emit_k1(
                            links0,
                            links1,
                            widths,
                            words,
                            sw,
                            lit,
                            ci,
                            geom.is_anchor(st),
                            geom.is_anchor(su),
                        );
                        prev_o = o;
                    }
                }
                if t_end > next_t_cut[ci] {
                    let mut nxt = u32::MAX;
                    let be = bkt_end[ci];
                    for &p in &cuts[..ncuts] {
                        if p > t_end && p < be {
                            nxt = p;
                            break;
                        }
                    }
                    next_t_cut[ci] = nxt;
                }
            }
        }

        let mut prev0 = 0usize;
        for &(head, tail) in f_a.iter().chain(f_b.iter()) {
            if tail == 0 {
                continue;
            }
            links0[prev0][1] = I::from_u32(head);
            links0[head as usize][0] = I::from_usize(prev0);
            prev0 = tail as usize;
        }
        links0[prev0][1] = I::from_usize(0);
        links0[0][0] = I::from_usize(prev0);

        let mut prev1 = 0usize;
        for &(lo, hi) in a_ranges[..na_ranges]
            .iter()
            .chain(b_ranges[..nb_ranges].iter())
        {
            links1[prev1][1] = I::from_u32(lo);
            links1[lo as usize][0] = I::from_usize(prev1);
            prev1 = hi as usize;
        }
        links1[prev1][1] = I::from_usize(0);
        links1[0][0] = I::from_usize(prev1);
    } else {
        // Multi-sentinel K >= 2 single-pass L2-resident SoA linking
        let mut f_cur_reg = [255u8; 256];
        let mut f_cur_ht = [(0u32, 0u32); 256];
        let mut f_seq = [0u16; 256];
        f_segs.clear();

        // Precompute initial Side-0 region per F-bucket (updated only when a cut is crossed!)
        let mut f_bkt_reg = [0u8; 256];
        for c in 0..256 {
            if starts[c] < bkt_end[c] {
                f_bkt_reg[c] = region_of(starts[c], geom, &q_cuts[..nq]) as u8;
            }
        }

        // Side 1 contiguous node ranges per region 0..=K (at most 3 ranges per region)
        let mut l_ranges = [[(0u32, 0u32); 4]; 9];
        let mut nl_ranges = [0usize; 9];

        let mut emit_ms = |links0: &mut Vec<[I; 2]>,
                           links1: &mut Vec<[I; 2]>,
                           widths: &mut Vec<W>,
                           words: &mut Vec<u64>,
                           f_segs: &mut Vec<(u8, u8, u16, u32, u32)>,
                           w: u32,
                           lit: u64,
                           ci: usize,
                           reg0: u8,
                           reg1: usize| {
            let id = links0.len() as u32;
            let prev0 = if f_cur_reg[ci] == reg0 {
                let p = f_cur_ht[ci].1;
                f_cur_ht[ci].1 = id;
                p
            } else {
                if f_cur_ht[ci].1 != 0 {
                    f_segs.push((
                        f_cur_reg[ci],
                        ci as u8,
                        f_seq[ci],
                        f_cur_ht[ci].0,
                        f_cur_ht[ci].1,
                    ));
                    f_seq[ci] += 1;
                }
                f_cur_reg[ci] = reg0;
                f_cur_ht[ci] = (id, id);
                0
            };
            links0.push([I::from_u32(prev0), I::default()]);
            links1.push([I::from_u32(id - 1), I::from_u32(id + 1)]);
            widths.push(W::from_u32(w));
            words.push(lit);
            if prev0 != 0 {
                links0[prev0 as usize][1] = I::from_u32(id);
            }

            let nr = &mut nl_ranges[reg1];
            let ranges = &mut l_ranges[reg1];
            if *nr > 0 && ranges[*nr - 1].1 + 1 == id {
                ranges[*nr - 1].1 = id;
            } else {
                ranges[*nr] = (id, id);
                *nr += 1;
            }
        };

        let mut cur_u_reg = region_of(0, geom, &q_cuts[..nq]);
        for j in 0..r {
            let u = run_pos[j];
            let u_end = run_pos[j + 1];
            let w = u_end - u;
            let c = run_byte[j];
            let ci = usize::from(c);
            let t = cur_f[ci];
            let t_end = t + w;
            cur_f[ci] = t_end;
            let lit = literal(c);

            if next_u_cut <= u {
                while next_u_cut <= u {
                    cut_idx += 1;
                    next_u_cut = cuts[cut_idx];
                }
                cur_u_reg = region_of(u, geom, &q_cuts[..nq]);
            }

            if u_end <= next_u_cut && t_end <= next_t_cut[ci] {
                let reg0 = f_bkt_reg[ci];
                emit_ms(
                    links0, links1, widths, words, f_segs, w, lit, ci, reg0, cur_u_reg,
                );
                if t_end == next_t_cut[ci] {
                    // Advance bucket's next_t_cut and f_bkt_reg for the NEXT run in bucket ci
                    let mut nxt = u32::MAX;
                    let be = bkt_end[ci];
                    for &p in &cuts[..ncuts] {
                        if p > t_end && p < be {
                            nxt = p;
                            break;
                        }
                    }
                    next_t_cut[ci] = nxt;
                    if t_end < be {
                        f_bkt_reg[ci] = region_of(t_end, geom, &q_cuts[..nq]) as u8;
                    }
                }
            } else {
                let mut offs = [0u32; 24];
                let mut noffs = 2usize;
                offs[0] = 0;
                offs[1] = w;
                for &p in &cuts[..ncuts] {
                    if p > t && p < t_end {
                        offs[noffs] = p - t;
                        noffs += 1;
                    }
                    if p > u && p < u_end {
                        offs[noffs] = p - u;
                        noffs += 1;
                    }
                }
                if noffs == 2 {
                    let reg0 = region_of(t, geom, &q_cuts[..nq]) as u8;
                    let reg1 = region_of(u, geom, &q_cuts[..nq]);
                    emit_ms(
                        links0, links1, widths, words, f_segs, w, lit, ci, reg0, reg1,
                    );
                } else {
                    offs[..noffs].sort_unstable();
                    let mut prev_o = 0u32;
                    for &o in &offs[1..noffs] {
                        if o == prev_o {
                            continue;
                        }
                        let sw = o - prev_o;
                        let st = t + prev_o;
                        let su = u + prev_o;
                        let reg0 = region_of(st, geom, &q_cuts[..nq]) as u8;
                        let reg1 = region_of(su, geom, &q_cuts[..nq]);
                        emit_ms(
                            links0, links1, widths, words, f_segs, sw, lit, ci, reg0, reg1,
                        );
                        prev_o = o;
                    }
                }
                if t_end >= next_t_cut[ci] {
                    let mut nxt = u32::MAX;
                    let be = bkt_end[ci];
                    for &p in &cuts[..ncuts] {
                        if p > t_end && p < be {
                            nxt = p;
                            break;
                        }
                    }
                    next_t_cut[ci] = nxt;
                    if t_end < be {
                        f_bkt_reg[ci] = region_of(t_end, geom, &q_cuts[..nq]) as u8;
                    }
                }
            }
        }

        // Flush remaining active F-buckets
        for ci in 0..256 {
            if f_cur_ht[ci].1 != 0 {
                f_segs.push((
                    f_cur_reg[ci],
                    ci as u8,
                    f_seq[ci],
                    f_cur_ht[ci].0,
                    f_cur_ht[ci].1,
                ));
            }
        }
        f_segs.sort_unstable_by_key(|&(reg, ci, seq, _, _)| (reg, ci, seq));

        // Link Side 0: region 0 -> s_0(1) -> region 1 -> s_1(2) -> ... -> region K -> s_K(0)
        let mut prev0 = 0usize;
        let mut seg_idx = 0usize;
        for reg in 0..=K {
            while seg_idx < f_segs.len() && usize::from(f_segs[seg_idx].0) == reg {
                let (_, _, _, head, tail) = f_segs[seg_idx];
                links0[prev0][1] = I::from_u32(head);
                links0[head as usize][0] = I::from_usize(prev0);
                prev0 = tail as usize;
                seg_idx += 1;
            }
            if reg < K {
                let sent = reg + 1; // s_reg
                links0[prev0][1] = I::from_usize(sent);
                links0[sent][0] = I::from_usize(prev0);
                prev0 = sent;
            }
        }
        links0[prev0][1] = I::from_usize(0);
        links0[0][0] = I::from_usize(prev0);

        // Link Side 1: region 0 -> s_0(1) -> region 1 -> s_1(2) -> ... -> region K -> s_K(0)
        let mut prev1 = 0usize;
        for reg in 0..=K {
            for &(lo, hi) in &l_ranges[reg][..nl_ranges[reg]] {
                links1[prev1][1] = I::from_u32(lo);
                links1[lo as usize][0] = I::from_usize(prev1);
                prev1 = hi as usize;
            }
            if reg < K {
                let sent = reg + 1;
                links1[prev1][1] = I::from_usize(sent);
                links1[sent][0] = I::from_usize(prev1);
                prev1 = sent;
            }
        }
        links1[prev1][1] = I::from_usize(0);
        links1[0][0] = I::from_usize(prev1);
    }

    let initial_nodes = (links0.len() - num_sentinels) as u64;
    short_rules.clear();
    long_rules.clear();

    let t_tbl1 = Instant::now();
    *table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    // Phase 3: Eliminate n - m suffix rows
    let t_prop0 = Instant::now();
    let (steps, spirals) = if !use_ms {
        if widest_in > CERTIFIED_WIDTH {
            eliminate_k1::<I, W, true>(
                links0,
                links1,
                widths,
                words,
                short_rules,
                long_rules,
                b_len,
            )
        } else {
            eliminate_k1::<I, W, false>(
                links0,
                links1,
                widths,
                words,
                short_rules,
                long_rules,
                b_len,
            )
        }
    } else if widest_in > CERTIFIED_WIDTH {
        eliminate_multisentinel::<I, W, K, true>(
            links0,
            links1,
            widths,
            words,
            short_rules,
            long_rules,
            rem_k,
        )
    } else {
        eliminate_multisentinel::<I, W, K, false>(
            links0,
            links1,
            widths,
            words,
            short_rules,
            long_rules,
            rem_k,
        )
    };
    let t_elim1 = Instant::now();
    let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

    let rules_count = (short_rules.len() + long_rules.len()) as u64;

    if bottom.len() < links0.len() {
        bottom.resize(links0.len(), 0);
    }
    assign_bottom_soa(links1, widths, bottom, m);

    rep.n = n as usize;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    memo.clear();
    memo.resize(long_rules.len(), u32::MAX);
    inline_keys[..INLINE_SLOTS].fill(0);
    short_lens[..SHORT_SLOTS].fill(0);
    pairs[..2 * PAIR_SLOTS].fill(0);
    contents[..CONTENT_SLOTS].fill(0);

    let bits = geom.bits;
    let code_cap = geom.code_cap as u32;
    let mut wide = false;
    let mut surviving_nodes = 0u64;
    let mut k = 0usize;
    let mut id = links0[0][1].to_usize();
    while id != 0 {
        surviving_nodes += 1;
        let w = widths[id].to_usize();
        let dst = bottom[id];
        let handle = words[id];
        let code = intern_v5(
            handle,
            short_rules,
            long_rules,
            inline_keys,
            inline_codes,
            short_keys,
            short_lens,
            short_codes,
            memo,
            pairs,
            contents,
            stack,
            tmp_word,
            rel_memos,
            rep,
        );
        if !wide && code >= code_cap {
            wide = true;
            rep.extra.resize(geom.m, 0);
            let mask = (1u32 << bits) - 1;
            for i in 0..k {
                let edge = rep.edges[i];
                rep.extra[i] = edge >> bits;
                rep.edges[i] = edge & mask;
            }
        }
        if !wide {
            let shifted = code << bits;
            for (slot, dst_i) in rep.edges[k..k + w].iter_mut().zip(dst..) {
                *slot = shifted | dst_i;
            }
        } else {
            for j in 0..w {
                rep.edges[k + j] = dst + j as u32;
                rep.extra[k + j] = code;
            }
        }
        k += w;
        id = links0[id][1].to_usize();
    }
    debug_assert_eq!(k, geom.m);

    let t_prop1 = Instant::now();
    let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
    *prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

    let topo_cap = (links0.capacity() + links1.capacity()) * std::mem::size_of::<[I; 2]>()
        + widths.capacity() * std::mem::size_of::<W>()
        + words.capacity() * 8
        + bottom.capacity() * 4;
    let peak_scratch_cap_bytes = topo_cap
        + (short_rules.capacity() + long_rules.capacity()) * 16
        + memo.capacity() * 4
        + stack.capacity() * 8
        + tmp_word.capacity()
        + rel_memos.capacity() * 8
        + INLINE_SLOTS * 12
        + SHORT_SLOTS * 21
        + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;

    V5Detail {
        initial_nodes,
        steps,
        spirals,
        rules: rules_count,
        surviving_nodes,
        elim_ns,
        mat_ns,
        peak_scratch_cap_bytes,
    }
}

pub fn construct_v5_multisentinel<const K: usize>(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5Scratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_v5(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some((disc, widest)) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes(),
            declined: true,
            ..Default::default()
        });
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let max_nodes = disc.r + 2 * K + 16;
    let use_narrow = max_nodes <= NARROW_LIMIT && widest <= u16::MAX as u32;

    let (detail, topo_len_bytes) = if use_narrow {
        let d = run_v5_soa::<u16, u16, K>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            widest,
            &mut scratch.links0_u16,
            &mut scratch.links1_u16,
            &mut scratch.widths_u16,
            &mut scratch.words,
            &mut scratch.bottom,
            &mut scratch.f_segs,
            &mut scratch.short_rules,
            &mut scratch.long_rules,
            &mut scratch.inline_keys,
            &mut scratch.inline_codes,
            &mut scratch.short_keys,
            &mut scratch.short_lens,
            &mut scratch.short_codes,
            &mut scratch.memo,
            &mut scratch.stack,
            &mut scratch.tmp_word,
            &mut scratch.rel_memos,
            &mut scratch.pairs,
            &mut scratch.contents,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        let len_b = scratch.links0_u16.len() * 4
            + scratch.links1_u16.len() * 4
            + scratch.widths_u16.len() * 2
            + scratch.words.len() * 8
            + scratch.links0_u16.len() * 4; // active bottom slice
        (d, len_b)
    } else {
        let d = run_v5_soa::<u32, u32, K>(
            &scratch.run_pos,
            &scratch.run_byte,
            &disc.starts,
            n as u32,
            geom,
            widest,
            &mut scratch.links0_u32,
            &mut scratch.links1_u32,
            &mut scratch.widths_u32,
            &mut scratch.words,
            &mut scratch.bottom,
            &mut scratch.f_segs,
            &mut scratch.short_rules,
            &mut scratch.long_rules,
            &mut scratch.inline_keys,
            &mut scratch.inline_codes,
            &mut scratch.short_keys,
            &mut scratch.short_lens,
            &mut scratch.short_codes,
            &mut scratch.memo,
            &mut scratch.stack,
            &mut scratch.tmp_word,
            &mut scratch.rel_memos,
            &mut scratch.pairs,
            &mut scratch.contents,
            rep,
            &mut timings.table_ns,
            &mut timings.prop_ns,
        );
        let len_b = scratch.links0_u32.len() * 8
            + scratch.links1_u32.len() * 8
            + scratch.widths_u32.len() * 4
            + scratch.words.len() * 8
            + scratch.links0_u32.len() * 4;
        (d, len_b)
    };
    scratch.last_detail = detail;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    let p1_bytes = scratch.phase1_bytes();
    let p23_bytes = topo_len_bytes
        + (scratch.short_rules.len() + scratch.long_rules.len()) * 16
        + scratch.memo.len() * 4
        + INLINE_SLOTS * 12
        + SHORT_SLOTS * 21
        + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4;
    let peak_scratch_bytes = p1_bytes.max(p23_bytes);

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: detail.steps,
        multi_nodes: detail.rules,
        pieces: detail.surviving_nodes,
        levels: detail.spirals,
    })
}

/// Convenience entry points for K = 1, 2, 4, 8
pub fn construct_v5a_soa_k1(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5Scratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    construct_v5_multisentinel::<1>(records, n, orig_ptr, enforce_guard, scratch, rep)
}

pub fn construct_v5b_ms_k2(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5Scratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    construct_v5_multisentinel::<2>(records, n, orig_ptr, enforce_guard, scratch, rep)
}

pub fn construct_v5c_ms_k4(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5Scratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    construct_v5_multisentinel::<4>(records, n, orig_ptr, enforce_guard, scratch, rep)
}

pub fn construct_v5d_ms_k8(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5Scratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    construct_v5_multisentinel::<8>(records, n, orig_ptr, enforce_guard, scratch, rep)
}

#[allow(dead_code)]
pub fn _touch_unused(_s: &ConstructScratch) {}
