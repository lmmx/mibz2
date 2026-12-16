#![deny(unsafe_op_in_unsafe_fn)]
//! Direct RLE2-executing 4 KiB/table (`1024 x u32`) collective Huffman LUT (`RleHuff`)
//! paired with direct bitmap-free 128-bit XMM MTF front (`drain_direct_mtf_avx2`).
//!
//! Eliminates:
//! - raw `RUNA`/`RUNB` byte emission and `SymBuf` (25 MB/copy write+read on Wikidata)
//! - Pass-1 `build_bitmaps_avx2_u8` (`lit`/`one` bitmaps, 6.2 MB/copy write+read)
//! - Pass-2 `tzcnt`/`blsr`/`bzhi`/`seek!`/`count!` RLE2 extraction inside `front_avx2_u8`
//! - K=3 cap on run-heavy tables (collapses up to K=10 consecutive RUNA/RUNB digits per lookup)

use crate::bits::{Bits, Reg};
use crate::block::{self, BLOCK_MAGIC, END_MAGIC};
use crate::huff::{BAD, EOB_FAST, GROUP, LUT_BITS, MAX_ALPHA, SUB_PTR, SYM256};
use crate::runs::{Runs, STEPS};
use crate::{ErrorKind, Kernels};

const LUT_LEN: usize = 1 << LUT_BITS; // 1024 -> 4 KiB per table
const MAX_CODE_LEN: usize = 23;
const MAX_GROUPS: usize = 6;
const MAX_SELECTORS: usize = 18002;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;
const CAP: u32 = 127;

/// Bit layout of a 32-bit `RleHuff` root LUT entry (`1024 x u32 = 4 KiB`):
/// - bits `30..31`: `tag`
///   - `0` (`00`): SLOW (`EOB_FAST`, `SYM256`, `SUB_PTR`, `BAD`, or `>10`-bit slow)
///   - `1` (`01`): PURE RUN `[R]^k` (`k = 1..=10`, `v_pre = 1..=2046`, `emit = 0`)
///   - `2` (`10`): ONE LIT + TRAILING RUN `LIT(s1) + [R]^k2` (`s1 = 2..=255`, `k2 = 0..=8`, `1+v2 = 1..=511`, `emit = 1`)
///   - `3` (`11`): TWO LITS + TRAILING RUN `LIT(s1) + LIT(s2) + [R]^{0..2}` (`s1,s2 = 2..=255`, `k2 = 0..=2`, `v2 = 0..=6`, `emit = 2`)
/// - bits `0..3`: total bits consumed (`1..=10`)
/// - bits `4..5`: zero (so `shlx` shifts by `e` directly without masking!)
/// - bits `6..9`: `syms_n` = total symbols consumed (`1..=10`)
/// - bits `10..20`: `payload` (11 bits):
///   - `tag == 1`: `v_pre` (`1..=2046`)
///   - `tag == 2`: `1 + v2` (`1..=511`)
///   - `tag == 3`: `s2` (`2..=255`) in bits `10..17`, `v2` (`0..=6`) in bits `18..20`
/// - bits `21..28`: `s1` (`2..=255` for `tag == 2` and `tag == 3`; `0` for `tag == 1`)
///   Putting `s1` in bits `21..28` for BOTH `tag == 2` and `tag == 3` makes template cloning
///   a single `wrapping_add((s1 - s0) << 21)` across all literals of the same code length!
/// - bit `29`: unused (`0`)
const TAG_SH: u32 = 30;
const SYMS_SH: u32 = 6;
const PAY_SH: u32 = 10;
const S1_SH: u32 = 21;

/// For Arm R2 (`Lit3` mode on literal-heavy tables where `RUNA`/`RUNB` are rare):
/// - `tag == 3` with `bit 29 == 1`: THREE LITS `LIT(s1) + LIT(s2) + LIT(s3)` (`emit = 3`, `syms_n = 3`)!
///   - bits `0..3`: `bits` (`3..=10`), bits `4..5`: `0`
///   - bits `6..13`: `s1` (`2..=255`)
///   - bits `14..21`: `s2` (`2..=255`)
///   - bits `22..29`: `s3` (`2..=255`)
///   (In `Lit3` mode, `tag == 3` always means 3 pure literals — checked only in `decode_run_r2_lit3`!)
const L3_S1_SH: u32 = 6;
const L3_S2_SH: u32 = 14;
const L3_S3_SH: u32 = 22;

const CHUNK_CAP: usize = 540; // flush once oi >= CHUNK_FLUSH; max +8 per 4-step batch (or +12 in Lit3)
const CHUNK_FLUSH: usize = 512;

/// Sentinel in high byte of a packed `(s << 24) | run_len` packet:
/// - `0`: opening run (before first literal; occurs at most once at block start)
/// - `1`: literal symbol `256` (MTF index 255; only when `alpha == 258`)
/// - `2..=255`: ordinary literal `s` (MTF index `s - 1`)
const PKT_OPEN: u32 = 0;
const PKT_SYM256: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Unified branchless R1 (`tag = 1` pure run `K<=10`, `tag = 2` `LIT+R`, `tag = 3` `LIT+LIT+R^{0..2}`)
    R1,
    /// Per-table adaptive R2 (R1 for run/mixed tables, K=3 pure-lit loop for literal-heavy tables)
    R2,
}

#[derive(Clone)]
pub struct RleHuff {
    lut: [u32; LUT_LEN],
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    alpha: i32,
    eob: u16,
    lit3_mode: bool,
}

impl Default for RleHuff {
    fn default() -> Self {
        Self {
            lut: [0; LUT_LEN],
            sub_lut: [0; SUB_CAP],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            perm: [0; MAX_ALPHA],
            sym_len: [0; 256],
            min_len: 1,
            alpha: 0,
            eob: 0,
            lit3_mode: false,
        }
    }
}

impl RleHuff {
    #[inline(always)]
    fn symbol(&self, zn: u32, zvec: i32) -> Option<u16> {
        let i = zvec - self.base[zn as usize];
        (0..self.alpha).contains(&i).then(|| self.perm[i as usize])
    }

