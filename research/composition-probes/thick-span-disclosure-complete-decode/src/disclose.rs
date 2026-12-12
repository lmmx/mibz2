#![forbid(unsafe_code)]
#![allow(dead_code)]

//! Thick-span disclosure (`7f0f274b` / `aa2eacc9`) integrated with the complete BWT decode.
//!
//! Provides three exact `#![forbid(unsafe_code)]` implementations:
//! 1. `TS-Ref`: faithful port of `aa2eacc9`'s `disclose::Builder` (dense 4-level hierarchical
//!    bitmap + `id[n]` with full per-block clear, comparison width sort, `2R + 2*joins`
//!    predecessor queries, 2-pass `table()` sort).
//! 2. `TS-Linked`: structurally improved linked thick-span disclosure eliminating both
//!    `table()` sorts (via O(1) doubly-linked F/L band lists) and all inner-loop `prev()`
//!    queries (`2R + 2*joins -> 2R` queries), plus O(R) bucket width sort, sparse-dirty
//!    bitmap reset, and fused inline16 rule packing.
//! 3. `TS-BTree`: same linked F/L lists + `2R` queries + O(R) width sort, using a compact
//!    L2-resident `BTreeMap<u32, u32>` predecessor directory over live/historical starts
//!    to separate memory-footprint effects from predecessor-search cost.
//!
//! Also provides an exact unexpanded-interface SLP audit (`SlpAudit`) and direct `LIMIT = 0`
//! SLP evaluators (`eval_slp_dfs` and `eval_slp_memo`).

