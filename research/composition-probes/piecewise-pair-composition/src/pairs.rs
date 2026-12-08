#![forbid(unsafe_code)]

//! Pair-code doubling in shipped 4-byte narrow edges. One round rewrites `link | code << bits`
//! so that a row whose word and successor's word are both inline (joined length at most `INLINE`)
//! and whose successor is not an anchor links to `J(J(j))` with a pair code: a new dictionary entry
//! holding the joined word, interned by an open-addressing table keyed on the two codes. A pair
//! that would overflow the code field keeps `J`. The consumer is the unchanged shipped-speed walk.

use crate::open2::{LabelledPerm, INLINE, LONG};
use crate::packed::anchors_of;

const SLOTS: usize = 1 << 15;
const EMPTY: u32 = u32::MAX;

#[derive(Default)]
pub struct PairScratch {
    keys: Vec<u32>,
    vals: Vec<u16>,
    anchor: Vec<u64>,
    /// successor edges gathered ahead of the interning pass (decoupled round)
    gathered: Vec<u32>,
    /// per first code, the two most recent (successor code << 16 | pair code + 1) entries
    recent: Vec<[u32; 2]>,
}

/// One pair-code round from `src` into `dst` (narrow in, narrow out). Returns rows doubled.
pub fn pair_round(src: &LabelledPerm, dst: &mut LabelledPerm, sc: &mut PairScratch) -> usize {
    assert!(!src.wide);
    let m = src.m as usize;
    let bits = src.bits;
    let mask = (1u32 << bits) - 1;
    // shipped lanes admit codes up to (u32::MAX >> 1) >> bits (bit 31 is the anchor tag)
    let max_code = ((u32::MAX >> 1) >> bits) as usize;
    dst.m = src.m;
    dst.mark = src.mark;
    dst.bits = bits;
    dst.wide = false;
    dst.extra.clear();
    dst.inline16.clone_from(&src.inline16);
    dst.lens.clone_from(&src.lens);
    dst.spelling.clone_from(&src.spelling);
    dst.edges.clear();
    dst.edges.reserve(m);
    sc.keys.clear();
    sc.keys.resize(SLOTS, EMPTY);
    sc.vals.resize(SLOTS, 0);
    sc.anchor.clear();
    sc.anchor.resize(m.div_ceil(64), 0);
    for a in anchors_of(src.mark, src.m) {
        sc.anchor[a as usize / 64] |= 1 << (a % 64);
    }
    sc.recent.clear();
    sc.recent.resize(src.lens.len(), [0; 2]);
    let edges = &src.edges[..m];
    let lens = &src.lens;
    let mut doubled = 0usize;
    // phase 1: the independent gather alone, so many loads are in flight
    sc.gathered.clear();
    sc.gathered
        .extend(edges.iter().map(|&e| edges[(e & mask) as usize]));
    // phase 2: every row probes (a non-joinable row probes the sentinel key, pre-inserted with
    // code 0 = keep J), so the only data-dependent branches are the rare insertion and probe miss
    let sentinel = u32::MAX - 1;
    {
        let h = (sentinel.wrapping_mul(0x9E37_79B1) >> (32 - 15)) as usize;
        sc.keys[h] = sentinel;
        sc.vals[h] = 0;
    }
    let mut next_code = dst.lens.len();
    for (&e, &es) in edges.iter().zip(sc.gathered.iter()) {
        let s = e & mask;
        let (c1, c2) = (e >> bits, es >> bits);
        let (l1, l2) = (lens[c1 as usize], lens[c2 as usize]);
        let anchored = (sc.anchor[s as usize / 64] >> (s % 64)) & 1 != 0;
        let ok =
            (l1 != LONG) & (l2 != LONG) & (usize::from(l1) + usize::from(l2) <= INLINE) & !anchored;
        let key = if ok { (c1 << 16) | c2 } else { sentinel };
        let mut h = (key.wrapping_mul(0x9E37_79B1) >> (32 - 15)) as usize;
        let code = loop {
            let k = sc.keys[h];
            if k == key {
                break u32::from(sc.vals[h]);
            }
            if k == EMPTY {
                // insert (cold): code + 1 stored, 0 means keep J
                if next_code > max_code || next_code >= u16::MAX as usize {
                    break 0;
                }
                let mut w = [0u8; INLINE];
                let (a, b) = (usize::from(l1), usize::from(l2));
                w[..a].copy_from_slice(&src.inline16[c1 as usize][..a]);
                w[a..a + b].copy_from_slice(&src.inline16[c2 as usize][..b]);
                dst.inline16.push(w);
                dst.lens.push(l1 + l2);
                next_code += 1;
                sc.keys[h] = key;
                sc.vals[h] = next_code as u16;
                break next_code as u32;
            }
            h = (h + 1) & (SLOTS - 1);
        };
        let take = code != 0;
        let paired = (es & mask) | (code.wrapping_sub(1) << bits);
        dst.edges.push(if take { paired } else { e });
        doubled += usize::from(take);
    }
    doubled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open1::{walk_perm, LanesArena};

    fn lcg(s: &mut u64) -> u64 {
        *s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *s >> 33
    }

    #[test]
    fn pair_rounds_exact_on_random_narrow_cycles() {
        let mut seed = 5u64;
        for &m in &[1u32, 2, 3, 7, 256, 300, 1000, 5000, 40000] {
            let mut order: Vec<u32> = (0..m).collect();
            for i in (1..order.len()).rev() {
                let j = (lcg(&mut seed) as usize) % (i + 1);
                order.swap(i, j);
            }
            let words = 1 + (lcg(&mut seed) % 300) as usize;
            let bits = 32 - (m.max(2) - 1).leading_zeros();
            let mut inline16 = Vec::new();
            let mut lens = Vec::new();
            let mut spelling = Vec::new();
            for _ in 0..words {
                let len = 1 + (lcg(&mut seed) % 20) as usize;
                let w: Vec<u8> = (0..len).map(|_| lcg(&mut seed) as u8).collect();
                if len <= 15 {
                    let mut s = [0u8; INLINE];
                    s[..len].copy_from_slice(&w);
                    inline16.push(s);
                    lens.push(len as u8);
                } else {
                    let s0 = spelling.len() as u32;
                    spelling.extend_from_slice(&w);
                    inline16.push(crate::open2::long_slot(s0, spelling.len() as u32));
                    lens.push(LONG);
                }
            }
            let mut edges = vec![0u32; m as usize];
            for (i, &u) in order.iter().enumerate() {
                let c = (lcg(&mut seed) % words as u64) as u32;
                edges[u as usize] = order[(i + 1) % m as usize] | (c << bits);
            }
            let p = LabelledPerm {
                m,
                mark: order[0],
                bits,
                wide: false,
                edges,
                extra: Vec::new(),
                inline16,
                lens,
                spelling,
            };
            let mut n = 0usize;
            let mut u = p.mark as usize;
            for _ in 0..m {
                let (nx, c) = p.next_and_code(u);
                n += crate::open2::word_slice(c as usize, &p.inline16, &p.lens, &p.spelling).len();
                u = nx as usize;
            }
            let mut want = Vec::new();
            p.emit_reference(n, &mut want);
            let mut sc = PairScratch::default();
            let mut arena = LanesArena::default();
            let mut out = Vec::new();
            let mut cur = p.clone();
            for r in 0..3 {
                let mut nx = LabelledPerm::default();
                pair_round(&cur, &mut nx, &mut sc);
                nx.emit_reference(n, &mut out);
                assert_eq!(out, want, "m={m} round {r} reference");
                let mut w = nx.clone();
                walk_perm(&mut w, n, &mut arena, &mut out);
                assert_eq!(out, want, "m={m} round {r} walk");
                cur = nx;
            }
            let mut ss = SlotScratch::default();
            let mut cur = p.clone();
            for r in 0..3 {
                let mut nx = LabelledPerm::default();
                pair_round_slots(&cur, &mut nx, &mut ss);
                let mut w = nx.clone();
                walk_perm(&mut w, n, &mut arena, &mut out);
                assert_eq!(out, want, "m={m} slot round {r} walk");
                cur = nx;
            }
        }
    }
}