    /// Single-pass O(LUT) direct table build from canonical code lengths (zero search).
    pub fn build_into(&mut self, lens: &[u8], build_multi: bool, mode: Mode) {
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let n = alpha.min(256);
        self.sym_len[..n].copy_from_slice(&lens[..n]);

        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            if lu < min_l {
                min_l = lu;
            }
            if lu > max_l {
                max_l = lu;
            }
        }
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0u16; MAX_CODE_LEN];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as u16;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            let idx = pos[lu] as usize;
            self.perm[idx] = j as u16;
            pos[lu] = (idx + 1) as u16;
        }
        let mut limit = [0i32; MAX_CODE_LEN];
        let mut vec = 0i32;
        for i in min_l..=max_l {
            vec += counts[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in min_l + 1..=max_l {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        self.limit = limit;
        self.base = base;
        self.min_len = min_l as u32;
        self.alpha = alpha as i32;
        self.eob = eob;

        // Decide whether this table uses Lit3 mode (R2 only):
        // Use Lit3 when 3 literals can fit in 10 bits AND RUNA/RUNB are NOT ultra-short
        // (i.e. min(len[0], len[1]) >= 4, so runs are rare and 3-lit tuples dominate).
        let run_min = lens[0].min(lens[1]);
        let use_lit3 = mode == Mode::R2
            && build_multi
            && min_l <= 3
            && run_min >= 4;
        self.lit3_mode = use_lit3;

        // ---- Step 1: Collect canonical ranges for lengths min_l..=10 ----
        let min_len = min_l as u32;
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;

        // First fill K=1 base entries (and track RUNA/RUNB prefix codes)
        // Base encoding during Pass 1:
        // - slow/eob/sym256/bad: tag=0
        // - RUNA (0): tag=1, syms_n=1, v=1, bits=zn
        // - RUNB (1): tag=1, syms_n=1, v=2, bits=zn
        // - LIT (s in 2..=255): tag=2, syms_n=1, payload=1 (1+0), s1=s, bits=zn
        let mut runa_info: Option<(u32, usize, usize)> = None; // (len, off, span)
        let mut runb_info: Option<(u32, usize, usize)> = None;
        for zn in min_len..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            for p in a..=hi {
                let off_p = (p as usize) << sh;
                let e = match self.symbol(zn, p as i32) {
                    Some(s) if s == eob => EOB_FAST | zn,
                    Some(256) => SYM256 | zn,
                    Some(0) => {
                        runa_info = Some((zn, off_p, span));
                        (1u32 << TAG_SH) | (1u32 << PAY_SH) | (1u32 << SYMS_SH) | zn
                    }
                    Some(1) => {
                        runb_info = Some((zn, off_p, span));
                        (1u32 << TAG_SH) | (2u32 << PAY_SH) | (1u32 << SYMS_SH) | zn
                    }
                    Some(s) => {
                        (2u32 << TAG_SH)
                            | ((s as u32) << S1_SH)
                            | (1u32 << PAY_SH)
                            | (1u32 << SYMS_SH)
                            | zn
                    }
                    None => BAD,
                };
                self.lut[off_p..off_p + span].fill(e);
                filled_to = off_p + span;
            }
            a = 2 * a.max(hi + 1);
        }

        // Fill >10-bit SubLut (identical to src/huff.rs)
        if filled_to < LUT_LEN {
            if max_l <= LUT_BITS as usize {
                self.lut[filled_to..].fill(BAD);
            } else {
                self.fill_sublut(filled_to, min_len, max_l, a);
            }
        }

        if !build_multi {
            return;
        }

        // ---- Step 2: Collapse pure RUNA/RUNB sequences up to K=10 in O(span) ----
        // Build `pure_run[1024]`: for any 10-bit window starting with >=1 RUNA/RUNB,
        // store `(k << 16) | (bits << 12) | v` (0 if bit 0 is not a <=10-bit RUNA/RUNB).
        // Because `rem_bits` strictly decreases, we build it bottom-up by remaining bits or
        // simply evaluate each of the <= 2 run spans directly!
        let mut pure_run = [0u32; LUT_LEN];
        let mut has_short_run = false;
        if let Some((la, off_a, span_a)) = runa_info {
            has_short_run = true;
            let base_v = (1u32 << 16) | (la << 12) | 1u32;
            pure_run[off_a..off_a + span_a].fill(base_v);
        }
        if let Some((lb, off_b, span_b)) = runb_info {
            has_short_run = true;
            let base_v = (1u32 << 16) | (lb << 12) | 2u32;
            pure_run[off_b..off_b + span_b].fill(base_v);
        }
        if has_short_run {
            // Iteratively extend run spans from right to left (at most 9 passes, only touching
            // RUNA/RUNB spans; exits immediately when no extension fits in 10 bits).
            let r_min = runa_info
                .map(|x| x.0)
                .into_iter()
                .chain(runb_info.map(|x| x.0))
                .min()
                .unwrap();
            if r_min * 2 <= LUT_BITS {
                // Compute exact multi-digit run values for all slots inside RUNA/RUNB spans
                // using a tiny direct loop over the two spans (at most 1024 entries total!).
                let mut next_pure = pure_run;
                // Maximum chain length in 10 bits is 10 / r_min <= 10.
                // Each pass doubles the chain length (at most 4 iterations: 1->2->4->8->10!).
                for _ in 0..4 {
                    let mut changed = false;
                    for &info in &[runa_info, runb_info] {
                        let Some((_, off, span)) = info else {
                            continue;
                        };
                        for w in off..off + span {
                            let cur = next_pure[w];
                            let b1 = (cur >> 12) & 15;
                            let rem = LUT_BITS - b1;
                            if rem < r_min {
                                continue;
                            }
                            let suf_idx = (w << b1) & (LUT_LEN - 1);
                            let suf = next_pure[suf_idx];
                            if suf == 0 {
                                continue;
                            }
                            let b2 = (suf >> 12) & 15;
                            if b1 + b2 <= LUT_BITS {
                                let k1 = cur >> 16;
                                let v1 = cur & 0xfff;
                                let k2 = suf >> 16;
                                let v2 = suf & 0xfff;
                                let k = k1 + k2;
                                let v = v1 + (v2 << k1);
                                let b = b1 + b2;
                                next_pure[w] = (k << 16) | (b << 12) | v;
                                changed = true;
                            } else {
                                // Try just the single first symbol of suf if suf itself was multi-digit
                                let e_suf = self.lut[suf_idx];
                                if (e_suf >> TAG_SH) == 1 {
                                    let bs = e_suf & 15;
                                    if b1 + bs <= LUT_BITS {
                                        let k1 = cur >> 16;
                                        let v1 = cur & 0xfff;
                                        let vs = (e_suf >> PAY_SH) & 0x7ff;
                                        next_pure[w] = ((k1 + 1) << 16) | ((b1 + bs) << 12) | (v1 + (vs << k1));
                                        changed = true;
                                    }
                                }
                            }
                        }
                    }
                    pure_run = next_pure;
                    if !changed {
                        break;
                    }
                }
                // Write collapsed pure-run entries into `self.lut` for RUNA and RUNB spans
                for &info in &[runa_info, runb_info] {
                    let Some((_, off, span)) = info else {
                        continue;
                    };
                    for w in off..off + span {
                        let pr = pure_run[w];
                        let k = pr >> 16;
                        let b = (pr >> 12) & 15;
                        let v = pr & 0xfff;
                        debug_assert!(k >= 1 && k <= 10 && b >= 1 && b <= 10 && v >= 1 && v <= 2046);
                        self.lut[w] = (1u32 << TAG_SH) | (v << PAY_SH) | (k << SYMS_SH) | b;
                    }
                }
            }
        }

        // ---- Step 3: Upgrade literal spans via template cloning! ----
        // Save a copy of K=1 literal entries (tag==2) before overwriting with tag==3, OR
        // notice: since we read `suf_idx = u << zn`, we only need K=1 `s2` and `l2`!
        // Because `self.lut` at `suf_idx` has NOT been corrupted for `tag == 2` (`s1` is still at S1_SH,
        // `sym_len[s1]` gives exact `l2`!), we can read `s2` directly from `self.lut[suf_idx]`!
        let max_multi_l1 = LUT_BITS.saturating_sub(min_len);
        let mask = LUT_LEN - 1;

        if !use_lit3 {
            // R1 mode: for each literal s1 of length zn <= 10 - min_len:
            //   - if suffix starts with pure run of <= 8 digits fitting in rem_bits:
            //       tag=2: LIT(s1) + [R]^k2 (syms_n = 1 + k2, payload = 1 + v2)
            //   - else if suffix starts with literal s2 of length l2 <= rem_bits:
            //       check if 0..=2 trailing run digits fit in rem_bits - l2!
            //       tag=3: LIT(s1) + LIT(s2) + [R]^{0..2} (syms_n = 2 + k3, payload = s2 | (v3 << 8))
            // Template clone across all literals of length zn via `wrapping_add((s1 - s0) << S1_SH)`!
            // Snapshot K=1 literal info (only 1024 u16s = 2 KiB on stack) so order doesn't matter!
            let mut k1_lit = [0u16; LUT_LEN]; // (s << 4) | len if K=1 literal, else 0
            for w in 0..filled_to {
                let e = self.lut[w];
                if (e >> TAG_SH) == 2 {
                    let s = (e >> S1_SH) & 0xff;
                    let l = e & 15;
                    k1_lit[w] = ((s << 4) | l) as u16;
                }
            }

            for zn in min_len..=max_multi_l1 {
                let (lo_p, hi_p) = zn_ranges[zn as usize];
                if lo_p > hi_p {
                    continue;
                }
                let sh = (LUT_BITS - zn) as usize;
                let span = 1usize << sh;
                let rem = LUT_BITS - zn;
                let mut tpl: Option<(usize, u32)> = None;

                for p in lo_p..=hi_p {
                    let off_p = (p as usize) << sh;
                    let e0 = self.lut[off_p];
                    if (e0 >> TAG_SH) != 2 {
                        continue; // skip EOB, SYM256, RUNA, RUNB, BAD
                    }
                    let s1 = (e0 >> S1_SH) & 0xff;
                    if let Some((off0, s0)) = tpl {
                        let delta = s1.wrapping_sub(s0) << S1_SH;
                        for u in 0..span {
                            self.lut[off_p + u] = self.lut[off0 + u].wrapping_add(delta);
                        }
                    } else {
                        for u in 0..span {
                            let suf_idx = (u << zn) & mask;
                            let pr = pure_run[suf_idx];
                            if pr != 0 {
                                // Suffix starts with RUNA/RUNB! Find longest run chain fitting in `rem` bits
                                // (and k2 <= 8 so 1 + v2 <= 511 fits in 9 bits!)
                                let (k2, b2, v2) = fit_run_prefix_exact(&pure_run, &self.lut, &self.sym_len, suf_idx, rem, 8);
                                if k2 > 0 {
                                    self.lut[off_p + u] = (2u32 << TAG_SH)
                                        | (s1 << S1_SH)
                                        | ((1 + v2) << PAY_SH)
                                        | ((1 + k2) << SYMS_SH)
                                        | (zn + b2);
                                }
                                continue;
                            }
                            let kl = k1_lit[suf_idx];
                            if kl != 0 {
                                let s2 = (kl >> 4) as u32;
                                let l2 = (kl & 15) as u32;
                                if l2 <= rem {
                                    let rem2 = rem - l2;
                                    let (k3, b3, v3) = if rem2 > 0 && has_short_run {
                                        let suf2 = (suf_idx << l2) & mask;
                                        fit_run_prefix_exact(&pure_run, &self.lut, &self.sym_len, suf2, rem2, 2)
                                    } else {
                                        (0, 0, 0)
                                    };
                                    debug_assert!(v3 <= 6 && k3 <= 2);
                                    let pay = s2 | (v3 << 8);
                                    self.lut[off_p + u] = (3u32 << TAG_SH)
                                        | (s1 << S1_SH)
                                        | (pay << PAY_SH)
                                        | ((2 + k3) << SYMS_SH)
                                        | (zn + l2 + b3);
                                }
                            }
                        }
                        tpl = Some((off_p, s1));
                    }
                }
            }
        } else {
            // R2 Lit3 mode (literal-heavy table with min_l <= 3 and run_min >= 4):
            // - tag=1: pure run (K<=10, rare)
            // - tag=2: LIT(s1) + [R]^k2 (or single LIT(s1))
            // - tag=3: 2 or 3 pure literals! Packed as:
            //   - s1 in bits 6..13, s2 in bits 14..21, s3 in bits 22..29 (s3 == 0 => 2 lits, s3 >= 2 => 3 lits!)
            //   - bits in 0..3, bits 4..5 == 0
            let mut k1_lit = [0u16; LUT_LEN];
            for w in 0..filled_to {
                let e = self.lut[w];
                if (e >> TAG_SH) == 2 {
                    let s = (e >> S1_SH) & 0xff;
                    let l = e & 15;
                    k1_lit[w] = ((s << 4) | l) as u16;
                }
            }
            for zn in min_len..=max_multi_l1 {
                let (lo_p, hi_p) = zn_ranges[zn as usize];
                if lo_p > hi_p {
                    continue;
                }
                let sh = (LUT_BITS - zn) as usize;
                let span = 1usize << sh;
                let rem = LUT_BITS - zn;
                for p in lo_p..=hi_p {
                    let off_p = (p as usize) << sh;
                    let e0 = self.lut[off_p];
                    if (e0 >> TAG_SH) != 2 {
                        continue;
                    }
                    let s1 = (e0 >> S1_SH) & 0xff;
                    for u in 0..span {
                        let suf_idx = (u << zn) & mask;
                        let kl2 = k1_lit[suf_idx];
                        if kl2 != 0 {
                            let s2 = (kl2 >> 4) as u32;
                            let l2 = (kl2 & 15) as u32;
                            if l2 <= rem {
                                let rem2 = rem - l2;
                                let mut s3 = 0u32;
                                let mut l3 = 0u32;
                                if rem2 >= min_len {
                                    let suf2 = (suf_idx << l2) & mask;
                                    let kl3 = k1_lit[suf2];
                                    if kl3 != 0 {
                                        let cand_l3 = (kl3 & 15) as u32;
                                        if cand_l3 <= rem2 {
                                            s3 = (kl3 >> 4) as u32;
                                            l3 = cand_l3;
                                        }
                                    }
                                }
                                self.lut[off_p + u] = (3u32 << TAG_SH)
                                    | (s3 << L3_S3_SH)
                                    | (s2 << L3_S2_SH)
                                    | (s1 << L3_S1_SH)
                                    | (zn + l2 + l3);
                                continue;
                            }
                        }
                        if has_short_run && pure_run[suf_idx] != 0 {
                            let (k2, b2, v2) = fit_run_prefix_exact(&pure_run, &self.lut, &self.sym_len, suf_idx, rem, 8);
                            if k2 > 0 {
                                self.lut[off_p + u] = (2u32 << TAG_SH)
                                    | (s1 << S1_SH)
                                    | ((1 + v2) << PAY_SH)
                                    | ((1 + k2) << SYMS_SH)
                                    | (zn + b2);
                            }
                        }
                    }
                }
            }
        }
    }

    fn fill_sublut(&mut self, filled_to: usize, min_len: u32, max_l: usize, a: i64) {
        self.lut[filled_to..].fill(0);
        let mut ranges = [(0u32, 0i64, -1i64); 10];
        let mut sub_used = 0usize;
        let mut pending: Option<(usize, u32)> = None;
        let mut assign = |lut: &mut [u32; LUT_LEN], w: usize, d_w: u32| {
            if w >= filled_to && sub_used + (1usize << d_w) <= SUB_CAP {
                lut[w] = SUB_PTR | (d_w << 16) | (sub_used as u32);
                sub_used += 1usize << d_w;
            }
        };
        let start_zn = (LUT_BITS + 1).max(min_len);
        let mut a_hi = a;
        for zn in start_zn..=(max_l as u32) {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            ranges[(zn - 11) as usize] = (zn, a_hi, hi);
            if hi >= a_hi {
                let sh = zn - LUT_BITS;
                let w_lo = (a_hi >> sh) as usize;
                let w_hi = ((hi >> sh) as usize).min(LUT_LEN - 1);
                for w in w_lo..=w_hi {
                    match pending {
                        Some((pw, _)) if pw == w => {}
                        Some((pw, pd)) => assign(&mut self.lut, pw, pd),
                        None => {}
                    }
                    pending = Some((w, sh));
                }
            }
            a_hi = 2 * a_hi.max(hi + 1);
        }
        if let Some((pw, pd)) = pending {
            assign(&mut self.lut, pw, pd);
        }
        if sub_used == 0 {
            return;
        }
        self.sub_lut[..sub_used].fill(SUB_BAD_U16);
        for &(zn, lo_c, hi_c) in &ranges {
            if zn == 0 || lo_c > hi_c {
                continue;
            }
            let sh = zn - LUT_BITS;
            for p in lo_c..=hi_c {
                let e_root = self.lut[(p >> sh) as usize];
                if (e_root & SUB_PTR) == 0 {
                    continue;
                }
                let d_w = (e_root >> 16) & 15;
                let sub_off = (e_root & 0xffff) as usize;
                let idx_sym = (p as i32) - self.base[zn as usize];
                let se = if (0..self.alpha).contains(&idx_sym) {
                    (self.perm[idx_sym as usize] << 6) | (zn as u16)
                } else {
                    SUB_BAD_U16
                };
                let pad = d_w - sh;
                let local = ((p as usize) & ((1usize << sh) - 1)) << pad;
                self.sub_lut[sub_off + local..sub_off + local + (1usize << pad)].fill(se);
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {
        if (e & SUB_PTR) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = (e & 0xffff) as usize;
            let d_w = (e >> 16) & 15;
            let idx = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (Ok(se >> 6), r);
            }
        } else if (e & EOB_FAST) != 0 {
            r.skip_short(e & 63);
            return (Ok(self.eob), r);
        } else if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            return (Ok(256), r);
        } else if (e & BAD) != 0 {
            return (Err(ErrorKind::BadHuffmanCode), r);
        }
        let mut br = Bits::of(data, r);
        let s = self.decode_slow(&mut br);
        br.refill();
        (s, br.parts().1)
    }

    #[cold]
    fn decode_slow(&self, br: &mut Bits) -> Result<u16, ErrorKind> {
        let mut zn = self.min_len;
        let mut zvec = br.peek(zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return Err(ErrorKind::BadHuffmanCode);
            }
            zvec = br.peek(zn) as i32;
        }
        br.skip(zn);
        self.symbol(zn, zvec).ok_or(ErrorKind::BadHuffmanCode)
    }
}