use crate::open_kernel::{begin_inline, long_slot, Band, First, Kernel, Strip, INLINE, LONG};
use mibz2::Kernels;
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscloseError {
    InternalCycle,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct DiscloseStats {
    pub strips: usize,
    pub retained: usize,
    pub bands: usize,
    pub empty_bands: usize,
    pub joins: usize,
    pub binary_products: usize,
    pub splits: usize,
    pub trim_splits: usize,
    pub unit_joins: usize,
    pub single_join_strips: usize,
    pub feedback_joins: usize,
    pub feedback_strips: usize,
    pub max_joins_strip: usize,
    pub prev_calls: usize,
    pub bitmap_probes: usize,
}

/// Detailed structural audit of the unexpanded SLP + response-band interface.
#[derive(Default, Clone, Copy, Debug)]
pub struct InterfaceAudit {
    pub strips: usize,
    pub retained: usize,
    pub bands: usize,
    pub empty_bands: usize,
    pub nonempty_bands: usize,
    pub joins: usize,
    pub binary_rules: usize,
    pub live_binary_rules: usize,
    pub shared_binary_rules: usize,
    pub distinct_band_bytes: u64,
    pub total_expanded_thick_bytes: u64,
    pub total_output_bytes: u64,
    pub band_dfs_rule_visits: u64,
    pub output_dfs_rule_visits: u64,
    pub inline_bands: usize,
    pub long_bands: usize,
    pub inline_band_bytes: u64,
    pub long_band_bytes: u64,
}

impl InterfaceAudit {
    pub fn add_assign(&mut self, o: InterfaceAudit) {
        self.strips += o.strips;
        self.retained += o.retained;
        self.bands += o.bands;
        self.empty_bands += o.empty_bands;
        self.nonempty_bands += o.nonempty_bands;
        self.joins += o.joins;
        self.binary_rules += o.binary_rules;
        self.live_binary_rules += o.live_binary_rules;
        self.shared_binary_rules += o.shared_binary_rules;
        self.distinct_band_bytes += o.distinct_band_bytes;
        self.total_expanded_thick_bytes += o.total_expanded_thick_bytes;
        self.total_output_bytes += o.total_output_bytes;
        self.band_dfs_rule_visits += o.band_dfs_rule_visits;
        self.output_dfs_rule_visits += o.output_dfs_rule_visits;
        self.inline_bands += o.inline_bands;
        self.long_bands += o.long_bands;
        self.inline_band_bytes += o.inline_band_bytes;
        self.long_band_bytes += o.long_band_bytes;
    }
}

/// Faithful `aa2eacc9` 4-level 64-ary hierarchical monotone bitmap + dense `id[n]` array.
#[derive(Default)]
pub struct DenseDirectory {
    id: Vec<u32>,
    levels: Vec<Vec<u64>>,
    dirty_l0: Vec<u32>,
    n: usize,
    untracked_dirty: bool,
}

impl DenseDirectory {
    pub fn ensure_size(&mut self, n: usize) {
        if n <= self.n && !self.levels.is_empty() {
            return;
        }
        self.id.resize(n, u32::MAX);
        self.levels.clear();
        let mut k = n.div_ceil(64).max(1);
        loop {
            self.levels.push(vec![0u64; k]);
            if k == 1 {
                break;
            }
            k = k.div_ceil(64);
        }
        self.dirty_l0.clear();
        self.n = n;
        self.untracked_dirty = false;
    }

    /// Full O(n) reset (faithful to `aa2eacc9`'s per-block construction).
    pub fn reset_full(&mut self, n: usize) {
        self.ensure_size(n);
        self.id[..n].fill(u32::MAX);
        for lvl in &mut self.levels {
            lvl.fill(0);
        }
        self.dirty_l0.clear();
        self.untracked_dirty = false;
    }

    /// Sparse O(touched) reset: clears only bitmap words touched in the previous block.
    /// `id[x]` is only read when bit `x` is set in `levels[0]`, and `add` always writes
    /// `id[x]` before setting bit `x`, so `id` never requires zeroing.
    pub fn reset_sparse(&mut self, n: usize) {
        if self.untracked_dirty {
            self.reset_full(n);
            return;
        }
        self.ensure_size(n);
        for &w0 in &self.dirty_l0 {
            let mut idx = w0 as usize;
            self.levels[0][idx] = 0;
            for h in 1..self.levels.len() {
                idx >>= 6;
                self.levels[h][idx] = 0;
            }
        }
        self.dirty_l0.clear();
    }

    #[inline(always)]
    pub fn add_tracked(&mut self, mut x: usize, val: u32) {
        self.id[x] = val;
        let w0 = x >> 6;
        let old0 = self.levels[0][w0];
        if old0 == 0 {
            self.dirty_l0.push(w0 as u32);
        }
        self.levels[0][w0] = old0 | (1u64 << (x & 63));
        if old0 != 0 {
            return;
        }
        x = w0;
        for h in 1..self.levels.len() {
            let w = x >> 6;
            let old = self.levels[h][w];
            self.levels[h][w] = old | (1u64 << (x & 63));
            if old != 0 {
                break;
            }
            x = w;
        }
    }

    #[inline(always)]
    pub fn add_untracked(&mut self, mut x: usize, val: u32) {
        self.untracked_dirty = true;
        self.id[x] = val;
        for lvl in &mut self.levels {
            let w = x >> 6;
            let old = lvl[w];
            lvl[w] = old | (1u64 << (x & 63));
            if old != 0 {
                break;
            }
            x = w;
        }
    }

    #[inline(always)]
    pub fn set_id(&mut self, x: usize, val: u32) {
        self.id[x] = val;
    }

    #[inline(always)]
    pub fn prev(&self, mut x: usize, stats: &mut DiscloseStats) -> u32 {
        stats.prev_calls += 1;
        let mut h = 0usize;
        loop {
            stats.bitmap_probes += 1;
            let v = self.levels[h][x >> 6] & (u64::MAX >> (63 - (x & 63)));
            if v != 0 {
                x = (x & !63) + 63 - v.leading_zeros() as usize;
                break;
            }
            x = (x >> 6) - 1;
            h += 1;
        }
        while h > 0 {
            h -= 1;
            stats.bitmap_probes += 1;
            let v = self.levels[h][x];
            x = (x << 6) + 63 - v.leading_zeros() as usize;
        }
        self.id[x]
    }

    #[inline(always)]
    pub fn prev_fast(&self, mut x: usize) -> u32 {
        let mut h = 0usize;
        loop {
            let v = self.levels[h][x >> 6] & (u64::MAX >> (63 - (x & 63)));
            if v != 0 {
                x = (x & !63) + 63 - v.leading_zeros() as usize;
                break;
            }
            x = (x >> 6) - 1;
            h += 1;
        }
        while h > 0 {
            h -= 1;
            let v = self.levels[h][x];
            x = (x << 6) + 63 - v.leading_zeros() as usize;
        }
        self.id[x]
    }

    pub fn allocated_bytes(&self) -> usize {
        self.id.capacity() * 4
            + self.levels.iter().map(|v| v.capacity() * 8).sum::<usize>()
            + self.dirty_l0.capacity() * 4
    }
}

/// Compact L2-resident B-tree predecessor directory over live/historical starts.
#[derive(Default)]
pub struct BTreeDirectory {
    map: BTreeMap<u32, u32>,
}

impl BTreeDirectory {
    pub fn reset(&mut self) {
        self.map.clear();
    }
    #[inline(always)]
    pub fn add(&mut self, x: u32, val: u32) {
        self.map.insert(x, val);
    }
    #[inline(always)]
    pub fn set_id(&mut self, x: u32, val: u32) {
        if let Some(slot) = self.map.get_mut(&x) {
            *slot = val;
        }
    }
    #[inline(always)]
    pub fn prev(&self, x: u32) -> u32 {
        *self.map.range(..=x).next_back().expect("prev in btree").1
    }
    pub fn approx_bytes(&self) -> usize {
        // BTreeMap node overhead ~2x key+val bytes
        self.map.len() * 16
    }
}

/// Plain binary SLP book matching `aa2eacc9` (`0` = empty, `1..=256` = byte, `>=257` = binary rule).
#[derive(Default)]
pub struct BinaryBook {
    pub rules: Vec<(u32, u32)>,
}

impl BinaryBook {
    pub fn clear(&mut self) {
        self.rules.clear();
    }
    #[inline(always)]
    pub fn pair(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let id = 257 + self.rules.len() as u32;
        self.rules.push((x, y));
        id
    }
    #[inline(always)]
    pub fn join3(&mut self, left: u32, c: u8, right: u32) -> u32 {
        let p = self.pair(left, u32::from(c) + 1);
        self.pair(p, right)
    }
    pub fn spell_into(&self, word: u32, stack: &mut Vec<u32>, out: &mut Vec<u8>) {
        if word == 0 {
            return;
        }
        stack.clear();
        stack.push(word);
        while let Some(id) = stack.pop() {
            if id <= 256 {
                out.push((id - 1) as u8);
            } else {
                let (a, b) = self.rules[(id - 257) as usize];
                stack.push(b);
                stack.push(a);
            }
        }
    }
    /// Expand one SLP root into `out` by direct unexpanded stack DFS (zero intermediate buffer).
    pub fn eval_dfs(
        &self,
        root: u32,
        final_byte: u8,
        n: usize,
        stack: &mut Vec<u32>,
        out: &mut Vec<u8>,
    ) {
        out.clear();
        out.reserve(n);
        if root != 0 {
            stack.clear();
            stack.push(root);
            while let Some(id) = stack.pop() {
                if id <= 256 {
                    out.push((id - 1) as u8);
                } else {
                    let (a, b) = self.rules[(id - 257) as usize];
                    stack.push(b);
                    stack.push(a);
                }
            }
        }
        out.push(final_byte);
    }

    /// Expand one SLP root into `out` while memoizing each nonterminal's first emitted slice
    /// `(start, len)` and replaying shared nonterminals via `extend_from_within`.
    pub fn eval_memo(
        &self,
        root: u32,
        final_byte: u8,
        n: usize,
        memo: &mut Vec<(u32, u32)>,
        stack: &mut Vec<u32>,
        out: &mut Vec<u8>,
    ) {
        out.clear();
        out.reserve(n);
        let nr = self.rules.len();
        memo.clear();
        memo.resize(nr, (u32::MAX, 0));
        if root != 0 {
            // Stack entries: high bit 0 = enter node id; high bit 1 = finish rule idx
            const FINISH_BIT: u32 = 1 << 31;
            stack.clear();
            stack.push(root);
            while let Some(tok) = stack.pop() {
                if (tok & FINISH_BIT) != 0 {
                    let idx = (tok & !FINISH_BIT) as usize;
                    let start = memo[idx].0;
                    memo[idx].1 = out.len() as u32 - start;
                } else if tok <= 256 {
                    out.push((tok - 1) as u8);
                } else {
                    let idx = (tok - 257) as usize;
                    let (start, len) = memo[idx];
                    if len != 0 {
                        let s = start as usize;
                        out.extend_from_within(s..s + len as usize);
                    } else {
                        memo[idx].0 = out.len() as u32;
                        let (a, b) = self.rules[idx];
                        stack.push(FINISH_BIT | idx as u32);
                        stack.push(b);
                        stack.push(a);
                    }
                }
            }
        }
        out.push(final_byte);
    }

    pub fn allocated_bytes(&self) -> usize {
        self.rules.capacity() * 8
    }
}

/// Inline16-packed SLP arena matching `endpoint.rs`'s `Elim::join` + `Dictionary` cache so
/// `TS-Linked` and `TS-BTree` get identical short-word packing and deduplication to `Open`.
const ID_BITS: u32 = 22;
const ID_MASK: u32 = (1 << ID_BITS) - 1;
const SATURATED: u32 = u32::MAX >> ID_BITS;

#[derive(Default)]
pub struct InlineRuleArena {
    rules: Vec<[u32; 4]>,
    stack: Vec<u32>,
    pairs: Vec<u32>,
    contents: Vec<u32>,
}

impl InlineRuleArena {
    pub fn clear(&mut self) {
        self.rules.clear();
    }

    #[inline(always)]
    fn literal(byte: u8) -> u32 {
        (1 << ID_BITS) | (u32::from(byte) + 1)
    }

    #[inline(always)]
    fn rule_len(&self, id: u32) -> u32 {
        if id <= 256 {
            u32::from(id != 0)
        } else {
            let r = self.rules[(id - 257) as usize];
            if r[3] >> 28 == 0 {
                r[3] >> 24
            } else {
                r[2]
            }
        }
    }

    #[inline(always)]
    fn short_payload(&self, id: u32) -> u128 {
        if id <= 256 {
            return u128::from(id - 1);
        }
        let r = self.rules[(id - 257) as usize];
        u128::from(r[0])
            | (u128::from(r[1]) << 32)
            | (u128::from(r[2]) << 64)
            | (u128::from(r[3] & 0x00ff_ffff) << 96)
    }

    #[inline(always)]
    pub fn join(&mut self, left: u32, right: u32) -> u32 {
        if left == 0 {
            return right;
        }
        if right == 0 {
            return left;
        }
        let id = 257 + self.rules.len() as u32;
        let (left_len, right_len) = (left >> ID_BITS, right >> ID_BITS);
        let (left_id, right_id) = (left & ID_MASK, right & ID_MASK);
        let len = if left_len < SATURATED && right_len < SATURATED {
            left_len + right_len
        } else {
            self.rule_len(left_id) + self.rule_len(right_id)
        };
        let rule = if len < INLINE as u32 {
            let bytes = self.short_payload(left_id)
                | (self.short_payload(right_id) << (8 * left_len))
                | (u128::from(len) << 120);
            [
                bytes as u32,
                (bytes >> 32) as u32,
                (bytes >> 64) as u32,
                (bytes >> 96) as u32,
            ]
        } else {
            [left_id, right_id, len, u32::MAX]
        };
        self.rules.push(rule);
        (len.min(SATURATED) << ID_BITS) | id
    }

    #[inline(always)]
    pub fn join3(&mut self, left: u32, byte: u8, right: u32) -> u32 {
        let mid = self.join(left, Self::literal(byte));
        self.join(mid, right)
    }

    fn append(&mut self, word: u32, dest: &mut Vec<u8>) {
        self.stack.clear();
        self.stack.push(word);
        while let Some(id) = self.stack.pop() {
            if id <= 256 {
                dest.push((id - 1) as u8);
            } else {
                let idx = (id - 257) as usize;
                let tag = self.rules[idx][3];
                if tag >> 28 == 0 {
                    let bytes = self.short_payload(id).to_le_bytes();
                    dest.extend_from_slice(&bytes[..(tag >> 24) as usize]);
                    continue;
                }
                if tag == u32::MAX {
                    self.rules[idx][3] = 0x8000_0000 | dest.len() as u32;
                    let left = self.rules[idx][0];
                    let right = self.rules[idx][1];
                    self.stack.push(right);
                    self.stack.push(left);
                } else {
                    let start = (tag & 0x7fff_ffff) as usize;
                    let len = self.rules[idx][2] as usize;
                    dest.extend_from_within(start..start + len);
                }
            }
        }
    }

    pub fn prepare_dict(&mut self, n: usize) {
        if n >= 65_536 {
            self.pairs.resize(2 * 1024, 0);
            self.pairs.fill(0);
            self.contents.resize(4096, 0);
            self.contents.fill(0);
        } else {
            self.pairs.clear();
            self.contents.clear();
        }
    }

    #[inline(always)]
    pub fn code(
        &mut self,
        handle: u32,
        byte: u8,
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        spelling: &mut Vec<u8>,
    ) -> u32 {
        if handle == 0 {
            return u32::from(byte);
        }
        let id = handle & ID_MASK;
        let key = (id << 8) | u32::from(byte);
        let slot = 2 * (key.wrapping_mul(0x9e37_79b9) >> 22) as usize;
        if !self.pairs.is_empty() && self.pairs[slot] == key {
            return self.pairs[slot + 1];
        }

        let start = spelling.len();
        let height = (handle >> ID_BITS) as usize;
        let memoized = height >= INLINE && self.rules[(id - 257) as usize][3] != u32::MAX;
        let (entry, len) = if height < INLINE {
            let mut bytes = self.short_payload(id).to_le_bytes();
            bytes[height] = byte;
            (bytes, (height + 1) as u8)
        } else {
            let s0 = spelling.len() as u32;
            self.append(id, spelling);
            spelling.push(byte);
            (long_slot(s0, spelling.len() as u32), LONG)
        };
        if self.contents.is_empty() {
            let c = inline16.len() as u32;
            inline16.push(entry);
            lens.push(len);
            return c;
        }
        let bytes = if len == LONG {
            &spelling[start..]
        } else {
            &entry[..len as usize]
        };
        let index = spelling_hash(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && lens[old] == len
            && if len == LONG {
                let s = u32::from_le_bytes(inline16[old][..4].try_into().unwrap()) as usize;
                let e = u32::from_le_bytes(inline16[old][4..8].try_into().unwrap()) as usize;
                &spelling[s..e] == bytes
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
            let c = inline16.len() as u32;
            inline16.push(entry);
            lens.push(len);
            self.contents[index] = c;
            c
        };
        if !self.pairs.is_empty() {
            self.pairs[slot] = key;
            self.pairs[slot + 1] = code;
        }
        code
    }

    pub fn allocated_bytes(&self) -> usize {
        self.rules.capacity() * 16
            + self.stack.capacity() * 4
            + self.pairs.capacity() * 4
            + self.contents.capacity() * 4
    }
}

fn spelling_hash(entry: &[u8; INLINE], len: u8, bytes: &[u8]) -> u64 {
    const K: u64 = 0x9e37_79b9_7f4a_7c15;
    if len != LONG {
        let lo = u64::from_le_bytes(entry[..8].try_into().unwrap());
        let hi = u64::from_le_bytes(entry[8..16].try_into().unwrap());
        let h = (lo ^ (hi.rotate_left(17)) ^ (u64::from(len) << 56)).wrapping_mul(K);
        return h ^ (h >> 32);
    }
    let mut h = (bytes.len() as u64).wrapping_mul(K);
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        let w = u64::from_le_bytes(c.try_into().unwrap());
        h = (h ^ w).wrapping_mul(K);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = [0u8; 8];
        tail[..rem.len()].copy_from_slice(rem);
        h = (h ^ u64::from_le_bytes(tail)).wrapping_mul(K);
    }
    h ^ (h >> 32)
}

/// O(R) stable bucket sort of thick strips by decreasing width (`w <= 512` direct buckets,
/// `w > 512` stable-sorted descending). Produces the exact same order as `stable_sort`
/// descending by width while retaining original L-order on ties.
pub fn sort_strips_widest_first_bucket(
    strips_raw: &[u32],
    ns: usize,
    out: &mut Vec<Strip>,
    counts: &mut [u32; 514],
    overflow: &mut Vec<Strip>,
) {
    const MAX_B: usize = 512;
    counts.fill(0);
    overflow.clear();
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        if (s.width as usize) <= MAX_B {
            counts[s.width as usize] += 1;
        } else {
            overflow.push(s);
        }
    }
    overflow.sort_by(|a, b| b.width.cmp(&a.width));
    out.resize(
        ns,
        Strip {
            from: 0,
            to: 0,
            width: 0,
            byte: 0,
        },
    );
    let mut pos = overflow.len();
    out[..pos].copy_from_slice(overflow);
    let mut offsets = [0usize; MAX_B + 1];
    for w in (1..=MAX_B).rev() {
        offsets[w] = pos;
        pos += counts[w] as usize;
    }
    debug_assert_eq!(pos, ns);
    for i in 0..ns {
        let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
        if (s.width as usize) <= MAX_B {
            let idx = offsets[s.width as usize];
            out[idx] = s;
            offsets[s.width as usize] = idx + 1;
        }
    }
}

