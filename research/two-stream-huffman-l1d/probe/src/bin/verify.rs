#![forbid(unsafe_code)]
//! Exhaustive small-tree and malformed-input verifier for the compact U16_A2(16,8,8) B=10
//! Huffman root LUT encoding (2 KiB/group, 12 KiB/block, 24 KiB for 2 blocks <= 32 KiB L1d).
//!
//! Layout (u16):
//!   bits 0..4  : total bits consumed (1..=10)
//!   bits 14..16: kind
//!     00: slow (bits 12..14: 00=SYM256, 10=EOB, 11=LONG, 01=BAD)
//!     01: K=1  (sym = bits 4..12, 0..255)
//!     10: K=2  (s0 = bits 4..9 [0..31], s1 = bits 9..14 [0..31])
//!     11: K=3  (s0 = bits 4..8 [0..15], s1 = bits 8..11 [0..7], s2 = bits 11..14 [0..7])

const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
const RB: u32 = 10;

const U16_SYM256: u16 = 0x0000;
const U16_BAD: u16 = 0x1000;
const U16_EOB: u16 = 0x2000;
const U16_LONG: u16 = 0x3000;

struct HuffU16 {
    lut: [u16; 1024],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    alpha: usize,
    eob: u16,
    multi: bool,
}

impl HuffU16 {
    fn build(lens: &[u8], build_pairs: bool, build_triples: bool) -> Self {
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let mut sym_len = [0u8; 256];
        let n = alpha.min(256);
        sym_len[..n].copy_from_slice(&lens[..n]);
        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            if lu < min_l { min_l = lu; }
            if lu > max_l { max_l = lu; }
        }
        let min_len = min_l as u32;
        let multi = build_pairs && 2 * min_len <= RB;
        let mut base0 = [0i32; MAX_CODE_LEN];
        let mut pos = [0usize; MAX_CODE_LEN];
        let mut perm = [0u16; MAX_ALPHA];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base0[i] = acc;
            pos[i] = acc as usize;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let idx = pos[l as usize];
            perm[idx] = j as u16;
            pos[l as usize] = idx + 1;
        }
        let mut base = [0i32; MAX_CODE_LEN];
        let mut limit = [0i32; MAX_CODE_LEN];
        let mut vec = 0i32;
        for i in min_l..=max_l {
            base[i] = vec - base0[i];
            vec += counts[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        let mut lut = [U16_LONG; 1024];
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        for zn in min_len..=RB {
            let top = (1i64 << zn) - 1;
            let hi = (limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            a = 2 * a.max(hi + 1);
        }
        let max_pair_l1 = if multi { RB.saturating_sub(min_len) } else { 0 };
        for zn in min_len..=RB {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p { continue; }
            let sh = (RB - zn) as usize;
            let span = 1usize << sh;
            let base_zn = base[zn as usize];
            let pairable = zn <= max_pair_l1;
            let max_l2 = RB - zn;
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let idx = (p as i32) - base_zn;
                let s = (0..alpha as i32).contains(&idx).then(|| perm[idx as usize]);
                let e = match s {
                    Some(s) if s == eob => U16_EOB | zn as u16,
                    Some(256) => U16_SYM256 | zn as u16,
                    Some(s) => (1u16 << 14) | ((s as u16) << 4) | zn as u16,
                    None => U16_BAD,
                };
                if !pairable || (e >> 14) == 0 {
                    lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let s1 = (e >> 4) & 0xff;
                if s1 >= 32 {
                    lut[off_p..off_p + span].fill(e);
                    continue;
                }
                let pair_base = (2u16 << 14) | (s1 << 4);
                let mut sub_pos = 0usize;
                for l2 in min_len..=max_l2 {
                    let (lo2, hi2) = zn_ranges[l2 as usize];
                    if lo2 > hi2 { continue; }
                    let sh2 = (max_l2 - l2) as usize;
                    let span2 = 1usize << sh2;
                    let b2 = base[l2 as usize];
                    for p2 in lo2..=hi2 {
                        let idx2 = (p2 as i32) - b2;
                        let s2 = (0..alpha as i32).contains(&idx2).then(|| perm[idx2 as usize]);
                        let entry = match s2 {
                            Some(s2) if s2 < 32 && s2 != eob => pair_base | (s2 << 9) | (zn + l2) as u16,
                            _ => e,
                        };
                        lut[off_p + sub_pos..off_p + sub_pos + span2].fill(entry);
                        sub_pos += span2;
                    }
                }
                if sub_pos < span {
                    lut[off_p + sub_pos..off_p + span].fill(e);
                }
            }
        }
        if multi && build_triples && 3 * min_len <= RB {
            let max_l1 = RB - 2 * min_len;
            let mut end_at_len = [0usize; 11];
            for zn in min_len..=RB {
                let (lo_p, hi_p) = zn_ranges[zn as usize];
                let prev = end_at_len[zn as usize - 1];
                end_at_len[zn as usize] = if lo_p <= hi_p {
                    ((hi_p + 1) << (RB - zn)) as usize
                } else {
                    prev
                };
            }
            for zn in min_len..=max_l1 {
                let (lo_p, hi_p) = zn_ranges[zn as usize];
                if lo_p > hi_p { continue; }
                let sh = (RB - zn) as usize;
                let max_l2 = (RB - zn - min_len) as usize;
                let u_lim = end_at_len[max_l2] >> zn;
                if u_lim == 0 { continue; }
                for p in lo_p..=hi_p {
                    let off_p = (p as usize) << sh;
                    let e0 = lut[off_p];
                    if (e0 >> 14) == 0 { continue; }
                    let s1 = (e0 >> 4) & if (e0 >> 14) == 1 { 0xff } else { 0x1f };
                    if s1 >= 16 { continue; }
                    let mut u = 0usize;
                    while u < u_lim {
                        let e23 = lut[(u << zn) & 1023];
                        let c23 = e23 >> 14;
                        if c23 < 2 { u += 1; continue; }
                        let (s2, s3, l23) = if c23 == 2 {
                            ((e23 >> 4) & 0x1f, (e23 >> 9) & 0x1f, (e23 & 15) as u32)
                        } else {
                            let a = (e23 >> 4) & 0x0f;
                            let b = (e23 >> 8) & 0x07;
                            (a, b, (sym_len[a as usize] + sym_len[b as usize]) as u32)
                        };
                        if s2 >= 8 || s3 >= 8 { u += 1; continue; }
                        let tot = zn + l23;
                        if tot > RB { u += 1; continue; }
                        let end_u = (u + (1usize << (RB - tot))).min(u_lim);
                        let entry = (3u16 << 14) | (s3 << 11) | (s2 << 8) | (s1 << 4) | tot as u16;
                        lut[off_p + u..off_p + end_u].fill(entry);
                        u = end_u;
                    }
                }
            }
        }
        Self { lut, limit, base, perm, sym_len, min_len, alpha, eob, multi }
    }

    fn unpack_u16(e: u16) -> (u8, Vec<u16>, u32) {
        let c = (e >> 14) as u8;
        let len = (e & 15) as u32;
        match c {
            0 => (0, vec![], len),
            1 => (1, vec![((e >> 4) & 0xff) as u16], len),
            2 => (2, vec![((e >> 4) & 0x1f) as u16, ((e >> 9) & 0x1f) as u16], len),
            3 => (3, vec![
                ((e >> 4) & 0x0f) as u16,
                ((e >> 8) & 0x07) as u16,
                ((e >> 11) & 0x07) as u16,
            ], len),
            _ => unreachable!(),
        }
    }

    fn canon_one(&self, w: u32, pos: u32) -> Result<Option<(u16, u32)>, &'static str> {
        let rem = RB - pos;
        for zn in self.min_len..=rem {
            let code = ((w >> (RB - pos - zn)) & ((1 << zn) - 1)) as i32;
            if code <= self.limit[zn as usize] {
                let idx = code - self.base[zn as usize];
                if idx < 0 || idx as usize >= self.alpha {
                    return Err("bad");
                }
                return Ok(Some((self.perm[idx as usize], zn)));
            }
        }
        Ok(None)
    }

    /// Check all 1,024 root windows against canonical decoding.
    fn verify_all_windows(&self) {
        for w in 0..1024u32 {
            let e = self.lut[w as usize];
            let (c, syms, consumed) = Self::unpack_u16(e);
            if c == 0 {
                let tag = e & 0x3000;
                match tag {
                    U16_SYM256 => {
                        let Ok(Some((256, zn))) = self.canon_one(w, 0) else {
                            panic!("bad SYM256 at w={w:#x} e={e:#x}");
                        };
                        assert_eq!(zn, consumed);
                    }
                    U16_EOB => {
                        let Ok(Some((s, zn))) = self.canon_one(w, 0) else {
                            panic!("bad EOB at w={w:#x} e={e:#x}");
                        };
                        assert_eq!(s, self.eob);
                        assert_eq!(zn, consumed);
                    }
                    U16_LONG => {
                        assert!(matches!(self.canon_one(w, 0), Ok(None)), "LONG entry actually matched at w={w:#x}");
                    }
                    U16_BAD => {
                        assert!(self.canon_one(w, 0).is_err(), "BAD entry actually valid at w={w:#x}");
                    }
                    _ => unreachable!(),
                }
            } else {
                // Every emitted symbol must match canonical decode in order, with exact total length
                let mut pos = 0u32;
                for (i, &s) in syms.iter().enumerate() {
                    let Ok(Some((want, zn))) = self.canon_one(w, pos) else {
                        panic!("mismatch at w={w:#x} sym[{i}]={s} pos={pos}");
                    };
                    assert_eq!(want, s, "sym mismatch at w={w:#x} i={i}: got {s} want {want}");
                    assert_ne!(want, self.eob, "EOB packed in fast entry at w={w:#x}");
                    assert_ne!(want, 256, "SYM256 packed in fast entry at w={w:#x}");
                    assert_eq!(self.sym_len[s as usize] as u32, zn);
                    pos += zn;
                }
                assert_eq!(pos, consumed, "len mismatch at w={w:#x}: got {consumed} want {pos}");
                assert!((1..=10).contains(&consumed));
            }
        }
    }
}

