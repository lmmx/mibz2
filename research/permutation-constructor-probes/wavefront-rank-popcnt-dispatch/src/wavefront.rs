//! `wf0_wavefront_direct` / `wf1_wavefront_fused`: `derived_select_rle_u8` for
//! `A = I(top_3gram) ∪ {orig_ptr}` without eliminating any non-anchor row.
//!
//! Frozen contract: `registration.md` beside this crate (commit `94485428`).
//!
//! 1. Discovery: `discover_top_3gram_bnb` and the density guard, unchanged (shared with `v4d`).
//! 2. Rank structures over the maximal `L`-runs: one `(bits, base)` pair per 64 rows for `L`-run
//!    starts (`LF`) and one for `F`-band starts (gap -> band and shift).
//! 3. Wavefront (`#2561` M1 + M3): every `L`-run boundary gap moves by its `F`-band's shift while
//!    both rows stay in one band, dying at the first cut, hitting on an interior gap of `I`.
//! 4. Spelling: per `L_D` run, `LF` from its first row back into `I` (full, or resumed at the seed's
//!    `+1` row after copying the `t` letters the pair shared), interned into the dictionary; the
//!    landing row is the run's forward piece start.
//! 5. Primary-row rule and `write_rle`, exactly as `v4e`.

use crate::constructors::{
    passes_density_guard, ConstructScratch, ConstructStats, FlatSpanMap, PhaseTimings, INLINE32,
};
use crate::endpoint_v4b::discover_top_3gram_bnb;
use crate::rle::{push_piece, write_rle, Piece, PrimaryRule, WILD};
use std::time::Instant;

/// Rank over interval starts: one bit per row and the count of starts before each 64-row word.
#[derive(Default)]
struct Rank {
    bits: Vec<u64>,
    base: Vec<u32>,
    /// `bytecum` only: byte `k` of word `w` is the number of starts in bytes `0..k` of `bits[w]`.
    #[cfg(feature = "bytecum")]
    cum: Vec<u64>,
}

/// `bytecum` only: `IN_BYTE[b][i]` is the number of set bits of `b` at positions `0..=i`.
#[cfg(feature = "bytecum")]
static IN_BYTE: [[u8; 8]; 256] = {
    let mut t = [[0u8; 8]; 256];
    let mut b = 0;
    while b < 256 {
        let mut i = 0;
        while i < 8 {
            t[b][i] = ((b as u32) & ((2u32 << i) - 1)).count_ones() as u8;
            i += 1;
        }
        b += 1;
    }
    t
};

impl Rank {
    fn reset(&mut self, nwords: usize) {
        self.bits.clear();
        self.bits.resize(nwords, 0);
        self.base.clear();
        self.base.resize(nwords, 0);
        #[cfg(feature = "bytecum")]
        {
            self.cum.clear();
            self.cum.resize(nwords, 0);
        }
    }

    #[inline(always)]
    fn set(&mut self, x: u32) {
        self.bits[(x >> 6) as usize] |= 1u64 << (x & 63);
    }

    /// Smallest start strictly greater than `g` (a start at `n` must be set as a sentinel).
    #[inline(always)]
    fn next_start(&self, g: u32) -> u32 {
        let mut w = (g >> 6) as usize;
        let sh = (g & 63) + 1;
        let mut b = if sh == 64 {
            0
        } else {
            self.bits[w] & (u64::MAX << sh)
        };
        while b == 0 {
            w += 1;
            b = self.bits[w];
        }
        ((w as u32) << 6) | b.trailing_zeros()
    }

