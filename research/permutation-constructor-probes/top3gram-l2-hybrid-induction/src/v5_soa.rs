#![allow(dead_code)]
//! Mechanism 1 (`soa-l2-endpoint-induction`):
//! L2-resident 4-array SoA endpoint induction with register-cached tails,
//! direct equal-width (`aw == bw`) Side-0 replacement, bulk sequential Side-1
//! initialization, and zero-copy direct-to-spelling `u64`-hashed materialisation.
//!
//! `#![forbid(unsafe_code)]`; produces exact `top_3gram_flat_c32_1lane` (`FlatSpanMap`).

use crate::constructors::{
    passes_density_guard, AnchorGeom, ConstructScratch, ConstructStats, FlatSpanMap, PhaseTimings,
    INLINE32,
};
use crate::endpoint_v4b::discover_top_3gram_bnb;
use std::time::Instant;

const NARROW_NODES: usize = 1 << 16;
const CERTIFIED_WIDTH: u32 = 32_768;

const TAG_RULE: u64 = 1u64 << 63;
const ID_BITS: u32 = 28;
const ID_MASK: u64 = (1u64 << ID_BITS) - 1;
const LEN_SHIFT: u32 = 28;
const LEN_MASK: u64 = (1u64 << 35) - 1;
const INLINE_PAYLOAD_MASK: u64 = (1u64 << 56) - 1;

const PAIR_SLOTS: usize = 2048;
const CONTENT_SLOTS: usize = 8192;
const INLINE_CACHE_SLOTS: usize = 4096;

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
    if ((left | right) & TAG_RULE) == 0 {
        let l1 = left >> 56;
        let l2 = right >> 56;
        let sum = l1 + l2;
        if sum <= 7 {
            let p1 = left & INLINE_PAYLOAD_MASK;
            let p2 = right & INLINE_PAYLOAD_MASK;
            return (sum << 56) | p1 | (p2 << (l1 * 8));
        }
    }
    join7_split_slow(short_rules, long_rules, left, right)
}

#[inline(never)]
fn join7_split_slow(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    left: u64,
    right: u64,
) -> u64 {
    let l1 = handle_len(left);
    let l2 = handle_len(right);
    let total = l1 + l2;
    if total <= 15 {
        let v1 = inline_u128(short_rules, left);
        let v2 = inline_u128(short_rules, right);
        let comb = v1 | (v2 << (l1 * 8));
        let id = short_rules.len() as u64;
        short_rules.push([comb as u64, (comb >> 64) as u64]);
        TAG_RULE | (u64::from(total) << LEN_SHIFT) | id
    } else {
        let id = long_rules.len() as u64;
        long_rules.push([left, right]);
        TAG_RULE | (u64::from(total) << LEN_SHIFT) | id
    }
}

#[cold]
#[inline(never)]
fn power7_split(
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    word: u64,
    mut q: u32,
) -> u64 {
    let mut base = word;
    let mut acc = 0u64;
    let mut has_acc = false;
    while q > 0 {
        if (q & 1) != 0 {
            acc = if has_acc {
                join7_split(short_rules, long_rules, acc, base)
            } else {
                has_acc = true;
                base
            };
        }
        q >>= 1;
        if q == 0 {
            return acc;
        }
        base = join7_split(short_rules, long_rules, base, base);
    }
    acc
}

