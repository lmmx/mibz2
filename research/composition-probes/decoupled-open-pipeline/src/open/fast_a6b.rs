#![forbid(unsafe_code)]

//! Fast unpacked `u16` Structure-of-Arrays (SoA) `endpoint::induced` (`E2` from
//! `2026-12-02-explore-open-work-anatomy`), band-exact and spelling-exact to `endpoint.rs`
//! whenever `3 * ns + 3 < 65_536` (`100%` of Wikidata Open blocks; falls back cleanly to
//! `endpoint.rs` if `3 * ns + 3 >= 65_536`).
//!
//! Note on memory accounting: in this standalone `#![forbid(unsafe_code)]` probe, the SoA
//! arrays live in dedicated `Vec`s (`~16 B/node`, e.g., `~172 KiB` peak at `LIMIT = 32` where
//! `max ns = 3,587`), reported explicitly in `peak_scratch_bytes()`. In production, these
//! temporary induction arrays are dead before `wire` and overlay inside `edges` (`~1,010 KiB`),
//! adding `0 B` extra per-worker RSS.

use super::{begin_inline, long_slot, long_word, Band, Counts, Strip, INLINE, LONG};

const ID_BITS: u32 = 24;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = INLINE as u32;
const CERTIFIED_WIDTH: u32 = 1 << 19;

#[inline(always)]
fn literal(c: u8) -> u32 {
    (1 << ID_BITS) | (u32::from(c) + 1)
}

