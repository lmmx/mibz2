//! `v5e`, `v5f`, `v5g`: Register-carried L2-resident SoA, 15-byte inline `u128` handles,
//! cache-pure separated `tbl`, direct-to-spelling `mat`, and sequential multi-sentinel
//! region elimination for `top_3gram_flat_c32_1lane`.
//!
//! Standalone `#![forbid(unsafe_code)]` module.

use crate::constructors::{
    passes_density_guard, AnchorGeom, ConstructStats, FlatSpanMap, PhaseTimings, INLINE32,
};
use crate::v5_multisentinel::{discover_top_3gram_v5, V5Detail, V5Scratch};
use std::time::Instant;

const NARROW_LIMIT: usize = 1 << 16;
const CERTIFIED_WIDTH: u32 = 32_768;

// 64-bit word handle (v5e, v5g)
const TAG_RULE64: u64 = 1u64 << 63;
const ID_MASK64: u64 = (1u64 << 28) - 1;
const LEN_SHIFT64: u32 = 28;
const LEN_MASK64: u64 = (1u64 << 35) - 1;
const INLINE_MASK64: u64 = (1u64 << 56) - 1;

// 128-bit word handle (v5f):
//   bit 127 == 0: inline word of length 1..=15 bytes:
//                 bits 120..127 = len (1..=15), bits 0..120 = little-endian bytes.
//   bit 127 == 1: long_rule (len >= 16):
//                 bits 0..32   = rule_id (index into long_rules_u128: Vec<[u128; 2]>),
//                 bits 32..64  = exact byte length.
const TAG_RULE128: u128 = 1u128 << 127;
const LEN_SHIFT128_INLINE: u32 = 120;
const INLINE_MASK128: u128 = (1u128 << 120) - 1;
const ID_MASK128: u128 = 0xFFFF_FFFF;
const LEN_SHIFT128_RULE: u32 = 32;

const INLINE_CACHE_SLOTS: usize = 4096;
const SHORT_CACHE_SLOTS: usize = 2048;
const PAIR_SLOTS: usize = 2048;
const CONTENT_SLOTS: usize = 8192;

#[inline(always)]
fn lit64(c: u8) -> u64 {
    (1u64 << 56) | u64::from(c)
}

#[inline(always)]
fn lit128(c: u8) -> u128 {
    (1u128 << LEN_SHIFT128_INLINE) | u128::from(c)
}

#[inline(always)]
fn hlen64(h: u64) -> u32 {
    if (h & TAG_RULE64) == 0 {
        (h >> 56) as u32
    } else {
        ((h >> LEN_SHIFT64) & LEN_MASK64) as u32
    }
}

#[inline(always)]
fn hlen128(h: u128) -> u32 {
    if (h & TAG_RULE128) == 0 {
        (h >> LEN_SHIFT128_INLINE) as u32
    } else {
        ((h >> LEN_SHIFT128_RULE) & 0xFFFF_FFFF) as u32
    }
}

#[inline(always)]
fn u128_of_64(short_rules: &[[u64; 2]], h: u64) -> u128 {
    if (h & TAG_RULE64) == 0 {
        u128::from(h & INLINE_MASK64)
    } else {
        let r = short_rules[(h & ID_MASK64) as usize];
        u128::from(r[0]) | (u128::from(r[1]) << 64)
    }
}

#[inline(always)]
fn join64_fast(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    left: u64,
    right: u64,
) -> u64 {
    if ((left | right) & TAG_RULE64) == 0 {
        let ll = (left >> 56) as u32;
        let rl = (right >> 56) as u32;
        let len = ll + rl;
        if len <= 7 {
            let lp = left & INLINE_MASK64;
            let rp = right & INLINE_MASK64;
            return (u64::from(len) << 56) | lp | (rp << (8 * ll));
        }
        let lp = u128::from(left & INLINE_MASK64);
        let rp = u128::from(right & INLINE_MASK64);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        return TAG_RULE64 | (u64::from(len) << LEN_SHIFT64) | id;
    }
    let ll = hlen64(left);
    let rl = hlen64(right);
    let len = ll + rl;
    if len <= 15 {
        let lp = u128_of_64(short_rules, left);
        let rp = u128_of_64(short_rules, right);
        let bytes = lp | (rp << (8 * ll));
        let id = short_rules.len() as u64;
        short_rules.push([bytes as u64, (bytes >> 64) as u64]);
        TAG_RULE64 | (u64::from(len) << LEN_SHIFT64) | id
    } else {
        let id = long_rules.len() as u64;
        long_rules.push([left, right]);
        TAG_RULE64 | (u64::from(len) << LEN_SHIFT64) | id
    }
}

fn power64_fast(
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
                join64_fast(short_rules, long_rules, acc, base)
            };
        }
        e >>= 1;
        if e == 0 {
            break acc;
        }
        base = join64_fast(short_rules, long_rules, base, base);
    }
}

#[inline(always)]
fn join128_fast(long_rules: &mut Vec<[u128; 2]>, left: u128, right: u128) -> u128 {
    if ((left | right) & TAG_RULE128) == 0 {
        let ll = (left >> LEN_SHIFT128_INLINE) as u32;
        let rl = (right >> LEN_SHIFT128_INLINE) as u32;
        let len = ll + rl;
        if len <= 15 {
            let lp = left & INLINE_MASK128;
            let rp = right & INLINE_MASK128;
            return (u128::from(len) << LEN_SHIFT128_INLINE) | lp | (rp << (8 * ll));
        }
        let id = long_rules.len() as u128;
        long_rules.push([left, right]);
        return TAG_RULE128 | (u128::from(len) << LEN_SHIFT128_RULE) | id;
    }
    let len = hlen128(left) + hlen128(right);
    let id = long_rules.len() as u128;
    long_rules.push([left, right]);
    TAG_RULE128 | (u128::from(len) << LEN_SHIFT128_RULE) | id
}

fn power128_fast(long_rules: &mut Vec<[u128; 2]>, word: u128, q: u32) -> u128 {
    let (mut acc, mut base, mut e) = (0u128, word, q);
    loop {
        if (e & 1) == 1 {
            acc = if acc == 0 {
                base
            } else {
                join128_fast(long_rules, acc, base)
            };
        }
        e >>= 1;
        if e == 0 {
            break acc;
        }
        base = join128_fast(long_rules, base, base);
    }
}