/// Fast 8-byte word hash for `contents` direct-mapped dedup cache.
#[inline(always)]
fn hash_bytes_fast(bytes: &[u8]) -> usize {
    let mut h: u64 =
        0xcbf2_9ce4_8422_2325 ^ (bytes.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let (chunks, rem) = bytes.as_chunks::<8>();
    for &ch in chunks {
        let w = u64::from_le_bytes(ch);
        h = (h ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 32;
    }
    if !rem.is_empty() {
        let mut tail = 0u64;
        for (i, &b) in rem.iter().enumerate() {
            tail |= u64::from(b) << (i * 8);
        }
        h = (h ^ tail).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 32;
    }
    (h ^ (h >> 17)) as usize
}

/// Reusable scratch for Mechanism 1 (`v5a` / `v5b`).
#[derive(Default)]
pub struct V5SoaScratch {
    // 4-array Narrow SoA (each link array is 4 B/node = 256 KiB for 65k nodes -> L2 resident!)
    pub links0: Vec<u32>,
    pub links1: Vec<u32>,
    // Wide fallback links (> 65535 nodes)
    pub links0_w: Vec<[u32; 2]>,
    pub links1_w: Vec<[u32; 2]>,
    // Shared node payload arrays (only touched for active endpoints x, y; never for neighbors!)
    pub width: Vec<u32>,
    pub word: Vec<u64>,
    // Bottom coordinates (reuses links1 in narrow mode, separate only for wide)
    pub bottom_w: Vec<u32>,
    // Split rules & materialisation scratch
    pub short_rules: Vec<[u64; 2]>,
    pub long_rules: Vec<[u64; 2]>,
    pub memo: Vec<u32>,
    pub stack: Vec<u64>,
    pub rel_memos: Vec<(u32, u32)>,
    pub pairs: Vec<u32>,
    pub contents: Vec<u32>,
    pub inline_cache_k: Vec<u64>,
    pub inline_cache_v: Vec<u32>,
    // Sub-phase detail from last block
    pub last_elim_ns: u64,
    pub last_mat_ns: u64,
    pub last_steps: u64,
    pub last_spirals: u64,
    pub last_rules: u64,
    pub last_surviving: u64,
    pub last_peak_cap_bytes: usize,
}

/// Narrow 4-array SoA elimination (`id < 65_536`).
/// Hot topology (`links0`, `links1`) is `256 KiB` each; register tails + direct `aw == bw` replace.
fn eliminate_narrow_soa<const SPIRALS: bool>(
    links0: &mut [u32],
    links1: &mut [u32],
    width: &mut [u32],
    word: &mut [u64],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    mut left: u32,
) -> (u64, u64) {
    #[inline(always)]
    fn prev(links: &[u32], id: u32) -> u32 {
        links[id as usize] & 0xFFFF
    }
    #[inline(always)]
    fn next(links: &[u32], id: u32) -> u32 {
        links[id as usize] >> 16
    }
    #[inline(always)]
    fn set_prev(links: &mut [u32], id: u32, v: u32) {
        let w = &mut links[id as usize];
        *w = (*w & 0xFFFF_0000) | v;
    }
    #[inline(always)]
    fn set_next(links: &mut [u32], id: u32, v: u32) {
        let w = &mut links[id as usize];
        *w = (*w & 0xFFFF) | (v << 16);
    }

    let mut tail0 = prev(links0, 0);
    let mut tail1 = prev(links1, 0);
    let mut steps = 0u64;
    let mut spirals = 0u64;

    while left > 0 {
        let x = tail0;
        let y = tail1;
        let aw = width[x as usize];
        let bw = width[y as usize];

        if SPIRALS && x != y {
            if aw > bw && prev(links1, y) == x && aw > 2 * bw {
                let q = (aw - 1) / bw;
                let tail = power7_split(short_rules, long_rules, word[x as usize], q);
                let w_new = join7_split(short_rules, long_rules, word[y as usize], tail);
                word[y as usize] = w_new;
                width[x as usize] = aw - q * bw;
                left -= q * bw;
                steps += 1;
                spirals += 1;
                continue;
            }
            if aw < bw && prev(links0, x) == y && bw > 2 * aw {
                let q = (bw - 1) / aw;
                let head = power7_split(short_rules, long_rules, word[y as usize], q);
                let w_new = join7_split(short_rules, long_rules, head, word[x as usize]);
                word[x as usize] = w_new;
                width[y as usize] = bw - q * aw;
                left -= q * aw;
                steps += 1;
                spirals += 1;
                continue;
            }
        }

        let w = aw.min(bw);
        left -= w;
        steps += 1;

        if x == y {
            let xp0 = prev(links0, x);
            set_next(links0, xp0, 0);
            tail0 = xp0;
            let yp1 = prev(links1, x);
            set_next(links1, yp1, 0);
            tail1 = yp1;
            continue;
        }

        let w_new = join7_split(short_rules, long_rules, word[y as usize], word[x as usize]);

        if aw < bw {
            // Pop x from tail0 and insert x immediately after y in Side 0.
            let xp0 = prev(links0, x);
            set_next(links0, xp0, 0);
            let yn0 = next(links0, y);
            links0[x as usize] = y | (yn0 << 16);
            set_next(links0, y, x);
            if yn0 != 0 {
                set_prev(links0, yn0, x);
                tail0 = xp0;
            } else {
                // y == xp0 was immediately before x; x returns to tail0.
                tail0 = x;
            }
            word[x as usize] = w_new;
            width[y as usize] = bw - w;
        } else if aw == bw {
            // Direct Side-0 replacement: x takes y's exact slot in Side 0; y leaves Side 1.
            let xp0 = prev(links0, x);
            let yl0 = links0[y as usize];
            let yp0 = yl0 & 0xFFFF;
            if y == xp0 {
                // Adjacent tail: y was immediately before x; x becomes new tail0 after yp0.
                links0[x as usize] = yp0; // next0 = 0
                set_next(links0, yp0, x);
                tail0 = x;
            } else {
                set_next(links0, xp0, 0);
                tail0 = xp0;
                let yn0 = yl0 >> 16;
                links0[x as usize] = yl0;
                set_next(links0, yp0, x);
                set_prev(links0, yn0, x);
            }
            let yp1 = prev(links1, y);
            set_next(links1, yp1, 0);
            tail1 = yp1;
            word[x as usize] = w_new;
        } else {
            // aw > bw: Pop y from tail1 and insert y immediately after x in Side 1.
            let yp1 = prev(links1, y);
            set_next(links1, yp1, 0);
            let xn1 = next(links1, x);
            links1[y as usize] = x | (xn1 << 16);
            set_next(links1, x, y);
            if xn1 != 0 {
                set_prev(links1, xn1, y);
                tail1 = yp1;
            } else {
                tail1 = y;
            }
            word[y as usize] = w_new;
            width[x as usize] = aw - w;
        }
    }

    set_prev(links0, 0, tail0);
    set_prev(links1, 0, tail1);
    (steps, spirals)
}

/// Wide 4-array SoA elimination (`id >= 65_536`).
fn eliminate_wide_soa<const SPIRALS: bool>(
    links0: &mut [[u32; 2]],
    links1: &mut [[u32; 2]],
    width: &mut [u32],
    word: &mut [u64],
    short_rules: &mut Vec<[u64; 2]>,
    long_rules: &mut Vec<[u64; 2]>,
    mut left: u32,
) -> (u64, u64) {
    let mut tail0 = links0[0][0];
    let mut tail1 = links1[0][0];
    let mut steps = 0u64;
    let mut spirals = 0u64;

    while left > 0 {
        let x = tail0;
        let y = tail1;
        let aw = width[x as usize];
        let bw = width[y as usize];

        if SPIRALS && x != y {
            if aw > bw && links1[y as usize][0] == x && aw > 2 * bw {
                let q = (aw - 1) / bw;
                let tail = power7_split(short_rules, long_rules, word[x as usize], q);
                let w_new = join7_split(short_rules, long_rules, word[y as usize], tail);
                word[y as usize] = w_new;
                width[x as usize] = aw - q * bw;
                left -= q * bw;
                steps += 1;
                spirals += 1;
                continue;
            }
            if aw < bw && links0[x as usize][0] == y && bw > 2 * aw {
                let q = (bw - 1) / aw;
                let head = power7_split(short_rules, long_rules, word[y as usize], q);
                let w_new = join7_split(short_rules, long_rules, head, word[x as usize]);
                word[x as usize] = w_new;
                width[y as usize] = bw - q * aw;
                left -= q * aw;
                steps += 1;
                spirals += 1;
                continue;
            }
        }

        let w = aw.min(bw);
        left -= w;
        steps += 1;

        if x == y {
            let xp0 = links0[x as usize][0];
            links0[xp0 as usize][1] = 0;
            tail0 = xp0;
            let yp1 = links1[x as usize][0];
            links1[yp1 as usize][1] = 0;
            tail1 = yp1;
            continue;
        }

        let w_new = join7_split(short_rules, long_rules, word[y as usize], word[x as usize]);

        if aw < bw {
            let xp0 = links0[x as usize][0];
            links0[xp0 as usize][1] = 0;
            let yn0 = links0[y as usize][1];
            links0[x as usize] = [y, yn0];
            links0[y as usize][1] = x;
            if yn0 != 0 {
                links0[yn0 as usize][0] = x;
                tail0 = xp0;
            } else {
                tail0 = x;
            }
            word[x as usize] = w_new;
            width[y as usize] = bw - w;
        } else if aw == bw {
            let xp0 = links0[x as usize][0];
            let [yp0, yn0] = links0[y as usize];
            if y == xp0 {
                links0[x as usize] = [yp0, 0];
                links0[yp0 as usize][1] = x;
                tail0 = x;
            } else {
                links0[xp0 as usize][1] = 0;
                tail0 = xp0;
                links0[x as usize] = [yp0, yn0];
                links0[yp0 as usize][1] = x;
                links0[yn0 as usize][0] = x;
            }
            let yp1 = links1[y as usize][0];
            links1[yp1 as usize][1] = 0;
            tail1 = yp1;
            word[x as usize] = w_new;
        } else {
            let yp1 = links1[y as usize][0];
            links1[yp1 as usize][1] = 0;
            let xn1 = links1[x as usize][1];
            links1[y as usize] = [x, xn1];
            links1[x as usize][1] = y;
            if xn1 != 0 {
                links1[xn1 as usize][0] = y;
                tail1 = yp1;
            } else {
                tail1 = y;
            }
            word[y as usize] = w_new;
            width[x as usize] = aw - w;
        }
    }

    links0[0][0] = tail0;
    links1[0][0] = tail1;
    (steps, spirals)
}

#[inline(always)]
fn assign_bottom_narrow(links1: &mut [u32], width: &[u32], rows: u32) {
    let mut first = links1[0] >> 16;
    let mut last = links1[0] & 0xFFFF;
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let next = links1[first as usize] >> 16;
        let prev = links1[last as usize] & 0xFFFF;
        links1[first as usize] = lo;
        lo += width[first as usize];
        hi -= width[last as usize];
        links1[last as usize] = hi;
        if next == last {
            return;
        }
        first = next;
        last = prev;
    }
    if first != 0 {
        links1[first as usize] = lo;
    }
}

#[inline(always)]
fn assign_bottom_wide(links1: &[[u32; 2]], width: &[u32], bottom: &mut [u32], rows: u32) {
    let mut first = links1[0][1];
    let mut last = links1[0][0];
    let (mut lo, mut hi) = (0u32, rows);
    while first != last {
        let next = links1[first as usize][1];
        let prev = links1[last as usize][0];
        bottom[first as usize] = lo;
        lo += width[first as usize];
        hi -= width[last as usize];
        bottom[last as usize] = hi;
        if next == last {
            return;
        }
        first = next;
        last = prev;
    }
    if first != 0 {
        bottom[first as usize] = lo;
    }
}

/// Direct-to-`rep.spelling` DAG expansion (zero `tmp_word` double-copy!).
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn expand_direct_into_spelling(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    memo: &[u32],
    stack: &mut Vec<u64>,
    rel_memos: &mut Vec<(u32, u32)>,
    spelling: &mut Vec<u8>,
) -> usize {
    let start = spelling.len();
    rel_memos.clear();
    stack.clear();
    stack.push(handle);
    while let Some(h) = stack.pop() {
        if (h & TAG_RULE) == 0 {
            let len = (h >> 56) as usize;
            let buf = h.to_le_bytes();
            spelling.extend_from_slice(&buf[..len]);
        } else {
            let id = (h & ID_MASK) as usize;
            let len = ((h >> LEN_SHIFT) & LEN_MASK) as usize;
            if len <= 15 {
                let r = short_rules[id];
                let mut buf = [0u8; 16];
                buf[0..8].copy_from_slice(&r[0].to_le_bytes());
                buf[8..16].copy_from_slice(&r[1].to_le_bytes());
                spelling.extend_from_slice(&buf[..len]);
            } else {
                let m = memo[id];
                if m != u32::MAX {
                    let s = m as usize;
                    let cur = spelling.len();
                    spelling.reserve(len);
                    spelling.extend_from_within(s..s + len);
                    let _ = cur;
                } else {
                    rel_memos.push((id as u32, (spelling.len() - start) as u32));
                    let r = long_rules[id];
                    stack.push(r[1]);
                    stack.push(r[0]);
                }
            }
        }
    }
    start
}

/// Fast direct-to-spelling interner with 1-instruction `inline_cache` for `len <= 7`
/// and `u64`-chunk content hashing with truncate-on-hit for `len >= 16`.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn intern_v5(
    handle: u64,
    short_rules: &[[u64; 2]],
    long_rules: &[[u64; 2]],
    memo: &mut [u32],
    pairs: &mut [u32],
    contents: &mut [u32],
    inline_cache_k: &mut [u64],
    inline_cache_v: &mut [u32],
    stack: &mut Vec<u64>,
    rel_memos: &mut Vec<(u32, u32)>,
    rep: &mut FlatSpanMap,
) -> u32 {
    if (handle & TAG_RULE) == 0 {
        let islot =
            (handle.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 52) as usize & (INLINE_CACHE_SLOTS - 1);
        if inline_cache_k[islot] == handle {
            return inline_cache_v[islot];
        }
        let len = (handle >> 56) as usize;
        let buf = handle.to_le_bytes();
        let bytes = &buf[..len];
        let cslot = hash_bytes_fast(bytes) & (CONTENT_SLOTS - 1);
        let prev = contents[cslot];
        let c = if prev != 0 {
            let old = (prev - 1) as usize;
            let sp = rep.spans[old];
            let ol = (sp >> 32) as usize;
            let os = sp as u32 as usize;
            if ol == len && &rep.spelling[os..os + ol] == bytes {
                prev - 1
            } else {
                let start = rep.spelling.len() as u32;
                rep.spelling.extend_from_slice(bytes);
                let nc = rep.spans.len() as u32;
                rep.spans.push(((len as u64) << 32) | u64::from(start));
                contents[cslot] = nc + 1;
                nc
            }
        } else {
            let start = rep.spelling.len() as u32;
            rep.spelling.extend_from_slice(bytes);
            let nc = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(start));
            contents[cslot] = nc + 1;
            nc
        };
        inline_cache_k[islot] = handle;
        inline_cache_v[islot] = c;
        return c;
    }

    let id = (handle & ID_MASK) as u32;
    let len = ((handle >> LEN_SHIFT) & LEN_MASK) as usize;
    let pkey = if len <= 15 {
        id + 1
    } else {
        0x8000_0000 | (id + 1)
    };
    let pslot = 2 * ((pkey.wrapping_mul(0x9e37_79b9) >> 21) as usize & (PAIR_SLOTS - 1));
    if pairs[pslot] == pkey {
        return pairs[pslot + 1];
    }

    let code = if len <= 15 {
        let r = short_rules[id as usize];
        let mut buf = [0u8; 16];
        buf[0..8].copy_from_slice(&r[0].to_le_bytes());
        buf[8..16].copy_from_slice(&r[1].to_le_bytes());
        let bytes = &buf[..len];
        let cslot = hash_bytes_fast(bytes) & (CONTENT_SLOTS - 1);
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
            let start = rep.spelling.len() as u32;
            rep.spelling.extend_from_slice(bytes);
            let c = rep.spans.len() as u32;
            rep.spans.push(((len as u64) << 32) | u64::from(start));
            contents[cslot] = c + 1;
            c
        }
    } else {
        let m = memo[id as usize];
        if m != u32::MAX {
            let start = m as usize;
            let bytes = &rep.spelling[start..start + len];
            let cslot = hash_bytes_fast(bytes) & (CONTENT_SLOTS - 1);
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
            let start = expand_direct_into_spelling(
                handle,
                short_rules,
                long_rules,
                memo,
                stack,
                rel_memos,
                &mut rep.spelling,
            );
            let bytes = &rep.spelling[start..start + len];
            let cslot = hash_bytes_fast(bytes) & (CONTENT_SLOTS - 1);
            let prev = contents[cslot];
            let mut hit: Option<(u32, u32)> = None;
            if prev != 0 {
                let old = (prev - 1) as usize;
                let sp = rep.spans[old];
                let ol = (sp >> 32) as usize;
                let os = sp as u32;
                if ol == len && &rep.spelling[os as usize..os as usize + ol] == bytes {
                    hit = Some((prev - 1, os));
                }
            }
            let (c, base_start) = if let Some((old_code, old_start)) = hit {
                rep.spelling.truncate(start);
                (old_code, old_start)
            } else {
                let c = rep.spans.len() as u32;
                rep.spans.push(((len as u64) << 32) | (start as u64));
                contents[cslot] = c + 1;
                (c, start as u32)
            };
            for &(sub_id, rel_off) in rel_memos.iter() {
                memo[sub_id as usize] = base_start + rel_off;
            }
            c
        }
    };

    pairs[pslot] = pkey;
    pairs[pslot + 1] = code;
    code
}