/// Exact prefix run fitter with `sym_len`.
#[inline(always)]
fn fit_run_prefix_exact(
    pure_run: &[u32; LUT_LEN],
    lut: &[u32; LUT_LEN],
    sym_len: &[u8; 256],
    mut idx: usize,
    rem_bits: u32,
    max_k: u32,
) -> (u32, u32, u32) {
    let pr = pure_run[idx];
    if pr == 0 {
        return (0, 0, 0);
    }
    let k = pr >> 16;
    let b = (pr >> 12) & 15;
    if b <= rem_bits && k <= max_k {
        return (k, b, pr & 0xfff);
    }
    let mut k_acc = 0u32;
    let mut b_acc = 0u32;
    let mut v_acc = 0u32;
    while k_acc < max_k && b_acc < rem_bits {
        if pure_run[idx] == 0 {
            break;
        }
        let e = lut[idx];
        let v_full = (e >> PAY_SH) & 0x7ff;
        let sym = if (v_full & 1) == 1 { 0usize } else { 1usize };
        let l = sym_len[sym] as u32;
        if b_acc + l > rem_bits {
            break;
        }
        v_acc += (1 + sym as u32) << k_acc;
        k_acc += 1;
        b_acc += l;
        idx = (idx << l) & (LUT_LEN - 1);
    }
    (k_acc, b_acc, v_acc)
}

#[cold]
#[inline(never)]
fn cold_hint() {}

/// 64-byte aligned MTF + Runs output state for direct bitmap-free AVX2 draining.
#[repr(C, align(64))]
struct MtfState {
    front: [u8; 32],
    rows: [u8; 224],
    cnt: [u32; 256],
    slack: usize,
    big: u64,
    max_len: u64,
    open_done: bool,
    bailed: bool,
}

impl MtfState {
    #[inline(always)]
    fn init(&mut self, seq_to_unseq: &[u8; 256], max_len: usize) {
        self.front.copy_from_slice(&seq_to_unseq[..32]);
        self.rows.copy_from_slice(&seq_to_unseq[32..]);
        self.cnt = [0u32; 256];
        self.slack = max_len / CAP as usize + 1;
        self.big = 0;
        self.max_len = max_len as u64;
        self.open_done = false;
        self.bailed = false;
    }
}

/// Isolated `#[cold] #[inline(never)]` AVX2 YMM second-level MTF shift (identical to `runs::second`).
/// Kept out-of-line so `drain_direct_mtf_avx2` stays pure 128-bit XMM with ZERO `vzeroupper`!
#[cfg(target_arch = "x86_64")]
#[cold]
#[inline(never)]
#[target_feature(enable = "avx2")]
unsafe fn second_cold(tail: *mut u8, t: usize, f1: std::arch::x86_64::__m128i) -> u8 {
    use std::arch::x86_64::*;
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    // SAFETY: `t < 224`, `tail` is 64-byte aligned and holds 224 bytes.
    let v = unsafe { *tail.add(t) };
    let row = |j: usize| unsafe { _mm256_load_si256(tail.add(32 * j) as *const __m256i) };
    let below0 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(f1), f1);
    let on = |r: __m256i, below: __m256i| {
        _mm256_alignr_epi8::<15>(r, _mm256_permute2x128_si256::<0x03>(r, below))
    };
    if t < 32 {
        let r0 = row(0);
        let m = _mm256_cmpgt_epi8(_mm256_set1_epi8(t as i8 + 1), idx);
        unsafe {
            _mm256_store_si256(
                tail as *mut __m256i,
                _mm256_blendv_epi8(r0, on(r0, below0), m),
            );
        }
    } else {
        let tv = _mm256_set1_epi8(t as u8 as i8);
        let r: [__m256i; 7] = std::array::from_fn(row);
        for j in 0..7 {
            let p = _mm256_add_epi8(idx, _mm256_set1_epi8((32 * j) as u8 as i8));
            let m = _mm256_cmpeq_epi8(_mm256_min_epu8(p, tv), p);
            let below = if j == 0 { below0 } else { r[j - 1] };
            let new = _mm256_blendv_epi8(r[j], on(r[j], below), m);
            unsafe {
                _mm256_store_si256(tail.add(32 * j) as *mut __m256i, new);
            }
        }
    }
    v
}

/// Emit a long run (`total > CAP = 127`) into `runs_vec` and update `cnt`, `big`, `slack`.
#[cold]
#[inline(never)]
fn emit_long_into_runs(st: &mut MtfState, runs_vec: &mut Vec<u16>, c: usize, total: u64) -> bool {
    let recs = total.div_ceil(CAP as u64);
    let more = recs.saturating_sub(1) as usize;
    st.big += total;
    if more > st.slack || st.big > st.max_len {
        st.bailed = true;
        return false;
    }
    st.slack -= more;
    st.cnt[c] = st.cnt[c].wrapping_add(total as u32);
    runs_vec.reserve(recs as usize);
    let mut left = total;
    while left > 0 {
        let len = left.min(CAP as u64);
        runs_vec.push(((c as u16) << 8) | (len as u16));
        left -= len;
    }
    true
}

