#![allow(dead_code)]
// The shipped root-table builder's text, taken from src/huff.rs, against a builder from suffix tables.
use cen::bz;
const MAX_ALPHA: usize = 258; const MAX_CODE_LEN: usize = 23; const LUT_BITS: u32 = 10; const LUT_LEN: usize = 1024; const SUB_CAP: usize = 1024; const SUB_BAD_U16: u16 = 0xffff;
const SYM256: u32 = 1 << 26; const SUB_PTR: u32 = 1 << 27; const BAD: u32 = 1 << 28; const EOB_FAST: u32 = 1 << 29; const SYM1: u32 = 6; const SYM2: u32 = 14; const SYM3: u32 = 22; const CNT_SH: u32 = 30;
struct Huff { lut: [u32; LUT_LEN], sub_lut: [u16; SUB_CAP], limit: [i32; MAX_CODE_LEN], base: [i32; MAX_CODE_LEN], perm: [u16; MAX_ALPHA], sym_len: [u8; 256], min_len: u32, multi: bool, alpha: i32, eob: u16 }
impl Default for Huff { fn default() -> Self { Self { lut: [0; LUT_LEN], sub_lut: [0; SUB_CAP], limit: [0; MAX_CODE_LEN], base: [0; MAX_CODE_LEN], perm: [0; MAX_ALPHA], sym_len: [0; 256], min_len: 1, multi: false, alpha: 0, eob: 0 } } }
impl Huff {
    pub(crate) fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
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

        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;
        self.fill_lut(min_l as u32, max_l, build_pairs);
        if build_pairs && build_triples {
            self.fill_triples(min_l as u32);
        }
    }

    /// Upgrade pair entries in place to `K=3` where a third whole code fits in the root's
    /// 10 bits. For a first symbol of length `zn`, the rest of an entry's bits (`u`, the
    /// next `10 - zn`) are the root index `u << zn`, whose (pair or already upgraded) entry
    /// gives the 2nd and 3rd symbols; the indices `u` sharing those two codes are one
    /// aligned run, filled at once. The first code of each length builds its span and the
    /// rest clone it with a `SYM1` delta, as in `fill_lut`. Fast entries are never the end
    /// or `256`, so neither is ever part of a triple.
    fn fill_triples(&mut self, min_len: u32) {
        if min_len * 3 > LUT_BITS {
            return;
        }
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut end_at_len = [0usize; 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (LUT_BITS - zn)) as usize;
            }
            end_at_len[zn as usize] = filled_to;
            a = 2 * a.max(hi + 1);
        }
        let mask = LUT_LEN - 1;
        for zn in min_len..=LUT_BITS - 2 * min_len {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            // the suffixes whose first code is short enough to leave room for another
            let max_l2 = (LUT_BITS - zn - min_len) as usize;
            let u_lim = end_at_len[max_l2] >> zn;
            if u_lim == 0 {
                continue;
            }
            let mut tpl: Option<(usize, u32)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let e0 = self.lut[off_p];
                if (e0 >> CNT_SH) == 0 {
                    continue;
                }
                let s1 = (e0 >> SYM1) & 0xff;
                if let Some((off0, s0)) = tpl {
                    // `perm` ascends within a length: `s0 < s1 <= 255`, no carry out of `SYM1`
                    let delta = s1.wrapping_sub(s0) << SYM1;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (d, &s) in right[..u_lim].iter_mut().zip(&left[off0..off0 + u_lim]) {
                        *d = s.wrapping_add(delta);
                    }
                    continue;
                }
                let mut u = 0usize;
                while u < u_lim {
                    let e23 = self.lut[(u << zn) & mask];
                    let c23 = e23 >> CNT_SH;
                    if c23 < 2 {
                        u += 1;
                        continue;
                    }
                    let s2 = (e23 >> SYM1) & 0xff;
                    let s3 = (e23 >> SYM2) & 0xff;
                    let l23 = if c23 == 2 {
                        e23 & 15
                    } else {
                        (self.sym_len[s2 as usize] + self.sym_len[s3 as usize]) as u32
                    };
                    let tot = zn + l23;
                    if tot > LUT_BITS {
                        u += 1;
                        continue;
                    }
                    // `u` starts its run: the previous `u` visited was outside it, or the
                    // previous run ended here
                    let end_u = (u + (1usize << (LUT_BITS - tot))).min(u_lim);
                    let entry = (3u32 << CNT_SH) | (s3 << SYM3) | (s2 << SYM2) | (s1 << SYM1) | tot;
                    self.lut[off_p + u..off_p + end_u].fill(entry);
                    u = end_u;
                }
                tpl = Some((off_p, s1));
            }
        }
    }

    /// The root LUT and `SubLut` from `limit`/`base`/`perm`, every root entry written once:
    /// a pairable first symbol's span gets its `K=2` pairs and `K=1` remainder directly
    /// (the first literal of each length builds it, the rest clone it with a symbol delta),
    /// and only the `1024 - filled_to` tail past the `<= 10`-bit codes is touched by the
    /// long-code `SubLut` pass. Bit-identical to [`Huff::build_into_reference`].
    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool) {
        let alpha = self.alpha;
        let eob = self.eob;
        let max_pair_l1 = if build_pairs {
            LUT_BITS.saturating_sub(min_len)
        } else {
            0
        };
        // canonical code ranges `[lo, hi]` of each length `<= 10`, and where they end
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_len..=LUT_BITS {
            let top = (1i64 << zn) - 1;
            let hi = (self.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            if hi >= a {
                filled_to = ((hi + 1) << (LUT_BITS - zn)) as usize;
            }
            a = 2 * a.max(hi + 1);
        }
        let k1 = |s: Option<u16>, zn: u32| -> u32 {
            match s {
                Some(s) if s == eob => EOB_FAST | zn,
                Some(256) => SYM256 | zn,
                Some(s) => (1u32 << CNT_SH) | ((s as u32) << SYM1) | zn,
                None => BAD,
            }
        };
        for zn in min_len..=LUT_BITS {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p {
                continue;
            }
            let sh = (LUT_BITS - zn) as usize;
            let span = 1usize << sh;
            let base_zn = self.base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = LUT_BITS - zn;
            let mut tpl: Option<(usize, u32)> = None;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..alpha).contains(&idx).then(|| self.perm[idx as usize]);
                let e = k1(s, zn);
                if !pairable || (e >> CNT_SH) == 0 {
                    self.lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = (e >> SYM1) & 0xff;
                if let Some((off0, s0)) = tpl {
                    // `perm` is ascending within a length, so `s0 < s1 <= 255`: the delta
                    // never carries out of the `SYM1` byte
                    let delta = s1.wrapping_sub(s0) << SYM1;
                    let (left, right) = self.lut.split_at_mut(off_p);
                    for (dst, &src) in right[..span].iter_mut().zip(&left[off0..off0 + span]) {
                        *dst = src.wrapping_add(delta);
                    }
                    continue;
                }
                let pair_base = (2u32 << CNT_SH) | (s1 << SYM1);
                let mut sub_pos = 0usize;
                for l2 in min_len..=max_l2 {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 {
                        continue;
                    }
                    let sh2 = (max_l2 - l2) as usize;
                    let base2 = self.base[l2 as usize];
                    for p2 in lo2..=hi2 {
                        let idx2 = (p2 as i32) - base2;
                        let e2 = k1(
                            (0..alpha).contains(&idx2).then(|| self.perm[idx2 as usize]),
                            l2,
                        );
                        let ep = if (e2 >> CNT_SH) != 0 {
                            pair_base | (((e2 >> SYM1) & 0xff) << SYM2) | (zn + l2)
                        } else {
                            e
                        };
                        let start = off_p + ((p2 as usize) << sh2);
                        self.lut[start..start + (1usize << sh2)].fill(ep);
                        sub_pos = ((p2 as usize) + 1) << sh2;
                    }
                }
                self.lut[off_p + sub_pos..off_p + span].fill(e);
                tpl = Some((off_p, s1));
            }
        }

        if filled_to >= LUT_LEN {
            return;
        }
        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(BAD);
            return;
        }
        self.lut[filled_to..].fill(0);
        // Each root index `w` past `filled_to` gets a `SubLut` of `2^d` entries, `d` the
        // widest overhang of the long codes under it. The roots each length covers ascend
        // and meet only at one shared boundary root (where the longer length wins), so the
        // pointers are assigned in one ascending pass with a one-root lookahead, no `d_arr`.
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

}
#[derive(Default, Clone, Copy)] struct C { tables: u64, iters: u64, vecs: u64, turns: u64, root_syms: u64, root_vecs: u64, long: u64, alpha: u64 }
// 8-entry stores, ascending, each symbol's span written whole and its overshoot overwritten by the next
fn put(dst: &mut [u32], off: usize, span: usize, src: Option<&[u32]>, k: u32, c: &mut C, last: &mut usize) {
    let v = span.div_ceil(8); c.iters += 1; c.vecs += v as u64; if v != *last { c.turns += 1; *last = v; }
    for i in 0..v * 8 { dst[off + i] = src.map_or(0, |s| s[i]).wrapping_add(k); }
}
fn suffix(h: &Huff, pairs: bool, triples: bool, c: &mut C) -> Vec<u32> {
    let min = h.min_len; let mut r = [(0i64, -1i64); 11]; let mut a = 0i64;
    for zn in min..=LUT_BITS { let top = (1i64 << zn) - 1; let hi = (h.limit[zn as usize] as i64).min(top); r[zn as usize] = (a, hi); a = 2 * a.max(hi + 1); }
    let sym = |zn: u32, p: i64| -> Option<u16> { let i = p as i32 - h.base[zn as usize]; (0..h.alpha).contains(&i).then(|| h.perm[i as usize]) };
    let fast = |s: Option<u16>| matches!(s, Some(s) if s != h.eob && s < 256);
    c.tables += 1; c.alpha += h.alpha as u64; let mut last = 0;
    // u[j]: the one symbol that fits in the next j bits, as a third symbol; t[k]: the one or two in the next k
    let zero = || vec![0u32; 1024 + 8];
    let mut u: Vec<Vec<u32>> = (0..=10).map(|_| zero()).collect(); let mut t = u.clone();
    if triples && 3 * min <= 10 { for j in min..=10 - 2 * min { let mut end = 0; for l in min..=j { let (lo, hi) = r[l as usize]; for p in lo..=hi { let s = sym(l, p); let sp = 1usize << (j - l);
        let k = if fast(s) { 1 << CNT_SH | (s.unwrap() as u32) << SYM3 | l } else { 0 }; put(&mut u[j as usize], (p as usize) << (j - l), sp, None, k, c, &mut last); end = ((p + 1) as usize) << (j - l); } } for x in &mut u[j as usize][end..] { *x = 0; } } }
    if pairs && 2 * min <= 10 { for k in min..=10 - min { let mut end = 0; for l in min..=k { let (lo, hi) = r[l as usize]; for p in lo..=hi { let s = sym(l, p); let sp = 1usize << (k - l);
        let (src, kk) = if fast(s) { (Some(&u[(k - l) as usize][..]), 1 << CNT_SH | (s.unwrap() as u32) << SYM2 | l) } else { (None, 0) };
        put(&mut t[k as usize], (p as usize) << (k - l), sp, src, kk, c, &mut last); end = ((p + 1) as usize) << (k - l); } } for x in &mut t[k as usize][end..] { *x = 0; } } }
    let mut root = zero(); let mut end = 0;
    let (i0, v0) = (c.iters, c.vecs);
    for l in min..=10 { let (lo, hi) = r[l as usize]; for p in lo..=hi { let s = sym(l, p); let sp = 1usize << (10 - l);
        let (src, k) = match s { Some(s) if s == h.eob => (None, EOB_FAST | l), Some(256) => (None, SYM256 | l), None => (None, BAD), Some(s) => (Some(&t[(10 - l) as usize][..]), 1 << CNT_SH | (s as u32) << SYM1 | l) };
        put(&mut root, (p as usize) << (10 - l), sp, src, k, c, &mut last); end = ((p + 1) as usize) << (10 - l); } }
    c.root_syms += c.iters - i0; c.root_vecs += c.vecs - v0;
    for x in &mut root[end..] { *x = 0xffff_fff0; } // not this builder's: the tail stays the shipped pass's
    root
}
fn check(lens: &[u8], pairs: bool, triples: bool, c: &mut C) { let mut h = Huff::default(); h.build_into(lens, pairs, triples); c.long += lens.iter().filter(|&&l| l > 10).count() as u64;
    let r = suffix(&h, pairs, triples, c); for i in 0..1024 { if r[i] != 0xffff_fff0 { assert_eq!(r[i], h.lut[i], "entry {i} lens {lens:?} {pairs} {triples}"); } else { assert!(h.lut[i] == 0 || h.lut[i] == BAD || h.lut[i] & SUB_PTR != 0); } } }