/// Faithful `TS-Ref` vertex.
#[derive(Clone, Copy, Default)]
struct RefVertex {
    l: u32,
    f: u32,
    w: u32,
    word: u32,
}

/// Linked `TS-Linked` / `TS-BTree` vertex (doubly-linked in both L-order and F-order).
#[derive(Clone, Copy, Default)]
struct LinkedVertex {
    l: u32,
    f: u32,
    w: u32,
    word: u32,
    prev_l: u32,
    next_l: u32,
    prev_f: u32,
    next_f: u32,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct A6bSubStage {
    pub sort_ns: u64,
    pub reset_ns: u64,
    pub loop_ns: u64,
    pub table_sort_ns: u64,
    pub emit_ns: u64,
}

impl A6bSubStage {
    pub fn add_assign(&mut self, o: A6bSubStage) {
        self.sort_ns += o.sort_ns;
        self.reset_ns += o.reset_ns;
        self.loop_ns += o.loop_ns;
        self.table_sort_ns += o.table_sort_ns;
        self.emit_ns += o.emit_ns;
    }
}

/// Reusable scratch state for `TS-Ref` and `TS-Fast`.
#[derive(Default)]
pub struct TsRefState {
    pub dir_l: DenseDirectory,
    pub dir_f: DenseDirectory,
    strips: Vec<Strip>,
    overflow: Vec<Strip>,
    verts: Vec<RefVertex>,
    live_bands: Vec<RefVertex>,
    radix_tmp: Vec<RefVertex>,
    rule_memo: Vec<(u32, u32)>,
    pub book: BinaryBook,
    stack: Vec<u32>,
    pub word_buf: Vec<u8>,
    pub last_sub: A6bSubStage,
}

impl TsRefState {
    pub fn allocated_bytes(&self) -> usize {
        self.dir_l.allocated_bytes()
            + self.dir_f.allocated_bytes()
            + self.strips.capacity() * std::mem::size_of::<Strip>()
            + self.overflow.capacity() * std::mem::size_of::<Strip>()
            + self.verts.capacity() * std::mem::size_of::<RefVertex>()
            + self.live_bands.capacity() * std::mem::size_of::<RefVertex>()
            + self.radix_tmp.capacity() * std::mem::size_of::<RefVertex>()
            + self.rule_memo.capacity() * 8
            + self.book.allocated_bytes()
            + self.stack.capacity() * 4
    }