/// Pure 128-bit XMM direct bitmap-free MTF drain (`#[inline(never)]`, ZERO `vzeroupper`!).
///
/// Consumes `pkts` of `(mtf_lit << 24) | run_len` (no `PKT_OPEN`, already handled before first
/// drain; `mtf_lit == 1` is `SYM256`, `2..=255` are ordinary literals) and appends exact
/// `Runs` `u16` records `(c << 8) | len` directly into `runs_vec` while accumulating `st.cnt`.
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2")]
unsafe fn drain_direct_mtf_avx2(
    st: &mut MtfState,
    mut pkts: &[u32],
    runs_vec: &mut Vec<u16>,
) -> bool {
    use std::arch::x86_64::*;

    if pkts.is_empty() {
        return true;
    }

    // Handle opening run (packet 0 of block) once outside the hot loop
    if !st.open_done {
        st.open_done = true;
        let p0 = pkts[0];
        if (p0 >> 24) == PKT_OPEN {
            let open_len = (p0 & 0x00ff_ffff) as u64;
            if open_len > 0 {
                let c0 = st.front[0] as usize;
                if !emit_long_into_runs(st, runs_vec, c0, open_len) {
                    return false;
                }
            }
            pkts = &pkts[1..];
            if pkts.is_empty() {
                return true;
            }
        }
    }

    // Reserve capacity for at least `pkts.len()` short records (1 per literal) up front
    runs_vec.reserve(pkts.len());
    let base_len = runs_vec.len();
    let out0 = unsafe { runs_vec.as_mut_ptr().add(base_len) };
    let mut out = out0;

    // SAFETY: `MtfState` is `repr(C, align(64))` with `front: [u8; 32]` at offset 0.
    let mut f0 = unsafe { _mm_load_si128(st.front.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_load_si128(st.front.as_ptr().add(16) as *const __m128i) };
    let tail = st.rows.as_mut_ptr();
    let steps = STEPS.as_ptr();
    let cnt = st.cnt.as_mut_ptr();

    let mut cur = pkts.as_ptr();
    let end = unsafe { cur.add(pkts.len()) };

    while cur < end {
        // SAFETY: `cur < end` within `pkts`.
        let pkt = unsafe { *cur };
        cur = unsafe { cur.add(1) };
        let s = (pkt >> 24) as usize;
        if s.wrapping_sub(2) < 31 {
            // 98.48% fast path: `2 <= s <= 32` -> 2-cycle 128-bit `(f0, f1)` STEPS32
            // SAFETY: `1 <= s - 1 <= 31 < 32`, `Step` is 64-byte aligned.
            let t = unsafe { steps.add(s - 1) };
            let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
            let b = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
            let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
            let d = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
            let g0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, b));
            f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, d));
            f0 = g0;
        } else {
            // Cold tail: `s == 1` (`SYM256`, idx 255 -> t=223) or `33 <= s <= 255` (`t = s - 33`)
            let t_idx = if s == PKT_SYM256 as usize { 223 } else { s - 33 };
            let v = unsafe { second_cold(tail, t_idx, f1) };
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        }

        let c = _mm_cvtsi128_si32(f0) as u8 as usize;
        let total = pkt & 0x00ff_ffff;
        if total <= CAP {
            // SAFETY: `runs_vec` reserved `pkts.len()` slots; each short packet writes 1 `u16`.
            unsafe {
                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                *cnt.add(c) = (*cnt.add(c)).wrapping_add(total);
            }
        } else {
            // Cold long run (>127): commit written records, emit long run, re-reserve remainder
            let written = unsafe { out.offset_from(out0) as usize };
            unsafe {
                runs_vec.set_len(base_len + written);
            }
            if !emit_long_into_runs(st, runs_vec, c, total as u64) {
                unsafe {
                    _mm_store_si128(st.front.as_mut_ptr() as *mut __m128i, f0);
                    _mm_store_si128(st.front.as_mut_ptr().add(16) as *mut __m128i, f1);
                }
                return false;
            }
            // Tail-recurse / continue cleanly on remaining packets
            let rem = unsafe { end.offset_from(cur) as usize };
            unsafe {
                _mm_store_si128(st.front.as_mut_ptr() as *mut __m128i, f0);
                _mm_store_si128(st.front.as_mut_ptr().add(16) as *mut __m128i, f1);
            }
            if rem == 0 {
                return true;
            }
            let tail_slice = unsafe { std::slice::from_raw_parts(cur, rem) };
            return unsafe { drain_direct_mtf_avx2(st, tail_slice, runs_vec) };
        }
    }

    let written = unsafe { out.offset_from(out0) as usize };
    unsafe {
        runs_vec.set_len(base_len + written);
        _mm_store_si128(st.front.as_mut_ptr() as *mut __m128i, f0);
        _mm_store_si128(st.front.as_mut_ptr().add(16) as *mut __m128i, f1);
    }
    true
}

/// Scalar fallback drain (non-AVX2 or testing).
#[allow(dead_code)]
fn drain_direct_mtf_scalar(st: &mut MtfState, mut pkts: &[u32], runs_vec: &mut Vec<u16>) -> bool {
    if pkts.is_empty() {
        return true;
    }
    if !st.open_done {
        st.open_done = true;
        let p0 = pkts[0];
        if (p0 >> 24) == PKT_OPEN {
            let open_len = (p0 & 0x00ff_ffff) as u64;
            if open_len > 0 {
                let c0 = st.front[0] as usize;
                if !emit_long_into_runs(st, runs_vec, c0, open_len) {
                    return false;
                }
            }
            pkts = &pkts[1..];
        }
    }
    let mut list = [0u8; 256];
    list[..32].copy_from_slice(&st.front);
    list[32..].copy_from_slice(&st.rows);
    for &pkt in pkts {
        let s = (pkt >> 24) as usize;
        let mtf_idx = if s == PKT_SYM256 as usize { 255 } else { s - 1 };
        let c = list[mtf_idx];
        list.copy_within(0..mtf_idx, 1);
        list[0] = c;
        let total = pkt & 0x00ff_ffff;
        if total <= CAP {
            runs_vec.push(((c as u16) << 8) | (total as u16));
            st.cnt[c as usize] = st.cnt[c as usize].wrapping_add(total);
        } else if !emit_long_into_runs(st, runs_vec, c as usize, total as u64) {
            st.front.copy_from_slice(&list[..32]);
            st.rows.copy_from_slice(&list[32..]);
            return false;
        }
    }
    st.front.copy_from_slice(&list[..32]);
    st.rows.copy_from_slice(&list[32..]);
    true
}

#[inline(always)]
fn drain_chunk(st: &mut MtfState, pkts: &[u32], runs_vec: &mut Vec<u16>) -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: probe runs on x86_64 AVX2 host (checked once at startup).
        unsafe { drain_direct_mtf_avx2(st, pkts, runs_vec) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        drain_direct_mtf_scalar(st, pkts, runs_vec)
    }
}

struct RleRunState {
    prev_lit: u32,
    run_acc: u64,
    run_shift: u32,
    oi: usize,
    chunk: [u32; CHUNK_CAP],
}

impl RleRunState {
    #[inline(always)]
    fn new() -> Self {
        Self {
            prev_lit: PKT_OPEN,
            run_acc: 0,
            run_shift: 0,
            oi: 0,
            chunk: [0u32; CHUNK_CAP],
        }
    }

    #[inline(always)]
    fn reset(&mut self) {
        self.prev_lit = PKT_OPEN;
        self.run_acc = 0;
        self.run_shift = 0;
        self.oi = 0;
    }

    #[inline(always)]
    fn push_single_sym(&mut self, sym: u16, mtf: &mut MtfState, runs_vec: &mut Vec<u16>) -> bool {
        if sym <= 1 {
            if self.run_shift >= 22 {
                mtf.bailed = true;
                return false;
            }
            self.run_acc += (1 + sym as u64) << self.run_shift;
            self.run_shift += 1;
        } else {
            if self.run_shift >= 22 {
                mtf.bailed = true;
                return false;
            }
            self.chunk[self.oi] = (self.prev_lit << 24) | (self.run_acc as u32);
            self.oi += 1;
            self.prev_lit = if sym == 256 { PKT_SYM256 } else { sym as u32 };
            self.run_acc = 1;
            self.run_shift = 0;
            if self.oi >= CHUNK_FLUSH {
                let ok = drain_chunk(mtf, &self.chunk[..self.oi], runs_vec);
                self.oi = 0;
                if !ok {
                    return false;
                }
            }
        }
        true
    }

    #[inline(always)]
    fn finish_eob(&mut self, mtf: &mut MtfState, runs_vec: &mut Vec<u16>) -> bool {
        if self.run_shift >= 22 {
            mtf.bailed = true;
            return false;
        }
        self.chunk[self.oi] = (self.prev_lit << 24) | (self.run_acc as u32);
        self.oi += 1;
        let ok = drain_chunk(mtf, &self.chunk[..self.oi], runs_vec);
        self.oi = 0;
        ok
    }
}

enum StepOut {
    Continue,
    Eob,
    Bail,
    Err(ErrorKind),
}