fn main() {
    let mut c = C::default(); let d = std::fs::read("/home/user/mibz2/corpora/wikidata.bz2").unwrap(); let bs = bz::blocks(&d); let mut nb = 0;
    for b in &bs { if b.syms.len() < 60_000 { continue; } nb += 1; for l in &b.lens { check(l, true, true, &mut c); } }
    let q = |x: u64| x as f64 / c.tables as f64;
    println!("wikidata: {nb} blocks, {} tables ({:.2} a block) identical; a table: alphabet {:.1}, codes over 10 bits {:.1}, symbols placed {:.1} (root {:.1}), 8-entry stores {:.1} (root {:.1}), trip-count changes {:.1}", c.tables, c.tables as f64 / nb as f64, q(c.alpha), q(c.long), q(c.iters), q(c.root_syms), q(c.vecs), q(c.root_vecs), q(c.turns));
    // any lengths 1..=20: complete, under- and oversubscribed, 3 to 258 symbols
    let mut s = 0x9e37_79b9_7f4a_7c15u64; let mut rnd = |n: u64| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 11) % n };
    let mut e = C::default();
    for case in 0..60_000u32 { let alpha = 3 + rnd(256) as usize; let (lo, w) = match case % 5 { 0 => (1, 20), 1 => (1 + rnd(10), 1 + rnd(4)), 2 => (6, 6), 3 => (1, 1 + rnd(20)), _ => (8, 1 + rnd(12)) };
        let mut l: Vec<u8> = (0..alpha).map(|_| (lo + rnd(w)).min(20) as u8).collect();
        if case % 5 == 3 { // a skewed complete-ish code
            let mut left = 1u64 << 20; for x in l.iter_mut() { let k = 1 + rnd(20); if left >= 1 << (20 - k) { *x = k as u8; left -= 1 << (20 - k); } else { *x = 20; } } }
        check(&l, case % 3 != 0, case % 3 == 2, &mut e); }
    println!("random: {} tables identical", e.tables);
}