/// Successor slots per first code in the branch-free round
pub const WAYS: usize = 8;

#[derive(Default)]
pub struct SlotScratch {
    slots: Vec<[u32; WAYS]>,
    fill: Vec<u8>,
    anchor: Vec<u64>,
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn intern(
    slots: &mut [u32; WAYS],
    fill: &mut u8,
    c2: u32,
    w1: &[u8],
    w2: &[u8],
    dst: &mut LabelledPerm,
    max_code: usize,
) -> u32 {
    let code = dst.lens.len();
    if usize::from(*fill) == WAYS || code > max_code || code >= 0xFFFF {
        return 0;
    }
    let mut w = [0u8; INLINE];
    w[..w1.len()].copy_from_slice(w1);
    w[w1.len()..w1.len() + w2.len()].copy_from_slice(w2);
    dst.inline16.push(w);
    dst.lens.push((w1.len() + w2.len()) as u8);
    slots[usize::from(*fill)] = (c2 << 16) | (code as u32 + 1);
    *fill += 1;
    code as u32 + 1
}

/// Branch-free pair round: each first code keeps up to `WAYS` successor pairs in a slot row
/// searched by conditional moves; new pairs are interned on a cold path, and a first code whose
/// slots are full keeps `J` for further successors. Exact for any input.
pub fn pair_round_slots(src: &LabelledPerm, dst: &mut LabelledPerm, sc: &mut SlotScratch) -> usize {
    assert!(!src.wide);
    let m = src.m as usize;
    let bits = src.bits;
    let mask = (1u32 << bits) - 1;
    let max_code = ((u32::MAX >> 1) >> bits) as usize;
    dst.m = src.m;
    dst.mark = src.mark;
    dst.bits = bits;
    dst.wide = false;
    dst.extra.clear();
    dst.inline16.clone_from(&src.inline16);
    dst.lens.clone_from(&src.lens);
    dst.spelling.clone_from(&src.spelling);
    dst.edges.clear();
    dst.edges.reserve(m);
    let words = src.lens.len();
    sc.slots.clear();
    sc.slots.resize(words, [0; WAYS]);
    sc.fill.clear();
    sc.fill.resize(words, 0);
    sc.anchor.clear();
    sc.anchor.resize(m.div_ceil(64), 0);
    for a in anchors_of(src.mark, src.m) {
        sc.anchor[a as usize / 64] |= 1 << (a % 64);
    }
    let edges = &src.edges[..m];
    let lens = &src.lens[..words];
    let inline = &src.inline16[..words];
    let mut doubled = 0usize;
    for &e in edges {
        let s = e & mask;
        let es = edges[s as usize];
        let (c1, c2) = ((e >> bits) as usize, es >> bits);
        let (l1, l2) = (lens[c1], lens[c2 as usize]);
        let anchored = (sc.anchor[s as usize / 64] >> (s % 64)) & 1 != 0;
        let ok =
            (l1 != LONG) & (l2 != LONG) & (usize::from(l1) + usize::from(l2) <= INLINE) & !anchored;
        let row = &sc.slots[c1];
        let mut code = 0u32;
        for &x in row {
            code |= if x >> 16 == c2 { x & 0xFFFF } else { 0 };
        }
        if ok & (code == 0) & (usize::from(sc.fill[c1]) < WAYS) {
            code = intern(
                &mut sc.slots[c1],
                &mut sc.fill[c1],
                c2,
                &inline[c1][..usize::from(l1)],
                &inline[c2 as usize][..usize::from(l2)],
                dst,
                max_code,
            );
        }
        let take = ok & (code != 0);
        let paired = (es & mask) | (code.wrapping_sub(1) << bits);
        dst.edges.push(if take { paired } else { e });
        doubled += usize::from(take);
    }
    doubled
}