/// Core `R1` unified branchless `RleHuff` run decoder (`#[target_feature(enable = "bmi2")]`,
/// zero `vzeroupper`, zero `SymBuf`, zero bitmaps).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_run_r1_bmi2(
    h: &RleHuff,
    r_out: &mut Reg,
    data: &[u8],
    rs: &mut RleRunState,
    mtf: &mut MtfState,
    runs_vec: &mut Vec<u16>,
    target: usize,
) -> StepOut {
    let mut r = *r_out;
    let mut prev_lit = rs.prev_lit;
    let mut run_acc = rs.run_acc;
    let mut run_shift = rs.run_shift;
    let mut oi = rs.oi;
    let mut rem_syms = target;
    let eob = h.eob;
    let lut = &h.lut;
    let chunk_ptr = rs.chunk.as_mut_ptr();

    macro_rules! save_state {
        () => {{
            rs.prev_lit = prev_lit;
            rs.run_acc = run_acc;
            rs.run_shift = run_shift;
            rs.oi = oi;
            *r_out = r;
        }};
    }

    macro_rules! handle_slow {
        ($e:expr) => {{
            cold_hint();
            if ($e & SYM256) != 0 {
                r.skip_short($e & 63);
                if run_shift >= 22 {
                    mtf.bailed = true;
                    save_state!();
                    return StepOut::Bail;
                }
                unsafe {
                    *chunk_ptr.add(oi) = (prev_lit << 24) | (run_acc as u32);
                }
                oi += 1;
                prev_lit = PKT_SYM256;
                run_acc = 1;
                run_shift = 0;
                rem_syms -= 1;
            } else {
                let (s_res, after) = h.decode_entry_slow($e, r, data);
                r = after;
                let s = match s_res {
                    Ok(s) => s,
                    Err(err) => {
                        save_state!();
                        return StepOut::Err(err);
                    }
                };
                if s == eob {
                    save_state!();
                    if !rs.finish_eob(mtf, runs_vec) {
                        return StepOut::Bail;
                    }
                    return StepOut::Eob;
                }
                if s <= 1 {
                    if run_shift >= 22 {
                        mtf.bailed = true;
                        save_state!();
                        return StepOut::Bail;
                    }
                    run_acc += (1 + s as u64) << run_shift;
                    run_shift += 1;
                } else {
                    if run_shift >= 22 {
                        mtf.bailed = true;
                        save_state!();
                        return StepOut::Bail;
                    }
                    unsafe {
                        *chunk_ptr.add(oi) = (prev_lit << 24) | (run_acc as u32);
                    }
                    oi += 1;
                    prev_lit = if s == 256 { PKT_SYM256 } else { s as u32 };
                    run_acc = 1;
                    run_shift = 0;
                }
                rem_syms -= 1;
            }
        }};
    }

    macro_rules! fast_step {
        ($refill:expr, $bad_sh:ident) => {{
            let e = lut[r.peek_live(LUT_BITS) as usize];
            if $refill {
                r.refill(data);
            }
            let tag = e >> TAG_SH;
            if tag != 0 {
                r.skip_short_shl_low4(e);
                let syms_n = (e >> SYMS_SH) & 15;
                let payload = (e >> PAY_SH) & 0x7ff;
                let s1 = (e >> S1_SH) & 0xff;
                let emit = (tag - 1) as usize; // 0, 1, or 2

                // Speculative 2-slot write into L1d-hot chunk (zero branches!)
                unsafe {
                    *chunk_ptr.add(oi) = (prev_lit << 24) | (run_acc as u32);
                    *chunk_ptr.add(oi + 1) = (s1 << 24) | 1;
                }
                oi += emit;

                // Branchless state update (CMOVs, zero data-dependent branches!)
                let next_acc_run = run_acc.wrapping_add((payload as u64) << run_shift);
                let next_sh_run = run_shift + syms_n;
                let acc_lit = if tag == 2 {
                    payload as u64
                } else {
                    ((payload >> 8) + 1) as u64
                };
                let sh_lit = syms_n - (emit as u32);
                let lit_next = if tag == 3 { payload & 0xff } else { s1 };

                let is_lit = tag >= 2;
                prev_lit = if is_lit { lit_next } else { prev_lit };
                run_acc = if is_lit { acc_lit } else { next_acc_run };
                run_shift = if is_lit { sh_lit } else { next_sh_run };
                $bad_sh |= run_shift.saturating_sub(21);
                rem_syms -= syms_n as usize;
            } else {
                handle_slow!(e);
            }
        }};
    }

    r.refill(data);
    // Unrolled 4-step batches while `rem_syms >= 40` (4 * max 10 syms/lookup = 40)
    while rem_syms >= 40 {
        while rem_syms >= 40 && oi < CHUNK_FLUSH {
            let mut bad_sh = 0u32;
            fast_step!(false, bad_sh);
            fast_step!(false, bad_sh);
            fast_step!(false, bad_sh);
            fast_step!(true, bad_sh);
            if bad_sh != 0 {
                mtf.bailed = true;
                save_state!();
                return StepOut::Bail;
            }
        }
        if oi >= CHUNK_FLUSH {
            let ok = drain_chunk(mtf, &rs.chunk[..oi], runs_vec);
            oi = 0;
            if !ok {
                save_state!();
                return StepOut::Bail;
            }
        }
    }

    // Single-lookup loop while `rem_syms >= 10`
    while rem_syms >= 10 {
        if r.live < LUT_BITS {
            r.refill(data);
        }
        let mut bad_sh = 0u32;
        fast_step!(false, bad_sh);
        if bad_sh != 0 {
            mtf.bailed = true;
            save_state!();
            return StepOut::Bail;
        }
        if oi >= CHUNK_FLUSH {
            let ok = drain_chunk(mtf, &rs.chunk[..oi], runs_vec);
            oi = 0;
            if !ok {
                save_state!();
                return StepOut::Bail;
            }
        }
    }

    // Final `< 10` symbols of the coalesced selector run: still take fast entry if `syms_n <= rem_syms`,
    // otherwise peel the exact first symbol using `sym_len` (zero extra tables!).
    while rem_syms > 0 {
        if r.live < LUT_BITS {
            r.refill(data);
        }
        let e = lut[r.peek_live(LUT_BITS) as usize];
        let tag = e >> TAG_SH;
        if tag != 0 {
            let syms_n = ((e >> SYMS_SH) & 15) as usize;
            if syms_n <= rem_syms {
                let mut bad_sh = 0u32;
                fast_step!(false, bad_sh);
                if bad_sh != 0 {
                    mtf.bailed = true;
                    save_state!();
                    return StepOut::Bail;
                }
            } else {
                // Peel exact 1st symbol from `e`!
                let sym: u16 = if tag == 1 {
                    let v = (e >> PAY_SH) & 0x7ff;
                    if (v & 1) == 1 { 0 } else { 1 }
                } else {
                    ((e >> S1_SH) & 0xff) as u16
                };
                r.skip_short(h.sym_len[sym as usize] as u32);
                save_state!();
                if !rs.push_single_sym(sym, mtf, runs_vec) {
                    return StepOut::Bail;
                }
                prev_lit = rs.prev_lit;
                run_acc = rs.run_acc;
                run_shift = rs.run_shift;
                oi = rs.oi;
                rem_syms -= 1;
            }
        } else {
            handle_slow!(e);
        }
        if oi >= CHUNK_FLUSH {
            let ok = drain_chunk(mtf, &rs.chunk[..oi], runs_vec);
            oi = 0;
            if !ok {
                save_state!();
                return StepOut::Bail;
            }
        }
    }

    save_state!();
    StepOut::Continue
}