#[inline(always)]
fn spelling_hash(entry: &[u8; INLINE], len: u8, bytes: &[u8]) -> u32 {
    let mut h = if len == LONG {
        let n = bytes.len();
        let mut x = (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ u64::from_le_bytes(bytes[..8].try_into().unwrap());
        x ^= u64::from_le_bytes(bytes[n - 8..].try_into().unwrap()).rotate_left(29);
        x ^= u64::from_le_bytes(bytes[n / 2 - 4..n / 2 + 4].try_into().unwrap()).rotate_left(13);
        x
    } else {
        let lo = u64::from_le_bytes(entry[..8].try_into().unwrap());
        let hi = u64::from_le_bytes(entry[8..16].try_into().unwrap());
        lo.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ hi.rotate_left(31) ^ (u64::from(len) << 56)
    };
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    h as u32
}

#[derive(Default)]
pub struct SoaEndpoint {
    prev0: Vec<u16>,
    next0: Vec<u16>,
    prev1: Vec<u16>,
    next1: Vec<u16>,
    width: Vec<u32>,
    word: Vec<u32>,
    bottoms: Vec<u32>,
    cache: Vec<u32>,
    rules: Vec<[u32; 4]>,
    stack: Vec<u32>,
}

impl SoaEndpoint {
    pub fn scratch_bytes(&self) -> usize {
        self.prev0.capacity() * 2
            + self.next0.capacity() * 2
            + self.prev1.capacity() * 2
            + self.next1.capacity() * 2
            + self.width.capacity() * 4
            + self.word.capacity() * 4
            + self.bottoms.capacity() * 4
            + self.cache.capacity() * 4
            + self.rules.capacity() * 16
            + self.stack.capacity() * 4
    }

    pub fn fits(ns: usize) -> bool {
        3 * ns + 3 < u16::MAX as usize
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn induced(
        &mut self,
        strips_packed: &[u32],
        image_order: &[u32],
        ns: usize,
        n: u32,
        m: u32,
        thin: &[u32; 256],
        bands: &mut Vec<Band>,
        spelling: &mut Vec<u8>,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        stats: &mut Counts,
    ) -> [usize; 256] {
        let most = 3 * ns + 3;
        let p2 = most.next_power_of_two();
        let nmask = p2 - 1;
        if self.prev0.len() < p2 {
            self.prev0.resize(p2, 0);
            self.next0.resize(p2, 0);
            self.prev1.resize(p2, 0);
            self.next1.resize(p2, 0);
            self.width.resize(p2, 0);
            self.word.resize(p2, 0);
            self.bottoms.resize(p2, 0);
        }
        let prev0 = &mut self.prev0[..p2];
        let next0 = &mut self.next0[..p2];
        let prev1 = &mut self.prev1[..p2];
        let next1 = &mut self.next1[..p2];
        let widths = &mut self.width[..p2];
        let words = &mut self.word[..p2];
        let mut nodes = 1u32;
        widths[0] = 0;
        words[0] = 0;
        let mut widest = 0u32;
        for i in 0..ns {
            let s = Strip::unpack(&strips_packed[3 * i..3 * i + 3]);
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
            let s = Strip::unpack(&strips_packed[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = nodes as u16;
                nodes += 1;
                let iu = id as usize & nmask;
                widths[iu] = s.from - x;
                words[iu] = 0;
                if o0t == 0 {
                    o0h = id;
                } else {
                    next0[o0t as usize & nmask] = id;
                }
                prev0[iu] = o0t;
                o0t = id;
                if t1t == 0 {
                    t1h = id;
                } else {
                    next1[t1t as usize & nmask] = id;
                }
                prev1[iu] = t1t;
                t1t = id;
            }
            let id = (i + 1) as u16;
            let iu = id as usize & nmask;
            if o0t == 0 {
                o0h = id;
            } else {
                next0[o0t as usize & nmask] = id;
            }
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
            if o0t == 0 {
                o0h = id;
            } else {
                next0[o0t as usize & nmask] = id;
            }
            prev0[iu] = o0t;
            o0t = id;
            if t1t == 0 {
                t1h = id;
            } else {
                next1[t1t as usize & nmask] = id;
            }
            prev1[iu] = t1t;
            t1t = id;
        }
        x = 0;
        for &i in &image_order[..ns] {
            let idx = i as usize;
            let s = Strip::unpack(&strips_packed[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = nodes as u16;
                nodes += 1;
                let iu = id as usize & nmask;
                widths[iu] = s.to - x;
                words[iu] = 0;
                if o1t == 0 {
                    o1h = id;
                } else {
                    next1[o1t as usize & nmask] = id;
                }
                prev1[iu] = o1t;
                o1t = id;
                if t0t == 0 {
                    t0h = id;
                } else {
                    next0[t0t as usize & nmask] = id;
                }
                prev0[iu] = t0t;
                t0t = id;
            }
            let id = (i + 1) as u16;
            let iu = id as usize & nmask;
            if o1t == 0 {
                o1h = id;
            } else {
                next1[o1t as usize & nmask] = id;
            }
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
            if o1t == 0 {
                o1h = id;
            } else {
                next1[o1t as usize & nmask] = id;
            }
            prev1[iu] = o1t;
            o1t = id;
            if t0t == 0 {
                t0h = id;
            } else {
                next0[t0t as usize & nmask] = id;
            }
            prev0[iu] = t0t;
            t0t = id;
        }
        {
            let mut p = 0u16;
            for (h, t) in [(t0h, t0t), (o0h, o0t)] {
                if t == 0 {
                    continue;
                }
                next0[p as usize & nmask] = h;
                prev0[h as usize & nmask] = p;
                p = t;
            }
            next0[p as usize & nmask] = 0;
            prev0[0] = p;
        }
        {
            let mut p = 0u16;
            for (h, t) in [(t1h, t1t), (o1h, o1t)] {
                if t == 0 {
                    continue;
                }
                next1[p as usize & nmask] = h;
                prev1[h as usize & nmask] = p;
                p = t;
            }
            next1[p as usize & nmask] = 0;
            prev1[0] = p;
        }

        self.rules.clear();
        self.rules.reserve(nodes as usize * 2);

        #[inline(always)]
        fn rlen(rules: &[[u32; 4]], w: u32) -> u32 {
            if w <= 256 {
                u32::from(w != 0)
            } else {
                let r = &rules[(w - 257) as usize];
                let tag = r[3];
                if tag >> 28 == 0 {
                    tag >> 24
                } else {
                    r[2]
                }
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
            if left == 0 {
                return right;
            }
            if right == 0 {
                return left;
            }
            let id = rules.len() as u32 + 257;
            let (ll, rl) = (left >> ID_BITS, right >> ID_BITS);
            let (l, r) = (left & ID_MASK, right & ID_MASK);
            let len = if ll < SATURATED && rl < SATURATED {
                ll + rl
            } else {
                rlen(rules, l) + rlen(rules, r)
            };
            let rule = if len < INLINE as u32 {
                let bytes = spayload(rules, l)
                    | (spayload(rules, r) << (8 * ll))
                    | (u128::from(len) << 120);
                [
                    bytes as u32,
                    (bytes >> 32) as u32,
                    (bytes >> 64) as u32,
                    (bytes >> 96) as u32,
                ]
            } else {
                [l, r, len, u32::MAX]
            };
            rules.push(rule);
            (len.min(SATURATED) << ID_BITS) | id
        }
        fn power_r(rules: &mut Vec<[u32; 4]>, word: u32, q: u32) -> u32 {
            let (mut acc, mut base, mut e) = (0, word, q);
            loop {
                if e & 1 == 1 {
                    acc = join_r(rules, acc, base);
                }
                e >>= 1;
                if e == 0 {
                    break acc;
                }
                base = join_r(rules, base, base);
            }
        }

        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        let mut left = n;
        let rules = &mut self.rules;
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
                let px = prev0[xu];
                next0[px as usize & nmask] = 0;
                prev0[0] = px;
                let ny = next0[yu];
                prev0[xu] = y;
                next0[xu] = ny;
                next0[yu] = x;
                prev0[ny as usize & nmask] = x;
                words[xu] = nw;
                if aw == bw {
                    let py0 = prev0[yu];
                    let ny0 = next0[yu];
                    next0[py0 as usize & nmask] = ny0;
                    prev0[ny0 as usize & nmask] = py0;
                    let py1 = prev1[yu];
                    next1[py1 as usize & nmask] = 0;
                    prev1[0] = py1;
                } else {
                    widths[yu] = bw - w;
                }
            } else {
                let py = prev1[yu];
                next1[py as usize & nmask] = 0;
                prev1[0] = py;
                let nx = next1[xu];
                prev1[yu] = x;
                next1[yu] = nx;
                next1[xu] = y;
                prev1[nx as usize & nmask] = y;
                words[yu] = nw;
                widths[xu] = aw - w;
            }
        }

        let bottoms = &mut self.bottoms[..p2];
        {
            let mut first = next1[0];
            let mut last = prev1[0];
            let (mut lo, mut hi) = (0u32, m);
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

        bands.clear();
        spelling.clear();
        begin_inline(1536, inline16, lens);
        if self.cache.len() < 6144 {
            self.cache.resize(6144, 0);
        }
        self.cache[..6144].fill(0);
        let (pairs, contents) = self.cache[..6144].split_at_mut(2048);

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
            cursors[a] = bands.len();
            let end = k + thin[a];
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
                    if pairs[2 * pslot] == key {
                        pairs[2 * pslot + 1]
                    } else {
                        let start = spelling.len();
                        let height = (node_word >> ID_BITS) as usize;
                        let memoized =
                            height >= INLINE && rules[(wid - 257) as usize][3] != u32::MAX;
                        let (entry, len) = if height < INLINE {
                            let mut bytes = spayload(rules, wid).to_le_bytes();
                            bytes[height] = a as u8;
                            (bytes, (height + 1) as u8)
                        } else {
                            let st = spelling.len() as u32;
                            append_r(rules, wid, &mut self.stack, spelling);
                            spelling.push(a as u8);
                            (long_slot(st, spelling.len() as u32), LONG)
                        };
                        let bytes = if len == LONG {
                            &spelling[start..]
                        } else {
                            &entry[..len as usize]
                        };
                        let index = spelling_hash(&entry, len, bytes) as usize & 4095;
                        let old = contents[index] as usize;
                        let same = old != 0
                            && lens[old] == len
                            && if len == LONG {
                                long_word(&inline16[old], spelling) == bytes
                            } else {
                                inline16[old] == entry
                            };
                        let code = if same {
                            if len == LONG {
                                if memoized {
                                    spelling.truncate(start);
                                } else {
                                    spelling.pop();
                                }
                            }
                            old as u32
                        } else {
                            let c = lens.len() as u32;
                            inline16.push(entry);
                            lens.push(len);
                            contents[index] = c;
                            c
                        };
                        pairs[2 * pslot] = key;
                        pairs[2 * pslot + 1] = code;
                        code
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                k += width;
                in_node += width;
                if in_node == node_width {
                    id = next0[iu];
                    in_node = 0;
                }
            }
        }
        stats.bands = bands.len();
        stats.retained = m as usize;
        stats.thick = ns;
        cursors
    }
}