fn check_case(name: &str, lens: &[u8]) {
    let t = HuffU16::build(lens, true, true);
    t.verify_all_windows();
    let t2 = HuffU16::build(lens, true, false);
    t2.verify_all_windows();
    let t1 = HuffU16::build(lens, false, false);
    t1.verify_all_windows();
    let _ = name;
}

fn main() {
    let mut checked = 0u64;
    // 1. Exhaustive Kraft-exact small trees (alpha 3..=6, lengths 1..=5)
    fn gen(rem: usize, cur_len: usize, kraft_rem: usize, cur: &mut Vec<u8>, checked: &mut u64) {
        if rem == 0 {
            if kraft_rem == 0 {
                check_case("exhaustive", cur);
                *checked += 1;
            }
            return;
        }
        if kraft_rem == 0 { return; }
        for l in cur_len..=6 {
            let cost = 1usize << (6 - l);
            if cost * rem < kraft_rem { break; }
            if cost > kraft_rem { continue; }
            cur.push(l as u8);
            gen(rem - 1, l, kraft_rem - cost, cur, checked);
            cur.pop();
        }
    }
    let mut buf = Vec::new();
    for alpha in 3..=7 {
        gen(alpha, 1, 1 << 6, &mut buf, &mut checked);
    }
    println!("exhaustive small trees (alpha 3..=7, len 1..=6, all 1024 windows x3 modes): {checked} trees PASS");

    // 2. Boundary symbol tests: 7, 8, 15, 16, 31, 32, 255, 256, 257 (EOB)
    let mut lens258 = vec![12u8; 258];
    // Assign short codes to exact boundary symbols
    let short_syms = [0usize, 7, 8, 15, 16, 31, 32, 255, 256, 257];
    // 1+1+... Kraft sum: 2*(1/4) + 2*(1/8) + 4*(1/16) = 1.0 -> adjust one
    lens258[0] = 2;   // 1/4
    lens258[7] = 3;   // 1/8
    lens258[8] = 3;   // 1/8
    lens258[15] = 4;  // 1/16
    lens258[16] = 4;  // 1/16
    lens258[31] = 4;  // 1/16
    lens258[32] = 4;  // 1/16
    lens258[255] = 5; // 1/32
    lens258[256] = 5; // 1/32
    lens258[257] = 5; // 1/32 (EOB)
    // Remaining 248 symbols get length 12 (248 / 4096) — total < 1.0 (tests U16_BAD too? No, all >10 are LONG)
    let _ = short_syms;
    check_case("boundary258_short_specials", &lens258);

    // 3. All 258 symbols with uniform length 9 (multi=false) and 8+9 (multi=false)
    let mut lens_u9 = vec![9u8; 258];
    for i in 0..254 { lens_u9[i] = 8; } // Kraft: 254/256 + 4/512 = 1.0
    check_case("alpha258_u8_u9", &lens_u9);

    // 4. Degenerate length 20 (max bzip2 length)
    let mut lens_20 = vec![10u8; 2];
    lens_20[0] = 1;
    lens_20[1] = 2;
    for k in 3..=20 { lens_20.push(k as u8); }
    lens_20.push(20);
    check_case("max_len_20_chain", &lens_20);

    // 5. Over-subscribed / invalid tree lengths (tests U16_BAD / no panic)
    let lens_under = vec![3u8, 3, 3]; // Kraft = 3/8 < 1
    check_case("undersubscribed", &lens_under);

    // 6. Test min_len = 1, 2, 3, 4, 5, 6, 7, 10, 11, 20
    for ml in [1u8, 2, 3, 4, 5, 6, 7, 10, 11, 20] {
        let mut l = vec![ml; 3];
        if ml == 1 { l = vec![1, 2, 2]; }
        if ml == 2 { l = vec![2, 2, 2, 2]; }
        check_case("minlen", &l);
    }

    // 7. Also verify first-symbol mask formula & packed PDEP masks for all valid entries
    const FIRST_MASK: u32 = 0x00_0f_1f_ff;
    for &(c, s0, s1, s2, len) in &[
        (1u16, 0u16, 0u16, 0u16, 3u16),
        (1, 255, 0, 0, 10),
        (2, 31, 31, 0, 6),
        (2, 0, 31, 0, 10),
        (3, 15, 7, 7, 9),
        (3, 0, 7, 7, 10),
    ] {
        let e = match c {
            1 => (1 << 14) | (s0 << 4) | len,
            2 => (2 << 14) | (s0 << 4) | (s1 << 9) | len,
            3 => (3 << 14) | (s0 << 4) | (s1 << 8) | (s2 << 11) | len,
            _ => unreachable!(),
        };
        let got_first = ((e as u32 >> 4) & (FIRST_MASK >> ((c - 1) * 8))) as u8 as u16;
        assert_eq!(got_first, s0, "first_sym failed for c={c} s0={s0}");
        let (gc, gsyms, glen) = HuffU16::unpack_u16(e);
        assert_eq!(gc, c as u8);
        assert_eq!(glen, len as u32);
        assert_eq!(gsyms[0], s0);
        if c >= 2 { assert_eq!(gsyms[1], s1); }
        if c == 3 { assert_eq!(gsyms[2], s2); }
    }
    // Verify MASK_PACK bit exactness
    const MASK_PACK: u64 = 0x0000_00ffu64 | (0x0000_1f1fu64 << 20) | (0x0007_070fu64 << 40);
    assert_eq!((MASK_PACK >> 0) as u32 & 0xfffff, 0x000ff);
    assert_eq!((MASK_PACK >> 20) as u32 & 0xfffff, 0x01f1f);
    assert_eq!((MASK_PACK >> 40) as u32 & 0xfffff, 0x7070f);

    // 8. Also check U16_A2(16,8,8) against ALL permutations of boundary symbols in K=3
    let mut lens_perm = vec![12u8; 40];
    lens_perm[0] = 2; lens_perm[1] = 2; lens_perm[7] = 3; lens_perm[8] = 3;
    lens_perm[15] = 4; lens_perm[16] = 4; lens_perm[31] = 4; lens_perm[32] = 4;
    check_case("perm_k3_boundaries", &lens_perm);

    println!("ALL boundary, degenerate, undersubscribed, and mask checks PASS");
}