    /// Run faithful `aa2eacc9` thick-span disclosure (widest-first by `sort_by`, full clear,
    /// inner-loop `prev()`, 2-pass `table()` sort) and populate `kernel`'s `bands`, `spelling`,
    /// `inline16`, `lens`, returning `(cursors, stats)`.
    pub fn run_into_kernel(
        &mut self,
        kernel: &mut Kernel,
        f: &First,
        ns: usize,
        n: u32,
        count_probes: bool,
    ) -> Result<([usize; 256], DiscloseStats), DiscloseError> {
        let mut st = DiscloseStats {
            strips: ns,
            retained: f.m as usize,
            ..DiscloseStats::default()
        };
        let t_sort = Instant::now();
        // 1. Unpack & stable-sort thick strips by decreasing width
        self.strips.clear();
        self.strips.reserve(ns);
        for i in 0..ns {
            self.strips
                .push(Strip::unpack(&kernel.edges[3 * i..3 * i + 3]));
        }
        self.strips.sort_by(|a, b| b.width.cmp(&a.width));
        let sort_ns = t_sort.elapsed().as_nanos() as u64;

        let t_reset = Instant::now();
        // 2. Full O(n) reset of both dense directories
        self.dir_l.reset_full(n as usize);
        self.dir_f.reset_full(n as usize);
        self.verts.clear();
        self.book.clear();
        self.verts.push(RefVertex {
            l: 0,
            f: 0,
            w: n,
            word: 0,
        });
        self.dir_l.add_untracked(0, 0);
        self.dir_f.add_untracked(0, 0);
        let reset_ns = t_reset.elapsed().as_nanos() as u64;

        let t_loop = Instant::now();
        // 3. Disclose each strip widest-first
        for si in 0..self.strips.len() {
            let a = self.strips[si];
            let (l, ff, w, byte) = (a.from, a.to, a.width, a.byte);
            let before = st.joins;
            let mut seen_fb = false;

            // trim(1, f+w)
            {
                let x = ff + w;
                let j = if count_probes {
                    self.dir_f.prev((x - 1) as usize, &mut st)
                } else {
                    self.dir_f.prev_fast((x - 1) as usize)
                };
                let z = self.verts[j as usize];
                let k = (z.f + z.w) - x;
                if k > 0 {
                    let h = z.w - k;
                    self.verts[j as usize].w = h;
                    let nv = RefVertex {
                        l: z.l + h,
                        f: z.f + h,
                        w: k,
                        word: z.word,
                    };
                    let nj = self.verts.len() as u32;
                    self.verts.push(nv);
                    self.dir_l.add_untracked(nv.l as usize, nj);
                    self.dir_f.add_untracked(nv.f as usize, nj);
                    st.splits += 1;
                    st.trim_splits += 1;
                }
            }
            // trim(0, l+w)
            {
                let x = l + w;
                let j = if count_probes {
                    self.dir_l.prev((x - 1) as usize, &mut st)
                } else {
                    self.dir_l.prev_fast((x - 1) as usize)
                };
                let z = self.verts[j as usize];
                let k = (z.l + z.w) - x;
                if k > 0 {
                    let h = z.w - k;
                    self.verts[j as usize].w = h;
                    let nv = RefVertex {
                        l: z.l + h,
                        f: z.f + h,
                        w: k,
                        word: z.word,
                    };
                    let nj = self.verts.len() as u32;
                    self.verts.push(nv);
                    self.dir_l.add_untracked(nv.l as usize, nj);
                    self.dir_f.add_untracked(nv.f as usize, nj);
                    st.splits += 1;
                    st.trim_splits += 1;
                }
            }

            let mut k = w;
            while k > 0 {
                let mut i = if count_probes {
                    self.dir_f.prev((ff + k - 1) as usize, &mut st)
                } else {
                    self.dir_f.prev_fast((ff + k - 1) as usize)
                };
                let mut j = if count_probes {
                    self.dir_l.prev((l + k - 1) as usize, &mut st)
                } else {
                    self.dir_l.prev_fast((l + k - 1) as usize)
                };
                if i == j {
                    return Err(DiscloseError::InternalCycle);
                }
                let vx = self.verts[i as usize];
                let vy = self.verts[j as usize];
                let t = vx.w.min(vy.w).min(k);
                st.joins += 1;
                if t == 1 {
                    st.unit_joins += 1;
                }
                if t < vx.w {
                    let h = vx.w - t;
                    self.verts[i as usize].w = h;
                    let nv = RefVertex {
                        l: vx.l + h,
                        f: vx.f + h,
                        w: t,
                        word: vx.word,
                    };
                    let ni = self.verts.len() as u32;
                    self.verts.push(nv);
                    self.dir_l.add_untracked(nv.l as usize, ni);
                    self.dir_f.add_untracked(nv.f as usize, ni);
                    i = ni;
                    st.splits += 1;
                }
                if t < vy.w {
                    let h = vy.w - t;
                    self.verts[j as usize].w = h;
                    let nv = RefVertex {
                        l: vy.l + h,
                        f: vy.f + h,
                        w: t,
                        word: vy.word,
                    };
                    let nj = self.verts.len() as u32;
                    self.verts.push(nv);
                    self.dir_l.add_untracked(nv.l as usize, nj);
                    self.dir_f.add_untracked(nv.f as usize, nj);
                    j = nj;
                    st.splits += 1;
                }
                let z = self.verts[i as usize];
                let qf = self.verts[j as usize].f;
                let ql = self.verts[j as usize].l;
                let qw = self.verts[j as usize].word;

                let end_l = z.l + t;
                let end_f = qf + t;
                let left_fb = z.l < l + k - t && end_l > l.max(z.l);
                let right_fb = qf < ff + k - t && end_f > ff.max(qf);
                if left_fb || right_fb {
                    seen_fb = true;
                    st.feedback_joins += 1;
                }

                self.dir_f.set_id(z.f as usize, u32::MAX);
                self.dir_l.set_id(ql as usize, u32::MAX);
                self.verts[j as usize].l = z.l;
                self.dir_l.set_id(z.l as usize, j);
                self.verts[j as usize].word = self.book.join3(z.word, byte, qw);
                self.verts[i as usize].w = 0;
                k -= t;
            }
            let cost = st.joins - before;
            if cost == 1 {
                st.single_join_strips += 1;
            }
            if seen_fb {
                st.feedback_strips += 1;
            }
            st.max_joins_strip = st.max_joins_strip.max(cost);
        }
        st.binary_products = self.book.rules.len();
        let loop_ns = t_loop.elapsed().as_nanos() as u64;

        let t_tsort = Instant::now();
        // 4. Faithful 2-pass `table()` sort (sort by L to compact L-rank, then sort by F to emit F-ordered bands)
        self.live_bands.clear();
        for &v in &self.verts {
            if v.w > 0 {
                self.live_bands.push(v);
                if v.word == 0 {
                    st.empty_bands += 1;
                }
            }
        }
        st.bands = self.live_bands.len();
        self.live_bands.sort_unstable_by_key(|v| v.l);
        let mut l_rank = 0u32;
        for b in &mut self.live_bands {
            b.l = l_rank;
            l_rank += b.w;
        }
        assert_eq!(l_rank, f.m);
        self.live_bands.sort_unstable_by_key(|v| v.f);
        let table_sort_ns = t_tsort.elapsed().as_nanos() as u64;

        let t_emit = Instant::now();
        // 5. Emit Open's `bands`, `cursors`, `spelling`, `inline16`, `lens`
        kernel.bands.clear();
        kernel.spelling.clear();
        if n >= 65_536 {
            kernel.spelling.reserve_exact(48 * 1024);
        }
        begin_inline(
            if n >= 65_536 { 1536 } else { 0 },
            &mut kernel.inline16,
            &mut kernel.lens,
        );
        let mut cursors = [0usize; 256];
        let mut bi = 0usize;
        let mut in_band = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = kernel.bands.len();
            let end = k + f.thin[a];
            while k < end {
                let bv = self.live_bands[bi];
                let width = (end - k).min(bv.w - in_band);
                let dst = bv.l + in_band;
                let code = if bv.word == 0 {
                    a as u32
                } else {
                    self.word_buf.clear();
                    self.book
                        .spell_into(bv.word, &mut self.stack, &mut self.word_buf);
                    self.word_buf.push(a as u8);
                    let wlen = self.word_buf.len();
                    let code = kernel.inline16.len() as u32;
                    if wlen <= INLINE {
                        let mut slot = [0u8; INLINE];
                        slot[..wlen].copy_from_slice(&self.word_buf);
                        kernel.inline16.push(slot);
                        kernel.lens.push(wlen as u8);
                    } else {
                        let s0 = kernel.spelling.len() as u32;
                        kernel.spelling.extend_from_slice(&self.word_buf);
                        kernel
                            .inline16
                            .push(long_slot(s0, kernel.spelling.len() as u32));
                        kernel.lens.push(LONG);
                    }
                    code
                };
                kernel.bands.push(Band::new(k + width, dst, code));
                in_band += width;
                k += width;
                if in_band == bv.w {
                    bi += 1;
                    in_band = 0;
                }
            }
        }
        assert_eq!(bi, self.live_bands.len());
        let emit_ns = t_emit.elapsed().as_nanos() as u64;
        self.last_sub = A6bSubStage {
            sort_ns,
            reset_ns,
            loop_ns,
            table_sort_ns,
            emit_ns,
        };
        Ok((cursors, st))
    }

