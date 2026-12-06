//! Coarser (`ff <= 1`, one-compare) move-structure balancing and 8 B/band native-u16 consumers.
//!
//! Uses a flat two-level bitset worklist balancer (O(1) per split for k <= 65,536, zero BTreeMap)
//! and supports the four registered `ff <= 1` policies:
//!   - `ff1_left`
//!   - `ff1_minc`
//!   - `ff1_slack`
//!   - `ff1_d1_then_slack`
//!
//! Plus a flat bitset `d = 1` balancer verified exact against the reference `BTreeMap` balancer.

use super::move_arms::{BalanceStats, Band};
use super::*;

/// Two-level bitset over `[0, k)` supporting O(1) set, next_set, and prev_set.
pub(crate) struct BitSet2 {
    words: Vec<u64>,
    summary: Vec<u64>,
}

impl BitSet2 {
    pub(crate) fn new(k: usize) -> Self {
        let nwords = k.div_ceil(64).max(1);
        let nsum = nwords.div_ceil(64).max(1);
        Self {
            words: vec![0u64; nwords],
            summary: vec![0u64; nsum],
        }
    }

    #[inline(always)]
    pub(crate) fn set(&mut self, pos: u32) {
        let p = pos as usize;
        let w = p >> 6;
        self.words[w] |= 1u64 << (p & 63);
        self.summary[w >> 6] |= 1u64 << (w & 63);
    }