    fn finish(&mut self) {
        let mut acc = 0u32;
        #[cfg(feature = "swarcum")]
        {
            // Per-byte counts by the SWAR reduction, their exclusive prefix by one multiply: byte
            // `k` of `x * 0x0101..01` is the inclusive count of bytes `0..=k` (at most 64, no carry
            // across bytes), so shifting it up one byte gives the exclusive prefix and its top byte
            // the word total.
            const M1: u64 = 0x5555_5555_5555_5555;
            const M2: u64 = 0x3333_3333_3333_3333;
            const M4: u64 = 0x0f0f_0f0f_0f0f_0f0f;
            const H: u64 = 0x0101_0101_0101_0101;
            for ((b, c), &w) in self.base.iter_mut().zip(self.cum.iter_mut()).zip(self.bits.iter()) {
                let mut x = w - ((w >> 1) & M1);
                x = (x & M2) + ((x >> 2) & M2);
                x = (x + (x >> 4)) & M4;
                let incl = x.wrapping_mul(H);
                *b = acc;
                *c = incl << 8;
                acc += (incl >> 56) as u32;
            }
            return;
        }
        #[allow(unreachable_code)]
        for (b, &w) in self.base.iter_mut().zip(self.bits.iter()) {
            *b = acc;
            acc += w.count_ones();
        }
        #[cfg(feature = "bytecum")]
        for (c, &w) in self.cum.iter_mut().zip(self.bits.iter()) {
            let mut packed = 0u64;
            let mut run = 0u64;
            for k in 0..8 {
                packed |= run << (8 * k);
                run += u64::from(((w >> (8 * k)) & 0xff).count_ones());
            }
            *c = packed;
        }
    }

    /// Index of the interval containing row `j`.
    #[inline(always)]
    #[cfg(not(feature = "bytecum"))]
    fn idx(&self, j: u32) -> usize {
        let w = (j >> 6) as usize;
        (self.base[w] + (self.bits[w] & (u64::MAX >> (63 - (j & 63)))).count_ones()) as usize - 1
    }

    /// Index of the interval containing row `j`, without a popcount: the starts before `j`'s byte
    /// come from `cum`, those in its byte up to `j` from `IN_BYTE`.
    #[inline(always)]
    #[cfg(feature = "bytecum")]
    fn idx(&self, j: u32) -> usize {
        let w = (j >> 6) as usize;
        let sh = (j & 0x38) as u64;
        let before = ((self.cum[w] >> sh) & 0xff) as u32;
        let byte = ((self.bits[w] >> sh) & 0xff) as usize;
        let within = u32::from(IN_BYTE[byte][(j & 7) as usize]);
        (self.base[w] + before + within) as usize - 1
    }

    #[inline(always)]
    fn is_start(&self, j: u32) -> bool {
        (self.bits[(j >> 6) as usize] >> (j & 63)) & 1 != 0
    }

    fn bytes(&self) -> usize {
        let extra = 0;
        #[cfg(feature = "bytecum")]
        let extra = self.cum.len() * 8 + std::mem::size_of_val(&IN_BYTE);
        self.bits.len() * 8 + self.base.len() * 4 + extra
    }
}

/// Entry of the run in force at row `j`: `(shift << 8) | byte`.
#[inline(always)]
fn entry(rank: &Rank, lrun: &[u32], j: u32) -> u32 {
    lrun[rank.idx(j)]
}

/// Seed flag: the pair touched gap `lo - 1` or `hi - 1` (straddled `I`'s edge).
const STRADDLE: u32 = 1 << 31;
const NO_SEED: u32 = u32::MAX;
/// Interleaved independent `LF` walks in the spelling phase.
const LANES: usize = 8;

#[derive(Default, Clone, Copy, Debug)]
pub struct WfDetail {
    pub seeds: u64,
    pub hit_step0: u64,
    pub moves: u64,
    pub died: u64,
    pub hits: u64,
    pub levels: u64,
    pub b_wave: u64,
    pub activations: u64,
    pub r_d: u64,
    pub spell_steps: u64,
    pub copied: u64,
    pub straddles: u64,
    pub sigma_d: u64,
    pub pieces: u64,
    pub rank_ns: u64,
    pub wave_ns: u64,
    pub spell_ns: u64,
    pub asm_ns: u64,
    pub rle_ns: u64,
}

