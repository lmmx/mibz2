//! Move structures (Nishimoto–Tabei) over the derived run-coded column's bands.
//!
//! The walk state is `(r, x)`: the derived row `r ∈ [0, k)` and the band `x` that contains it.
//! One step emits band `x`'s word, moves `r' = r + delta[x]` (exact on the whole band because
//! every band is an equal-word slope-1 piece of `FL_D`), and finds the band of `r'` from the
//! destination band `dest[x]` (the band containing the image of `x`'s first row) plus a
//! fast-forward over the input band starts lying inside `x`'s image.
//!
//! `d = 1` balancing leaves at most two such interior starts, so the fast-forward is
//! `x' = dest + [r' >= b1] + [r' >= b2]` with the two bounds stored in `x`'s own record: one
//! dependent load per anchor.

use super::*;

/// One band in derived-row coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Band {
    /// first source row
    pub(crate) s: u32,
    pub(crate) len: u32,
    /// image of `s` under `FL_D`
    pub(crate) t: u32,
    /// fixture word code
    pub(crate) code: u32,
}

pub(crate) fn base_bands_pub(dm: &DerivedModel) -> Vec<Band> {
    base_bands(dm)
}

/// Maximal equal-word slope-1 pieces of `FL_D`, exactly as `DerivedSelectRleU8::build` forms them.
fn base_bands(dm: &DerivedModel) -> Vec<Band> {
    let mut bands: Vec<Band> = Vec::new();
    let mut cur_d = 0usize;
    let mut prev_d = usize::MAX;
    let mut prev_fl = usize::MAX;
    for r in 0..dm.k {
        while r >= dm.c_d[cur_d + 1] as usize {
            cur_d += 1;
        }
        let fl = dm.fl_d[r] as usize;
        let same_band = cur_d == prev_d && fl == prev_fl.wrapping_add(1);
        if same_band {
            bands.last_mut().unwrap().len += 1;
        } else {
            bands.push(Band {
                s: r as u32,
                len: 1,
                t: fl as u32,
                code: dm.d_to_fixture_code[cur_d].unwrap_or(0),
            });
        }
        prev_d = cur_d;
        prev_fl = fl;
    }
    assert_eq!(bands.len(), dm.runs_l_d);
    bands
}

/// Interior input starts strictly inside `(t, t + len)` of a band, from the sorted start list.
fn interior(starts: &[u32], b: &Band) -> (usize, usize) {
    let lo = starts.partition_point(|&q| q <= b.t);
    let hi = starts.partition_point(|&q| q < b.t + b.len);
    (lo, hi)
}