#[derive(Default)]
pub struct V5FastScratch {
    pub base: V5Scratch,
    // Temporary byte array for cache-pure separated tbl (65 KiB, fits in L2)
    pub node_byte: Vec<u8>,
    // 128-bit word handles & rules for v5f
    pub words128: Vec<u128>,
    pub long_rules128: Vec<[u128; 2]>,
    // Generation-stamped L1/L2 interning caches (ZERO .fill(0) between blocks!)
    pub gen: u32,
    pub ic_gen: Vec<u32>,
    pub ic_key64: Vec<u64>,
    pub ic_key128: Vec<u128>,
    pub ic_code: Vec<u32>,
    pub sc_gen: Vec<u32>,
    pub sc_key: Vec<[u64; 2]>,
    pub sc_len: Vec<u8>,
    pub sc_code: Vec<u32>,
    pub pair_gen: Vec<u32>,
    pub pair_key: Vec<u32>,
    pub pair_val: Vec<u32>,
    pub cont_gen: Vec<u32>,
    pub cont_val: Vec<u32>,
    pub stack128: Vec<u128>,
    pub last_detail: V5Detail,
}

impl V5FastScratch {
    fn ensure_init(&mut self) {
        self.base.ensure_init();
        if self.ic_gen.len() < INLINE_CACHE_SLOTS {
            self.ic_gen.resize(INLINE_CACHE_SLOTS, 0);
            self.ic_key64.resize(INLINE_CACHE_SLOTS, 0);
            self.ic_key128.resize(INLINE_CACHE_SLOTS, 0);
            self.ic_code.resize(INLINE_CACHE_SLOTS, 0);
        }
        if self.sc_gen.len() < SHORT_CACHE_SLOTS {
            self.sc_gen.resize(SHORT_CACHE_SLOTS, 0);
            self.sc_key.resize(SHORT_CACHE_SLOTS, [0, 0]);
            self.sc_len.resize(SHORT_CACHE_SLOTS, 0);
            self.sc_code.resize(SHORT_CACHE_SLOTS, 0);
        }
        if self.pair_gen.len() < PAIR_SLOTS {
            self.pair_gen.resize(PAIR_SLOTS, 0);
            self.pair_key.resize(PAIR_SLOTS, 0);
            self.pair_val.resize(PAIR_SLOTS, 0);
        }
        if self.cont_gen.len() < CONTENT_SLOTS {
            self.cont_gen.resize(CONTENT_SLOTS, 0);
            self.cont_val.resize(CONTENT_SLOTS, 0);
        }
        self.gen = self.gen.wrapping_add(1);
        if self.gen == 0 {
            self.ic_gen.fill(0);
            self.sc_gen.fill(0);
            self.pair_gen.fill(0);
            self.cont_gen.fill(0);
            self.gen = 1;
        }
    }
}