    /// Rescue arm `TS-Fast`: combines the fastest sub-stage from every variant without
    /// linked-list neighbor pointer chasing:
    /// - O(R) bucket width sort (`sort_strips_widest_first_bucket`)
    /// - Sparse-dirty dense bitmap reset (`reset_sparse`)
    /// - Compact 16-byte `RefVertex` + 8-byte `BinaryBook` (zero linked-list mutations)
    /// - `trim` hands `(i, j)` directly into join 1 (eliminating `2R` redundant first-join
    ///   `prev()` calls; only multi-join continuations call `prev()`)
    /// - 2-pass 10-bit radix sort for `table()` (eliminating O(B log B) comparison sort)
    /// - Memoized `BinaryBook` expansion into `Open`'s `spelling`/`inline16`/`lens`.
    pub fn run_fast_into_kernel(
        &mut self,
        kernel: &mut Kernel,
        f: &First,
        ns: usize,
        n: u32,
    ) -> Result<([usize; 256], DiscloseStats), DiscloseError> {
        let mut st = DiscloseStats {
            strips: ns,
            retained: f.m as usize,
            ..DiscloseStats::default()
        };
        let t_sort = Instant::now();
        let mut bcounts = [0u32; 514];
        sort_strips_widest_first_bucket(
            &kernel.edges,
            ns,
            &mut self.strips,
            &mut bcounts,
            &mut self.overflow,
        );
        let sort_ns = t_sort.elapsed().as_nanos() as u64;

        let t_reset = Instant::now();
        self.dir_l.reset_sparse(n as usize);
        self.dir_f.reset_sparse(n as usize);
        self.verts.clear();
        self.book.clear();
        self.verts.push(RefVertex {
            l: 0,
            f: 0,
            w: n,
            word: 0,
        });
        self.dir_l.add_tracked(0, 0);
        self.dir_f.add_tracked(0, 0);
        let reset_ns = t_reset.elapsed().as_nanos() as u64;

        let t_loop = Instant::now();
        for si in 0..ns {
            let a = self.strips[si];
            let (l, ff, w, byte) = (a.from, a.to, a.width, a.byte);

            let mut i = self.dir_f.prev_fast((ff + w - 1) as usize);
            {
                let z = self.verts[i as usize];
                let rem = (z.f + z.w) - (ff + w);
                if rem > 0 {
                    let h = z.w - rem;
                    self.verts[i as usize].w = h;
                    let nv = RefVertex {
                        l: z.l + h,
                        f: z.f + h,
                        w: rem,
                        word: z.word,
                    };
                    let nj = self.verts.len() as u32;
                    self.verts.push(nv);
                    self.dir_l.add_tracked(nv.l as usize, nj);
                    self.dir_f.add_tracked(nv.f as usize, nj);
                    st.splits += 1;
                }
            }
            let mut j = self.dir_l.prev_fast((l + w - 1) as usize);
            {
                let z = self.verts[j as usize];
                let rem = (z.l + z.w) - (l + w);
                if rem > 0 {
                    let h = z.w - rem;
                    self.verts[j as usize].w = h;
                    let nv = RefVertex {
                        l: z.l + h,
                        f: z.f + h,
                        w: rem,
                        word: z.word,
                    };
                    let nj = self.verts.len() as u32;
                    self.verts.push(nv);
                    self.dir_l.add_tracked(nv.l as usize, nj);
                    self.dir_f.add_tracked(nv.f as usize, nj);
                    if j == i {
                        i = nj;
                    }
                    st.splits += 1;
                }
            }

            let mut k = w;
            let mut first_iter = true;
            while k > 0 {
                if !first_iter {
                    i = self.dir_f.prev_fast((ff + k - 1) as usize);
                    j = self.dir_l.prev_fast((l + k - 1) as usize);
                }
                first_iter = false;
                if i == j {
                    return Err(DiscloseError::InternalCycle);
                }
                let vx = self.verts[i as usize];
                let vy = self.verts[j as usize];
                let t = vx.w.min(vy.w).min(k);
                st.joins += 1;
                if t < vx.w {
                    let h = vx.w - t;
                    self.verts[i as usize].w = h;
                    let nv = RefVertex {
                        l: vx.l + h,
                        f: vx.f + h,
                        w: t,
                        word: vx.word,
                    };
                    let ni = self.verts.len() as u32;
                    self.verts.push(nv);
                    self.dir_l.add_tracked(nv.l as usize, ni);
                    self.dir_f.add_tracked(nv.f as usize, ni);
                    i = ni;
                    st.splits += 1;
                }
                if t < vy.w {
                    let h = vy.w - t;
                    self.verts[j as usize].w = h;
                    let nv = RefVertex {
                        l: vy.l + h,
                        f: vy.f + h,
                        w: t,
                        word: vy.word,
                    };
                    let nj = self.verts.len() as u32;
                    self.verts.push(nv);
                    self.dir_l.add_tracked(nv.l as usize, nj);
                    self.dir_f.add_tracked(nv.f as usize, nj);
                    j = nj;
                    st.splits += 1;
                }
                let z = self.verts[i as usize];
                let qw = self.verts[j as usize].word;
                self.verts[j as usize].l = z.l;
                self.dir_l.set_id(z.l as usize, j);
                self.verts[j as usize].word = self.book.join3(z.word, byte, qw);
                self.verts[i as usize].w = 0;
                k -= t;
            }
        }
        st.binary_products = self.book.rules.len();
        let loop_ns = t_loop.elapsed().as_nanos() as u64;

        let t_tsort = Instant::now();
        self.live_bands.clear();
        for &v in &self.verts {
            if v.w > 0 {
                self.live_bands.push(v);
            }
        }
        st.bands = self.live_bands.len();
        // 2-pass 10-bit radix sort by `l` (coordinates < 2^20)
        radix_sort_ref_by(&mut self.live_bands, &mut self.radix_tmp, |v| v.l);
        let mut l_rank = 0u32;
        for b in &mut self.live_bands {
            b.l = l_rank;
            l_rank += b.w;
        }
        assert_eq!(l_rank, f.m);
        // 2-pass 10-bit radix sort by `f`
        radix_sort_ref_by(&mut self.live_bands, &mut self.radix_tmp, |v| v.f);
        let table_sort_ns = t_tsort.elapsed().as_nanos() as u64;

        let t_emit = Instant::now();
        kernel.bands.clear();
        kernel.spelling.clear();
        if n >= 65_536 {
            kernel.spelling.reserve_exact(48 * 1024);
        }
        begin_inline(
            if n >= 65_536 { 1536 } else { 0 },
            &mut kernel.inline16,
            &mut kernel.lens,
        );
        // Memoize expanded long rules in `kernel.spelling` to avoid redundant DFS
        let nr = self.book.rules.len();
        self.rule_memo.clear();
        self.rule_memo.resize(nr, (u32::MAX, 0));
        let mut cursors = [0usize; 256];
        let mut bi = 0usize;
        let mut in_band = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = kernel.bands.len();
            let end = k + f.thin[a];
            while k < end {
                let bv = self.live_bands[bi];
                let width = (end - k).min(bv.w - in_band);
                let dst = bv.l + in_band;
                let code = if bv.word == 0 {
                    a as u32
                } else {
                    let s0 = kernel.spelling.len();
                    spell_memo_into(
                        &self.book,
                        bv.word,
                        &mut self.rule_memo,
                        &mut self.stack,
                        &mut kernel.spelling,
                    );
                    kernel.spelling.push(a as u8);
                    let s1 = kernel.spelling.len();
                    let wlen = s1 - s0;
                    let code = kernel.inline16.len() as u32;
                    if wlen <= INLINE {
                        let mut slot = [0u8; INLINE];
                        slot[..wlen].copy_from_slice(&kernel.spelling[s0..s1]);
                        kernel.inline16.push(slot);
                        kernel.lens.push(wlen as u8);
                        if bv.word <= 256 {
                            kernel.spelling.truncate(s0);
                        }
                    } else {
                        kernel.inline16.push(long_slot(s0 as u32, s1 as u32));
                        kernel.lens.push(LONG);
                    }
                    code
                };
                kernel.bands.push(Band::new(k + width, dst, code));
                in_band += width;
                k += width;
                if in_band == bv.w {
                    bi += 1;
                    in_band = 0;
                }
            }
        }
        assert_eq!(bi, self.live_bands.len());
        let emit_ns = t_emit.elapsed().as_nanos() as u64;
        self.last_sub = A6bSubStage {
            sort_ns,
            reset_ns,
            loop_ns,
            table_sort_ns,
            emit_ns,
        };
        Ok((cursors, st))
    }
}

fn radix_sort_ref_by(
    a: &mut Vec<RefVertex>,
    tmp: &mut Vec<RefVertex>,
    key: impl Fn(RefVertex) -> u32,
) {
    let n = a.len();
    if n <= 32 {
        a.sort_unstable_by_key(|&v| key(v));
        return;
    }
    tmp.resize(n, RefVertex::default());
    let mut c0 = [0u32; 1024];
    let mut c1 = [0u32; 1024];
    for &v in a.iter() {
        let k = key(v);
        c0[(k & 1023) as usize] += 1;
        c1[((k >> 10) & 1023) as usize] += 1;
    }
    let (mut s0, mut s1) = (0usize, 0usize);
    for i in 0..1024 {
        let t0 = c0[i] as usize;
        c0[i] = s0 as u32;
        s0 += t0;
        let t1 = c1[i] as usize;
        c1[i] = s1 as u32;
        s1 += t1;
    }
    for &v in a.iter() {
        let b = (key(v) & 1023) as usize;
        let p = c0[b] as usize;
        tmp[p] = v;
        c0[b] = (p + 1) as u32;
    }
    for &v in tmp.iter() {
        let b = ((key(v) >> 10) & 1023) as usize;
        let p = c1[b] as usize;
        a[p] = v;
        c1[b] = (p + 1) as u32;
    }
}

fn spell_memo_into(
    book: &BinaryBook,
    word: u32,
    memo: &mut [(u32, u32)],
    stack: &mut Vec<u32>,
    out: &mut Vec<u8>,
) {
    const FINISH_BIT: u32 = 1 << 31;
    stack.clear();
    stack.push(word);
    while let Some(tok) = stack.pop() {
        if (tok & FINISH_BIT) != 0 {
            let idx = (tok & !FINISH_BIT) as usize;
            let start = memo[idx].0;
            memo[idx].1 = out.len() as u32 - start;
        } else if tok <= 256 {
            out.push((tok - 1) as u8);
        } else {
            let idx = (tok - 257) as usize;
            let (start, len) = memo[idx];
            if len != 0 {
                let s = start as usize;
                out.extend_from_within(s..s + len as usize);
            } else {
                memo[idx].0 = out.len() as u32;
                let (a, b) = book.rules[idx];
                stack.push(FINISH_BIT | idx as u32);
                stack.push(b);
                stack.push(a);
            }
        }
    }
}