fn split_at(b: &Band, p: u32) -> (Band, Band) {
    debug_assert!(p > b.s && p < b.s + b.len);
    let a_len = p - b.s;
    (
        Band {
            s: b.s,
            len: a_len,
            t: b.t,
            code: b.code,
        },
        Band {
            s: p,
            len: b.len - a_len,
            t: b.t + a_len,
            code: b.code,
        },
    )
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct BalanceStats {
    pub b0: usize,
    pub b_bal: usize,
    pub splits: usize,
    pub passes: usize,
}

/// Split until every band's image holds `c <= 2` interior starts (`d = 1`), and, when
/// `cap_len1` is set, the overlap of the image with band `dest + 1` is at most `cap_len1`.
///
/// Worklist form: images of the bands partition `[0, k)` (`FL_D` is a bijection and every band
/// is slope 1), so a new start `p` lies strictly inside the image of at most one band, which is
/// the only band re-queued besides the two halves. Returns `None` when more than `4 * B_0`
/// splits are needed (registered non-constructibility bound for the capped variant; the pure
/// `d = 1` rule is bounded by `B_0 / 2` by the balancing theorem).
fn balance(bands: Vec<Band>, cap_len1: Option<u32>) -> Option<(Vec<Band>, BalanceStats)> {
    use std::collections::BTreeMap;
    let b0 = bands.len();
    let mut src: BTreeMap<u32, Band> = BTreeMap::new();
    let mut img: BTreeMap<u32, u32> = BTreeMap::new();
    for b in &bands {
        src.insert(b.s, *b);
        img.insert(b.t, b.s);
    }
    let mut work: Vec<u32> = bands.iter().map(|b| b.s).collect();
    let mut splits = 0usize;
    let mut pops = 0usize;
    while let Some(s0) = work.pop() {
        pops += 1;
        let b = src[&s0];
        let mut it = src.range(b.t + 1..b.t + b.len).map(|(&q, _)| q);
        let q1 = it.next();
        let q2 = it.next();
        let q3 = it.next();
        let cut = match (q1, q2, q3) {
            (Some(_), Some(q2), Some(_)) => Some(b.s + (q2 - b.t)),
            (Some(q1), q2, None) => cap_len1.and_then(|cap| {
                let end = q2.unwrap_or(b.t + b.len);
                (end - q1 > cap).then(|| b.s + (q1 + cap - b.t))
            }),
            _ => None,
        };
        if let Some(p) = cut {
            let (a, z) = split_at(&b, p);
            src.insert(a.s, a);
            src.insert(z.s, z);
            img.insert(z.t, z.s);
            splits += 1;
            if splits > 4 * b0 {
                return None;
            }
            work.push(a.s);
            work.push(z.s);
            if let Some((&th, &sh)) = img.range(..=p).next_back() {
                if th < p {
                    work.push(sh);
                }
            }
        }
    }
    let out: Vec<Band> = src.into_values().collect();
    let n = out.len();
    Some((
        out,
        BalanceStats {
            b0,
            b_bal: n,
            splits,
            passes: pops,
        },
    ))
}

/// Destination band (band containing `t`) for every band.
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

/// Start rows with two sentinels `k` so that `start[dest + 1]` and `start[dest + 2]` exist.
fn starts_with_sentinels(bands: &[Band], k: usize) -> Vec<u32> {
    let mut st: Vec<u32> = bands.iter().map(|b| b.s).collect();
    st.push(k as u32);
    st.push(k as u32);
    st
}

/// Exhaustive structural check: every row's move step lands on `FL_D(r)` and in the right band.
fn verify_rows(dm: &DerivedModel, bands: &[Band], step: &dyn Fn(u32, u32) -> (u32, u32)) {
    for (x, b) in bands.iter().enumerate() {
        for r in b.s..b.s + b.len {
            let (r2, x2) = step(r, x as u32);
            assert_eq!(r2, dm.fl_d[r as usize], "move row mismatch r={r}");
            let want = band_of(bands, r2);
            assert_eq!(x2, want, "move band mismatch r={r}");
            // dictionary word of the band equals the row's derived word
        }
    }
}

/// Initial `(r, x)` and stop row for each primary-row case, mirroring the incumbent consumer.
fn init_band(bands: &[Band], rule: &PrimaryRule) -> u32 {
    match *rule {
        PrimaryRule::Inside { mark_r } => band_of(bands, mark_r),
        PrimaryRule::OutsideMeeting { r_dest, .. } => band_of(bands, r_dest),
        PrimaryRule::OutsideDisjoint { .. } => 0,
    }
}

const META_BYTES: usize = std::mem::size_of::<PrimaryRule>() + 16 + 4;

// ---------------------------------------------------------------------------
// move_d1_soa10: u64 {code, delta, dest, b1} + parallel u16 b2; branchless or branchy
// ---------------------------------------------------------------------------

pub(crate) struct MoveD1Soa10 {
    pub n: usize,
    pub k: usize,
    pub rule: PrimaryRule,
    pub x0: u32,
    pub rec: Vec<u64>,
    pub b2: Vec<u16>,
    pub spans: Vec<u64>,
    pub spelling: Vec<u8>,
    pub breakdown: RoutingBreakdown,
    pub stats: BalanceStats,
}

impl MoveD1Soa10 {
    pub(crate) fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        assert!(dm.k < u16::MAX as usize && fixture.spans.len() <= u16::MAX as usize);
        let (bands, stats) = balance(base_bands(dm), None).expect("d=1 balance terminates");
        assert!(bands.len() <= u16::MAX as usize);
        let dest = dests(&bands);
        let st = starts_with_sentinels(&bands, dm.k);
        let mut rec = Vec::with_capacity(bands.len());
        let mut b2 = Vec::with_capacity(bands.len());
        for (x, b) in bands.iter().enumerate() {
            let d = dest[x] as usize;
            let delta = (b.t as u16).wrapping_sub(b.s as u16);
            rec.push(
                u64::from(b.code as u16)
                    | (u64::from(delta) << 16)
                    | ((d as u64) << 32)
                    | (u64::from(st[d + 1] as u16) << 48),
            );
            b2.push(st[d + 2] as u16);
        }
        verify_rows(dm, &bands, &|r, x| {
            let e = rec[x as usize];
            let r2 = (r as u16).wrapping_add((e >> 16) as u16);
            let d = ((e >> 32) & 0xffff) as u32;
            let b1 = (e >> 48) as u16;
            let x2 = d + u32::from(r2 >= b1) + u32::from(r2 >= b2[x as usize]);
            (u32::from(r2), x2)
        });
        let rule = dm.forward_rule(fixture);
        let x0 = init_band(&bands, &rule);
        let breakdown = RoutingBreakdown {
            code_bytes: rec.len() * 2,
            support_bytes: rec.len() * 6 + b2.len() * 2,
            exception_meta_bytes: META_BYTES,
        };
        Self {
            n: fixture.n,
            k: dm.k,
            rule,
            x0,
            rec,
            b2,
            spans: fixture.spans.clone(),
            spelling: fixture.spelling.clone(),
            breakdown,
            stats,
        }
    }

    /// Visit-weighted fast-forward histogram on the actual walk (0, 1, 2 steps).
    pub(crate) fn ff_histogram(&self) -> [u64; 3] {
        let mut h = [0u64; 3];
        let (mut r, mut x, stop, limit) = match self.rule {
            PrimaryRule::Inside { mark_r } => (mark_r as u16, self.x0 as usize, mark_r as u16, 0),
            PrimaryRule::OutsideMeeting {
                r_split, r_dest, ..
            } => (r_dest as u16, self.x0 as usize, r_split as u16, 1),
            PrimaryRule::OutsideDisjoint { .. } => return h,
        };
        for i in 0..self.k {
            if limit == 1 && r == stop {
                break;
            }
            let e = self.rec[x];
            r = r.wrapping_add((e >> 16) as u16);
            let d = ((e >> 32) & 0xffff) as usize;
            let f = usize::from(r >= (e >> 48) as u16) + usize::from(r >= self.b2[x]);
            h[f] += 1;
            x = d + f;
            if limit == 0 && r == stop {
                let _ = i;
                break;
            }
        }
        h
    }
}