#[derive(Default)]
pub struct WfScratch {
    lrank: Rank,
    frank: Rank,
    /// Per run in `L` order: `(a_m - u_m) << 8 | byte` (24-bit signed shift).
    lrun: Vec<u32>,
    /// Per `F`-band in `F` order: shift `u_m - a_m` (wrapping).
    fshift: Vec<u32>,
    active: Vec<(u32, u32)>,
    next: Vec<(u32, u32)>,
    /// Group ends in `active` / `next`: members of one group share an `F`-band and stay sorted.
    groups: Vec<u32>,
    next_groups: Vec<u32>,
    /// Per `I` offset: `t` (steps) of the seed whose hit starts an `L_D` run there, else `NO_SEED`.
    start_t: Vec<u32>,
    /// Per `I` offset: the seed's `+1` row, with `STRADDLE`.
    start_s0: Vec<u32>,
    band_seen: Vec<u32>,
    /// Per `I` offset of a forward piece start: `(width, code, delta)`.
    piece_at: Vec<(u32, u32, u16)>,
    /// `(I offset, width, tail's first row, copied prefix length)` per `L_D` run.
    runs: Vec<(u32, u32, u32, u32)>,
    /// `(lane, offset, length, landing row)` of each run's tail.
    tails: Vec<(u32, u32, u32, u32)>,
    lane_bufs: [Vec<u8>; LANES],
    bwd: Vec<u8>,
    prev: Vec<u8>,
    fwd: Vec<u8>,
    ht: Vec<u32>,
    hashes: Vec<u64>,
    pieces: Vec<Piece>,
    pub last: WfDetail,
}

impl WfScratch {
    fn bytes(&self) -> usize {
        self.lrank.bytes()
            + self.frank.bytes()
            + self.lrun.len() * 4
            + self.fshift.len() * 4
            + (self.active.capacity() + self.next.capacity()) * 8
            + (self.groups.capacity() + self.next_groups.capacity()) * 4
            + (self.start_t.len() + self.start_s0.len()) * 4
            + self.piece_at.len() * 12
            + self.ht.len() * 4
            + self.hashes.len() * 8
            + self.pieces.len() * std::mem::size_of::<Piece>()
            + (self.runs.len() + self.tails.len()) * 16
            + self.lane_bufs.iter().map(Vec::capacity).sum::<usize>()
            + self.bwd.capacity()
            + self.prev.capacity()
            + self.fwd.capacity()
    }
}

/// Appends `src` reversed, eight bytes at a time.
#[inline(always)]
fn reverse_into(src: &[u8], dst: &mut Vec<u8>) {
    let n = src.len();
    let at = dst.len();
    dst.resize(at + n, 0);
    let out = &mut dst[at..];
    let mut i = 0usize;
    while i + 8 <= n {
        let c = &src[n - i - 8..n - i];
        let v = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]).swap_bytes();
        out[i..i + 8].copy_from_slice(&v.to_le_bytes());
        i += 8;
    }
    while i < n {
        out[i] = src[n - 1 - i];
        i += 1;
    }
}

#[inline(always)]
fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0x9E37_79B9_7F4A_7C15 ^ (bytes.len() as u64);
    let (chunks, rem) = bytes.as_chunks::<8>();
    for c in chunks {
        let v = u64::from_le_bytes(*c);
        h = (h ^ v).wrapping_mul(0xFF51_AFD7_ED55_8CCD).rotate_left(29);
    }
    let mut v = 0u64;
    for (i, &b) in rem.iter().enumerate() {
        v |= u64::from(b) << (8 * i);
    }
    h = (h ^ v).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    h ^ (h >> 31)
}