/// Reusable scratch state for `TS-Linked` and `TS-BTree`.
#[derive(Default)]
pub struct TsLinkedState {
    pub dir_l: DenseDirectory,
    pub dir_f: DenseDirectory,
    pub btree_l: BTreeDirectory,
    pub btree_f: BTreeDirectory,
    strips: Vec<Strip>,
    overflow: Vec<Strip>,
    verts: Vec<LinkedVertex>,
    pub arena: InlineRuleArena,
    pub book: BinaryBook,
    stack: Vec<u32>,
    memo: Vec<(u32, u32)>,
    pub last_sub: A6bSubStage,
}

impl TsLinkedState {
    pub fn allocated_bytes_dense(&self) -> usize {
        self.dir_l.allocated_bytes()
            + self.dir_f.allocated_bytes()
            + self.strips.capacity() * std::mem::size_of::<Strip>()
            + self.verts.capacity() * std::mem::size_of::<LinkedVertex>()
            + self.arena.allocated_bytes()
    }

    pub fn allocated_bytes_btree(&self) -> usize {
        self.btree_l.approx_bytes()
            + self.btree_f.approx_bytes()
            + self.strips.capacity() * std::mem::size_of::<Strip>()
            + self.verts.capacity() * std::mem::size_of::<LinkedVertex>()
            + self.arena.allocated_bytes()
    }

    pub fn allocated_bytes_limit0(&self) -> usize {
        self.dir_l.allocated_bytes()
            + self.dir_f.allocated_bytes()
            + self.strips.capacity() * std::mem::size_of::<Strip>()
            + self.verts.capacity() * std::mem::size_of::<LinkedVertex>()
            + self.book.allocated_bytes()
            + self.memo.capacity() * 8
            + self.stack.capacity() * 4
    }

    #[inline(always)]
    fn insert_after_l(&mut self, u: u32, v: u32) {
        let nx = self.verts[u as usize].next_l;
        self.verts[v as usize].prev_l = u;
        self.verts[v as usize].next_l = nx;
        self.verts[u as usize].next_l = v;
        self.verts[nx as usize].prev_l = v;
    }

    #[inline(always)]
    fn insert_after_f(&mut self, u: u32, v: u32) {
        let nx = self.verts[u as usize].next_f;
        self.verts[v as usize].prev_f = u;
        self.verts[v as usize].next_f = nx;
        self.verts[u as usize].next_f = v;
        self.verts[nx as usize].prev_f = v;
    }

    #[inline(always)]
    fn cut_f(&mut self, z: u32) {
        let p = self.verts[z as usize].prev_f;
        let nx = self.verts[z as usize].next_f;
        self.verts[p as usize].next_f = nx;
        self.verts[nx as usize].prev_f = p;
    }

    #[inline(always)]
    fn cut_l(&mut self, q: u32) {
        let p = self.verts[q as usize].prev_l;
        let nx = self.verts[q as usize].next_l;
        self.verts[p as usize].next_l = nx;
        self.verts[nx as usize].prev_l = p;
    }

    /// Replace `z` with `q` in L-list (after `cut_l(q)` has already removed `q` from its old slot).
    #[inline(always)]
    fn replace_l(&mut self, z: u32, q: u32) {
        let p = self.verts[z as usize].prev_l;
        let nx = self.verts[z as usize].next_l;
        self.verts[q as usize].prev_l = p;
        self.verts[q as usize].next_l = nx;
        self.verts[p as usize].next_l = q;
        self.verts[nx as usize].prev_l = q;
    }

    #[inline(always)]
    fn split_dense(&mut self, u: u32, k: u32) -> u32 {
        let vu = self.verts[u as usize];
        let h = vu.w - k;
        self.verts[u as usize].w = h;
        let nl = vu.l + h;
        let nf = vu.f + h;
        let v = self.verts.len() as u32;
        self.verts.push(LinkedVertex {
            l: nl,
            f: nf,
            w: k,
            word: vu.word,
            prev_l: 0,
            next_l: 0,
            prev_f: 0,
            next_f: 0,
        });
        self.insert_after_l(u, v);
        self.insert_after_f(u, v);
        self.dir_l.add_tracked(nl as usize, v);
        self.dir_f.add_tracked(nf as usize, v);
        v
    }

    #[inline(always)]
    fn split_btree(&mut self, u: u32, k: u32) -> u32 {
        let vu = self.verts[u as usize];
        let h = vu.w - k;
        self.verts[u as usize].w = h;
        let nl = vu.l + h;
        let nf = vu.f + h;
        let v = self.verts.len() as u32;
        self.verts.push(LinkedVertex {
            l: nl,
            f: nf,
            w: k,
            word: vu.word,
            prev_l: 0,
            next_l: 0,
            prev_f: 0,
            next_f: 0,
        });
        self.insert_after_l(u, v);
        self.insert_after_f(u, v);
        self.btree_l.add(nl, v);
        self.btree_f.add(nf, v);
        v
    }

    /// Run `TS-Linked` (dense sparse-dirty directory, O(R) bucket width sort, `2R` queries,
    /// linked F/L lists, inline16 join arena) and populate `kernel` for `A6c`/`A7`/`A8`.
    pub fn run_linked_dense_into_kernel(
        &mut self,
        kernel: &mut Kernel,
        f: &First,
        ns: usize,
        n: u32,
        count_probes: bool,
    ) -> Result<([usize; 256], DiscloseStats), DiscloseError> {
        let mut st = DiscloseStats {
            strips: ns,
            retained: f.m as usize,
            ..DiscloseStats::default()
        };
        let t_sort = Instant::now();
        // 1. O(R) bucket width sort
        let mut bcounts = [0u32; 514];
        sort_strips_widest_first_bucket(
            &kernel.edges,
            ns,
            &mut self.strips,
            &mut bcounts,
            &mut self.overflow,
        );
        let sort_ns = t_sort.elapsed().as_nanos() as u64;

        let t_reset = Instant::now();
        // 2. Sparse-dirty directory reset + sentinel 0 + initial band 1
        self.dir_l.reset_sparse(n as usize);
        self.dir_f.reset_sparse(n as usize);
        self.verts.clear();
        self.arena.clear();
        self.verts.push(LinkedVertex {
            prev_l: 1,
            next_l: 1,
            prev_f: 1,
            next_f: 1,
            ..LinkedVertex::default()
        });
        self.verts.push(LinkedVertex {
            l: 0,
            f: 0,
            w: n,
            word: 0,
            prev_l: 0,
            next_l: 0,
            prev_f: 0,
            next_f: 0,
        });
        self.dir_l.add_tracked(0, 1);
        self.dir_f.add_tracked(0, 1);
        let reset_ns = t_reset.elapsed().as_nanos() as u64;

        let t_loop = Instant::now();
        // 3. Disclose each strip: ONLY 2 `prev()` calls per strip; O(1) linked walk inside loop
        for si in 0..ns {
            let a = self.strips[si];
            let (l, ff, w, byte) = (a.from, a.to, a.width, a.byte);
            let before = st.joins;

            let mut i = if count_probes {
                self.dir_f.prev((ff + w - 1) as usize, &mut st)
            } else {
                self.dir_f.prev_fast((ff + w - 1) as usize)
            };
            {
                let v = self.verts[i as usize];
                let rem = (v.f + v.w) - (ff + w);
                if rem > 0 {
                    self.split_dense(i, rem);
                    st.splits += 1;
                    st.trim_splits += 1;
                }
            }
            let mut j = if count_probes {
                self.dir_l.prev((l + w - 1) as usize, &mut st)
            } else {
                self.dir_l.prev_fast((l + w - 1) as usize)
            };
            {
                let v = self.verts[j as usize];
                let rem = (v.l + v.w) - (l + w);
                if rem > 0 {
                    let nv = self.split_dense(j, rem);
                    if j == i {
                        i = nv;
                    }
                    st.splits += 1;
                    st.trim_splits += 1;
                }
            }

            let mut k = w;
            while k > 0 {
                if i == j {
                    return Err(DiscloseError::InternalCycle);
                }
                let vx_w = self.verts[i as usize].w;
                let vy_w = self.verts[j as usize].w;
                let t = vx_w.min(vy_w).min(k);
                st.joins += 1;
                let z = if t < vx_w {
                    st.splits += 1;
                    self.split_dense(i, t)
                } else {
                    i
                };
                let q = if t < vy_w {
                    st.splits += 1;
                    self.split_dense(j, t)
                } else {
                    j
                };
                let next_i = self.verts[z as usize].prev_f;
                let mut next_j = self.verts[q as usize].prev_l;

                let zl = self.verts[z as usize].l;
                let zw = self.verts[z as usize].word;
                let qw = self.verts[q as usize].word;

                self.cut_f(z);
                self.cut_l(q);
                self.replace_l(z, q);
                if next_j == z {
                    next_j = q;
                }
                self.verts[q as usize].l = zl;
                self.dir_l.set_id(zl as usize, q);
                self.verts[q as usize].word = self.arena.join3(zw, byte, qw);
                self.verts[z as usize].w = 0;

                i = next_i;
                j = next_j;
                k -= t;
            }
            let cost = st.joins - before;
            st.max_joins_strip = st.max_joins_strip.max(cost);
        }
        let loop_ns = t_loop.elapsed().as_nanos() as u64;

        let t_emit = Instant::now();
        // 4. Linear O(#bands) L-rank assignment + F-ordered band emission (ZERO sorts!)
        let cursors = self.emit_linked_bands_to_kernel(kernel, f, n, &mut st);
        let emit_ns = t_emit.elapsed().as_nanos() as u64;
        self.last_sub = A6bSubStage {
            sort_ns,
            reset_ns,
            loop_ns,
            table_sort_ns: 0,
            emit_ns,
        };
        Ok((cursors, st))
    }