/// Fast cache-pure separated `tbl` for `u16` narrow blocks (`K = 1`):
/// Loop 1: emits contiguous `widths_u16`, `node_byte`, and Side-1 ranges with ZERO Side-0 scatter!
/// Loop 2: initializes `links1_u16` linearly (LLVM auto-vectorizes!) and links `links0_u16`
///         touching ONLY `links0_u16` (253 KiB) + `node_byte` (65 KiB) in L2!
/// Loop 3: fills `words` (64-bit or 128-bit) sequentially from `node_byte`!
#[allow(clippy::too_many_arguments)]
fn build_separated_k1_u16(
    run_pos: &[u32],
    run_byte: &[u8],
    starts: &[u32; 256],
    n: u32,
    geom: AnchorGeom,
    links0: &mut Vec<[u16; 2]>,
    links1: &mut Vec<[u16; 2]>,
    widths: &mut Vec<u16>,
    node_byte: &mut Vec<u8>,
) -> usize {
    let r = run_byte.len();

    let mut cuts = [u32::MAX; 5];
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
    cuts[..ncuts].sort_unstable();
    cuts[ncuts] = u32::MAX;

    let mut bkt_end = [n; 256];
    bkt_end[..255].copy_from_slice(&starts[1..256]);
    let mut next_t_cut = [u32::MAX; 256];
    // Mark which <= 2 buckets contain ANY anchor interval
    let mut anchor_bkt = [0u8; 256];
    {
        let c_l3 = starts.partition_point(|&s| s <= geom.l3).saturating_sub(1);
        anchor_bkt[c_l3] = 1;
        if geom.orig_outside {
            let c_p = starts
                .partition_point(|&s| s <= geom.orig_ptr)
                .saturating_sub(1);
            anchor_bkt[c_p] = 1;
        }
    }
    for &p in &cuts[..ncuts] {
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        if p > starts[c] && p < bkt_end[c] && p < next_t_cut[c] {
            next_t_cut[c] = p;
        }
    }

    let max_nodes = r + 2 * ncuts + 2;
    widths.clear();
    widths.reserve(max_nodes);
    widths.push(0);
    node_byte.clear();
    node_byte.reserve(max_nodes);
    node_byte.push(0);

    // Record the <= 2 anchor node sets on Side 0 (only needed for the <= 2 anchor_bkt buckets!)
    // For all other 254 buckets, EVERY node in bucket ci goes into f_b[ci]!
    let mut a_f_flags: Vec<u16> = Vec::new(); // node ids in A on Side 0 (only from <= 2 buckets!)
    let mut a_ranges = [(0u32, 0u32); 3];
    let mut na_ranges = 0usize;
    let mut b_ranges = [(0u32, 0u32); 4];
    let mut nb_ranges = 0usize;

    let mut cur_f = *starts;
    let mut cut_idx = 0usize;
    let mut next_u_cut = cuts[0];
    let mut cur_in_a_l = geom.is_anchor(0);

    // Track whether a cut happened in any bucket so we know if we need f_a separation
    let mut emit_meta = |widths: &mut Vec<u16>,
                         node_byte: &mut Vec<u8>,
                         a_f_flags: &mut Vec<u16>,
                         w: u32,
                         c: u8,
                         in_a_f: bool,
                         in_a_l: bool| {
        let id = widths.len() as u32;
        widths.push(w as u16);
        node_byte.push(c);
        if in_a_f {
            a_f_flags.push(id as u16);
        }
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

    // Pass 2a: pure sequential emit of widths + node_byte + Side-1 ranges
    for j in 0..r {
        let u = run_pos[j];
        let u_end = run_pos[j + 1];
        let w = u_end - u;
        let c = run_byte[j];
        let ci = usize::from(c);
        let t = cur_f[ci];
        let t_end = t + w;
        cur_f[ci] = t_end;

        if next_u_cut <= u {
            while next_u_cut <= u {
                cut_idx += 1;
                next_u_cut = cuts[cut_idx];
            }
            cur_in_a_l = geom.is_anchor(u);
        }

        if u_end <= next_u_cut && t_end <= next_t_cut[ci] {
            let in_a_f = anchor_bkt[ci] != 0 && geom.is_anchor(t);
            emit_meta(widths, node_byte, &mut a_f_flags, w, c, in_a_f, cur_in_a_l);
            if t_end == next_t_cut[ci] {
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
        } else {
            let mut offs = [0u32; 10];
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
                emit_meta(
                    widths,
                    node_byte,
                    &mut a_f_flags,
                    w,
                    c,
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
                    emit_meta(
                        widths,
                        node_byte,
                        &mut a_f_flags,
                        sw,
                        c,
                        geom.is_anchor(st),
                        geom.is_anchor(su),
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
            }
        }
    }

    let n_tot = widths.len();

    // Pass 2b: Auto-vectorized sequential Side-1 init (`links1[id] = [id-1, id+1]`)
    links1.clear();
    links1.resize(n_tot, [0, 0]);
    for (id, slot) in links1.iter_mut().enumerate().skip(1) {
        *slot = [(id - 1) as u16, (id + 1) as u16];
    }
    let mut prev1 = 0usize;
    for &(lo, hi) in a_ranges[..na_ranges]
        .iter()
        .chain(b_ranges[..nb_ranges].iter())
    {
        links1[prev1][1] = lo as u16;
        links1[lo as usize][0] = prev1 as u16;
        prev1 = hi as usize;
    }
    links1[prev1][1] = 0;
    links1[0][0] = prev1 as u16;

    // Pass 2c: Pure L2-resident Side-0 bucket linking!
    // Touches ONLY links0 (253 KiB) + node_byte (65 KiB) — ZERO words/links1/widths traffic!
    links0.clear();
    links0.resize(n_tot, [0, 0]);
    let mut f_a = [(0u16, 0u16); 256];
    let mut f_b = [(0u16, 0u16); 256];
    let mut a_idx = 0usize;
    let mut next_a_id = a_f_flags.first().copied().unwrap_or(0);

    for id in 1..n_tot {
        let id16 = id as u16;
        let ci = usize::from(node_byte[id]);
        if id16 == next_a_id {
            a_idx += 1;
            next_a_id = a_f_flags.get(a_idx).copied().unwrap_or(0);
            let list0 = &mut f_a[ci];
            let p0 = list0.1;
            links0[id][0] = p0;
            if p0 == 0 {
                list0.0 = id16;
            } else {
                links0[usize::from(p0)][1] = id16;
            }
            list0.1 = id16;
        } else {
            let list0 = &mut f_b[ci];
            let p0 = list0.1;
            links0[id][0] = p0;
            if p0 == 0 {
                list0.0 = id16;
            } else {
                links0[usize::from(p0)][1] = id16;
            }
            list0.1 = id16;
        }
    }

    let mut prev0 = 0usize;
    for &(head, tail) in f_a.iter().chain(f_b.iter()) {
        if tail == 0 {
            continue;
        }
        links0[prev0][1] = head;
        links0[usize::from(head)][0] = prev0 as u16;
        prev0 = usize::from(tail);
    }
    links0[prev0][1] = 0;
    links0[0][0] = prev0 as u16;

    n_tot - 1
}

/// Register-carried `u16` SoA elimination (`v5e_reg_soa`):
/// Keeps `(x, aw, wx)` and `(y, bw, wy)` in CPU registers across iterations, eliminating
/// ~35-40% of `widths`/`words` loads & stores and all sentinel `links0[0]`/`links1[0]` writes!
fn eliminate_reg_u16_64<const SPIRALS: bool>(
    links0: &mut [[u16; 2]],
    links1: &mut [[u16; 2]],
    widths: &mut [u16],
    words: &mut [u64],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    mut left: u32,
) -> (u64, u64) {
    if left == 0 {
        return (0, 0);
    }
    let mut steps = 0u64;
    let mut spirals = 0u64;

    let mut x = usize::from(links0[0][0]);
    let mut y = usize::from(links1[0][0]);
    let mut aw = u32::from(widths[x]);
    let mut bw = u32::from(widths[y]);
    let mut wx = words[x];
    let mut wy = words[y];

    while left > 0 {
        if SPIRALS && x != y {
            if aw > bw && usize::from(links1[y][0]) == x && aw > 2 * bw {
                let q = (aw - 1) / bw;
                let tail = power64_fast(short_rules, long_rules, wx, q);
                wy = join64_fast(short_rules, long_rules, wy, tail);
                words[y] = wy;
                aw -= q * bw;
                left -= q * bw;
                steps += 1;
                spirals += 1;
                continue;
            }
            if aw < bw && usize::from(links0[x][0]) == y && bw > 2 * aw {
                let q = (bw - 1) / aw;
                let head = power64_fast(short_rules, long_rules, wy, q);
                wx = join64_fast(short_rules, long_rules, head, wx);
                words[x] = wx;
                bw -= q * aw;
                left -= q * aw;
                steps += 1;
                spirals += 1;
                continue;
            }
        }

        steps += 1;
        if x == y {
            left -= aw;
            let nx = usize::from(links0[x][0]);
            let ny = usize::from(links1[x][0]);
            links0[nx][1] = 0;
            links1[ny][1] = 0;
            x = nx;
            y = ny;
            if left > 0 {
                aw = u32::from(widths[x]);
                bw = u32::from(widths[y]);
                wx = words[x];
                wy = words[y];
            }
            continue;
        }

        let joined = join64_fast(short_rules, long_rules, wy, wx);
        if aw < bw {
            left -= aw;
            bw -= aw;
            let px0 = usize::from(links0[x][0]);
            if px0 == y {
                // Fast path: popping x and inserting right after y leaves x at tail!
                wx = joined;
                continue;
            }
            // Pop x from tail of Side 0
            links0[px0][1] = 0;
            // Insert x after y on Side 0
            let ny0 = usize::from(links0[y][1]);
            links0[x] = [y as u16, ny0 as u16];
            links0[y][1] = x as u16;
            links0[ny0][0] = x as u16;
            words[x] = joined;
            widths[x] = aw as u16;
            // Only x advances; y, bw, wy stay hot in registers!
            x = px0;
            aw = u32::from(widths[x]);
            wx = words[x];
        } else if aw > bw {
            left -= bw;
            aw -= bw;
            let py1 = usize::from(links1[y][0]);
            if py1 == x {
                // Fast path: popping y and inserting right after x leaves y at tail!
                wy = joined;
                continue;
            }
            // Pop y from tail of Side 1
            links1[py1][1] = 0;
            // Insert y after x on Side 1
            let nx1 = usize::from(links1[x][1]);
            links1[y] = [x as u16, nx1 as u16];
            links1[x][1] = y as u16;
            links1[nx1][0] = y as u16;
            words[y] = joined;
            widths[y] = bw as u16;
            // Only y advances; x, aw, wx stay hot in registers!
            y = py1;
            bw = u32::from(widths[y]);
            wy = words[y];
        } else {
            // aw == bw: y dies completely, x replaces y on Side 0!
            left -= aw;
            let px0 = usize::from(links0[x][0]);
            let py1 = usize::from(links1[y][0]);
            words[x] = joined;
            widths[x] = aw as u16;
            if px0 == y {
                // [..., py0, y, x, 0] -> pop x, replace y with x -> [..., py0, x, 0]
                let py0 = usize::from(links0[y][0]);
                links0[py0][1] = x as u16;
                links0[x] = [py0 as u16, 0];
                // y popped from Side 1
                links1[py1][1] = 0;
                // x stays tail of Side 0 (with updated wx = joined!), y advances to py1
                wx = joined;
                y = py1;
                if left > 0 {
                    bw = u32::from(widths[y]);
                    wy = words[y];
                }
            } else {
                // Pop x from Side 0 tail
                links0[px0][1] = 0;
                // Replace y in-place with x on Side 0! (Saves 2 writes vs insert_after + cut!)
                let [py0, ny0] = links0[y];
                links0[x] = [py0, ny0];
                links0[usize::from(py0)][1] = x as u16;
                links0[usize::from(ny0)][0] = x as u16;
                // Pop y from Side 1 tail
                links1[py1][1] = 0;
                x = px0;
                y = py1;
                if left > 0 {
                    aw = u32::from(widths[x]);
                    bw = u32::from(widths[y]);
                    wx = words[x];
                    wy = words[y];
                }
            }
        }
    }

    // Flush final live tails back to sentinel 0 (all surviving widths/words are already in memory!)
    links0[0][0] = x as u16;
    links0[x][1] = 0;
    links1[0][0] = y as u16;
    links1[y][1] = 0;

    (steps, spirals)
}

/// Register-carried `u16` SoA elimination with 15-byte inline `u128` handles (`v5f_u128_inline`).
fn eliminate_reg_u16_128<const SPIRALS: bool>(
    links0: &mut [[u16; 2]],
    links1: &mut [[u16; 2]],
    widths: &mut [u16],
    words: &mut [u128],
    long_rules: &mut Vec<[u128; 2]>,
    mut left: u32,
) -> (u64, u64) {
    if left == 0 {
        return (0, 0);
    }
    let mut steps = 0u64;
    let mut spirals = 0u64;

    let mut x = usize::from(links0[0][0]);
    let mut y = usize::from(links1[0][0]);
    let mut aw = u32::from(widths[x]);
    let mut bw = u32::from(widths[y]);
    let mut wx = words[x];
    let mut wy = words[y];

    while left > 0 {
        if SPIRALS && x != y {
            if aw > bw && usize::from(links1[y][0]) == x && aw > 2 * bw {
                let q = (aw - 1) / bw;
                let tail = power128_fast(long_rules, wx, q);
                wy = join128_fast(long_rules, wy, tail);
                words[y] = wy;
                aw -= q * bw;
                left -= q * bw;
                steps += 1;
                spirals += 1;
                continue;
            }
            if aw < bw && usize::from(links0[x][0]) == y && bw > 2 * aw {
                let q = (bw - 1) / aw;
                let head = power128_fast(long_rules, wy, q);
                wx = join128_fast(long_rules, head, wx);
                words[x] = wx;
                bw -= q * aw;
                left -= q * aw;
                steps += 1;
                spirals += 1;
                continue;
            }
        }

        steps += 1;
        if x == y {
            left -= aw;
            let nx = usize::from(links0[x][0]);
            let ny = usize::from(links1[x][0]);
            links0[nx][1] = 0;
            links1[ny][1] = 0;
            x = nx;
            y = ny;
            if left > 0 {
                aw = u32::from(widths[x]);
                bw = u32::from(widths[y]);
                wx = words[x];
                wy = words[y];
            }
            continue;
        }

        let joined = join128_fast(long_rules, wy, wx);
        if aw < bw {
            left -= aw;
            bw -= aw;
            let px0 = usize::from(links0[x][0]);
            if px0 == y {
                wx = joined;
                continue;
            }
            links0[px0][1] = 0;
            let ny0 = usize::from(links0[y][1]);
            links0[x] = [y as u16, ny0 as u16];
            links0[y][1] = x as u16;
            links0[ny0][0] = x as u16;
            words[x] = joined;
            widths[x] = aw as u16;
            x = px0;
            aw = u32::from(widths[x]);
            wx = words[x];
        } else if aw > bw {
            left -= bw;
            aw -= bw;
            let py1 = usize::from(links1[y][0]);
            if py1 == x {
                wy = joined;
                continue;
            }
            links1[py1][1] = 0;
            let nx1 = usize::from(links1[x][1]);
            links1[y] = [x as u16, nx1 as u16];
            links1[x][1] = y as u16;
            links1[nx1][0] = y as u16;
            words[y] = joined;
            widths[y] = bw as u16;
            y = py1;
            bw = u32::from(widths[y]);
            wy = words[y];
        } else {
            left -= aw;
            let px0 = usize::from(links0[x][0]);
            let py1 = usize::from(links1[y][0]);
            words[x] = joined;
            widths[x] = aw as u16;
            if px0 == y {
                let py0 = usize::from(links0[y][0]);
                links0[py0][1] = x as u16;
                links0[x] = [py0 as u16, 0];
                links1[py1][1] = 0;
                wx = joined;
                y = py1;
                if left > 0 {
                    bw = u32::from(widths[y]);
                    wy = words[y];
                }
            } else {
                links0[px0][1] = 0;
                let [py0, ny0] = links0[y];
                links0[x] = [py0, ny0];
                links0[usize::from(py0)][1] = x as u16;
                links0[usize::from(ny0)][0] = x as u16;
                links1[py1][1] = 0;
                x = px0;
                y = py1;
                if left > 0 {
                    aw = u32::from(widths[x]);
                    bw = u32::from(widths[y]);
                    wx = words[x];
                    wy = words[y];
                }
            }
        }
    }

    links0[0][0] = x as u16;
    links0[x][1] = 0;
    links1[0][0] = y as u16;
    links1[y][1] = 0;

    (steps, spirals)
}

/// Zero-allocation in-place bottom assignment: stores `bottom: u32` directly into `links1[id]`
/// as `[lo as u16, (lo >> 16) as u16]`, saving 256 KiB of scratch!
#[inline]
fn assign_bottom_inplace_u16(links1: &mut [[u16; 2]], widths: &[u16], rows: u32) {
    let mut first = usize::from(links1[0][1]);
    let mut last = usize::from(links1[0][0]);
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let next = usize::from(links1[first][1]);
        let prev = usize::from(links1[last][0]);
        let wf = u32::from(widths[first]);
        hi -= u32::from(widths[last]);
        links1[first] = [lo as u16, (lo >> 16) as u16];
        links1[last] = [hi as u16, (hi >> 16) as u16];
        lo += wf;
        if next == last {
            debug_assert_eq!(lo, hi);
            return;
        }
        first = next;
        last = prev;
    }
    if first != 0 {
        links1[first] = [lo as u16, (lo >> 16) as u16];
        lo += u32::from(widths[first]);
    }
    debug_assert_eq!(lo, hi);
}

#[inline(always)]
fn read_bottom_inplace_u16(links1: &[[u16; 2]], id: usize) -> u32 {
    let [a, b] = links1[id];
    u32::from(a) | (u32::from(b) << 16)
}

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

/// Direct-to-spelling expansion for 64-bit handles (ZERO `tmp_word` double-copy on miss!).
fn expand64_direct(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    memo: &[u32],
    spelling: &mut Vec<u8>,
    stack: &mut Vec<u64>,
    rel_memos: &mut Vec<(u32, u32)>,
) {
    let base_start = spelling.len();
    rel_memos.clear();
    stack.clear();
    stack.push(handle);
    while let Some(h) = stack.pop() {
        if (h & TAG_RULE64) == 0 {
            let len = (h >> 56) as usize;
            let buf = h.to_le_bytes();
            spelling.extend_from_slice(&buf[..len]);
        } else {
            let id = (h & ID_MASK64) as usize;
            let len = ((h >> LEN_SHIFT64) & LEN_MASK64) as usize;
            if len <= 15 {
                let r = short_rules[id];
                let b0 = r[0].to_le_bytes();
                let b1 = r[1].to_le_bytes();
                spelling.extend_from_slice(&b0);
                spelling.extend_from_slice(&b1[..len - 8]);
            } else {
                let m = memo[id];
                if m != u32::MAX {
                    let s = m as usize;
                    let cur = spelling.len();
                    spelling.resize(cur + len, 0);
                    spelling.copy_within(s..s + len, cur);
                } else {
                    rel_memos.push((id as u32, (spelling.len() - base_start) as u32));
                    let r = long_rules[id];
                    stack.push(r[1]);
                    stack.push(r[0]);
                }
            }
        }
    }
}

/// Direct-to-spelling expansion for 128-bit handles (ZERO `short_rules`, ZERO `tmp_word`!).
fn expand128_direct(
    handle: u128,
    long_rules: &[[u128; 2]],
    memo: &[u32],
    spelling: &mut Vec<u8>,
    stack: &mut Vec<u128>,
    rel_memos: &mut Vec<(u32, u32)>,
) {
    let base_start = spelling.len();
    rel_memos.clear();
    stack.clear();
    stack.push(handle);
    while let Some(h) = stack.pop() {
        if (h & TAG_RULE128) == 0 {
            let len = (h >> LEN_SHIFT128_INLINE) as usize;
            let buf = h.to_le_bytes();
            spelling.extend_from_slice(&buf[..len]);
        } else {
            let id = (h & ID_MASK128) as usize;
            let len = ((h >> LEN_SHIFT128_RULE) & 0xFFFF_FFFF) as usize;
            let m = memo[id];
            if m != u32::MAX {
                let s = m as usize;
                let cur = spelling.len();
                spelling.resize(cur + len, 0);
                spelling.copy_within(s..s + len, cur);
            } else {
                rel_memos.push((id as u32, (spelling.len() - base_start) as u32));
                let r = long_rules[id];
                stack.push(r[1]);
                stack.push(r[0]);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn intern_v5e(
    handle: u64,
    gen: u32,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    ic_gen: &mut [u32],
    ic_key: &mut [u64],
    ic_code: &mut [u32],
    sc_gen: &mut [u32],
    sc_key: &mut [[u64; 2]],
    sc_len: &mut [u8],
    sc_code: &mut [u32],
    memo: &mut [u32],
    pair_gen: &mut [u32],
    pair_key: &mut [u32],
    pair_val: &mut [u32],
    cont_gen: &mut [u32],
    cont_val: &mut [u32],
    stack: &mut Vec<u64>,
    rel_memos: &mut Vec<(u32, u32)>,
    rep: &mut FlatSpanMap,
) -> u32 {
    if (handle & TAG_RULE64) == 0 {
        let slot = ((handle.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 52) as usize
            & (INLINE_CACHE_SLOTS - 1);
        if ic_gen[slot] == gen && ic_key[slot] == handle {
            return ic_code[slot];
        }
        let len = (handle >> 56) as usize;
        let buf = handle.to_le_bytes();
        let start = rep.spelling.len() as u32;
        rep.spelling.extend_from_slice(&buf[..len]);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        ic_gen[slot] = gen;
        ic_key[slot] = handle;
        ic_code[slot] = c;
        return c;
    }

    let id = (handle & ID_MASK64) as u32;
    let len = ((handle >> LEN_SHIFT64) & LEN_MASK64) as usize;

    if len <= 15 {
        let r = short_rules[id as usize];
        let h = r[0].wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ r[1].rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ (len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let slot = ((h ^ (h >> 30)) as usize) & (SHORT_CACHE_SLOTS - 1);
        if sc_gen[slot] == gen && sc_len[slot] == len as u8 && sc_key[slot] == r {
            return sc_code[slot];
        }
        let start = rep.spelling.len() as u32;
        let b0 = r[0].to_le_bytes();
        let b1 = r[1].to_le_bytes();
        rep.spelling.extend_from_slice(&b0);
        rep.spelling.extend_from_slice(&b1[..len - 8]);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        sc_gen[slot] = gen;
        sc_key[slot] = r;
        sc_len[slot] = len as u8;
        sc_code[slot] = c;
        return c;
    }

    let pslot = ((id.wrapping_mul(0x9e37_79b9) >> 21) as usize) & (PAIR_SLOTS - 1);
    if pair_gen[pslot] == gen && pair_key[pslot] == id {
        return pair_val[pslot];
    }

    let m = memo[id as usize];
    let code = if m != u32::MAX {
        let start = m as usize;
        let bytes = &rep.spelling[start..start + len];
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let found = if cont_gen[cslot] == gen {
            let old = cont_val[cslot] as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32 as usize;
            ol == len && &rep.spelling[os..os + ol] == bytes
        } else {
            false
        };
        if found {
            cont_val[cslot]
        } else {
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(m));
            cont_gen[cslot] = gen;
            cont_val[cslot] = c;
            c
        }
    } else {
        let start = rep.spelling.len();
        expand64_direct(
            handle,
            short_rules,
            long_rules,
            memo,
            &mut rep.spelling,
            stack,
            rel_memos,
        );
        let bytes = &rep.spelling[start..start + len];
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let mut hit: Option<(u32, u32)> = None;
        if cont_gen[cslot] == gen {
            let old = cont_val[cslot] as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32;
            if ol == len && &rep.spelling[os as usize..os as usize + ol] == bytes {
                hit = Some((cont_val[cslot], os));
            }
        }
        let (c, base_start) = if let Some((old_code, old_start)) = hit {
            rep.spelling.truncate(start);
            (old_code, old_start)
        } else {
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | (start as u64));
            cont_gen[cslot] = gen;
            cont_val[cslot] = c;
            (c, start as u32)
        };
        for &(sub_id, rel_off) in rel_memos.iter() {
            memo[sub_id as usize] = base_start + rel_off;
        }
        c
    };

    pair_gen[pslot] = gen;
    pair_key[pslot] = id;
    pair_val[pslot] = code;
    code
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn intern_v5f(
    handle: u128,
    gen: u32,
    long_rules: &[[u128; 2]],
    ic_gen: &mut [u32],
    ic_key: &mut [u128],
    ic_code: &mut [u32],
    memo: &mut [u32],
    pair_gen: &mut [u32],
    pair_key: &mut [u32],
    pair_val: &mut [u32],
    cont_gen: &mut [u32],
    cont_val: &mut [u32],
    stack: &mut Vec<u128>,
    rel_memos: &mut Vec<(u32, u32)>,
    rep: &mut FlatSpanMap,
) -> u32 {
    // 80% of all surviving bands fit directly in u128!
    if (handle & TAG_RULE128) == 0 {
        let lo = handle as u64;
        let hi = (handle >> 64) as u64;
        let h = lo.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ hi.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB);
        let slot = ((h ^ (h >> 30)) as usize) & (INLINE_CACHE_SLOTS - 1);
        if ic_gen[slot] == gen && ic_key[slot] == handle {
            return ic_code[slot];
        }
        let len = (handle >> LEN_SHIFT128_INLINE) as usize;
        let buf = handle.to_le_bytes();
        let start = rep.spelling.len() as u32;
        rep.spelling.extend_from_slice(&buf[..len]);
        let c = rep.spans.len() as u32;
        rep.spans.push(((len as u64) << 32) | u64::from(start));
        ic_gen[slot] = gen;
        ic_key[slot] = handle;
        ic_code[slot] = c;
        return c;
    }

    let id = (handle & ID_MASK128) as u32;
    let len = ((handle >> LEN_SHIFT128_RULE) & 0xFFFF_FFFF) as usize;

    let pslot = ((id.wrapping_mul(0x9e37_79b9) >> 21) as usize) & (PAIR_SLOTS - 1);
    if pair_gen[pslot] == gen && pair_key[pslot] == id {
        return pair_val[pslot];
    }

    let m = memo[id as usize];
    let code = if m != u32::MAX {
        let start = m as usize;
        let bytes = &rep.spelling[start..start + len];
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let found = if cont_gen[cslot] == gen {
            let old = cont_val[cslot] as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32 as usize;
            ol == len && &rep.spelling[os..os + ol] == bytes
        } else {
            false
        };
        if found {
            cont_val[cslot]
        } else {
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(m));
            cont_gen[cslot] = gen;
            cont_val[cslot] = c;
            c
        }
    } else {
        let start = rep.spelling.len();
        expand128_direct(
            handle,
            long_rules,
            memo,
            &mut rep.spelling,
            stack,
            rel_memos,
        );
        let bytes = &rep.spelling[start..start + len];
        let cslot = hash_bytes_long(bytes) & (CONTENT_SLOTS - 1);
        let mut hit: Option<(u32, u32)> = None;
        if cont_gen[cslot] == gen {
            let old = cont_val[cslot] as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32;
            if ol == len && &rep.spelling[os as usize..os as usize + ol] == bytes {
                hit = Some((cont_val[cslot], os));
            }
        }
        let (c, base_start) = if let Some((old_code, old_start)) = hit {
            rep.spelling.truncate(start);
            (old_code, old_start)
        } else {
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | (start as u64));
            cont_gen[cslot] = gen;
            cont_val[cslot] = c;
            (c, start as u32)
        };
        for &(sub_id, rel_off) in rel_memos.iter() {
            memo[sub_id as usize] = base_start + rel_off;
        }
        c
    };

    pair_gen[pslot] = gen;
    pair_key[pslot] = id;
    pair_val[pslot] = code;
    code
}

/// `v5e_reg_soa`: Separated cache-pure `tbl` + Register-carried `u16` SoA elimination +
/// zero-alloc in-place `links1->bottom` + generation-stamped direct-to-spelling `mat`.
pub fn construct_v5e_reg_soa(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5FastScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();
    scratch.ensure_init();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_v5(records, n, orig_ptr, enforce_guard, &mut scratch.base)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some((disc, widest)) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let max_nodes = disc.r + 16;
    if max_nodes > NARROW_LIMIT || widest > u16::MAX as u32 {
        return crate::v5_multisentinel::construct_v5a_soa_k1(
            records,
            n,
            orig_ptr,
            enforce_guard,
            &mut scratch.base,
            rep,
        );
    }

    let t_tbl0 = Instant::now();
    let initial_nodes = build_separated_k1_u16(
        &scratch.base.run_pos,
        &scratch.base.run_byte,
        &disc.starts,
        n as u32,
        geom,
        &mut scratch.base.links0_u16,
        &mut scratch.base.links1_u16,
        &mut scratch.base.widths_u16,
        &mut scratch.node_byte,
    );
    let n_tot = scratch.node_byte.len();
    scratch.base.words.clear();
    scratch.base.words.reserve(n_tot);
    scratch.base.words.push(0);
    for &c in &scratch.node_byte[1..n_tot] {
        scratch.base.words.push(lit64(c));
    }
    scratch.base.short_rules.clear();
    scratch.base.long_rules.clear();
    let t_tbl1 = Instant::now();
    timings.table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    let t_prop0 = Instant::now();
    let b_len = n as u32 - geom.m as u32;
    let (steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_reg_u16_64::<true>(
            &mut scratch.base.links0_u16,
            &mut scratch.base.links1_u16,
            &mut scratch.base.widths_u16,
            &mut scratch.base.words,
            &mut scratch.base.short_rules,
            &mut scratch.base.long_rules,
            b_len,
        )
    } else {
        eliminate_reg_u16_64::<false>(
            &mut scratch.base.links0_u16,
            &mut scratch.base.links1_u16,
            &mut scratch.base.widths_u16,
            &mut scratch.base.words,
            &mut scratch.base.short_rules,
            &mut scratch.base.long_rules,
            b_len,
        )
    };
    let t_elim1 = Instant::now();
    let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

    let rules_count = (scratch.base.short_rules.len() + scratch.base.long_rules.len()) as u64;
    assign_bottom_inplace_u16(
        &mut scratch.base.links1_u16,
        &scratch.base.widths_u16,
        geom.m as u32,
    );

    rep.n = n;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    scratch.base.memo.clear();
    scratch
        .base
        .memo
        .resize(scratch.base.long_rules.len(), u32::MAX);

    let gen = scratch.gen;
    let bits = geom.bits;
    let code_cap = geom.code_cap as u32;
    let mut wide = false;
    let mut surviving_nodes = 0u64;
    let mut k = 0usize;
    let mut id = usize::from(scratch.base.links0_u16[0][1]);
    while id != 0 {
        surviving_nodes += 1;
        let w = usize::from(scratch.base.widths_u16[id]);
        let dst = read_bottom_inplace_u16(&scratch.base.links1_u16, id);
        let handle = scratch.base.words[id];
        let code = intern_v5e(
            handle,
            gen,
            &scratch.base.short_rules,
            &scratch.base.long_rules,
            &mut scratch.ic_gen,
            &mut scratch.ic_key64,
            &mut scratch.ic_code,
            &mut scratch.sc_gen,
            &mut scratch.sc_key,
            &mut scratch.sc_len,
            &mut scratch.sc_code,
            &mut scratch.base.memo,
            &mut scratch.pair_gen,
            &mut scratch.pair_key,
            &mut scratch.pair_val,
            &mut scratch.cont_gen,
            &mut scratch.cont_val,
            &mut scratch.base.stack,
            &mut scratch.base.rel_memos,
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
        id = usize::from(scratch.base.links0_u16[id][1]);
    }
    debug_assert_eq!(k, geom.m);

    let t_prop1 = Instant::now();
    let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
    timings.prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    timings.pad_ns = Instant::now().duration_since(t_pad0).as_nanos() as u64;

    let topo_len_bytes = scratch.base.links0_u16.len() * 4
        + scratch.base.links1_u16.len() * 4
        + scratch.base.widths_u16.len() * 2
        + scratch.base.words.len() * 8
        + scratch.node_byte.len();
    let cache_bytes =
        INLINE_CACHE_SLOTS * 16 + SHORT_CACHE_SLOTS * 25 + PAIR_SLOTS * 12 + CONTENT_SLOTS * 8;
    let peak_scratch_bytes = topo_len_bytes
        + (scratch.base.short_rules.len() + scratch.base.long_rules.len()) * 16
        + scratch.base.memo.len() * 4
        + cache_bytes;
    let peak_cap_bytes = (scratch.base.links0_u16.capacity() + scratch.base.links1_u16.capacity())
        * 4
        + scratch.base.widths_u16.capacity() * 2
        + scratch.base.words.capacity() * 8
        + scratch.node_byte.capacity()
        + (scratch.base.short_rules.capacity() + scratch.base.long_rules.capacity()) * 16
        + scratch.base.memo.capacity() * 4
        + cache_bytes;

    scratch.last_detail = V5Detail {
        initial_nodes: initial_nodes as u64,
        steps,
        spirals,
        rules: rules_count,
        surviving_nodes,
        elim_ns,
        mat_ns,
        peak_scratch_cap_bytes: peak_cap_bytes,
    };

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: steps,
        multi_nodes: rules_count,
        pieces: surviving_nodes,
        levels: spirals,
    })
}

/// `v5f_u128_inline`: 15-byte inline `u128` handles (eliminates `short_rules`, cuts arena
/// rule pushes ~48%) on top of `v5e_reg_soa`!
pub fn construct_v5f_u128_inline(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut V5FastScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();
    scratch.ensure_init();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_v5(records, n, orig_ptr, enforce_guard, &mut scratch.base)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some((disc, widest)) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.base.run_pos.len() * 4 + scratch.base.run_byte.len(),
            declined: true,
            ..Default::default()
        });
    }

    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let max_nodes = disc.r + 16;
    if max_nodes > NARROW_LIMIT || widest > u16::MAX as u32 {
        return crate::v5_multisentinel::construct_v5a_soa_k1(
            records,
            n,
            orig_ptr,
            enforce_guard,
            &mut scratch.base,
            rep,
        );
    }

    let t_tbl0 = Instant::now();
    let initial_nodes = build_separated_k1_u16(
        &scratch.base.run_pos,
        &scratch.base.run_byte,
        &disc.starts,
        n as u32,
        geom,
        &mut scratch.base.links0_u16,
        &mut scratch.base.links1_u16,
        &mut scratch.base.widths_u16,
        &mut scratch.node_byte,
    );
    let n_tot = scratch.node_byte.len();
    scratch.words128.clear();
    scratch.words128.reserve(n_tot);
    scratch.words128.push(0);
    for &c in &scratch.node_byte[1..n_tot] {
        scratch.words128.push(lit128(c));
    }
    scratch.long_rules128.clear();
    let t_tbl1 = Instant::now();
    timings.table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    let t_prop0 = Instant::now();
    let b_len = n as u32 - geom.m as u32;
    let (steps, spirals) = if widest > CERTIFIED_WIDTH {
        eliminate_reg_u16_128::<true>(
            &mut scratch.base.links0_u16,
            &mut scratch.base.links1_u16,
            &mut scratch.base.widths_u16,
            &mut scratch.words128,
            &mut scratch.long_rules128,
            b_len,
        )
    } else {
        eliminate_reg_u16_128::<false>(
            &mut scratch.base.links0_u16,
            &mut scratch.base.links1_u16,
            &mut scratch.base.widths_u16,
            &mut scratch.words128,
            &mut scratch.long_rules128,
            b_len,
        )
    };
    let t_elim1 = Instant::now();
    let elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;

    let rules_count = scratch.long_rules128.len() as u64;
    assign_bottom_inplace_u16(
        &mut scratch.base.links1_u16,
        &scratch.base.widths_u16,
        geom.m as u32,
    );

    rep.n = n;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    scratch.base.memo.clear();
    scratch
        .base
        .memo
        .resize(scratch.long_rules128.len(), u32::MAX);

    let gen = scratch.gen;
    let bits = geom.bits;
    let code_cap = geom.code_cap as u32;
    let mut wide = false;
    let mut surviving_nodes = 0u64;
    let mut k = 0usize;
    let mut id = usize::from(scratch.base.links0_u16[0][1]);
    while id != 0 {
        surviving_nodes += 1;
        let w = usize::from(scratch.base.widths_u16[id]);
        let dst = read_bottom_inplace_u16(&scratch.base.links1_u16, id);
        let handle = scratch.words128[id];
        let code = intern_v5f(
            handle,
            gen,
            &scratch.long_rules128,
            &mut scratch.ic_gen,
            &mut scratch.ic_key128,
            &mut scratch.ic_code,
            &mut scratch.base.memo,
            &mut scratch.pair_gen,
            &mut scratch.pair_key,
            &mut scratch.pair_val,
            &mut scratch.cont_gen,
            &mut scratch.cont_val,
            &mut scratch.stack128,
            &mut scratch.base.rel_memos,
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
        id = usize::from(scratch.base.links0_u16[id][1]);
    }
    debug_assert_eq!(k, geom.m);

    let t_prop1 = Instant::now();
    let mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
    timings.prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    timings.pad_ns = Instant::now().duration_since(t_pad0).as_nanos() as u64;

    let topo_len_bytes = scratch.base.links0_u16.len() * 4
        + scratch.base.links1_u16.len() * 4
        + scratch.base.widths_u16.len() * 2
        + scratch.words128.len() * 16
        + scratch.node_byte.len();
    let cache_bytes = INLINE_CACHE_SLOTS * 24 + PAIR_SLOTS * 12 + CONTENT_SLOTS * 8;
    let peak_scratch_bytes = topo_len_bytes
        + scratch.long_rules128.len() * 32
        + scratch.base.memo.len() * 4
        + cache_bytes;
    let peak_cap_bytes = (scratch.base.links0_u16.capacity() + scratch.base.links1_u16.capacity())
        * 4
        + scratch.base.widths_u16.capacity() * 2
        + scratch.words128.capacity() * 16
        + scratch.node_byte.capacity()
        + scratch.long_rules128.capacity() * 32
        + scratch.base.memo.capacity() * 4
        + cache_bytes;

    scratch.last_detail = V5Detail {
        initial_nodes: initial_nodes as u64,
        steps,
        spirals,
        rules: rules_count,
        surviving_nodes,
        elim_ns,
        mat_ns,
        peak_scratch_cap_bytes: peak_cap_bytes,
    };

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: steps,
        multi_nodes: rules_count,
        pieces: surviving_nodes,
        levels: spirals,
    })
}