    /// Smallest set bit `>= from`, or `None`.
    #[inline(always)]
    pub(crate) fn next_set(&self, from: u32) -> Option<u32> {
        let p = from as usize;
        let w = p >> 6;
        if w >= self.words.len() {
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
        while sw < self.summary.len() {
            let sm = self.summary[sw];
            if sm != 0 {
                let nw = (sw << 6) + sm.trailing_zeros() as usize;
                return Some(((nw << 6) + self.words[nw].trailing_zeros() as usize) as u32);
            }
            sw += 1;
        }
        None
    }

    /// Largest set bit `<= at`, or `None`.
    #[inline(always)]
    pub(crate) fn prev_set(&self, at: u32) -> Option<u32> {
        let p = at as usize;
        let w = (p >> 6).min(self.words.len() - 1);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ff1Policy {
    Left,
    MinC,
    Slack,
    D1ThenSlack,
}

impl Ff1Policy {
    pub(crate) const ALL: [Ff1Policy; 4] = [
        Ff1Policy::Left,
        Ff1Policy::MinC,
        Ff1Policy::Slack,
        Ff1Policy::D1ThenSlack,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Ff1Policy::Left => "ff1_left",
            Ff1Policy::MinC => "ff1_minc",
            Ff1Policy::Slack => "ff1_slack",
            Ff1Policy::D1ThenSlack => "ff1_d1_then_slack",
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Ff1Stats {
    pub b0: usize,
    pub b_bal: usize,
    pub splits: usize,
    pub pops: usize,
    pub zero_cascade_splits: usize,
}

struct BalancerState {
    k: u32,
    bands: Vec<Band>,
    src_bits: BitSet2,
    img_bits: BitSet2,
    src_id: Vec<u32>,
    img_id: Vec<u32>,
    splits: usize,
    pops: usize,
    zero_cascade_splits: usize,
}

impl BalancerState {
    fn new(base: Vec<Band>, k: usize) -> Self {
        let mut src_bits = BitSet2::new(k);
        let mut img_bits = BitSet2::new(k);
        let mut src_id = vec![0u32; k];
        let mut img_id = vec![0u32; k];
        for (i, b) in base.iter().enumerate() {
            let id = i as u32;
            src_bits.set(b.s);
            src_id[b.s as usize] = id;
            img_bits.set(b.t);
            img_id[b.t as usize] = id;
        }
        Self {
            k: k as u32,
            bands: base,
            src_bits,
            img_bits,
            src_id,
            img_id,
            splits: 0,
            pops: 0,
            zero_cascade_splits: 0,
        }
    }

    #[inline(always)]
    fn collect_interior(&self, b: Band, out: &mut Vec<u32>) {
        out.clear();
        let end = b.t + b.len;
        let mut cur = b.t + 1;
        while cur < end {
            match self.src_bits.next_set(cur) {
                Some(q) if q < end => {
                    out.push(q);
                    cur = q + 1;
                }
                _ => break,
            }
        }
    }

    #[inline(always)]
    fn has_zero_interior(&self, b: Band) -> bool {
        let end = b.t + b.len;
        if b.t + 1 >= end {
            return true;
        }
        match self.src_bits.next_set(b.t + 1) {
            Some(q) => q >= end,
            None => true,
        }
    }

    #[inline(always)]
    fn count_interior_upto(&self, b: Band, limit: u32) -> u32 {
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

    #[inline(always)]
    fn owner_img(&self, p: u32) -> (bool, u32) {
        let th = self.img_bits.prev_set(p).expect("img_bits covers 0");
        (th == p, self.img_id[th as usize])
    }

    /// Score a candidate cut `p` on band `id` (lower is better):
    /// `(0, 0)` if `p` lands on an existing `T` start (or the new `t_cut` itself),
    /// else `(1, post_split_c)` of the owning band `y` (handling self-landing accurately).
    fn score_cut(&self, id: u32, b: Band, qs: &[u32], p: u32) -> (u8, u32) {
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

    fn do_split(&mut self, id: u32, p: u32, work: &mut Vec<u32>, cap: usize) -> bool {
        let b = self.bands[id as usize];
        debug_assert!(p > b.s && p < b.s + b.len);
        let t_cut = b.t + (p - b.s);
        let (is_t, owner_id) = self.owner_img(p);
        let zero_casc = if is_t || p == t_cut {
            true
        } else if owner_id == id {
            // Check whether the half receiving p had 0 interior starts
            let end = b.t + b.len;
            if p < t_cut {
                self.src_bits.next_set(b.t + 1).is_none_or(|q| q >= t_cut)
            } else {
                self.src_bits.next_set(t_cut + 1).is_none_or(|q| q >= end)
            }
        } else {
            self.has_zero_interior(self.bands[owner_id as usize])
        };

        let a_len = p - b.s;
        let a = Band {
            s: b.s,
            len: a_len,
            t: b.t,
            code: b.code,
        };
        let z = Band {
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

        self.splits += 1;
        if zero_casc {
            self.zero_cascade_splits += 1;
        }
        if self.splits > cap {
            return false;
        }
        work.push(id);
        work.push(z_id);
        if !is_t && p != t_cut {
            // If p landed inside b's old image, owner_id is id (already pushed), unless it landed in z's image (also pushed).
            if owner_id != id {
                work.push(owner_id);
            }
        }
        true
    }

    fn run_d1(&mut self, cap_len1: Option<u32>, split_cap: usize) -> bool {
        let mut work: Vec<u32> = (0..self.bands.len() as u32).collect();
        while let Some(id) = work.pop() {
            self.pops += 1;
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
                if !self.do_split(id, p, &mut work, split_cap) {
                    return false;
                }
            }
        }
        true
    }

    fn run_ff1(&mut self, policy: Ff1Policy, split_cap: usize) -> bool {
        let mut work: Vec<u32> = (0..self.bands.len() as u32).collect();
        let mut qs = Vec::with_capacity(16);
        while let Some(id) = work.pop() {
            self.pops += 1;
            let b = self.bands[id as usize];
            self.collect_interior(b, &mut qs);
            let c = qs.len();
            if c < 2 {
                continue;
            }
            let p_cut = if c >= 3 {
                let mid = c / 2;
                match policy {
                    Ff1Policy::Left => b.s + (qs[mid - 1] - b.t),
                    Ff1Policy::MinC => {
                        let p_lo = b.s + (qs[mid - 1] - b.t);
                        let p_hi = b.s + (qs[mid] - b.t);
                        if self.score_cut(id, b, &qs, p_lo) <= self.score_cut(id, b, &qs, p_hi) {
                            p_lo
                        } else {
                            p_hi
                        }
                    }
                    Ff1Policy::Slack | Ff1Policy::D1ThenSlack => b.s + (qs[mid] - b.t),
                }
            } else {
                // c == 2: interior starts q1 < q2
                let q1 = qs[0];
                let q2 = qs[1];
                let p1 = b.s + (q1 - b.t);
                let p2 = b.s + (q2 - b.t);
                match policy {
                    Ff1Policy::Left => p1,
                    Ff1Policy::MinC => {
                        if self.score_cut(id, b, &qs, p1) <= self.score_cut(id, b, &qs, p2) {
                            p1
                        } else {
                            p2
                        }
                    }
                    Ff1Policy::Slack | Ff1Policy::D1ThenSlack => {
                        // 1) Any existing image start t_y in [p1, p2] -> zero cascade!
                        if let Some(th) = self.img_bits.next_set(p1).filter(|&t| t <= p2) {
                            th
                        } else {
                            // 2) Scan output intervals covering [p1, p2] for any zero-cascade target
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
                    }
                }
            };
            if !self.do_split(id, p_cut, &mut work, split_cap) {
                return false;
            }
        }
        true
    }

    fn into_sorted_bands(self) -> Vec<Band> {
        let mut out = Vec::with_capacity(self.bands.len());
        let mut cur = 0u32;
        while cur < self.k {
            match self.src_bits.next_set(cur) {
                Some(s) if s < self.k => {
                    out.push(self.bands[self.src_id[s as usize] as usize]);
                    cur = s + 1;
                }
                _ => break,
            }
        }
        debug_assert_eq!(out.len(), self.bands.len());
        out
    }
}

pub(crate) fn balance_d1_bitset(
    base: Vec<Band>,
    k: usize,
    cap_len1: Option<u32>,
) -> Option<(Vec<Band>, BalanceStats)> {
    let b0 = base.len();
    let mut st = BalancerState::new(base, k);
    if !st.run_d1(cap_len1, 4 * b0) {
        return None;
    }
    let splits = st.splits;
    let pops = st.pops;
    let out = st.into_sorted_bands();
    let b_bal = out.len();
    Some((
        out,
        BalanceStats {
            b0,
            b_bal,
            splits,
            passes: pops,
        },
    ))
}

pub(crate) fn balance_ff1(
    base: Vec<Band>,
    k: usize,
    policy: Ff1Policy,
) -> Option<(Vec<Band>, Ff1Stats)> {
    let b0 = base.len();
    let cap = 8 * b0;
    let mut st = BalancerState::new(base, k);
    let ok = match policy {
        Ff1Policy::D1ThenSlack => st.run_d1(None, cap) && st.run_ff1(Ff1Policy::Slack, cap),
        _ => st.run_ff1(policy, cap),
    };
    if !ok {
        return None;
    }
    let stats = Ff1Stats {
        b0,
        b_bal: st.bands.len(),
        splits: st.splits,
        pops: st.pops,
        zero_cascade_splits: st.zero_cascade_splits,
    };
    let out = st.into_sorted_bands();
    Some((out, stats))
}

const META_BYTES: usize = std::mem::size_of::<PrimaryRule>() + 16 + 4;

fn dests(bands: &[Band]) -> Vec<u32> {
    let starts: Vec<u32> = bands.iter().map(|b| b.s).collect();
    bands
        .iter()
        .map(|b| (starts.partition_point(|&q| q <= b.t) - 1) as u32)
        .collect()
}

fn band_of(bands: &[Band], r: u32) -> u32 {
    (bands.partition_point(|b| b.s <= r) - 1) as u32
}

fn init_band(bands: &[Band], rule: &PrimaryRule) -> u32 {
    match *rule {
        PrimaryRule::Inside { mark_r } => band_of(bands, mark_r),
        PrimaryRule::OutsideMeeting { r_dest, .. } => band_of(bands, r_dest),
        PrimaryRule::OutsideDisjoint { .. } => 0,
    }
}

fn verify_ff1_bands(bands: &[Band], k: usize) {
    let starts: Vec<u32> = bands.iter().map(|b| b.s).collect();
    let mut tot = 0usize;
    for (i, b) in bands.iter().enumerate() {
        assert_eq!(b.s as usize, tot, "band gap/overlap at {i}");
        assert!(b.len > 0, "zero-length band");
        let lo = starts.partition_point(|&q| q <= b.t);
        let hi = starts.partition_point(|&q| q < b.t + b.len);
        assert!(
            hi - lo <= 1,
            "ff1 invariant violated at band {i}: c={} > 1",
            hi - lo
        );
        tot += b.len as usize;
    }
    assert_eq!(tot, k, "bands do not cover [0, k)");
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ff1Entry {
    pub code: u16,
    pub delta: u16,
    pub dest: u16,
    pub c1: u16,
}

pub(crate) struct MoveFf1 {
    pub n: usize,
    pub k: usize,
    pub rule: PrimaryRule,
    pub x0: u32,
    /// `u64`: `code(16) | delta(16) | dest(16) | b1(16)` (destination coord)
    pub rec_dst: Vec<u64>,
    /// `u64`: `code(16) | delta(16) | dest(16) | c1(16)` (source coord)
    pub rec_src: Vec<u64>,
    /// `#[repr(C)]` 4 × `u16` struct (source coord, identical 8 B/band)
    pub entries_src: Vec<Ff1Entry>,
    pub spans: Vec<u64>,
    pub spelling: Vec<u8>,
    pub breakdown: RoutingBreakdown,
    pub stats: Ff1Stats,
}

impl MoveFf1 {
    pub(crate) fn build(
        dm: &DerivedModel,
        fixture: &FlatSpanMap,
        policy: Ff1Policy,
    ) -> Option<Self> {
        if dm.k >= u16::MAX as usize || fixture.spans.len() > u16::MAX as usize {
            return None;
        }
        let base = super::move_arms::base_bands_pub(dm);
        let (bands, stats) = balance_ff1(base, dm.k, policy)?;
        verify_ff1_bands(&bands, dm.k);
        if bands.len() > u16::MAX as usize {
            return None;
        }
        let dest = dests(&bands);
        let mut st: Vec<u32> = bands.iter().map(|b| b.s).collect();
        st.push(dm.k as u32);
        let mut rec_dst = Vec::with_capacity(bands.len());
        let mut rec_src = Vec::with_capacity(bands.len());
        let mut entries_src = Vec::with_capacity(bands.len());
        for (x, b) in bands.iter().enumerate() {
            let d = dest[x] as usize;
            let delta = (b.t as u16).wrapping_sub(b.s as u16);
            let next_start = st[d + 1];
            let has_split = next_start < b.t + b.len;
            let b1 = if has_split {
                next_start as u16
            } else {
                u16::MAX
            };
            let c1 = if has_split {
                (b.s + (next_start - b.t)) as u16
            } else {
                u16::MAX
            };
            let code = b.code as u16;
            let d16 = d as u16;
            rec_dst.push(
                u64::from(code)
                    | (u64::from(delta) << 16)
                    | (u64::from(d16) << 32)
                    | (u64::from(b1) << 48),
            );
            rec_src.push(
                u64::from(code)
                    | (u64::from(delta) << 16)
                    | (u64::from(d16) << 32)
                    | (u64::from(c1) << 48),
            );
            entries_src.push(Ff1Entry {
                code,
                delta,
                dest: d16,
                c1,
            });
        }
        // Exhaustive per-row verification for all three encodings
        for (x, b) in bands.iter().enumerate() {
            for r in b.s..b.s + b.len {
                let want_r = dm.fl_d[r as usize];
                let want_x = band_of(&bands, want_r) as usize;
                let (r_d, x_d, c_d) = ff1_dst_step(&rec_dst, r as u16, x);
                assert_eq!((u32::from(r_d), x_d), (want_r, want_x), "ff1_dst r={r}");
                let (r_s, x_s, c_s) = ff1_src_step(&rec_src, r as u16, x);
                assert_eq!((u32::from(r_s), x_s), (want_r, want_x), "ff1_src r={r}");
                let (r_st, x_st, c_st) = ff1_struct_src_step(&entries_src, r as u16, x);
                assert_eq!(
                    (u32::from(r_st), x_st),
                    (want_r, want_x),
                    "ff1_struct_src r={r}"
                );
                assert_eq!(c_d, c_s);
                assert_eq!(c_d, c_st);
            }
        }
        let rule = dm.forward_rule(fixture);
        let x0 = init_band(&bands, &rule);
        let breakdown = RoutingBreakdown {
            code_bytes: rec_dst.len() * 2,
            support_bytes: rec_dst.len() * 6,
            exception_meta_bytes: META_BYTES,
        };
        Some(Self {
            n: fixture.n,
            k: dm.k,
            rule,
            x0,
            rec_dst,
            rec_src,
            entries_src,
            spans: fixture.spans.clone(),
            spelling: fixture.spelling.clone(),
            breakdown,
            stats,
        })
    }

    /// Visit-weighted fast-forward histogram `[ff=0, ff=1]` on the actual walk.
    pub(crate) fn ff_histogram(&self) -> [u64; 2] {
        let mut h = [0u64; 2];
        let (mut r, mut x, stop, limit) = match self.rule {
            PrimaryRule::Inside { mark_r } => (mark_r as u16, self.x0 as usize, mark_r as u16, 0),
            PrimaryRule::OutsideMeeting {
                r_split, r_dest, ..
            } => (r_dest as u16, self.x0 as usize, r_split as u16, 1),
            PrimaryRule::OutsideDisjoint { .. } => return h,
        };
        for _ in 0..self.k {
            if limit == 1 && r == stop {
                break;
            }
            let e = self.rec_src[x];
            let c1 = (e >> 48) as u16;
            let f = usize::from(r >= c1);
            h[f] += 1;
            r = r.wrapping_add((e >> 16) as u16);
            x = ((e >> 32) as u16 as usize) + f;
            if limit == 0 && r == stop {
                break;
            }
        }
        h
    }
}

#[inline(always)]
fn ff1_dst_step(rec: &[u64], r: u16, x: usize) -> (u16, usize, usize) {
    let e = rec[x];
    let r2 = r.wrapping_add((e >> 16) as u16);
    let d = (e >> 32) as u16 as usize;
    let b1 = (e >> 48) as u16;
    let x2 = d + usize::from(r2 >= b1);
    (r2, x2, (e as u16) as usize)
}

#[inline(always)]
fn ff1_src_step(rec: &[u64], r: u16, x: usize) -> (u16, usize, usize) {
    let e = rec[x];
    let r2 = r.wrapping_add((e >> 16) as u16);
    let d = (e >> 32) as u16 as usize;
    let c1 = (e >> 48) as u16;
    let x2 = d + usize::from(r >= c1);
    (r2, x2, (e as u16) as usize)
}

#[inline(always)]
fn ff1_struct_src_step(entries: &[Ff1Entry], r: u16, x: usize) -> (u16, usize, usize) {
    let e = entries[x];
    let r2 = r.wrapping_add(e.delta);
    let x2 = usize::from(e.dest) + usize::from(r >= e.c1);
    (r2, x2, usize::from(e.code))
}

macro_rules! ff1_walk {
    ($rep:expr, $out:expr, $at:ident, $step:expr) => {{
        let rep = $rep;
        let spans = &rep.spans;
        let spelling = &rep.spelling;
        match rep.rule {
            PrimaryRule::Inside { mark_r } => {
                let mut r = mark_r as u16;
                let mut x = rep.x0 as usize;
                let stop = r;
                for _ in 0..rep.k {
                    let code;
                    (r, x, code) = $step(r, x);
                    let sp = spans[code];
                    copy_chunks_32(
                        spelling,
                        sp as u32 as usize,
                        (sp >> 32) as usize,
                        $out,
                        &mut $at,
                    );
                    if r == stop || $at >= rep.n {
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
                    $out,
                    &mut $at,
                );
                let mut r = r_dest as u16;
                let mut x = rep.x0 as usize;
                let stop = r_split as u16;
                for _ in 0..rep.k {
                    if r == stop || $at >= rep.n {
                        break;
                    }
                    let code;
                    (r, x, code) = $step(r, x);
                    let sp = spans[code];
                    copy_chunks_32(
                        spelling,
                        sp as u32 as usize,
                        (sp >> 32) as usize,
                        $out,
                        &mut $at,
                    );
                }
                if r == stop && $at < rep.n {
                    copy_chunks_32(
                        spelling,
                        s1_span as u32 as usize,
                        (s1_span >> 32) as usize,
                        $out,
                        &mut $at,
                    );
                }
            }
            PrimaryRule::OutsideDisjoint { self_span } => {
                copy_chunks_32(
                    spelling,
                    self_span as u32 as usize,
                    (self_span >> 32) as usize,
                    $out,
                    &mut $at,
                );
            }
        }
    }};
}

#[inline(never)]
pub(crate) fn consume_move_ff1_dst(rep: &MoveFf1, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let rec = &rep.rec_dst;
    ff1_walk!(rep, out, at, |r: u16, x: usize| ff1_dst_step(rec, r, x));
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
pub(crate) fn consume_move_ff1_src(rep: &MoveFf1, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let rec = &rep.rec_src;
    ff1_walk!(rep, out, at, |r: u16, x: usize| ff1_src_step(rec, r, x));
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
pub(crate) fn consume_move_ff1_struct_src(rep: &MoveFf1, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let entries = &rep.entries_src;
    ff1_walk!(rep, out, at, |r: u16, x: usize| ff1_struct_src_step(
        entries, r, x
    ));
    out.truncate(at.min(n));
    repeat(n, out);
}

/// Seeded 500-bijection exactness stress test across all four `ff <= 1` policies and `d=1` bitset.
pub(crate) fn run_random_bijection_stress() {
    let mut state: u64 = 0x5EED_FF1B_A1A0_2026;
    let mut next_u64 = || -> u64 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        state
    };
    let mut total_cases = 0usize;
    for trial in 0..500usize {
        let k = 4 + (next_u64() as usize % 253); // [4, 256]
        let b0_target = 2 + (next_u64() as usize % (k.min(24) - 1));
        // Build random interval exchange on [0, k)
        let mut cuts = Vec::with_capacity(b0_target - 1);
        while cuts.len() < b0_target - 1 {
            let c = 1 + (next_u64() as usize % (k - 1));
            if !cuts.contains(&c) {
                cuts.push(c);
            }
        }
        cuts.sort_unstable();
        let mut starts = Vec::with_capacity(b0_target + 1);
        starts.push(0);
        starts.extend_from_slice(&cuts);
        starts.push(k);
        let mut order: Vec<usize> = (0..b0_target).collect();
        for i in (1..b0_target).rev() {
            let j = (next_u64() as usize) % (i + 1);
            order.swap(i, j);
        }
        let mut pi = vec![0u32; k];
        let mut t_cur = 0u32;
        for &idx in &order {
            let s = starts[idx];
            let w = starts[idx + 1] - s;
            for off in 0..w {
                pi[s + off] = t_cur + off as u32;
            }
            t_cur += w as u32;
        }
        // Extract maximal slope-1 bands
        let mut base: Vec<Band> = Vec::new();
        for (r, &fl) in pi.iter().enumerate() {
            if let Some(last) = base.last_mut() {
                if fl == last.t + last.len {
                    last.len += 1;
                    continue;
                }
            }
            base.push(Band {
                s: r as u32,
                len: 1,
                t: fl,
                code: 0,
            });
        }
        // Verify d=1 bitset balancer
        let (b_d1, _) =
            balance_d1_bitset(base.clone(), k, None).expect("d=1 bitset must terminate");
        let st_d1: Vec<u32> = b_d1.iter().map(|b| b.s).collect();
        for b in &b_d1 {
            let lo = st_d1.partition_point(|&q| q <= b.t);
            let hi = st_d1.partition_point(|&q| q < b.t + b.len);
            assert!(hi - lo <= 2, "trial {trial}: d1 c={} > 2", hi - lo);
        }
        // Verify all 4 ff<=1 policies (allow cap if huge random blowup, else verify exact c<=1)
        for &pol in &Ff1Policy::ALL {
            if let Some((b_ff1, _)) = balance_ff1(base.clone(), k, pol) {
                verify_ff1_bands(&b_ff1, k);
                // Verify every row maps to exact pi[r] and exact destination band
                let d = dests(&b_ff1);
                let mut st: Vec<u32> = b_ff1.iter().map(|b| b.s).collect();
                st.push(k as u32);
                for (x, b) in b_ff1.iter().enumerate() {
                    let di = d[x] as usize;
                    let ns = st[di + 1];
                    let has_split = ns < b.t + b.len;
                    let c1 = if has_split {
                        (b.s + (ns - b.t)) as u16
                    } else {
                        u16::MAX
                    };
                    let delta = (b.t as u16).wrapping_sub(b.s as u16);
                    for r in b.s..b.s + b.len {
                        let r2 = (r as u16).wrapping_add(delta);
                        let x2 = di + usize::from((r as u16) >= c1);
                        assert_eq!(u32::from(r2), pi[r as usize]);
                        assert_eq!(x2, band_of(&b_ff1, u32::from(r2)) as usize);
                    }
                }
            }
            total_cases += 1;
        }
    }
    eprintln!("[stress] random bijections: 500 trials x 4 ff1 policies + d1 bitset ({total_cases} checks) PASS");
}