macro_rules! move_walk {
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
pub(crate) fn consume_move_d1_soa10(rep: &MoveD1Soa10, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let rec = &rep.rec;
    let b2 = &rep.b2;
    move_walk!(rep, out, at, |r: u16, x: usize| {
        let e = rec[x];
        let c = b2[x];
        let r2 = r.wrapping_add((e >> 16) as u16);
        let d = ((e >> 32) & 0xffff) as usize;
        let x2 = d + usize::from(r2 >= (e >> 48) as u16) + usize::from(r2 >= c);
        (r2, x2, (e & 0xffff) as usize)
    });
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(never)]
pub(crate) fn consume_move_d1_br(rep: &MoveD1Soa10, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let rec = &rep.rec;
    let b2 = &rep.b2;
    move_walk!(rep, out, at, |r: u16, x: usize| {
        let e = rec[x];
        let r2 = r.wrapping_add((e >> 16) as u16);
        let mut x2 = ((e >> 32) & 0xffff) as usize;
        if r2 >= (e >> 48) as u16 {
            x2 += 1;
            if r2 >= b2[x] {
                x2 += 1;
            }
        }
        (r2, x2, (e & 0xffff) as usize)
    });
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// move_d1_p64: one u64 per band, code(14) | delta(15) | dest(15) | b1(15) | len1(5)
// ---------------------------------------------------------------------------

pub(crate) const P64_LEN1_CAP: u32 = 31;

pub(crate) struct MoveD1P64 {
    pub n: usize,
    pub k: usize,
    pub rule: PrimaryRule,
    pub x0: u32,
    pub rec: Vec<u64>,
    /// Stage 2: same fields, bounds in source coordinates (`c1 = s + (b1 - t)`).
    pub rec_src: Vec<u64>,
    pub spans: Vec<u64>,
    pub spelling: Vec<u8>,
    pub breakdown: RoutingBreakdown,
    pub stats: BalanceStats,
}

impl MoveD1P64 {
    /// `None` = not constructible under the registered field widths / pass cap.
    pub(crate) fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Option<Self> {
        if dm.k >= 1 << 15 || fixture.spans.len() > 1 << 14 {
            return None;
        }
        let (bands, stats) = balance(base_bands(dm), Some(P64_LEN1_CAP))?;
        if bands.len() >= 1 << 15 {
            return None;
        }
        let dest = dests(&bands);
        let st = starts_with_sentinels(&bands, dm.k);
        let mut rec = Vec::with_capacity(bands.len());
        let mut rec_src = Vec::with_capacity(bands.len());
        for (x, b) in bands.iter().enumerate() {
            let d = dest[x] as usize;
            let delta = (b.t.wrapping_sub(b.s)) & 0x7fff;
            let b1 = st[d + 1];
            let len1 = if b1 >= b.t + b.len {
                0
            } else {
                (st[d + 2].min(b.t + b.len)) - b1
            };
            assert!(len1 <= P64_LEN1_CAP);
            rec.push(
                u64::from(b.code)
                    | (u64::from(delta) << 14)
                    | ((d as u64) << 29)
                    | (u64::from(b1) << 44)
                    | (u64::from(len1) << 59),
            );
            let c1 = if b1 >= b.t + b.len {
                b.s + b.len
            } else {
                b.s + (b1 - b.t)
            };
            rec_src.push(
                u64::from(b.code)
                    | (u64::from(delta) << 14)
                    | ((d as u64) << 29)
                    | (u64::from(c1) << 44)
                    | (u64::from(len1) << 59),
            );
        }
        verify_rows(dm, &bands, &|r, x| {
            let (r2, x2, _) = p64_step(&rec, r, x as usize);
            (r2, x2 as u32)
        });
        verify_rows(dm, &bands, &|r, x| {
            let (r2, x2, _) = p64src_step(&rec_src, r, x as usize);
            (r2, x2 as u32)
        });
        let rule = dm.forward_rule(fixture);
        let x0 = init_band(&bands, &rule);
        let breakdown = RoutingBreakdown {
            code_bytes: rec.len() * 2,
            support_bytes: rec.len() * 6,
            exception_meta_bytes: META_BYTES,
        };
        Some(Self {
            n: fixture.n,
            k: dm.k,
            rule,
            x0,
            rec,
            rec_src,
            spans: fixture.spans.clone(),
            spelling: fixture.spelling.clone(),
            breakdown,
            stats,
        })
    }
}

#[inline(always)]
fn p64_step(rec: &[u64], r: u32, x: usize) -> (u32, usize, usize) {
    let e = rec[x];
    let r2 = (r + ((e >> 14) as u32 & 0x7fff)) & 0x7fff;
    let d = ((e >> 29) & 0x7fff) as usize;
    let b1 = (e >> 44) as u32 & 0x7fff;
    let b2 = b1 + (e >> 59) as u32;
    let x2 = d + usize::from(r2 >= b1) + usize::from(r2 >= b2);
    (r2, x2, (e & 0x3fff) as usize)
}

#[inline(never)]
pub(crate) fn consume_move_d1_p64(rep: &MoveD1P64, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let rec = &rep.rec;
    move_walk!(rep, out, at, |r: u16, x: usize| {
        let (r2, x2, c) = p64_step(rec, u32::from(r), x);
        (r2 as u16, x2, c)
    });
    out.truncate(at.min(n));
    repeat(n, out);
}

#[inline(always)]
fn p64src_step(rec: &[u64], r: u32, x: usize) -> (u32, usize, usize) {
    let e = rec[x];
    let r2 = (r + ((e >> 14) as u32 & 0x7fff)) & 0x7fff;
    let d = ((e >> 29) & 0x7fff) as usize;
    let c1 = (e >> 44) as u32 & 0x7fff;
    let c2 = c1 + (e >> 59) as u32;
    let x2 = d + usize::from(r >= c1) + usize::from(r >= c2);
    (r2, x2, (e & 0x3fff) as usize)
}

#[inline(never)]
pub(crate) fn consume_move_d1_p64src(rep: &MoveD1P64, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let rec = &rep.rec_src;
    move_walk!(rep, out, at, |r: u16, x: usize| {
        let (r2, x2, c) = p64src_step(rec, u32::from(r), x);
        (r2 as u16, x2, c)
    });
    out.truncate(at.min(n));
    repeat(n, out);
}

// ---------------------------------------------------------------------------
// move_unbal_loop: classical move structure, unbalanced bands, looping fast-forward
// ---------------------------------------------------------------------------

pub(crate) struct MoveUnbalLoop {
    pub n: usize,
    pub k: usize,
    pub rule: PrimaryRule,
    pub x0: u32,
    pub rec: Vec<u64>,
    pub start: Vec<u16>,
    pub spans: Vec<u64>,
    pub spelling: Vec<u8>,
    pub breakdown: RoutingBreakdown,
    pub ff_max: u32,
}

impl MoveUnbalLoop {
    pub(crate) fn build(dm: &DerivedModel, fixture: &FlatSpanMap) -> Self {
        assert!(dm.k < u16::MAX as usize && fixture.spans.len() <= u16::MAX as usize);
        let bands = base_bands(dm);
        let dest = dests(&bands);
        let st = starts_with_sentinels(&bands, dm.k);
        let start: Vec<u16> = st.iter().map(|&s| s as u16).collect();
        let mut ff_max = 0u32;
        let mut rec = Vec::with_capacity(bands.len());
        for (x, b) in bands.iter().enumerate() {
            let delta = (b.t as u16).wrapping_sub(b.s as u16);
            rec.push(
                u64::from(b.code as u16) | (u64::from(delta) << 16) | (u64::from(dest[x]) << 32),
            );
            let (lo, hi) = interior(&st[..bands.len()], b);
            ff_max = ff_max.max((hi - lo) as u32);
        }
        verify_rows(dm, &bands, &|r, x| {
            let e = rec[x as usize];
            let r2 = (r as u16).wrapping_add((e >> 16) as u16);
            let mut x2 = (e >> 32) as usize;
            while start[x2 + 1] <= r2 {
                x2 += 1;
            }
            (u32::from(r2), x2 as u32)
        });
        let rule = dm.forward_rule(fixture);
        let x0 = init_band(&bands, &rule);
        let breakdown = RoutingBreakdown {
            code_bytes: rec.len() * 2,
            support_bytes: rec.len() * 6 + start.len() * 2,
            exception_meta_bytes: META_BYTES,
        };
        Self {
            n: fixture.n,
            k: dm.k,
            rule,
            x0,
            rec,
            start,
            spans: fixture.spans.clone(),
            spelling: fixture.spelling.clone(),
            breakdown,
            ff_max,
        }
    }
}

#[inline(never)]
pub(crate) fn consume_move_unbal_loop(rep: &MoveUnbalLoop, out: &mut Vec<u8>) {
    let n = rep.n;
    out.resize(n + INLINE32, 0);
    let mut at = 0usize;
    let rec = &rep.rec;
    let start = &rep.start;
    move_walk!(rep, out, at, |r: u16, x: usize| {
        let e = rec[x];
        let r2 = r.wrapping_add((e >> 16) as u16);
        let mut x2 = (e >> 32) as usize;
        while start[x2 + 1] <= r2 {
            x2 += 1;
        }
        (r2, x2, (e & 0xffff) as usize)
    });
    out.truncate(at.min(n));
    repeat(n, out);
}