/// Interns the forward word `w`; returns its code.
#[inline(always)]
fn intern(ht: &mut [u32], hashes: &mut Vec<u64>, rep: &mut FlatSpanMap, w: &[u8]) -> u32 {
    let h = hash_bytes(w);
    let mask = ht.len() - 1;
    let mut slot = (h as usize) & mask;
    loop {
        let e = ht[slot];
        if e == 0 {
            let code = rep.spans.len() as u32;
            let start = rep.spelling.len() as u64;
            rep.spelling.extend_from_slice(w);
            rep.spans.push(start | ((w.len() as u64) << 32));
            hashes.push(h);
            ht[slot] = code + 1;
            return code;
        }
        let code = (e - 1) as usize;
        if hashes[code] == h {
            let sp = rep.spans[code];
            let s = sp as u32 as usize;
            let len = (sp >> 32) as usize;
            if len == w.len() && rep.spelling[s..s + len] == *w {
                return code as u32;
            }
        }
        slot = (slot + 1) & mask;
    }
}

pub fn construct_wf<const FUSED: bool, const CENSUS: bool, const BATCH: bool>(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    enforce_guard: bool,
    scratch: &mut ConstructScratch,
    rep: &mut FlatSpanMap,
) -> Result<ConstructStats, &'static str> {
    rep.clear();
    let mut timings = PhaseTimings::default();
    let t0 = Instant::now();
    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, enforce_guard, scratch)?;
    let t1 = Instant::now();
    timings.discover_ns = t1.duration_since(t0).as_nanos() as u64;
    let declined = |timings| {
        Ok(ConstructStats {
            timings,
            declined: true,
            ..Default::default()
        })
    };
    let Some(disc) = disc_opt else {
        return declined(timings);
    };
    if !passes_density_guard(disc.l3, disc.r3, n, enforce_guard) {
        return declined(timings);
    }
    let lo = disc.l3;
    let hi = disc.r3;
    let kk = hi - lo;
    if kk == 0 || kk as usize > u16::MAX as usize {
        return Err("wf: empty or over-16-bit anchor interval");
    }
    let n32 = n as u32;
    let mut d = WfDetail::default();
    let mut rle_own = std::mem::take(&mut scratch.rle);
    rle_own.clear();
    let run_pos = &scratch.run_pos;
    let run_byte = &scratch.run_byte;
    let r = run_byte.len();
    let wf = &mut scratch.wf;

    // ---- 2. line structures -------------------------------------------------------------------
    if n >= 1 << 23 {
        return Err("wf: block too large for 24-bit shifts");
    }
    let nwords = n.div_ceil(64) + 1;
    wf.lrun.clear();
    wf.lrun.reserve(r);
    wf.lrank.reset(nwords);
    wf.frank.reset(nwords);
    wf.fshift.clear();
    wf.fshift.resize(r, 0);
    let mut runs_of = [0u32; 256];
    for &b in run_byte.iter() {
        runs_of[usize::from(b)] += 1;
    }
    let mut fidx = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        fidx[c] = acc;
        acc += runs_of[c];
    }
    let mut cur = disc.starts;
    for m in 0..r {
        let u = run_pos[m];
        let w = run_pos[m + 1] - u;
        let b = usize::from(run_byte[m]);
        let a = cur[b];
        cur[b] = a + w;
        wf.lrun.push((a.wrapping_sub(u) << 8) | b as u32);
        wf.lrank.set(u);
        wf.frank.set(a);
        wf.fshift[fidx[b] as usize] = u.wrapping_sub(a);
        fidx[b] += 1;
    }
    wf.frank.set(n32);
    wf.lrank.finish();
    wf.frank.finish();
    let t2 = Instant::now();
    d.rank_ns = t2.duration_since(t1).as_nanos() as u64;

    // ---- 3. wavefront -------------------------------------------------------------------------
    let lrank = &wf.lrank;
    let frank = &wf.frank;
    let lrun = &wf.lrun;
    let fshift = &wf.fshift;
    wf.start_t.clear();
    wf.start_t.resize(kk as usize, NO_SEED);
    wf.start_s0.clear();
    wf.start_s0.resize(kk as usize, 0);
    let start_t = &mut wf.start_t;
    let start_s0 = &mut wf.start_s0;
    let lo_m1 = lo.wrapping_sub(1);
    let hi_m1 = hi - 1;
    let inner = kk - 1; // interior gaps of I: g - lo < kk - 1
    wf.active.clear();
    wf.active.reserve(r);
    if CENSUS {
        wf.band_seen.clear();
        wf.band_seen.resize(r, 0);
    }
    // Step 0, inline over the seeds (the L-run boundary gaps u_m - 1, in row order): hits are
    // recorded, cut seeds die, and only movers enter the level-1 list.
    d.seeds = r.saturating_sub(1) as u64;
    wf.groups.clear();
    let mut last_f = usize::MAX;
    for &u in &run_pos[1..r] {
        let g = u - 1;
        let off = g.wrapping_sub(lo);
        if off < inner {
            start_t[(off + 1) as usize] = 0;
            start_s0[(off + 1) as usize] = u;
            if CENSUS {
                d.hits += 1;
                d.hit_step0 += 1;
            }
            continue;
        }
        if frank.is_start(u) {
            if CENSUS {
                d.died += 1;
            }
            continue;
        }
        let s0 = if g == lo_m1 || g == hi_m1 {
            u | STRADDLE
        } else {
            u
        };
        let f = frank.idx(g);
        if CENSUS {
            d.moves += 1;
            d.activations += 1;
            let bs = &mut wf.band_seen[f];
            if *bs != 1 {
                *bs = 1;
                d.b_wave += 1;
            }
        }
        if f != last_f && !wf.active.is_empty() {
            wf.groups.push(wf.active.len() as u32);
        }
        last_f = f;
        wf.active.push((g.wrapping_add(fshift[f]), s0));
    }
    if !wf.active.is_empty() {
        wf.groups.push(wf.active.len() as u32);
    }
    let mut t = 1u32;
    // Levels >= 1 (M1 batching): one rank lookup per (group, F-band) activation; each member
    // then only compares against the cached band end and adds the cached shift.
    while BATCH && !wf.active.is_empty() {
        wf.next.clear();
        wf.next_groups.clear();
        let mut gs = 0usize;
        for &ge in wf.groups.iter() {
            let ge = ge as usize;
            let mut band_end = 0u32;
            let mut shift = 0u32;
            let mut cur_f = 0usize;
            for &(g, s0) in &wf.active[gs..ge] {
                let off = g.wrapping_sub(lo);
                if off < inner {
                    start_t[(off + 1) as usize] = t;
                    start_s0[(off + 1) as usize] = s0;
                    if CENSUS {
                        d.hits += 1;
                    }
                    continue;
                }
                let s0 = if g == lo_m1 || g == hi_m1 {
                    s0 | STRADDLE
                } else {
                    s0
                };
                if g >= band_end {
                    let f = frank.idx(g);
                    shift = fshift[f];
                    band_end = frank.next_start(g);
                    if wf.next_groups.last().map_or(0, |&x| x as usize) != wf.next.len() {
                        wf.next_groups.push(wf.next.len() as u32);
                    }
                    cur_f = f;
                    if CENSUS {
                        d.activations += 1;
                    }
                }
                if g + 1 >= band_end {
                    if CENSUS {
                        d.died += 1;
                    }
                    continue;
                }
                if CENSUS {
                    d.moves += 1;
                    let bs = &mut wf.band_seen[cur_f];
                    if *bs != t + 1 {
                        *bs = t + 1;
                        d.b_wave += 1;
                    }
                }
                wf.next.push((g.wrapping_add(shift), s0));
            }
            gs = ge;
        }
        if wf.next_groups.last().map_or(0, |&x| x as usize) != wf.next.len() {
            wf.next_groups.push(wf.next.len() as u32);
        }
        std::mem::swap(&mut wf.active, &mut wf.next);
        std::mem::swap(&mut wf.groups, &mut wf.next_groups);
        t += 1;
    }
    // Unbatched levels >= 1: every member looks up its own band (no group bookkeeping).
    while !BATCH && !wf.active.is_empty() {
        wf.next.clear();
        for &(g, s0) in wf.active.iter() {
            let off = g.wrapping_sub(lo);
            if off < inner {
                start_t[(off + 1) as usize] = t;
                start_s0[(off + 1) as usize] = s0;
                if CENSUS {
                    d.hits += 1;
                }
                continue;
            }
            let s0 = if g == lo_m1 || g == hi_m1 {
                s0 | STRADDLE
            } else {
                s0
            };
            if frank.is_start(g + 1) {
                if CENSUS {
                    d.died += 1;
                }
                continue;
            }
            let f = frank.idx(g);
            if CENSUS {
                d.moves += 1;
                d.activations += 1;
                let bs = &mut wf.band_seen[f];
                if *bs != t + 1 {
                    *bs = t + 1;
                    d.b_wave += 1;
                }
            }
            wf.next.push((g.wrapping_add(fshift[f]), s0));
        }
        std::mem::swap(&mut wf.active, &mut wf.next);
        t += 1;
    }
    d.levels = u64::from(t);
    let t3 = Instant::now();
    d.wave_ns = t3.duration_since(t2).as_nanos() as u64;

    // ---- 4. spelling, codes, dictionary, forward pieces -----------------------------------------
    let ht_len = ((kk as usize) * 2).next_power_of_two().max(1024);
    wf.ht.clear();
    wf.ht.resize(ht_len, 0);
    wf.hashes.clear();
    wf.piece_at.clear();
    wf.piece_at.resize(kk as usize, (0, 0, 0));
    rep.spelling.reserve(kk as usize * 32);
    // 4a. L_D runs in row order, each with its tail's first row and copied prefix length.
    wf.runs.clear();
    let mut o = 0u32;
    while o < kk {
        let mut e = o + 1;
        while e < kk && start_t[e as usize] == NO_SEED {
            e += 1;
        }
        let st = start_t[o as usize];
        let s0 = start_s0[o as usize];
        let fuse = FUSED && o > 0 && st != NO_SEED && st > 0 && s0 & STRADDLE == 0;
        if CENSUS && st != NO_SEED && s0 & STRADDLE != 0 {
            d.straddles += 1;
        }
        let (row, tcopy) = if fuse { (s0, st) } else { (lo + o, 0) };
        wf.runs.push((o, e - o, row, tcopy));
        o = e;
    }
    let nr = wf.runs.len();
    // 4b. Tails: LANES independent LF walks interleaved (memory-level parallelism).
    wf.tails.clear();
    wf.tails.resize(nr, (0, 0, 0, 0));
    for b in wf.lane_bufs.iter_mut() {
        b.clear();
        b.reserve(n / LANES + 4096);
    }
    {
        let runs = &wf.runs;
        let tails = &mut wf.tails;
        let bufs = &mut wf.lane_bufs;
        let mut lj = [0u32; LANES];
        let mut lrunid = [u32::MAX; LANES];
        let mut lstart = [0u32; LANES];
        let mut next_run = 0usize;
        let mut live = 0usize;
        for l in 0..LANES {
            if next_run < nr {
                lj[l] = runs[next_run].2;
                lrunid[l] = next_run as u32;
                lstart[l] = 0;
                next_run += 1;
                live += 1;
            }
        }
        // Main phase: every lane is live at the start of each round, so no dead-lane test.
        while next_run < nr {
            for l in 0..LANES {
                let j = lj[l];
                let ent = entry(lrank, lrun, j);
                bufs[l].push(ent as u8);
                let j2 = j.wrapping_add(((ent as i32) >> 8) as u32);
                if j2.wrapping_sub(lo) < kk {
                    let len = bufs[l].len() as u32;
                    tails[lrunid[l] as usize] = (l as u32, lstart[l], len - lstart[l], j2);
                    if next_run < nr {
                        lj[l] = runs[next_run].2;
                        lrunid[l] = next_run as u32;
                        lstart[l] = len;
                        next_run += 1;
                    } else {
                        lrunid[l] = u32::MAX;
                        live -= 1;
                    }
                } else {
                    lj[l] = j2;
                }
            }
        }
        // Drain.
        while live > 0 {
            for l in 0..LANES {
                let id = lrunid[l];
                if id == u32::MAX {
                    continue;
                }
                let j = lj[l];
                let ent = entry(lrank, lrun, j);
                bufs[l].push(ent as u8);
                let j2 = j.wrapping_add(((ent as i32) >> 8) as u32);
                if j2.wrapping_sub(lo) < kk {
                    let len = bufs[l].len() as u32;
                    tails[id as usize] = (l as u32, lstart[l], len - lstart[l], j2);
                    if next_run < nr {
                        lj[l] = runs[next_run].2;
                        lrunid[l] = next_run as u32;
                        lstart[l] = len;
                        next_run += 1;
                    } else {
                        lrunid[l] = u32::MAX;
                        live -= 1;
                    }
                } else {
                    lj[l] = j2;
                }
            }
        }
    }
    let t_asm = Instant::now();
    d.spell_ns = t_asm.duration_since(t3).as_nanos() as u64;
    // 4c. Sequential assembly: forward word = reversed tail ++ last `t` bytes of the previous word.
    wf.prev.clear();
    for i in 0..nr {
        let (o, w, _row, tcopy) = wf.runs[i];
        let (l, off, len, a) = wf.tails[i];
        let tail = &wf.lane_bufs[l as usize][off as usize..(off + len) as usize];
        wf.fwd.clear();
        reverse_into(tail, &mut wf.fwd);
        if tcopy > 0 {
            let pl = wf.prev.len();
            assert!(
                pl >= tcopy as usize,
                "wf: copied prefix longer than previous word"
            );
            wf.fwd.extend_from_slice(&wf.prev[pl - tcopy as usize..]);
        }
        if CENSUS {
            d.copied += u64::from(tcopy);
            d.spell_steps += u64::from(len);
            d.r_d += 1;
        }
        let code = intern(&mut wf.ht, &mut wf.hashes, rep, &wf.fwd);
        let u = lo + o;
        let ao = a - lo;
        wf.piece_at[ao as usize] = (w, code, u.wrapping_sub(a) as u16);
        std::mem::swap(&mut wf.fwd, &mut wf.prev);
    }
    let t4 = Instant::now();
    d.asm_ns = t4.duration_since(t_asm).as_nanos() as u64;

    // ---- 5. primary row and run-coded column ---------------------------------------------------
    let pieces = &mut wf.pieces;
    pieces.clear();
    let mut p = 0u32;
    while p < kk {
        let (w, code, delta) = wf.piece_at[p as usize];
        debug_assert!(w > 0);
        pieces.push(Piece {
            start: p,
            width: w,
            code,
            delta,
        });
        p += w;
    }
    let rule = if orig_ptr >= lo && orig_ptr < hi {
        PrimaryRule::Inside {
            mark_r: orig_ptr - lo,
        }
    } else {
        // s1: the forward bytes from r_split to orig_ptr, read backwards from orig_ptr.
        wf.bwd.clear();
        let mut j = orig_ptr;
        let mut steps = 0usize;
        let landed = loop {
            let e = entry(lrank, lrun, j);
            wf.bwd.push(e as u8);
            j = j.wrapping_add(((e as i32) >> 8) as u32);
            steps += 1;
            if j.wrapping_sub(lo) < kk {
                break true;
            }
            if j == orig_ptr || steps > n {
                break false;
            }
        };
        if !landed {
            // OutsideDisjoint: orig_ptr's cycle never meets I; its self word is the whole cycle.
            let start = rep.spelling.len() as u64;
            rep.spelling.extend(wf.bwd.iter().rev());
            PrimaryRule::OutsideDisjoint {
                self_span: start | ((wf.bwd.len() as u64) << 32),
            }
        } else {
            let r_split = j - lo;
            let t1 = wf.bwd.len() as u64;
            let pi = pieces.partition_point(|pc| pc.start <= r_split) - 1;
            let pc = pieces[pi];
            let sp = rep.spans[pc.code as usize];
            let (s, len) = (sp & 0xFFFF_FFFF, sp >> 32);
            debug_assert!(t1 < len);
            let r_dest = u32::from((r_split as u16).wrapping_add(pc.delta));
            // Split the piece around r_split; write_rle resolves the wildcard as for v4e.
            let mut repl: [Piece; 3] = [Piece::default(); 3];
            let mut nrepl = 0usize;
            if r_split > pc.start {
                repl[nrepl] = Piece {
                    width: r_split - pc.start,
                    ..pc
                };
                nrepl += 1;
            }
            repl[nrepl] = Piece {
                start: r_split,
                width: 1,
                code: WILD,
                delta: 0,
            };
            nrepl += 1;
            if r_split + 1 < pc.start + pc.width {
                repl[nrepl] = Piece {
                    start: r_split + 1,
                    width: pc.start + pc.width - r_split - 1,
                    ..pc
                };
                nrepl += 1;
            }
            pieces.splice(pi..pi + 1, repl[..nrepl].iter().copied());
            PrimaryRule::OutsideMeeting {
                r_split,
                r_dest,
                s1_span: s | (t1 << 32),
                s2_span: (s + t1) | ((len - t1) << 32),
            }
        }
    };
    // Re-merge through push_piece semantics (adjacent equal pieces), as v4e builds its list.
    let mut merged: Vec<Piece> = Vec::with_capacity(pieces.len());
    for pc in pieces.iter() {
        if pc.code == WILD {
            merged.push(*pc);
        } else {
            push_piece(&mut merged, pc.start, pc.width, pc.code, pc.delta);
        }
    }
    *pieces = merged;
    d.sigma_d = rep.spans.len() as u64;
    let ok = write_rle(&mut rle_own, pieces, kk, rule, rep);
    rle_own.n = n;
    d.pieces = rle_own.bands as u64;
    rep.n = n;
    rep.l3 = lo;
    rep.r3 = hi;
    let t5 = Instant::now();
    d.rle_ns = t5.duration_since(t4).as_nanos() as u64;
    timings.table_ns = d.rank_ns;
    timings.prop_ns = d.wave_ns + d.spell_ns + d.asm_ns + d.rle_ns;
    let t_pad0 = Instant::now();
    rep.spelling.resize(rep.spelling.len() + INLINE32, 0);
    timings.pad_ns = t_pad0.elapsed().as_nanos() as u64;
    let peak = scratch.wf.bytes() + scratch.run_pos.len() * 4 + scratch.run_byte.len();
    scratch.wf.last = d;
    scratch.rle = rle_own;
    if !ok {
        return Err("wf: k or code exceeds 16 bits");
    }
    Ok(ConstructStats {
        timings,
        peak_scratch_bytes: peak,
        declined: false,
        singleton_steps: d.spell_steps,
        multi_nodes: d.moves,
        pieces: d.pieces,
        levels: d.levels,
    })
}

#[cfg(test)]
mod rank_tests {
    use super::Rank;

    /// `idx` against a naive count over every row, for both rank layouts (`--features bytecum`).
    #[test]
    fn idx_matches_naive_count() {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for &(n, density) in &[(1usize, 1u64), (63, 2), (64, 3), (65, 5), (1000, 7), (4099, 64)] {
            let nwords = n.div_ceil(64) + 1;
            let mut r = Rank::default();
            r.reset(nwords);
            let mut starts = vec![false; n + 1];
            starts[0] = true;
            starts[n] = true;
            for s in starts.iter_mut().take(n).skip(1) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                *s = state % density == 0;
            }
            for (x, &s) in starts.iter().enumerate() {
                if s {
                    r.set(x as u32);
                }
            }
            r.finish();
            let mut count = 0usize;
            for (j, &s) in starts.iter().enumerate().take(n) {
                count += usize::from(s);
                assert_eq!(r.idx(j as u32), count - 1, "n={n} j={j}");
                assert_eq!(r.is_start(j as u32), s);
            }
        }
    }
}
