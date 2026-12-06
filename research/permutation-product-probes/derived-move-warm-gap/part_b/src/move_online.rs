//! Paid online move-structure balancing inside `v4e`:
//! takes `v4e`'s resolved canonical `F`-bands (`pieces`) and builds either:
//!   - `v4e_move_d1_btree`: `BTreeMap` worklist `d = 1` (`cap_len1 = 31`) -> `move_d1_p64src`
//!   - `v4e_move_d1_bitset`: reusable flat two-level bitset `d = 1` (`cap_len1 = 31`) -> `move_d1_p64src`
//!   - `v4e_move_ff1_bitset`: reusable flat two-level bitset `ff1_d1_then_slack` -> `move_ff1_struct_src`
//!
//! All scratch buffers live in `MoveOnlineScratch` (reused across blocks and fully charged in
//! `peak_scratch_bytes`, `C`, and `C + E`). `#![forbid(unsafe_code)]`.

use crate::constructors::{copy_chunks_32, repeat, FlatSpanMap, INLINE32};
use crate::rle::{resolve_wild_pieces, Piece, PrimaryRule};
use std::collections::BTreeMap;
use std::time::Instant;

pub const P64_LEN1_CAP: u32 = 31;
const META_BYTES: usize = std::mem::size_of::<PrimaryRule>() + 16 + 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum V4eSink {
    RleU8,
    MoveD1Btree,
    MoveD1Bitset,
    MoveFf1Bitset,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct OnlineBand {
    pub s: u32,
    pub len: u32,
    pub t: u32,
    pub code: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Ff1Entry {
    pub code: u16,
    pub delta: u16,
    pub dest: u16,
    pub c1: u16,
}

#[derive(Default)]
struct BitSet2 {
    words: Vec<u64>,
    summary: Vec<u64>,
    nwords: usize,
    nsum: usize,
}

impl BitSet2 {
    fn reset(&mut self, k: usize) {
        let nwords = k.div_ceil(64).max(1);
        let nsum = nwords.div_ceil(64).max(1);
        if self.words.len() < nwords {
            self.words.resize(nwords, 0);
        }
        if self.summary.len() < nsum {
            self.summary.resize(nsum, 0);
        }
        self.words[..nwords].fill(0);
        self.summary[..nsum].fill(0);
        self.nwords = nwords;
        self.nsum = nsum;
    }

    fn cap_bytes(&self) -> usize {
        (self.words.capacity() + self.summary.capacity()) * 8
    }

    #[inline(always)]
    fn set(&mut self, pos: u32) {
        let p = pos as usize;
        let w = p >> 6;
        self.words[w] |= 1u64 << (p & 63);
        self.summary[w >> 6] |= 1u64 << (w & 63);
    }

    #[inline(always)]
    fn next_set(&self, from: u32) -> Option<u32> {
        let p = from as usize;
        let w = p >> 6;
        if w >= self.nwords {
            return None;
        }
        let mask = self.words[w] & (!0u64 << (p & 63));
        if mask != 0 {
            return Some(((w << 6) + mask.trailing_zeros() as usize) as u32);
        }
        let mut sw = w >> 6;
        let bit = (w & 63) + 1;
        if bit < 64 {
            let sm = self.summary[sw] & (!0u64 << bit);
            if sm != 0 {
                let nw = (sw << 6) + sm.trailing_zeros() as usize;
                return Some(((nw << 6) + self.words[nw].trailing_zeros() as usize) as u32);
            }
        }
        sw += 1;
        while sw < self.nsum {
            let sm = self.summary[sw];
            if sm != 0 {
                let nw = (sw << 6) + sm.trailing_zeros() as usize;
                return Some(((nw << 6) + self.words[nw].trailing_zeros() as usize) as u32);
            }
            sw += 1;
        }
        None
    }

    #[inline(always)]
    fn prev_set(&self, at: u32) -> Option<u32> {
        let p = at as usize;
        let w = (p >> 6).min(self.nwords - 1);
        let shift = 63 - (p & 63);
        let mask = self.words[w] & (!0u64 >> shift);
        if mask != 0 {
            return Some(((w << 6) + (63 - mask.leading_zeros() as usize)) as u32);
        }
        let mut sw = w >> 6;
        let bit = w & 63;
        if bit > 0 {
            let sm = self.summary[sw] & ((1u64 << bit) - 1);
            if sm != 0 {
                let nw = (sw << 6) + (63 - sm.leading_zeros() as usize);
                return Some(((nw << 6) + (63 - self.words[nw].leading_zeros() as usize)) as u32);
            }
        }
        while sw > 0 {
            sw -= 1;
            let sm = self.summary[sw];
            if sm != 0 {
                let nw = (sw << 6) + (63 - sm.leading_zeros() as usize);
                return Some(((nw << 6) + (63 - self.words[nw].leading_zeros() as usize)) as u32);
            }
        }
        None
    }
}

pub struct MoveOnlineScratch {
    // Reusable balancer scratch
    src_bits: BitSet2,
    img_bits: BitSet2,
    src_id: Vec<u32>,
    img_id: Vec<u32>,
    rank_prefix: Vec<u32>,
    bands: Vec<OnlineBand>,
    sorted: Vec<OnlineBand>,
    starts: Vec<u32>,
    work: Vec<u32>,
    qs: Vec<u32>,
    // Materialised output representation
    pub n: usize,
    pub k: usize,
    pub rule: PrimaryRule,
    pub x0: u32,
    pub rec_d1_src: Vec<u64>,
    pub entries_ff1_src: Vec<Ff1Entry>,
    // Sub-phase diagnostics for last block
    pub last_balance_ns: u64,
    pub last_pack_ns: u64,
    pub last_splits: usize,
    pub last_bands: usize,
}

impl Default for MoveOnlineScratch {
    fn default() -> Self {
        Self {
            src_bits: BitSet2::default(),
            img_bits: BitSet2::default(),
            src_id: Vec::new(),
            img_id: Vec::new(),
            rank_prefix: Vec::new(),
            bands: Vec::new(),
            sorted: Vec::new(),
            starts: Vec::new(),
            work: Vec::new(),
            qs: Vec::new(),
            n: 0,
            k: 0,
            rule: PrimaryRule::Inside { mark_r: 0 },
            x0: 0,
            rec_d1_src: Vec::new(),
            entries_ff1_src: Vec::new(),
            last_balance_ns: 0,
            last_pack_ns: 0,
            last_splits: 0,
            last_bands: 0,
        }
    }
}

impl MoveOnlineScratch {
    pub fn clear(&mut self) {
        self.n = 0;
        self.k = 0;
        self.rule = PrimaryRule::Inside { mark_r: 0 };
        self.x0 = 0;
        self.rec_d1_src.clear();
        self.entries_ff1_src.clear();
        self.last_balance_ns = 0;
        self.last_pack_ns = 0;
        self.last_splits = 0;
        self.last_bands = 0;
    }

    pub fn scratch_cap_bytes(&self) -> usize {
        self.src_bits.cap_bytes()
            + self.img_bits.cap_bytes()
            + (self.src_id.capacity()
                + self.img_id.capacity()
                + self.rank_prefix.capacity()
                + self.starts.capacity()
                + self.work.capacity()
                + self.qs.capacity())
                * 4
            + (self.bands.capacity() + self.sorted.capacity()) * std::mem::size_of::<OnlineBand>()
            + self.rec_d1_src.capacity() * 8
            + self.entries_ff1_src.capacity() * std::mem::size_of::<Ff1Entry>()
    }

    pub fn routing_bytes_d1(&self) -> usize {
        self.rec_d1_src.len() * 8 + META_BYTES
    }

    pub fn routing_bytes_ff1(&self) -> usize {
        self.entries_ff1_src.len() * std::mem::size_of::<Ff1Entry>() + META_BYTES
    }

    #[inline(always)]
    fn rank1_le(&self, r: u32) -> u32 {
        let p = r as usize;
        let w = p >> 6;
        let shift = 63 - (p & 63);
        let mask = self.src_bits.words[w] & (!0u64 >> shift);
        self.rank_prefix[w] + mask.count_ones()
    }

    #[inline(always)]
    fn band_of_rank(&self, r: u32) -> u32 {
        self.rank1_le(r) - 1
    }

    fn init_bitset_from_pieces(&mut self, pieces: &[Piece], k: usize) {
        self.src_bits.reset(k);
        self.img_bits.reset(k);
        if self.src_id.len() < k {
            self.src_id.resize(k, 0);
        }
        if self.img_id.len() < k {
            self.img_id.resize(k, 0);
        }
        self.bands.clear();
        self.bands.reserve(pieces.len() * 2);
        for (i, p) in pieces.iter().enumerate() {
            let s = p.start;
            let t = u32::from((s as u16).wrapping_add(p.delta));
            let id = i as u32;
            self.bands.push(OnlineBand {
                s,
                len: p.width,
                t,
                code: p.code,
            });
            self.src_bits.set(s);
            self.src_id[s as usize] = id;
            self.img_bits.set(t);
            self.img_id[t as usize] = id;
        }
    }

    #[inline(always)]
    fn owner_img(&self, p: u32) -> (bool, u32) {
        let th = self.img_bits.prev_set(p).expect("img_bits covers 0");
        (th == p, self.img_id[th as usize])
    }

    #[inline(always)]
    fn count_interior_upto(&self, b: OnlineBand, limit: u32) -> u32 {
        let end = b.t + b.len;
        let mut cur = b.t + 1;
        let mut cnt = 0u32;
        while cur < end && cnt < limit {
            match self.src_bits.next_set(cur) {
                Some(q) if q < end => {
                    cnt += 1;
                    cur = q + 1;
                }
                _ => break,
            }
        }
        cnt
    }

    fn score_cut(&self, id: u32, b: OnlineBand, qs: &[u32], p: u32) -> (u8, u32) {
        let t_cut = b.t + (p - b.s);
        let (is_t, y_id) = self.owner_img(p);
        if is_t || p == t_cut {
            return (0, 0);
        }
        if y_id == id {
            let c_after = if p < t_cut {
                qs.iter().filter(|&&q| q < t_cut).count() as u32 + 1
            } else {
                qs.iter().filter(|&&q| q > t_cut).count() as u32 + 1
            };
            (1, c_after)
        } else {
            let c_after = self.count_interior_upto(self.bands[y_id as usize], 8) + 1;
            (1, c_after)
        }
    }

    #[inline(always)]
    fn do_split(&mut self, id: u32, p: u32) {
        let b = self.bands[id as usize];
        let a_len = p - b.s;
        let t_cut = b.t + a_len;
        let (is_t, owner_id) = self.owner_img(p);
        let a = OnlineBand {
            s: b.s,
            len: a_len,
            t: b.t,
            code: b.code,
        };
        let z = OnlineBand {
            s: p,
            len: b.len - a_len,
            t: t_cut,
            code: b.code,
        };
        let z_id = self.bands.len() as u32;
        self.bands[id as usize] = a;
        self.bands.push(z);
        self.src_bits.set(z.s);
        self.src_id[z.s as usize] = z_id;
        self.img_bits.set(z.t);
        self.img_id[z.t as usize] = z_id;
        self.work.push(id);
        self.work.push(z_id);
        if !is_t && p != t_cut && owner_id != id {
            self.work.push(owner_id);
        }
    }

    fn run_d1_bitset(&mut self, cap_len1: Option<u32>, split_cap: usize) -> Option<usize> {
        self.work.clear();
        self.work.extend(0..self.bands.len() as u32);
        let mut splits = 0usize;
        while let Some(id) = self.work.pop() {
            let b = self.bands[id as usize];
            let end = b.t + b.len;
            let q1 = if b.t + 1 < end {
                self.src_bits.next_set(b.t + 1).filter(|&q| q < end)
            } else {
                None
            };
            let q2 = q1.and_then(|q| {
                if q + 1 < end {
                    self.src_bits.next_set(q + 1).filter(|&x| x < end)
                } else {
                    None
                }
            });
            let q3 = q2.and_then(|q| {
                if q + 1 < end {
                    self.src_bits.next_set(q + 1).filter(|&x| x < end)
                } else {
                    None
                }
            });
            let cut = match (q1, q2, q3) {
                (Some(_), Some(q2), Some(_)) => Some(b.s + (q2 - b.t)),
                (Some(q1), q2, None) => cap_len1.and_then(|cap| {
                    let e = q2.unwrap_or(end);
                    (e - q1 > cap).then(|| b.s + (q1 + cap - b.t))
                }),
                _ => None,
            };
            if let Some(p) = cut {
                splits += 1;
                if splits > split_cap {
                    return None;
                }
                self.do_split(id, p);
            }
        }
        Some(splits)
    }

    fn run_ff1_slack_bitset(&mut self, split_cap: usize) -> Option<usize> {
        self.work.clear();
        self.work.extend(0..self.bands.len() as u32);
        let mut splits = 0usize;
        let mut qs = std::mem::take(&mut self.qs);
        while let Some(id) = self.work.pop() {
            let b = self.bands[id as usize];
            qs.clear();
            let end = b.t + b.len;
            let mut cur = b.t + 1;
            while cur < end {
                match self.src_bits.next_set(cur) {
                    Some(q) if q < end => {
                        qs.push(q);
                        cur = q + 1;
                    }
                    _ => break,
                }
            }
            let c = qs.len();
            if c < 2 {
                continue;
            }
            let p_cut = if c >= 3 {
                b.s + (qs[c / 2] - b.t)
            } else {
                let p1 = b.s + (qs[0] - b.t);
                let p2 = b.s + (qs[1] - b.t);
                if let Some(th) = self.img_bits.next_set(p1).filter(|&t| t <= p2) {
                    th
                } else {
                    let mut best = (self.score_cut(id, b, &qs, p1), p1);
                    let sc2 = self.score_cut(id, b, &qs, p2);
                    if sc2 < best.0 {
                        best = (sc2, p2);
                    }
                    if best.0 > (1, 1) {
                        let mut th = self.img_bits.prev_set(p1).expect("img covers 0");
                        while th <= p2 {
                            let p_cand = p1.max(th);
                            if p_cand <= p2 {
                                let sc = self.score_cut(id, b, &qs, p_cand);
                                if sc < best.0 {
                                    best = (sc, p_cand);
                                    if sc <= (1, 1) {
                                        break;
                                    }
                                }
                            }
                            match self.img_bits.next_set(th + 1) {
                                Some(nt) if nt <= p2 => th = nt,
                                _ => break,
                            }
                        }
                    }
                    best.1
                }
            };
            splits += 1;
            if splits > split_cap {
                self.qs = qs;
                return None;
            }
            self.do_split(id, p_cut);
        }
        self.qs = qs;
        Some(splits)
    }

    fn build_sorted_and_rank(&mut self, k: u32) {
        let nwords = self.src_bits.nwords;
        self.rank_prefix.clear();
        self.rank_prefix.reserve(nwords);
        self.sorted.clear();
        self.sorted.reserve(self.bands.len());
        self.starts.clear();
        self.starts.reserve(self.bands.len() + 2);
        let mut acc = 0u32;
        for w in 0..nwords {
            self.rank_prefix.push(acc);
            let mut word = self.src_bits.words[w];
            acc += word.count_ones();
            let base = (w << 6) as u32;
            while word != 0 {
                let tz = word.trailing_zeros();
                let s = base + tz;
                if s < k {
                    self.starts.push(s);
                    self.sorted
                        .push(self.bands[self.src_id[s as usize] as usize]);
                }
                word &= word - 1;
            }
        }
        self.starts.push(k);
        self.starts.push(k);
    }
}

/// Write `move_d1_p64src` from `v4e`'s pieces using the reference `BTreeMap` worklist balancer.
pub fn write_move_d1_btree(
    ms: &mut MoveOnlineScratch,
    pieces: &mut Vec<Piece>,
    k: u32,
    rule: PrimaryRule,
    rep: &FlatSpanMap,
) -> bool {
    if k as usize >= (1 << 15) || rep.spans.len() > (1 << 14) {
        return false;
    }
    resolve_wild_pieces(pieces, rule, rep);
    let t_b0 = Instant::now();
    let b0 = pieces.len();
    let mut src: BTreeMap<u32, OnlineBand> = BTreeMap::new();
    let mut img: BTreeMap<u32, u32> = BTreeMap::new();
    ms.work.clear();
    ms.work.reserve(b0 * 2);
    for p in pieces.iter() {
        let s = p.start;
        let t = u32::from((s as u16).wrapping_add(p.delta));
        src.insert(
            s,
            OnlineBand {
                s,
                len: p.width,
                t,
                code: p.code,
            },
        );
        img.insert(t, s);
        ms.work.push(s);
    }
    let mut splits = 0usize;
    while let Some(s0) = ms.work.pop() {
        let b = src[&s0];
        let mut it = src.range(b.t + 1..b.t + b.len).map(|(&q, _)| q);
        let q1 = it.next();
        let q2 = it.next();
        let q3 = it.next();
        let cut = match (q1, q2, q3) {
            (Some(_), Some(q2), Some(_)) => Some(b.s + (q2 - b.t)),
            (Some(q1), q2, None) => {
                let end = q2.unwrap_or(b.t + b.len);
                (end - q1 > P64_LEN1_CAP).then(|| b.s + (q1 + P64_LEN1_CAP - b.t))
            }
            _ => None,
        };
        if let Some(p) = cut {
            let a_len = p - b.s;
            let a = OnlineBand {
                s: b.s,
                len: a_len,
                t: b.t,
                code: b.code,
            };
            let z = OnlineBand {
                s: p,
                len: b.len - a_len,
                t: b.t + a_len,
                code: b.code,
            };
            src.insert(a.s, a);
            src.insert(z.s, z);
            img.insert(z.t, z.s);
            splits += 1;
            if splits > 4 * b0 {
                return false;
            }
            ms.work.push(a.s);
            ms.work.push(z.s);
            if let Some((&th, &sh)) = img.range(..=p).next_back() {
                if th < p {
                    ms.work.push(sh);
                }
            }
        }
    }
    let t_b1 = Instant::now();

    let n_bands = src.len();
    if n_bands >= (1 << 15) {
        return false;
    }
    ms.sorted.clear();
    ms.sorted.extend(src.into_values());
    ms.starts.clear();
    ms.starts.extend(ms.sorted.iter().map(|b| b.s));
    ms.starts.push(k);
    ms.starts.push(k);
    let st_slice = &ms.starts[..n_bands];
    ms.rec_d1_src.clear();
    ms.rec_d1_src.reserve(n_bands);
    for b in &ms.sorted {
        let d = st_slice.partition_point(|&q| q <= b.t) - 1;
        let delta = (b.t.wrapping_sub(b.s)) & 0x7fff;
        let b1 = ms.starts[d + 1];
        let len1 = if b1 >= b.t + b.len {
            0
        } else {
            ms.starts[d + 2].min(b.t + b.len) - b1
        };
        let c1 = if b1 >= b.t + b.len {
            b.s + b.len
        } else {
            b.s + (b1 - b.t)
        };
        ms.rec_d1_src.push(
            u64::from(b.code)
                | (u64::from(delta) << 14)
                | ((d as u64) << 29)
                | (u64::from(c1) << 44)
                | (u64::from(len1) << 59),
        );
    }
    ms.x0 = match rule {
        PrimaryRule::Inside { mark_r } => (st_slice.partition_point(|&q| q <= mark_r) - 1) as u32,
        PrimaryRule::OutsideMeeting { r_dest, .. } => {
            (st_slice.partition_point(|&q| q <= r_dest) - 1) as u32
        }
        PrimaryRule::OutsideDisjoint { .. } => 0,
    };
    ms.k = k as usize;
    ms.rule = rule;
    let t_p1 = Instant::now();
    ms.last_balance_ns = t_b1.duration_since(t_b0).as_nanos() as u64;
    ms.last_pack_ns = t_p1.duration_since(t_b1).as_nanos() as u64;
    ms.last_splits = splits;
    ms.last_bands = n_bands;
    true
}

/// Write `move_d1_p64src` from `v4e`'s pieces using the flat two-level bitset worklist balancer.
pub fn write_move_d1_bitset(
    ms: &mut MoveOnlineScratch,
    pieces: &mut Vec<Piece>,
    k: u32,
    rule: PrimaryRule,
    rep: &FlatSpanMap,
) -> bool {
    if k as usize >= (1 << 15) || rep.spans.len() > (1 << 14) {
        return false;
    }
    resolve_wild_pieces(pieces, rule, rep);
    let t_b0 = Instant::now();
    let b0 = pieces.len();
    ms.init_bitset_from_pieces(pieces, k as usize);
    let Some(splits) = ms.run_d1_bitset(Some(P64_LEN1_CAP), 4 * b0) else {
        return false;
    };
    let t_b1 = Instant::now();

    let n_bands = ms.bands.len();
    if n_bands >= (1 << 15) {
        return false;
    }
    ms.build_sorted_and_rank(k);
    ms.rec_d1_src.clear();
    ms.rec_d1_src.reserve(n_bands);
    for i in 0..n_bands {
        let b = ms.sorted[i];
        let d = ms.band_of_rank(b.t) as usize;
        let delta = (b.t.wrapping_sub(b.s)) & 0x7fff;
        let b1 = ms.starts[d + 1];
        let len1 = if b1 >= b.t + b.len {
            0
        } else {
            ms.starts[d + 2].min(b.t + b.len) - b1
        };
        let c1 = if b1 >= b.t + b.len {
            b.s + b.len
        } else {
            b.s + (b1 - b.t)
        };
        ms.rec_d1_src.push(
            u64::from(b.code)
                | (u64::from(delta) << 14)
                | ((d as u64) << 29)
                | (u64::from(c1) << 44)
                | (u64::from(len1) << 59),
        );
    }
    ms.x0 = match rule {
        PrimaryRule::Inside { mark_r } => ms.band_of_rank(mark_r),
        PrimaryRule::OutsideMeeting { r_dest, .. } => ms.band_of_rank(r_dest),
        PrimaryRule::OutsideDisjoint { .. } => 0,
    };
    ms.k = k as usize;
    ms.rule = rule;
    let t_p1 = Instant::now();
    ms.last_balance_ns = t_b1.duration_since(t_b0).as_nanos() as u64;
    ms.last_pack_ns = t_p1.duration_since(t_b1).as_nanos() as u64;
    ms.last_splits = splits;
    ms.last_bands = n_bands;
    true
}

/// Write `move_ff1_struct_src` from `v4e`'s pieces using flat bitset `ff1_d1_then_slack`.
pub fn write_move_ff1_bitset(
    ms: &mut MoveOnlineScratch,
    pieces: &mut Vec<Piece>,
    k: u32,
    rule: PrimaryRule,
    rep: &FlatSpanMap,
) -> bool {
    if k as usize >= u16::MAX as usize || rep.spans.len() > u16::MAX as usize {
        return false;
    }
    resolve_wild_pieces(pieces, rule, rep);
    let t_b0 = Instant::now();
    let b0 = pieces.len();
    ms.init_bitset_from_pieces(pieces, k as usize);
    let Some(sp1) = ms.run_d1_bitset(None, 8 * b0) else {
        return false;
    };
    let Some(sp2) = ms.run_ff1_slack_bitset(8 * b0 - sp1) else {
        return false;
    };
    let splits = sp1 + sp2;
    let t_b1 = Instant::now();

    let n_bands = ms.bands.len();
    if n_bands > u16::MAX as usize {
        return false;
    }
    ms.build_sorted_and_rank(k);
    ms.entries_ff1_src.clear();
    ms.entries_ff1_src.reserve(n_bands);
    for i in 0..n_bands {
        let b = ms.sorted[i];
        let d = ms.band_of_rank(b.t) as usize;
        let delta = (b.t as u16).wrapping_sub(b.s as u16);
        let next_start = ms.starts[d + 1];
        let c1 = if next_start < b.t + b.len {
            (b.s + (next_start - b.t)) as u16
        } else {
            u16::MAX
        };
        ms.entries_ff1_src.push(Ff1Entry {
            code: b.code as u16,
            delta,
            dest: d as u16,
            c1,
        });
    }
    ms.x0 = match rule {
        PrimaryRule::Inside { mark_r } => ms.band_of_rank(mark_r),
        PrimaryRule::OutsideMeeting { r_dest, .. } => ms.band_of_rank(r_dest),
        PrimaryRule::OutsideDisjoint { .. } => 0,
    };
    ms.k = k as usize;
    ms.rule = rule;
    let t_p1 = Instant::now();
    ms.last_balance_ns = t_b1.duration_since(t_b0).as_nanos() as u64;
    ms.last_pack_ns = t_p1.duration_since(t_b1).as_nanos() as u64;
    ms.last_splits = splits;
    ms.last_bands = n_bands;
    true
}

/// Exhaustive per-row structural check for exactness tests (never called during timing).
pub fn verify_move_rows_exact(ms: &MoveOnlineScratch, is_ff1: bool) {
    let n_bands = ms.sorted.len();
    let st = &ms.starts[..n_bands];
    for (x, b) in ms.sorted.iter().enumerate() {
        for r in b.s..b.s + b.len {
            let want_r = b.t + (r - b.s);
            let want_x = st.partition_point(|&q| q <= want_r) - 1;
            if is_ff1 {
                let e = ms.entries_ff1_src[x];
                let r2 = (r as u16).wrapping_add(e.delta);
                let x2 = usize::from(e.dest) + usize::from((r as u16) >= e.c1);
                assert_eq!(u32::from(r2), want_r, "ff1 row mismatch r={r}");
                assert_eq!(x2, want_x, "ff1 band mismatch r={r}");
            } else {
                let e = ms.rec_d1_src[x];
                let r2 = (r + ((e >> 14) as u32 & 0x7fff)) & 0x7fff;
                let d = ((e >> 29) & 0x7fff) as usize;
                let c1 = (e >> 44) as u32 & 0x7fff;
                let c2 = c1 + (e >> 59) as u32;
                let x2 = d + usize::from(r >= c1) + usize::from(r >= c2);
                assert_eq!(r2, want_r, "d1 row mismatch r={r}");
                assert_eq!(x2, want_x, "d1 band mismatch r={r}");
            }
        }
    }
}

#[inline(never)]
pub fn consume_move_d1_p64src_online(
    ms: &MoveOnlineScratch,
    dict: &FlatSpanMap,
    out: &mut Vec<u8>,
) {
    let n = ms.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let rec = &ms.rec_d1_src;
    let spans = &dict.spans;
    let spelling = &dict.spelling;

    match ms.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r;
            let mut x = ms.x0 as usize;
            let stop = r;
            for _ in 0..ms.k {
                let e = rec[x];
                let r2 = (r + ((e >> 14) as u32 & 0x7fff)) & 0x7fff;
                let d = ((e >> 29) & 0x7fff) as usize;
                let c1 = (e >> 44) as u32 & 0x7fff;
                let c2 = c1 + (e >> 59) as u32;
                x = d + usize::from(r >= c1) + usize::from(r >= c2);
                r = r2;
                let sp = spans[(e & 0x3fff) as usize];
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at >= n {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32(
                spelling,
                s2_span as u32 as usize,
                (s2_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_dest;
            let mut x = ms.x0 as usize;
            let stop = r_split;
            for _ in 0..ms.k {
                if r == stop || at >= n {
                    break;
                }
                let e = rec[x];
                let r2 = (r + ((e >> 14) as u32 & 0x7fff)) & 0x7fff;
                let d = ((e >> 29) & 0x7fff) as usize;
                let c1 = (e >> 44) as u32 & 0x7fff;
                let c2 = c1 + (e >> 59) as u32;
                x = d + usize::from(r >= c1) + usize::from(r >= c2);
                r = r2;
                let sp = spans[(e & 0x3fff) as usize];
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
            if r == stop && at < n {
                copy_chunks_32(
                    spelling,
                    s1_span as u32 as usize,
                    (s1_span >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
pub fn consume_move_ff1_struct_src_online(
    ms: &MoveOnlineScratch,
    dict: &FlatSpanMap,
    out: &mut Vec<u8>,
) {
    let n = ms.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let entries = &ms.entries_ff1_src;
    let spans = &dict.spans;
    let spelling = &dict.spelling;

    match ms.rule {
        PrimaryRule::Inside { mark_r } => {
            let mut r = mark_r as u16;
            let mut x = ms.x0 as usize;
            let stop = r;
            for _ in 0..ms.k {
                let e = entries[x];
                let r2 = r.wrapping_add(e.delta);
                x = usize::from(e.dest) + usize::from(r >= e.c1);
                r = r2;
                let sp = spans[usize::from(e.code)];
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
                if r == stop || at >= n {
                    break;
                }
            }
        }
        PrimaryRule::OutsideMeeting {
            r_split,
            r_dest,
            s1_span,
            s2_span,
        } => {
            copy_chunks_32(
                spelling,
                s2_span as u32 as usize,
                (s2_span >> 32) as usize,
                out,
                &mut at,
            );
            let mut r = r_dest as u16;
            let mut x = ms.x0 as usize;
            let stop = r_split as u16;
            for _ in 0..ms.k {
                if r == stop || at >= n {
                    break;
                }
                let e = entries[x];
                let r2 = r.wrapping_add(e.delta);
                x = usize::from(e.dest) + usize::from(r >= e.c1);
                r = r2;
                let sp = spans[usize::from(e.code)];
                copy_chunks_32(
                    spelling,
                    sp as u32 as usize,
                    (sp >> 32) as usize,
                    out,
                    &mut at,
                );
            }
            if r == stop && at < n {
                copy_chunks_32(
                    spelling,
                    s1_span as u32 as usize,
                    (s1_span >> 32) as usize,
                    out,
                    &mut at,
                );
            }
        }
        PrimaryRule::OutsideDisjoint { self_span } => {
            copy_chunks_32(
                spelling,
                self_span as u32 as usize,
                (self_span >> 32) as usize,
                out,
                &mut at,
            );
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}