    /// Run `TS-BTree` (compact L2-resident `BTreeMap` directory, O(R) bucket width sort,
    /// `2R` queries, linked F/L lists, inline16 join arena) and populate `kernel`.
    pub fn run_linked_btree_into_kernel(
        &mut self,
        kernel: &mut Kernel,
        f: &First,
        ns: usize,
        n: u32,
    ) -> Result<([usize; 256], DiscloseStats), DiscloseError> {
        let mut st = DiscloseStats {
            strips: ns,
            retained: f.m as usize,
            ..DiscloseStats::default()
        };
        let t_sort = Instant::now();
        let mut bcounts = [0u32; 514];
        sort_strips_widest_first_bucket(
            &kernel.edges,
            ns,
            &mut self.strips,
            &mut bcounts,
            &mut self.overflow,
        );
        let sort_ns = t_sort.elapsed().as_nanos() as u64;

        let t_reset = Instant::now();
        self.btree_l.reset();
        self.btree_f.reset();
        self.verts.clear();
        self.arena.clear();
        self.verts.push(LinkedVertex {
            prev_l: 1,
            next_l: 1,
            prev_f: 1,
            next_f: 1,
            ..LinkedVertex::default()
        });
        self.verts.push(LinkedVertex {
            l: 0,
            f: 0,
            w: n,
            word: 0,
            prev_l: 0,
            next_l: 0,
            prev_f: 0,
            next_f: 0,
        });
        self.btree_l.add(0, 1);
        self.btree_f.add(0, 1);
        let reset_ns = t_reset.elapsed().as_nanos() as u64;

        let t_loop = Instant::now();
        for si in 0..ns {
            let a = self.strips[si];
            let (l, ff, w, byte) = (a.from, a.to, a.width, a.byte);

            let mut i = self.btree_f.prev(ff + w - 1);
            st.prev_calls += 1;
            {
                let v = self.verts[i as usize];
                let rem = (v.f + v.w) - (ff + w);
                if rem > 0 {
                    self.split_btree(i, rem);
                    st.splits += 1;
                    st.trim_splits += 1;
                }
            }
            let mut j = self.btree_l.prev(l + w - 1);
            st.prev_calls += 1;
            {
                let v = self.verts[j as usize];
                let rem = (v.l + v.w) - (l + w);
                if rem > 0 {
                    let nv = self.split_btree(j, rem);
                    if j == i {
                        i = nv;
                    }
                    st.splits += 1;
                    st.trim_splits += 1;
                }
            }

            let mut k = w;
            while k > 0 {
                if i == j {
                    return Err(DiscloseError::InternalCycle);
                }
                let vx_w = self.verts[i as usize].w;
                let vy_w = self.verts[j as usize].w;
                let t = vx_w.min(vy_w).min(k);
                st.joins += 1;
                let z = if t < vx_w {
                    st.splits += 1;
                    self.split_btree(i, t)
                } else {
                    i
                };
                let q = if t < vy_w {
                    st.splits += 1;
                    self.split_btree(j, t)
                } else {
                    j
                };
                let next_i = self.verts[z as usize].prev_f;
                let mut next_j = self.verts[q as usize].prev_l;

                let zl = self.verts[z as usize].l;
                let zw = self.verts[z as usize].word;
                let qw = self.verts[q as usize].word;

                self.cut_f(z);
                self.cut_l(q);
                self.replace_l(z, q);
                if next_j == z {
                    next_j = q;
                }
                self.verts[q as usize].l = zl;
                self.btree_l.set_id(zl, q);
                self.verts[q as usize].word = self.arena.join3(zw, byte, qw);
                self.verts[z as usize].w = 0;

                i = next_i;
                j = next_j;
                k -= t;
            }
        }
        let loop_ns = t_loop.elapsed().as_nanos() as u64;

        let t_emit = Instant::now();
        let cursors = self.emit_linked_bands_to_kernel(kernel, f, n, &mut st);
        let emit_ns = t_emit.elapsed().as_nanos() as u64;
        self.last_sub = A6bSubStage {
            sort_ns,
            reset_ns,
            loop_ns,
            table_sort_ns: 0,
            emit_ns,
        };
        Ok((cursors, st))
    }