/// Core `v5a_soa_l2_direct7` constructor.
/// `BUCKET_OPT`: when true (`v5b`), reorders non-anchor F-buckets by ascending run-count
/// (fewest-runs buckets at tail, gauge-invariant on B!) to test step/cache reduction.
pub fn construct_v5_soa<const BUCKET_OPT: bool>(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    v5: &mut V5SoaScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();

    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;

    let Some(disc) = disc_opt else {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    };

    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return Ok(ConstructStats {
            timings,
            peak_scratch_bytes: scratch.phase1_bytes_pub(),
            declined: true,
            ..Default::default()
        });
    }

    let t_tbl0 = Instant::now();
    let n32 = n as u32;
    let geom = AnchorGeom::new(disc.l3, disc.r3, orig_ptr);
    let run_pos = &scratch.run_pos;
    let run_byte = &scratch.run_byte;
    let r = run_byte.len();
    let starts = &disc.starts;

    let mut cuts = [u32::MAX; 5];
    let mut ncuts = 0usize;
    let mut push_cut = |x: u32| {
        if x > 0 && x < n32 && !cuts[..ncuts].contains(&x) {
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

    let mut bkt_end = [n32; 256];
    bkt_end[..255].copy_from_slice(&starts[1..256]);
    let mut next_t_cut = [u32::MAX; 256];
    for &p in &cuts[..ncuts] {
        let c = starts.partition_point(|&s| s <= p).saturating_sub(1);
        if p > starts[c] && p < bkt_end[c] && p < next_t_cut[c] {
            next_t_cut[c] = p;
        }
    }

    // Which byte buckets can ever contain an anchor on Side 0? (At most 2 bytes!)
    let mut bkt_has_anchor = [false; 256];
    {
        let c_l3 = starts.partition_point(|&s| s <= geom.l3).saturating_sub(1);
        bkt_has_anchor[c_l3] = true;
        if geom.orig_outside {
            let c_o = starts
                .partition_point(|&s| s <= geom.orig_ptr)
                .saturating_sub(1);
            bkt_has_anchor[c_o] = true;
        }
    }

    let max_nodes = r + 2 * ncuts + 2;
    let is_narrow = max_nodes <= NARROW_NODES;

    v5.width.clear();
    v5.word.clear();
    v5.width.reserve(max_nodes);
    v5.word.reserve(max_nodes);
    v5.width.push(0);
    v5.word.push(0);

    let mut f_a = [(0u32, 0u32); 256];
    let mut f_b = [(0u32, 0u32); 256];
    let mut fb_counts = [0u32; 256];
    let mut a_ranges = [(0u32, 0u32); 3];
    let mut na_ranges = 0usize;
    let mut b_ranges = [(0u32, 0u32); 4];
    let mut nb_ranges = 0usize;

    let mut cur_f = *starts;
    let mut cut_idx = 0usize;
    let mut next_u_cut = cuts[0];
    let mut widest = 0u32;

    if is_narrow {
        v5.links0.clear();
        v5.links0.reserve(max_nodes);
        v5.links0.push(0);

        let links0 = &mut v5.links0;
        let width_v = &mut v5.width;
        let word_v = &mut v5.word;

        let mut emit_narrow = |w: u32, lit: u64, ci: usize, in_a_f: bool, in_a_l: bool| {
            let id = links0.len() as u32;
            if w > widest {
                widest = w;
            }
            let list0 = if in_a_f {
                &mut f_a[ci]
            } else {
                if BUCKET_OPT {
                    fb_counts[ci] += 1;
                }
                &mut f_b[ci]
            };
            let prev0 = list0.1;
            links0.push(prev0); // next0 = 0
            width_v.push(w);
            word_v.push(lit);
            if prev0 == 0 {
                list0.0 = id;
            } else {
                let p = &mut links0[prev0 as usize];
                *p = (*p & 0xFFFF) | (id << 16);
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
                let in_a_f = bkt_has_anchor[ci] && geom.is_anchor(t);
                emit_narrow(w, lit, ci, in_a_f, geom.is_anchor(u));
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
                    let in_a_f = bkt_has_anchor[ci] && geom.is_anchor(t);
                    emit_narrow(w, lit, ci, in_a_f, geom.is_anchor(u));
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
                        emit_narrow(sw, lit, ci, geom.is_anchor(st), geom.is_anchor(su));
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

        let num_nodes = links0.len();
        // Close Side 0 circular list
        let mut prev0 = 0u32;
        for &(head, tail) in &f_a {
            if tail == 0 {
                continue;
            }
            links0[prev0 as usize] = (links0[prev0 as usize] & 0xFFFF) | (head << 16);
            links0[head as usize] = (links0[head as usize] & 0xFFFF_0000) | prev0;
            prev0 = tail;
        }
        // Note: Side 0 and Side 1 must use the SAME complement order!
        // `BUCKET_OPT` is disabled for cross-side reorder unless both sides reorder identically.
        // Keep exact original B order (0..256 on Side 0, b_ranges on Side 1).
        for &(head, tail) in &f_b {
            if tail == 0 {
                continue;
            }
            links0[prev0 as usize] = (links0[prev0 as usize] & 0xFFFF) | (head << 16);
            links0[head as usize] = (links0[head as usize] & 0xFFFF_0000) | prev0;
            prev0 = tail;
        }
        links0[prev0 as usize] &= 0xFFFF;
        links0[0] = (links0[0] & 0xFFFF_0000) | prev0;

        // Bulk sequential initialization of links1 (auto-vectorizable!)
        v5.links1.resize(num_nodes, 0);
        let links1 = &mut v5.links1;
        links1[0] = 0;
        for (i, slot) in links1.iter_mut().enumerate().skip(1) {
            let id = i as u32;
            *slot = (id - 1) | ((id + 1) << 16);
        }
        let mut prev1 = 0u32;
        for &(lo, hi) in a_ranges[..na_ranges]
            .iter()
            .chain(b_ranges[..nb_ranges].iter())
        {
            links1[prev1 as usize] = (links1[prev1 as usize] & 0xFFFF) | (lo << 16);
            links1[lo as usize] = (links1[lo as usize] & 0xFFFF_0000) | prev1;
            prev1 = hi;
        }
        links1[prev1 as usize] &= 0xFFFF;
        links1[0] = (links1[0] & 0xFFFF_0000) | prev1;
    } else {
        v5.links0_w.clear();
        v5.links0_w.reserve(max_nodes);
        v5.links0_w.push([0, 0]);

        let links0 = &mut v5.links0_w;
        let width_v = &mut v5.width;
        let word_v = &mut v5.word;

        let mut emit_wide = |w: u32, lit: u64, ci: usize, in_a_f: bool, in_a_l: bool| {
            let id = links0.len() as u32;
            if w > widest {
                widest = w;
            }
            let list0 = if in_a_f { &mut f_a[ci] } else { &mut f_b[ci] };
            let prev0 = list0.1;
            links0.push([prev0, 0]);
            width_v.push(w);
            word_v.push(lit);
            if prev0 == 0 {
                list0.0 = id;
            } else {
                links0[prev0 as usize][1] = id;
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
                let in_a_f = bkt_has_anchor[ci] && geom.is_anchor(t);
                emit_wide(w, lit, ci, in_a_f, geom.is_anchor(u));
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
                    let in_a_f = bkt_has_anchor[ci] && geom.is_anchor(t);
                    emit_wide(w, lit, ci, in_a_f, geom.is_anchor(u));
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
                        emit_wide(sw, lit, ci, geom.is_anchor(st), geom.is_anchor(su));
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

        let num_nodes = links0.len();
        let mut prev0 = 0u32;
        for &(head, tail) in f_a.iter().chain(f_b.iter()) {
            if tail == 0 {
                continue;
            }
            links0[prev0 as usize][1] = head;
            links0[head as usize][0] = prev0;
            prev0 = tail;
        }
        links0[prev0 as usize][1] = 0;
        links0[0][0] = prev0;

        v5.links1_w.resize(num_nodes, [0, 0]);
        let links1 = &mut v5.links1_w;
        links1[0] = [0, 0];
        for (i, slot) in links1.iter_mut().enumerate().skip(1) {
            let id = i as u32;
            *slot = [id - 1, id + 1];
        }
        let mut prev1 = 0u32;
        for &(lo, hi) in a_ranges[..na_ranges]
            .iter()
            .chain(b_ranges[..nb_ranges].iter())
        {
            links1[prev1 as usize][1] = lo;
            links1[lo as usize][0] = prev1;
            prev1 = hi;
        }
        links1[prev1 as usize][1] = 0;
        links1[0][0] = prev1;
    }

    v5.short_rules.clear();
    v5.long_rules.clear();

    let t_tbl1 = Instant::now();
    timings.table_ns = t_tbl1.duration_since(t_tbl0).as_nanos() as u64;

    // Phase 3a: Eliminate n - m suffix rows
    let t_prop0 = Instant::now();
    let remaining = n32 - geom.m as u32;
    let (steps, spirals) = if is_narrow {
        if widest > CERTIFIED_WIDTH {
            eliminate_narrow_soa::<true>(
                &mut v5.links0,
                &mut v5.links1,
                &mut v5.width,
                &mut v5.word,
                &mut v5.short_rules,
                &mut v5.long_rules,
                remaining,
            )
        } else {
            eliminate_narrow_soa::<false>(
                &mut v5.links0,
                &mut v5.links1,
                &mut v5.width,
                &mut v5.word,
                &mut v5.short_rules,
                &mut v5.long_rules,
                remaining,
            )
        }
    } else if widest > CERTIFIED_WIDTH {
        eliminate_wide_soa::<true>(
            &mut v5.links0_w,
            &mut v5.links1_w,
            &mut v5.width,
            &mut v5.word,
            &mut v5.short_rules,
            &mut v5.long_rules,
            remaining,
        )
    } else {
        eliminate_wide_soa::<false>(
            &mut v5.links0_w,
            &mut v5.links1_w,
            &mut v5.width,
            &mut v5.word,
            &mut v5.short_rules,
            &mut v5.long_rules,
            remaining,
        )
    };
    let t_elim1 = Instant::now();

    if is_narrow {
        assign_bottom_narrow(&mut v5.links1, &v5.width, geom.m as u32);
    } else {
        v5.bottom_w.resize(v5.links1_w.len(), 0);
        assign_bottom_wide(&v5.links1_w, &v5.width, &mut v5.bottom_w, geom.m as u32);
    }

    // Phase 3b: Direct-to-spelling materialisation
    rep.n = n;
    rep.mark = geom.mark;
    rep.bits = geom.bits;
    rep.l3 = geom.l3;
    rep.r3 = geom.r3;
    rep.edges.resize(geom.m, 0);
    rep.extra.clear();
    rep.spans.clear();
    rep.spelling.clear();

    v5.memo.clear();
    v5.memo.resize(v5.long_rules.len(), u32::MAX);

    if v5.pairs.len() < 2 * PAIR_SLOTS {
        v5.pairs.resize(2 * PAIR_SLOTS, 0);
    } else {
        v5.pairs[..2 * PAIR_SLOTS].fill(0);
    }
    if v5.contents.len() < CONTENT_SLOTS {
        v5.contents.resize(CONTENT_SLOTS, 0);
    } else {
        v5.contents[..CONTENT_SLOTS].fill(0);
    }
    if v5.inline_cache_k.len() < INLINE_CACHE_SLOTS {
        v5.inline_cache_k.resize(INLINE_CACHE_SLOTS, 0);
        v5.inline_cache_v.resize(INLINE_CACHE_SLOTS, 0);
    } else {
        v5.inline_cache_k[..INLINE_CACHE_SLOTS].fill(0);
    }

    let bits = geom.bits;
    let code_cap = geom.code_cap as u32;
    let mut wide = false;
    let mut surviving = 0u64;
    let mut k = 0usize;

    let mut id = if is_narrow {
        v5.links0[0] >> 16
    } else {
        v5.links0_w[0][1]
    };

    while id != 0 {
        surviving += 1;
        let w = v5.width[id as usize] as usize;
        let dst = if is_narrow {
            v5.links1[id as usize]
        } else {
            v5.bottom_w[id as usize]
        };
        let handle = v5.word[id as usize];
        let code = intern_v5(
            handle,
            &v5.short_rules,
            &v5.long_rules,
            &mut v5.memo,
            &mut v5.pairs[..2 * PAIR_SLOTS],
            &mut v5.contents[..CONTENT_SLOTS],
            &mut v5.inline_cache_k[..INLINE_CACHE_SLOTS],
            &mut v5.inline_cache_v[..INLINE_CACHE_SLOTS],
            &mut v5.stack,
            &mut v5.rel_memos,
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
            for j in 0..w {
                rep.edges[k + j] = shifted | (dst + j as u32);
            }
        } else {
            for j in 0..w {
                rep.edges[k + j] = dst + j as u32;
                rep.extra[k + j] = code;
            }
        }
        k += w;
        id = if is_narrow {
            v5.links0[id as usize] >> 16
        } else {
            v5.links0_w[id as usize][1]
        };
    }
    debug_assert_eq!(k, geom.m);

    let t_prop1 = Instant::now();
    v5.last_elim_ns = t_elim1.duration_since(t_prop0).as_nanos() as u64;
    v5.last_mat_ns = t_prop1.duration_since(t_elim1).as_nanos() as u64;
    v5.last_steps = steps;
    v5.last_spirals = spirals;
    v5.last_rules = (v5.short_rules.len() + v5.long_rules.len()) as u64;
    v5.last_surviving = surviving;
    timings.prop_ns = t_prop1.duration_since(t_prop0).as_nanos() as u64;

    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    let t_pad1 = Instant::now();
    timings.pad_ns = t_pad1.duration_since(t_pad0).as_nanos() as u64;

    let node_bytes = if is_narrow {
        v5.links0.len() * 4 + v5.links1.len() * 4 + v5.width.len() * 4 + v5.word.len() * 8
    } else {
        v5.links0_w.len() * 8
            + v5.links1_w.len() * 8
            + v5.bottom_w.len() * 4
            + v5.width.len() * 4
            + v5.word.len() * 8
    };
    let tg_bytes: usize = scratch
        .v4b
        .two_grams_packed
        .iter()
        .map(|v| v.len() * 4)
        .sum();
    let p1_bytes = scratch.run_pos.len() * 4 + scratch.run_byte.len() + tg_bytes;
    let p23_bytes = node_bytes
        + (v5.short_rules.len() + v5.long_rules.len()) * 16
        + v5.memo.len() * 4
        + (2 * PAIR_SLOTS + CONTENT_SLOTS) * 4
        + INLINE_CACHE_SLOTS * 12;
    let peak_scratch_bytes = p1_bytes.max(p23_bytes);

    v5.last_peak_cap_bytes = v5.links0.capacity() * 4
        + v5.links1.capacity() * 4
        + v5.links0_w.capacity() * 8
        + v5.links1_w.capacity() * 8
        + v5.width.capacity() * 4
        + v5.word.capacity() * 8
        + (v5.short_rules.capacity() + v5.long_rules.capacity()) * 16
        + v5.memo.capacity() * 4
        + v5.stack.capacity() * 8
        + v5.rel_memos.capacity() * 8
        + v5.pairs.capacity() * 4
        + v5.contents.capacity() * 4
        + v5.inline_cache_k.capacity() * 8
        + v5.inline_cache_v.capacity() * 4;

    Ok(ConstructStats {
        timings,
        peak_scratch_bytes,
        declined: false,
        singleton_steps: steps,
        multi_nodes: v5.last_rules,
        pieces: surviving,
        levels: spirals,
    })
}