/// Core `R2` Lit3 run decoder (for literal-heavy tables where `tag == 3` packs 2 or 3 pure literals).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn decode_run_r2_lit3_bmi2(
    h: &RleHuff,
    r_out: &mut Reg,
    data: &[u8],
    rs: &mut RleRunState,
    mtf: &mut MtfState,
    runs_vec: &mut Vec<u16>,
    target: usize,
) -> StepOut {
    let mut r = *r_out;
    let mut prev_lit = rs.prev_lit;
    let mut run_acc = rs.run_acc;
    let mut run_shift = rs.run_shift;
    let mut oi = rs.oi;
    let mut rem_syms = target;
    let eob = h.eob;
    let lut = &h.lut;
    let chunk_ptr = rs.chunk.as_mut_ptr();

    macro_rules! save_state {
        () => {{
            rs.prev_lit = prev_lit;
            rs.run_acc = run_acc;
            rs.run_shift = run_shift;
            rs.oi = oi;
            *r_out = r;
        }};
    }

    macro_rules! step_lit3 {
        ($refill:expr, $bad_sh:ident) => {{
            let e = lut[r.peek_live(LUT_BITS) as usize];
            if $refill {
                r.refill(data);
            }
            let tag = e >> TAG_SH;
            if tag == 3 {
                // 2 or 3 pure literals (dominant fast path on literal-heavy tables!)
                r.skip_short_shl_low4(e);
                let s1 = (e >> L3_S1_SH) & 0xff;
                let s2 = (e >> L3_S2_SH) & 0xff;
                let s3 = (e >> L3_S3_SH) & 0xff;
                let has3 = (s3 != 0) as usize;
                unsafe {
                    *chunk_ptr.add(oi) = (prev_lit << 24) | (run_acc as u32);
                    *chunk_ptr.add(oi + 1) = (s1 << 24) | 1;
                    *chunk_ptr.add(oi + 2) = (s2 << 24) | 1;
                }
                oi += 2 + has3;
                prev_lit = if has3 != 0 { s3 } else { s2 };
                run_acc = 1;
                run_shift = 0;
                rem_syms -= 2 + has3;
            } else if tag != 0 {
                r.skip_short_shl_low4(e);
                let syms_n = (e >> SYMS_SH) & 15;
                let payload = (e >> PAY_SH) & 0x7ff;
                let s1 = (e >> S1_SH) & 0xff;
                let emit = (tag - 1) as usize; // 0 or 1
                unsafe {
                    *chunk_ptr.add(oi) = (prev_lit << 24) | (run_acc as u32);
                }
                oi += emit;
                let is_lit = tag == 2;
                let next_acc = if is_lit {
                    payload as u64
                } else {
                    run_acc.wrapping_add((payload as u64) << run_shift)
                };
                let next_sh = if is_lit { syms_n - 1 } else { run_shift + syms_n };
                prev_lit = if is_lit { s1 } else { prev_lit };
                run_acc = next_acc;
                run_shift = next_sh;
                $bad_sh |= run_shift.saturating_sub(21);
                rem_syms -= syms_n as usize;
            } else {
                cold_hint();
                if (e & SYM256) != 0 {
                    r.skip_short(e & 63);
                    if run_shift >= 22 {
                        mtf.bailed = true;
                        save_state!();
                        return StepOut::Bail;
                    }
                    unsafe {
                        *chunk_ptr.add(oi) = (prev_lit << 24) | (run_acc as u32);
                    }
                    oi += 1;
                    prev_lit = PKT_SYM256;
                    run_acc = 1;
                    run_shift = 0;
                    rem_syms -= 1;
                } else {
                    let (s_res, after) = h.decode_entry_slow(e, r, data);
                    r = after;
                    let s = match s_res {
                        Ok(s) => s,
                        Err(err) => {
                            save_state!();
                            return StepOut::Err(err);
                        }
                    };
                    if s == eob {
                        save_state!();
                        if !rs.finish_eob(mtf, runs_vec) {
                            return StepOut::Bail;
                        }
                        return StepOut::Eob;
                    }
                    save_state!();
                    if !rs.push_single_sym(s, mtf, runs_vec) {
                        return StepOut::Bail;
                    }
                    prev_lit = rs.prev_lit;
                    run_acc = rs.run_acc;
                    run_shift = rs.run_shift;
                    oi = rs.oi;
                    rem_syms -= 1;
                }
            }
        }};
    }

    r.refill(data);
    while rem_syms >= 40 {
        while rem_syms >= 40 && oi < CHUNK_FLUSH {
            let mut bad_sh = 0u32;
            step_lit3!(false, bad_sh);
            step_lit3!(false, bad_sh);
            step_lit3!(false, bad_sh);
            step_lit3!(true, bad_sh);
            if bad_sh != 0 {
                mtf.bailed = true;
                save_state!();
                return StepOut::Bail;
            }
        }
        if oi >= CHUNK_FLUSH {
            let ok = drain_chunk(mtf, &rs.chunk[..oi], runs_vec);
            oi = 0;
            if !ok {
                save_state!();
                return StepOut::Bail;
            }
        }
    }

    while rem_syms > 0 {
        if r.live < LUT_BITS {
            r.refill(data);
        }
        let e = lut[r.peek_live(LUT_BITS) as usize];
        let tag = e >> TAG_SH;
        if tag != 0 {
            let syms_n = if tag == 3 {
                2 + (((e >> L3_S3_SH) & 0xff) != 0) as usize
            } else {
                ((e >> SYMS_SH) & 15) as usize
            };
            if syms_n <= rem_syms {
                let mut bad_sh = 0u32;
                step_lit3!(false, bad_sh);
                if bad_sh != 0 {
                    mtf.bailed = true;
                    save_state!();
                    return StepOut::Bail;
                }
            } else {
                let sym: u16 = if tag == 3 {
                    ((e >> L3_S1_SH) & 0xff) as u16
                } else if tag == 2 {
                    ((e >> S1_SH) & 0xff) as u16
                } else {
                    let v = (e >> PAY_SH) & 0x7ff;
                    if (v & 1) == 1 { 0 } else { 1 }
                };
                r.skip_short(h.sym_len[sym as usize] as u32);
                save_state!();
                if !rs.push_single_sym(sym, mtf, runs_vec) {
                    return StepOut::Bail;
                }
                prev_lit = rs.prev_lit;
                run_acc = rs.run_acc;
                run_shift = rs.run_shift;
                oi = rs.oi;
                rem_syms -= 1;
            }
        } else {
            let mut bad_sh = 0u32;
            step_lit3!(false, bad_sh);
            if bad_sh != 0 {
                mtf.bailed = true;
                save_state!();
                return StepOut::Bail;
            }
        }
        if oi >= CHUNK_FLUSH {
            let ok = drain_chunk(mtf, &rs.chunk[..oi], runs_vec);
            oi = 0;
            if !ok {
                save_state!();
                return StepOut::Bail;
            }
        }
    }

    save_state!();
    StepOut::Continue
}

/// Reusable scratch for direct RLE2-executing block acquisition.
pub struct RleScratch {
    sel_runs: Box<[(u8, u16); MAX_SELECTORS]>,
    tables: Box<[RleHuff; MAX_GROUPS]>,
    rs: Box<RleRunState>,
    mtf: Box<MtfState>,
}

impl Default for RleScratch {
    fn default() -> Self {
        Self {
            sel_runs: Box::new([(0, 0); MAX_SELECTORS]),
            tables: Box::new(std::array::from_fn(|_| RleHuff::default())),
            rs: Box::new(RleRunState::new()),
            mtf: Box::new(MtfState {
                front: [0; 32],
                rows: [0; 224],
                cnt: [0; 256],
                slack: 0,
                big: 0,
                max_len: 0,
                open_done: false,
                bailed: false,
            }),
        }
    }
}

pub enum DirectItem {
    Block {
        crc: u32,
        orig_ptr: u32,
        n: usize,
        max_len: usize,
        total_syms: usize,
    },
    End(u32),
    /// Cold malformed fallback: caller re-runs exact stock path from block start!
    Bail,
}

#[inline(always)]
fn parse_stream_header_local(br: &mut Bits) -> Result<u32, ErrorKind> {
    let b0 = br.bits(8) as u8;
    let b1 = br.bits(8) as u8;
    let b2 = br.bits(8) as u8;
    let b3 = br.bits(8) as u8;
    if br.overran() {
        return Err(ErrorKind::NotBz2);
    }
    if b0 != b'B' || b1 != b'Z' || b2 != b'h' || !(b'1'..=b'9').contains(&b3) {
        return Err(ErrorKind::NotBz2);
    }
    Ok((b3 - b'0') as u32)
}

/// Parse one block header, build 4 KiB `RleHuff` tables, decode bits + RLE2 + MTF directly into `runs`.
pub fn read_block_direct(
    br: &mut Bits,
    level: u32,
    sc: &mut RleScratch,
    runs: &mut Runs,
    mode: Mode,
) -> Result<DirectItem, ErrorKind> {
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        return Ok(DirectItem::End(br.bits(32)));
    }
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let crc = br.bits(32);
    if br.bit() {
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return Err(ErrorKind::BadOrigPtr);
    }

    let (data, mut r) = br.parts();

    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if n_in_use == 0 {
        br.set(r);
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        br.set(r);
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        br.set(r);
        return Err(ErrorKind::BadSelectors);
    }

    let (n_runs, used_groups) =
        match block::read_selectors_pub(&mut r, data, n_groups, n_sel, &mut sc.sel_runs) {
            Ok(v) => v,
            Err(k) => {
                br.set(r);
                return Err(k);
            }
        };

    let build_multi = n_sel >= 64;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = block::read_lengths_pub(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err(k);
        }
        if (used_groups & (1 << g)) != 0 {
            sc.tables[g].build_into(&lens[..alpha], build_multi, mode);
        }
    }

    if r.overran(data) {
        br.set(r);
        return Err(ErrorKind::Truncated);
    }

    sc.rs.reset();
    sc.mtf.init(&seq_to_unseq, max_len);
    let runs_vec = runs.prepare_fused();
    let est = (n_sel * 28).min(max_len + max_len / CAP as usize + 16);
    if runs_vec.capacity() < est {
        runs_vec.reserve(est - runs_vec.len());
    }

    let mut found_eob = false;
    let mut decoded_budget = 0usize;
    for &(g, cnt_sel) in &sc.sel_runs[..n_runs] {
        let h = &sc.tables[g as usize];
        let target = cnt_sel as usize * GROUP;
        decoded_budget += target;
        let out = if h.lit3_mode {
            // SAFETY: x86_64 BMI2 host checked at entry
            unsafe { decode_run_r2_lit3_bmi2(h, &mut r, data, &mut sc.rs, &mut sc.mtf, runs_vec, target) }
        } else {
            unsafe { decode_run_r1_bmi2(h, &mut r, data, &mut sc.rs, &mut sc.mtf, runs_vec, target) }
        };
        match out {
            StepOut::Continue => {}
            StepOut::Eob => {
                found_eob = true;
                break;
            }
            StepOut::Bail => {
                br.set(r);
                return Ok(DirectItem::Bail);
            }
            StepOut::Err(e) => {
                br.set(r);
                return Err(e);
            }
        }
    }

    br.set(r);
    if br.overran() {
        return Err(ErrorKind::Truncated);
    }
    if !found_eob {
        return Err(ErrorKind::SelectorOverrun);
    }

    let n: u64 = sc.mtf.cnt.iter().map(|&x| x as u64).sum();
    if n > max_len as u64 {
        return Ok(DirectItem::Bail);
    }
    let n = n as usize;
    runs.finish_fused(sc.mtf.cnt, n);
    Ok(DirectItem::Block {
        crc,
        orig_ptr,
        n,
        max_len,
        total_syms: decoded_budget,
    })
}

#[inline(always)]
fn align_byte(br: &mut Bits) {
    let rem = (8 - (br.bit_pos() & 7)) & 7;
    if rem != 0 {
        br.skip(rem as u32);
    }
}

#[inline(always)]
fn at_eof(br: &Bits, data_len: usize) -> bool {
    (br.bit_pos() >> 3) as usize >= data_len
}