    fn emit_linked_bands_to_kernel(
        &mut self,
        kernel: &mut Kernel,
        f: &First,
        n: u32,
        st: &mut DiscloseStats,
    ) -> [usize; 256] {
        // Assign compacted retained L-ranks along L-list in O(#bands)
        let mut l_rank = 0u32;
        let mut cur = self.verts[0].next_l;
        let mut nb = 0usize;
        while cur != 0 {
            self.verts[cur as usize].l = l_rank;
            l_rank += self.verts[cur as usize].w;
            if self.verts[cur as usize].word == 0 {
                st.empty_bands += 1;
            }
            nb += 1;
            cur = self.verts[cur as usize].next_l;
        }
        assert_eq!(l_rank, f.m);
        st.bands = nb;

        kernel.bands.clear();
        kernel.spelling.clear();
        if n >= 65_536 {
            kernel.spelling.reserve_exact(48 * 1024);
        }
        begin_inline(
            if n >= 65_536 { 1536 } else { 0 },
            &mut kernel.inline16,
            &mut kernel.lens,
        );
        self.arena.prepare_dict(n as usize);

        let mut cursors = [0usize; 256];
        let mut id = self.verts[0].next_f;
        let mut in_node = 0u32;
        let mut k = 0u32;
        for a in 0..256 {
            cursors[a] = kernel.bands.len();
            let end = k + f.thin[a];
            while k < end {
                let nv = self.verts[id as usize];
                let width = (end - k).min(nv.w - in_node);
                let dst = nv.l + in_node;
                let code = self.arena.code(
                    nv.word,
                    a as u8,
                    &mut kernel.inline16,
                    &mut kernel.lens,
                    &mut kernel.spelling,
                );
                kernel.bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == nv.w {
                    id = nv.next_f;
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        cursors
    }

    /// Run `TS-Linked` at `LIMIT = 0` (every run except the marked row is a thick strip!).
    /// Eliminates `outq`, `A6c` wiring, `edges[0..m]`, `table()` sort, and `lanes::walk`!
    /// Builds a single binary SLP root for the whole block, then evaluates it either by
    /// direct DFS (`memoize == false`) or memoized `extend_from_within` (`memoize == true`),
    /// followed by `A8` (RLE1+CRC32).
    #[allow(clippy::too_many_arguments)]
    pub fn run_limit0_timed(
        &mut self,
        kernel: &mut Kernel,
        records: &[u16],
        n: usize,
        p: u32,
        memoize: bool,
        out: &mut Vec<u8>,
        decoded: &mut Vec<u8>,
        kernels: Kernels,
    ) -> Result<(DiscloseStats, crate::open_kernel::StageTimings, Option<u32>), DiscloseError> {
        let mut tm = crate::open_kernel::StageTimings::default();
        let t0 = Instant::now();
        let (f, ns, _first) = kernel.pass1_strips_only(records, n as u32, p);
        tm.a6a_ns = t0.elapsed().as_nanos() as u64;

        let t1 = Instant::now();
        let (root_word, st) =
            self.build_binary_slp_linked(&kernel.edges, ns, n as u32, f.m, false)?;
        tm.a6b_ns = t1.elapsed().as_nanos() as u64;

        // A6c is 0 (completely eliminated!)
        tm.a6c_ns = 0;

        let t3 = Instant::now();
        if memoize {
            self.book.eval_memo(
                root_word,
                f.mark_byte,
                n,
                &mut self.memo,
                &mut self.stack,
                out,
            );
        } else {
            self.book
                .eval_dfs(root_word, f.mark_byte, n, &mut self.stack, out);
        }
        if out.len() < n {
            crate::open_kernel::repeat(n, out);
        }
        tm.a7_ns = t3.elapsed().as_nanos() as u64;

        let t4 = Instant::now();
        decoded.clear();
        let crc = match mibz2::rle::unrle(out, decoded, kernels) {
            Ok(()) => Some(mibz2::crc::crc32(decoded, kernels)),
            Err(_) => None,
        };
        tm.a8_ns = t4.elapsed().as_nanos() as u64;

        Ok((st, tm, crc))
    }

    /// Build the exact unexpanded `BinaryBook` + linked live bands (for `LIMIT = 0` execution
    /// AND for the exact unexpanded-interface structural audit at any `LIMIT`).
    pub fn build_binary_slp_linked(
        &mut self,
        strips_raw: &[u32],
        ns: usize,
        n: u32,
        expected_m: u32,
        count_probes: bool,
    ) -> Result<(u32, DiscloseStats), DiscloseError> {
        let mut st = DiscloseStats {
            strips: ns,
            retained: expected_m as usize,
            ..DiscloseStats::default()
        };
        let mut bcounts = [0u32; 514];
        sort_strips_widest_first_bucket(
            strips_raw,
            ns,
            &mut self.strips,
            &mut bcounts,
            &mut self.overflow,
        );

        self.dir_l.reset_sparse(n as usize);
        self.dir_f.reset_sparse(n as usize);
        self.verts.clear();
        self.book.clear();
        self.verts.push(LinkedVertex {
            prev_l: 1,
            next_l: 1,
            prev_f: 1,
            next_f: 1,
            ..LinkedVertex::default()
        });
        self.verts.push(LinkedVertex {
            l: 0,
            f: 0,
            w: n,
            word: 0,
            prev_l: 0,
            next_l: 0,
            prev_f: 0,
            next_f: 0,
        });
        self.dir_l.add_tracked(0, 1);
        self.dir_f.add_tracked(0, 1);

        for si in 0..ns {
            let a = self.strips[si];
            let (l, ff, w, byte) = (a.from, a.to, a.width, a.byte);
            let before = st.joins;
            let mut seen_fb = false;

            let mut i = if count_probes {
                self.dir_f.prev((ff + w - 1) as usize, &mut st)
            } else {
                self.dir_f.prev_fast((ff + w - 1) as usize)
            };
            {
                let v = self.verts[i as usize];
                let rem = (v.f + v.w) - (ff + w);
                if rem > 0 {
                    self.split_dense(i, rem);
                    st.splits += 1;
                    st.trim_splits += 1;
                }
            }
            let mut j = if count_probes {
                self.dir_l.prev((l + w - 1) as usize, &mut st)
            } else {
                self.dir_l.prev_fast((l + w - 1) as usize)
            };
            {
                let v = self.verts[j as usize];
                let rem = (v.l + v.w) - (l + w);
                if rem > 0 {
                    let nv = self.split_dense(j, rem);
                    if j == i {
                        i = nv;
                    }
                    st.splits += 1;
                    st.trim_splits += 1;
                }
            }

            let mut k = w;
            while k > 0 {
                if i == j {
                    return Err(DiscloseError::InternalCycle);
                }
                let vx_w = self.verts[i as usize].w;
                let vy_w = self.verts[j as usize].w;
                let t = vx_w.min(vy_w).min(k);
                st.joins += 1;
                if t == 1 {
                    st.unit_joins += 1;
                }
                let z = if t < vx_w {
                    st.splits += 1;
                    self.split_dense(i, t)
                } else {
                    i
                };
                let q = if t < vy_w {
                    st.splits += 1;
                    self.split_dense(j, t)
                } else {
                    j
                };
                let next_i = self.verts[z as usize].prev_f;
                let mut next_j = self.verts[q as usize].prev_l;

                let zl = self.verts[z as usize].l;
                let qf = self.verts[q as usize].f;
                let zw = self.verts[z as usize].word;
                let qw = self.verts[q as usize].word;

                if count_probes {
                    let end_l = zl + t;
                    let end_f = qf + t;
                    let left_fb = zl < l + k - t && end_l > l.max(zl);
                    let right_fb = qf < ff + k - t && end_f > ff.max(qf);
                    if left_fb || right_fb {
                        seen_fb = true;
                        st.feedback_joins += 1;
                    }
                }

                self.cut_f(z);
                self.cut_l(q);
                self.replace_l(z, q);
                if next_j == z {
                    next_j = q;
                }
                self.verts[q as usize].l = zl;
                self.dir_l.set_id(zl as usize, q);
                self.verts[q as usize].word = self.book.join3(zw, byte, qw);
                self.verts[z as usize].w = 0;

                i = next_i;
                j = next_j;
                k -= t;
            }
            let cost = st.joins - before;
            if cost == 1 {
                st.single_join_strips += 1;
            }
            if seen_fb {
                st.feedback_strips += 1;
            }
            st.max_joins_strip = st.max_joins_strip.max(cost);
        }

        st.binary_products = self.book.rules.len();
        let mut nb = 0usize;
        let mut cur = self.verts[0].next_f;
        let mut first_word = 0u32;
        while cur != 0 {
            if nb == 0 {
                first_word = self.verts[cur as usize].word;
            }
            if self.verts[cur as usize].word == 0 {
                st.empty_bands += 1;
            }
            nb += 1;
            cur = self.verts[cur as usize].next_f;
        }
        st.bands = nb;
        Ok((first_word, st))
    }

    /// Audit the exact unexpanded SLP + band object currently held in `self.verts` and `self.book`.
    pub fn audit_current_interface(&self, n: u32, st: &DiscloseStats) -> InterfaceAudit {
        let nr = self.book.rules.len();
        // Bottom-up lengths & DFS rule-visit counts for every SLP rule
        let mut rlen = vec![0u64; nr];
        let mut rvisits = vec![0u64; nr];
        for idx in 0..nr {
            let (a, b) = self.book.rules[idx];
            let la = if a <= 256 {
                1
            } else {
                rlen[(a - 257) as usize]
            };
            let lb = if b <= 256 {
                1
            } else {
                rlen[(b - 257) as usize]
            };
            let va = if a <= 256 {
                0
            } else {
                rvisits[(a - 257) as usize]
            };
            let vb = if b <= 256 {
                0
            } else {
                rvisits[(b - 257) as usize]
            };
            rlen[idx] = la + lb;
            rvisits[idx] = 1 + va + vb;
        }

        // Reachability + in-degree from surviving response bands
        let mut indeg = vec![0u32; nr];
        let mut live = vec![false; nr];
        let mut stack = Vec::new();
        let mut audit = InterfaceAudit {
            strips: st.strips,
            retained: st.retained,
            bands: st.bands,
            empty_bands: st.empty_bands,
            nonempty_bands: st.bands - st.empty_bands,
            joins: st.joins,
            binary_rules: nr,
            total_output_bytes: u64::from(n),
            ..InterfaceAudit::default()
        };

        let mut cur = self.verts[0].next_f;
        while cur != 0 {
            let v = self.verts[cur as usize];
            if v.word != 0 {
                let wlen = if v.word <= 256 {
                    1
                } else {
                    rlen[(v.word - 257) as usize]
                };
                let wvis = if v.word <= 256 {
                    0
                } else {
                    rvisits[(v.word - 257) as usize]
                };
                audit.distinct_band_bytes += wlen;
                audit.total_expanded_thick_bytes += wlen * u64::from(v.w);
                audit.band_dfs_rule_visits += wvis;
                audit.output_dfs_rule_visits += wvis * u64::from(v.w);
                if wlen < INLINE as u64 {
                    audit.inline_bands += 1;
                    audit.inline_band_bytes += wlen;
                } else {
                    audit.long_bands += 1;
                    audit.long_band_bytes += wlen;
                }
                if v.word >= 257 {
                    let idx = (v.word - 257) as usize;
                    indeg[idx] = indeg[idx].saturating_add(1);
                    if !live[idx] {
                        live[idx] = true;
                        stack.push(idx);
                    }
                }
            }
            cur = v.next_f;
        }

        while let Some(idx) = stack.pop() {
            let (a, b) = self.book.rules[idx];
            for child in [a, b] {
                if child >= 257 {
                    let cidx = (child - 257) as usize;
                    indeg[cidx] = indeg[cidx].saturating_add(1);
                    if !live[cidx] {
                        live[cidx] = true;
                        stack.push(cidx);
                    }
                }
            }
        }
        for idx in 0..nr {
            if live[idx] {
                audit.live_binary_rules += 1;
                if indeg[idx] >= 2 {
                    audit.shared_binary_rules += 1;
                }
            }
        }
        audit
    }
}