/// Stage-only benchmark helper: S0 production u8 `Huff::decode_run` + `runs::front_compact`.
pub fn bench_stage_s0(data: &[u8]) -> Result<(usize, usize, u64), crate::Error> {
    if data.is_empty() {
        return Err(crate::Error {
            kind: ErrorKind::Empty,
            block: None,
            bit: Some(0),
        });
    }
    let mut br = Bits::at(data, 0);
    let mut sc = block::ScanScratch::default();
    let mut syms = block::SymBuf::default();
    let mut runs = Runs::default();
    let k = Kernels::detect();
    let mut blocks = 0usize;
    let mut total_recs = 0usize;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut bno = 0u64;

    loop {
        let level = parse_stream_header_local(&mut br).map_err(|kind| crate::Error {
            kind,
            block: None,
            bit: Some(br.bit_pos()),
        })?;
        loop {
            let bit = br.bit_pos();
            match block::read_item_compact_with_scratch(&mut br, level, syms, &mut sc) {
                Ok((block::CompactItem::Block(b), _)) => {
                    let _n = crate::runs::front_compact(&b, &mut runs, k).map_err(|kind| {
                        crate::Error {
                            kind,
                            block: Some(bno),
                            bit: Some(bit),
                        }
                    })?;
                    let recs = runs.records();
                    total_recs += recs.len();
                    hash ^= (recs.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    if let Some(&first) = recs.first() {
                        hash = hash.rotate_left(7) ^ (first as u64);
                    }
                    if let Some(&last) = recs.last() {
                        hash = hash.rotate_left(13) ^ (last as u64);
                    }
                    syms = b.syms;
                    syms.clear();
                    blocks += 1;
                    bno += 1;
                }
                Ok((block::CompactItem::End(_), ret_syms)) => {
                    syms = ret_syms.unwrap_or_default();
                    align_byte(&mut br);
                    if at_eof(&br, data.len()) {
                        return Ok((blocks, total_recs, hash));
                    }
                    break;
                }
                Err((kind, _)) => {
                    let kind = if br.overran() { ErrorKind::Truncated } else { kind };
                    return Err(crate::Error {
                        kind,
                        block: Some(bno),
                        bit: Some(bit),
                    });
                }
            }
        }
    }
}

/// Stage-only benchmark helper: R1/R2 direct RLE2-executing `read_block_direct`.
pub fn bench_stage_rle(data: &[u8], mode: Mode) -> Result<(usize, usize, u64), crate::Error> {
    if data.is_empty() {
        return Err(crate::Error {
            kind: ErrorKind::Empty,
            block: None,
            bit: Some(0),
        });
    }
    let mut br = Bits::at(data, 0);
    let mut sc = RleScratch::default();
    let mut runs = Runs::default();
    let mut blocks = 0usize;
    let mut total_recs = 0usize;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut bno = 0u64;

    loop {
        let level = parse_stream_header_local(&mut br).map_err(|kind| crate::Error {
            kind,
            block: None,
            bit: Some(br.bit_pos()),
        })?;
        loop {
            let bit = br.bit_pos();
            let saved = br.parts().1;
            match read_block_direct(&mut br, level, &mut sc, &mut runs, mode) {
                Ok(DirectItem::Block { .. }) => {
                    let recs = runs.records();
                    total_recs += recs.len();
                    hash ^= (recs.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                    if let Some(&first) = recs.first() {
                        hash = hash.rotate_left(7) ^ (first as u64);
                    }
                    if let Some(&last) = recs.last() {
                        hash = hash.rotate_left(13) ^ (last as u64);
                    }
                    blocks += 1;
                    bno += 1;
                }
                Ok(DirectItem::End(_)) => {
                    align_byte(&mut br);
                    if at_eof(&br, data.len()) {
                        return Ok((blocks, total_recs, hash));
                    }
                    break;
                }
                Ok(DirectItem::Bail) => {
                    br.set(saved);
                    let mut stock_sc = block::ScanScratch::default();
                    let syms = block::SymBuf::default();
                    let b = match block::read_item_compact_with_scratch(&mut br, level, syms, &mut stock_sc) {
                        Ok((block::CompactItem::Block(b), _)) => b,
                        Ok((block::CompactItem::End(_), _)) => unreachable!(),
                        Err((kind, _)) => {
                            let kind = if br.overran() { ErrorKind::Truncated } else { kind };
                            return Err(crate::Error { kind, block: Some(bno), bit: Some(bit) });
                        }
                    };
                    let k = Kernels::detect();
                    let _n = crate::runs::front_compact(&b, &mut runs, k).map_err(|kind| {
                        crate::Error {
                            kind,
                            block: Some(bno),
                            bit: Some(bit),
                        }
                    })?;
                    blocks += 1;
                    bno += 1;
                }
                Err(kind) => {
                    let kind = if br.overran() { ErrorKind::Truncated } else { kind };
                    return Err(crate::Error {
                        kind,
                        block: Some(bno),
                        bit: Some(bit),
                    });
                }
            }
        }
    }
}

/// Full sequential whole-stream decoder using `RleHuff` + `drain_direct_mtf_avx2` -> OSF `SeqRouted` -> RLE1 + CRC!
pub fn decode_seq_rle(data: &[u8], mode: Mode) -> Result<Vec<u8>, crate::Error> {
    use crate::bwt::InverseBwt;
    if data.is_empty() {
        return Err(crate::Error {
            kind: ErrorKind::Empty,
            block: None,
            bit: Some(0),
        });
    }
    let mut br = Bits::at(data, 0);
    let mut sc = RleScratch::default();
    let mut s = crate::Scratch::<crate::open::SeqRouted>::default();
    let mut out = Vec::new();
    let k = Kernels::detect();
    let mut bno = 0u64;

    loop {
        let level = parse_stream_header_local(&mut br).map_err(|kind| crate::Error {
            kind,
            block: None,
            bit: Some(br.bit_pos()),
        })?;
        let mut combined = 0u32;
        loop {
            let bit = br.bit_pos();
            let saved = br.parts().1;
            match read_block_direct(&mut br, level, &mut sc, &mut s.runs, mode) {
                Ok(DirectItem::Block { crc, orig_ptr, n, max_len, total_syms }) => {
                    if n == 0 {
                        let got = crate::finish(&[], crc, k, &mut out).map_err(|kind| crate::Error {
                            kind,
                            block: Some(bno),
                            bit: Some(bit),
                        })?;
                        combined = combined.rotate_left(1) ^ got;
                        bno += 1;
                        continue;
                    }
                    if orig_ptr as usize >= n {
                        return Err(crate::Error {
                            kind: ErrorKind::BadOrigPtr,
                            block: Some(bno),
                            bit: Some(bit),
                        });
                    }
                    s.inverse.set_sym_open_pub(
                        (total_syms as u64).saturating_mul(100) < (max_len as u64).saturating_mul(32),
                    );
                    let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut s.ll, k);
                    debug_assert!(done);
                    let got = crate::finish(&s.ll, crc, k, &mut out).map_err(|kind| crate::Error {
                        kind,
                        block: Some(bno),
                        bit: Some(bit),
                    })?;
                    combined = combined.rotate_left(1) ^ got;
                    bno += 1;
                }
                Ok(DirectItem::End(stored)) => {
                    if br.overran() {
                        return Err(crate::Error {
                            kind: ErrorKind::Truncated,
                            block: Some(bno),
                            bit: Some(bit),
                        });
                    }
                    if combined != stored {
                        return Err(crate::Error {
                            kind: ErrorKind::StreamCrc {
                                stored,
                                computed: combined,
                            },
                            block: Some(bno),
                            bit: Some(bit),
                        });
                    }
                    align_byte(&mut br);
                    if at_eof(&br, data.len()) {
                        return Ok(out);
                    }
                    break;
                }
                Ok(DirectItem::Bail) => {
                    br.set(saved);
                    let mut stock_sc = block::ScanScratch::default();
                    let syms = block::SymBuf::default();
                    let b = match block::read_item_compact_with_scratch(&mut br, level, syms, &mut stock_sc) {
                        Ok((block::CompactItem::Block(b), _)) => b,
                        Ok((block::CompactItem::End(_), _)) => unreachable!(),
                        Err((kind, _)) => {
                            let kind = if br.overran() { ErrorKind::Truncated } else { kind };
                            return Err(crate::Error { kind, block: Some(bno), bit: Some(bit) });
                        }
                    };
                    let got = crate::decode_routed_block_compact(&b, k, &mut s, &mut out).map_err(|kind| {
                        crate::Error {
                            kind,
                            block: Some(bno),
                            bit: Some(bit),
                        }
                    })?;
                    combined = combined.rotate_left(1) ^ got;
                    bno += 1;
                }
                Err(kind) => {
                    let kind = if br.overran() { ErrorKind::Truncated } else { kind };
                    return Err(crate::Error {
                        kind,
                        block: Some(bno),
                        bit: Some(bit),
                    });
                }
            }
        }
    }
}

/// Exact per-block `Runs` parity verifier between `S0` and `R1`/`R2`.
pub fn verify_runs_parity(data: &[u8], mode: Mode) -> Result<(usize, usize, usize), String> {
    let mut br_s = Bits::at(data, 0);
    let mut br_r = Bits::at(data, 0);
    let mut sc_s = block::ScanScratch::default();
    let mut sc_r = RleScratch::default();
    let mut syms = block::SymBuf::default();
    let mut runs_s = Runs::default();
    let mut runs_r = Runs::default();
    let k = Kernels::detect();
    let mut blocks = 0usize;
    let mut total_recs = 0usize;
    let mut total_rows = 0usize;

    loop {
        let level_s = parse_stream_header_local(&mut br_s).map_err(|e| format!("S0 hdr: {e:?}"))?;
        let level_r = parse_stream_header_local(&mut br_r).map_err(|e| format!("R hdr: {e:?}"))?;
        if level_s != level_r {
            return Err("level mismatch".into());
        }
        loop {
            let (item_s, ret_syms) =
                block::read_item_compact_with_scratch(&mut br_s, level_s, syms, &mut sc_s)
                    .map_err(|(e, _)| format!("S0 blk {blocks}: {e:?}"))?;
            let item_r = read_block_direct(&mut br_r, level_r, &mut sc_r, &mut runs_r, mode)
                .map_err(|e| format!("R blk {blocks}: {e:?}"))?;
            match (item_s, item_r) {
                (block::CompactItem::End(c1), DirectItem::End(c2)) => {
                    syms = ret_syms.unwrap_or_default();
                    if c1 != c2 {
                        return Err(format!("stream crc mismatch: {c1:#x} vs {c2:#x}"));
                    }
                    align_byte(&mut br_s);
                    align_byte(&mut br_r);
                    if at_eof(&br_s, data.len()) {
                        return Ok((blocks, total_recs, total_rows));
                    }
                    break;
                }
                (block::CompactItem::Block(b), DirectItem::Block { n, .. }) => {
                    let ns = crate::runs::front_compact(&b, &mut runs_s, k)
                        .map_err(|e| format!("S0 front_compact err on blk {blocks}: {e:?}"))?;
                    if ns != n {
                        return Err(format!("blk {blocks}: row count mismatch S0={ns} R={n}"));
                    }
                    if runs_s.records() != runs_r.records() {
                        let rs = runs_s.records();
                        let rr = runs_r.records();
                        let mut first_diff = 0;
                        while first_diff < rs.len().min(rr.len()) && rs[first_diff] == rr[first_diff] {
                            first_diff += 1;
                        }
                        return Err(format!(
                            "blk {blocks}: Runs mismatch! len S0={} R={}, first diff at {first_diff}: S0={:?} R={:?}",
                            rs.len(),
                            rr.len(),
                            rs.get(first_diff),
                            rr.get(first_diff),
                        ));
                    }
                    if runs_s.counts_pub() != runs_r.counts_pub() {
                        return Err(format!("blk {blocks}: counts mismatch"));
                    }
                    if br_s.bit_pos() != br_r.bit_pos() {
                        return Err(format!(
                            "blk {blocks}: bit pos mismatch S0={} R={}",
                            br_s.bit_pos(),
                            br_r.bit_pos()
                        ));
                    }
                    total_recs += runs_r.records().len();
                    total_rows += n;
                    syms = b.syms;
                    syms.clear();
                    blocks += 1;
                }
                _ => return Err(format!("blk {blocks}: item variant mismatch")),
            }
        }
    }
}

/// Diagnostic census: count exact lookup distribution & symbols/lookup across S0 vs R1 vs R2!
pub fn census_corpus(data: &[u8]) -> Result<String, String> {
    let mut sc = RleScratch::default();
    let mut blocks = 0usize;
    let mut total_syms = 0usize;
    let mut run_syms = 0usize;
    let mut lit_syms = 0usize;
    let mut s_lt33 = 0usize;
    let mut s_lt17 = 0usize;
    let mut tables_used = 0usize;
    let mut lit3_tables = 0usize;
    let mut r1_lookups = 0usize;
    let mut r1_tag1 = 0usize;
    let mut r1_tag2 = 0usize;
    let mut r1_tag3 = 0usize;
    let mut r1_slow = 0usize;
    let mut s0_lookups = 0usize;

    let mut br_s = Bits::at(data, 0);
    let mut sc_s = block::ScanScratch::default();
    let mut syms = block::SymBuf::default();
    loop {
        let level = parse_stream_header_local(&mut br_s).map_err(|e| format!("{e:?}"))?;
        loop {
            match block::read_item_compact_with_scratch(&mut br_s, level, syms, &mut sc_s)
                .map_err(|(e, _)| format!("{e:?}"))?
            {
                (block::CompactItem::End(_), ret_syms) => {
                    syms = ret_syms.unwrap_or_default();
                    align_byte(&mut br_s);
                    break;
                }
                (block::CompactItem::Block(b), _) => {
                    for &s in &b.syms.bytes {
                        total_syms += 1;
                        if s <= 1 {
                            run_syms += 1;
                        } else {
                            lit_syms += 1;
                            if s < 33 {
                                s_lt33 += 1;
                            }
                            if s < 17 {
                                s_lt17 += 1;
                            }
                        }
                    }
                    syms = b.syms;
                    syms.clear();
                    blocks += 1;
                }
            }
        }
        if at_eof(&br_s, data.len()) {
            break;
        }
    }

    let mut br2 = Bits::at(data, 0);
    loop {
        let _level = parse_stream_header_local(&mut br2).map_err(|e| format!("{e:?}"))?;
        loop {
            let magic = (br2.bits(24) as u64) << 24 | br2.bits(24) as u64;
            if magic == END_MAGIC {
                let _ = br2.bits(32);
                align_byte(&mut br2);
                break;
            }
            let _crc = br2.bits(32);
            let _rand = br2.bit();
            let _orig = br2.bits(24);
            let (d, mut r) = br2.parts();
            let in_use16 = r.bits(d, 16) as u16;
            let mut n_in_use = 0usize;
            for i in 0..16 {
                if in_use16 & (0x8000 >> i) != 0 {
                    let w = r.bits(d, 16) as u16;
                    n_in_use += w.count_ones() as usize;
                }
            }
            let alpha = n_in_use + 2;
            let n_groups = r.bits(d, 3) as usize;
            let n_sel = r.bits(d, 15) as usize;
            let (n_runs, used_groups) =
                block::read_selectors_pub(&mut r, d, n_groups, n_sel, &mut sc.sel_runs)
                    .map_err(|e| format!("{e:?}"))?;
            let build_multi = n_sel >= 64;
            let mut lens = [0u8; MAX_ALPHA];
            let mut s0_tabs: [crate::huff::Huff; MAX_GROUPS] =
                std::array::from_fn(|_| crate::huff::Huff::default());
            for g in 0..n_groups {
                block::read_lengths_pub(&mut r, d, &mut lens[..alpha]).map_err(|e| format!("{e:?}"))?;
                if (used_groups & (1 << g)) != 0 {
                    tables_used += 1;
                    sc.tables[g].build_into(&lens[..alpha], build_multi, Mode::R1);
                    if build_multi
                        && lens[..alpha].iter().copied().min().unwrap_or(20) <= 3
                        && lens[0].min(lens[1]) >= 4
                    {
                        lit3_tables += 1;
                    }
                    s0_tabs[g].build_into(&lens[..alpha], build_multi, n_sel >= 1024);
                }
            }
            let mut r_s0 = r;
            'blk: for &(g, cnt_sel) in &sc.sel_runs[..n_runs] {
                let h = &sc.tables[g as usize];
                let mut rem = cnt_sel as usize * GROUP;
                while rem > 0 {
                    if r.live < LUT_BITS {
                        r.refill(d);
                    }
                    let e = h.lut[r.peek_live(LUT_BITS) as usize];
                    let tag = e >> TAG_SH;
                    r1_lookups += 1;
                    if tag != 0 {
                        let sn = ((e >> SYMS_SH) & 15) as usize;
                        if sn <= rem {
                            r.skip_short(e & 15);
                            match tag {
                                1 => r1_tag1 += 1,
                                2 => r1_tag2 += 1,
                                _ => r1_tag3 += 1,
                            }
                            rem -= sn;
                        } else {
                            let sym: usize = if tag == 1 {
                                let v = (e >> PAY_SH) & 0x7ff;
                                if (v & 1) == 1 { 0 } else { 1 }
                            } else {
                                ((e >> S1_SH) & 0xff) as usize
                            };
                            r.skip_short(h.sym_len[sym] as u32);
                            rem -= 1;
                        }
                    } else {
                        r1_slow += 1;
                        let (s_res, after) = h.decode_entry_slow(e, r, d);
                        r = after;
                        let s = s_res.map_err(|e| format!("{e:?}"))?;
                        if s == h.eob {
                            break 'blk;
                        }
                        rem -= 1;
                    }
                }
            }
            'blk_s0: for &(g, cnt_sel) in &sc.sel_runs[..n_runs] {
                let h = &s0_tabs[g as usize];
                let mut rem = cnt_sel as usize * GROUP;
                while rem > 0 {
                    if r_s0.live < LUT_BITS {
                        r_s0.refill(d);
                    }
                    let e = h.lut_pub()[r_s0.peek_live(LUT_BITS) as usize];
                    let c = (e >> crate::huff::CNT_SH) as usize;
                    s0_lookups += 1;
                    if c != 0 && c <= rem {
                        r_s0.skip_short(e & 15);
                        rem -= c;
                    } else if c != 0 {
                        let s = ((e >> crate::huff::SYM1) & 0xff) as usize;
                        r_s0.skip_short(h.sym_len_pub()[s] as u32);
                        rem -= 1;
                    } else {
                        let (s_res, after) = h.decode_entry_slow_pub(e, r_s0, d);
                        r_s0 = after;
                        let s = s_res.map_err(|e| format!("{e:?}"))?;
                        if s == h.eob_sym() {
                            break 'blk_s0;
                        }
                        rem -= 1;
                    }
                }
            }
            br2.set(r);
        }
        if at_eof(&br2, data.len()) {
            break;
        }
    }

    Ok(format!(
        "blocks={blocks} syms={total_syms} run_syms={run_syms} ({:.1}%) lit_syms={lit_syms} ({:.1}%) s<33={:.2}% s<17={:.2}% tables={tables_used} lit3_tables={lit3_tables} s0_lookups={s0_lookups} ({:.3} sym/lk) r1_lookups={r1_lookups} ({:.3} sym/lk, ratio={:.4}x) r1_tag1={:.1}% r1_tag2={:.1}% r1_tag3={:.1}% r1_slow={:.2}%",
        100.0 * run_syms as f64 / total_syms.max(1) as f64,
        100.0 * lit_syms as f64 / total_syms.max(1) as f64,
        100.0 * s_lt33 as f64 / lit_syms.max(1) as f64,
        100.0 * s_lt17 as f64 / lit_syms.max(1) as f64,
        total_syms as f64 / s0_lookups.max(1) as f64,
        total_syms as f64 / r1_lookups.max(1) as f64,
        r1_lookups as f64 / s0_lookups.max(1) as f64,
        100.0 * r1_tag1 as f64 / r1_lookups.max(1) as f64,
        100.0 * r1_tag2 as f64 / r1_lookups.max(1) as f64,
        100.0 * r1_tag3 as f64 / r1_lookups.max(1) as f64,
        100.0 * r1_slow as f64 / r1_lookups.max(1) as f64,
    ))
}

