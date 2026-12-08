//! Second design: `C` independent 8-lane vector chains interleaved step by step (8C blocks in
//! flight), branch-free group switching (blend to a precomputed next table base), and EOB found
//! after each 8-step chunk on the transposed columns instead of every step.

use super::{be64, build, parse, Hdr, GROUP, REGION, ROOT};
use std::arch::x86_64::*;
use std::hint::black_box;

struct Lane {
    block: usize,
    g: usize,
    pos: usize,
    off: [u32; 6],
}

#[target_feature(enable = "avx2,bmi2")]
pub unsafe fn decode_chains<const EMU: bool, const C: usize>(
    d: &[u8],
    starts: &[u64],
    outs: &mut [Vec<u16>],
    lens_out: &mut [usize],
    t: &mut [u16],
) {
    let nl = 8 * C;
    let nb = starts.len();
    let mut hdrs: Vec<Option<Hdr>> = (0..nl).map(|_| None).collect();
    let mut lanes: Vec<Option<Lane>> = (0..nl).map(|_| None).collect();
    let mut next = 0usize;
    let mut sink = [0u16; 64];
    let mut buf_lo = [[0u64; 4]; C];
    let mut buf_hi = [[0u64; 4]; C];
    let mut live = [[0u32; 8]; C];
    let mut bytep = [[0u32; 8]; C];
    let mut tb = [[0u32; 8]; C];
    let mut ntb = [[0u32; 8]; C];
    let mut gl = [[u32::MAX; 8]; C];
    let mut eob = [0u16; 64];
    let lo32 = _mm256_set1_epi64x(0xffff_ffff);
    let bsw = _mm256_setr_epi8(
        7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13,
        12, 11, 10, 9, 8,
    );
    let evod = _mm256_setr_epi32(0, 2, 4, 6, 1, 3, 5, 7);
    let tp = t.as_ptr();
    let dp = d.as_ptr();
    let mut ended = [None::<usize>; 64];
    loop {
        let mut active = 0;
        for id in 0..nl {
            let (c, j) = (id >> 3, id & 7);
            if let Some(e) = ended[id].take() {
                let l = lanes[id].take().unwrap();
                lens_out[l.block] = l.pos + e + 1;
            }
            if let (Some(l), Some(h)) = (lanes[id].as_mut(), hdrs[id].as_ref()) {
                // a switch happened in the last chunk iff the countdown was <= 8 at its start;
                // `gl` now holds the post-chunk countdown, so compare with the pre-chunk one
                if gl[c][j] > GROUP - 8 {
                    l.g += 1;
                    let ng = (l.g + 1).min(h.sel.len() - 1);
                    ntb[c][j] = (id * REGION) as u32 + l.off[h.sel[ng] as usize];
                }
                l.pos += 8;
            }
            if lanes[id].is_none() {
                if next < nb {
                    let h = parse(d, starts[next]);
                    let slot = &mut t[id * REGION..(id + 1) * REGION];
                    let off = build(&h, slot);
                    let bit = h.data_bit;
                    let bp = (bit >> 3) as usize;
                    let s0 = (bit & 7) as u32;
                    let bf = be64(d, bp) << s0;
                    if j & 1 == 0 {
                        buf_lo[c][j >> 1] = bf
                    } else {
                        buf_hi[c][j >> 1] = bf
                    }
                    live[c][j] = 56 - s0;
                    bytep[c][j] = (bp + 7) as u32;
                    tb[c][j] = (id * REGION) as u32 + off[h.sel[0] as usize];
                    let g1 = 1.min(h.sel.len() - 1);
                    ntb[c][j] = (id * REGION) as u32 + off[h.sel[g1] as usize];
                    gl[c][j] = GROUP;
                    eob[id] = h.eob;
                    lanes[id] = Some(Lane { block: next, g: 0, pos: 0, off });
                    hdrs[id] = Some(h);
                    next += 1;
                } else {
                    if j & 1 == 0 {
                        buf_lo[c][j >> 1] = 0
                    } else {
                        buf_hi[c][j >> 1] = 0
                    }
                    live[c][j] = 56;
                    bytep[c][j] = 0;
                    tb[c][j] = (id * REGION) as u32;
                    ntb[c][j] = (id * REGION) as u32;
                    gl[c][j] = u32::MAX / 2;
                    eob[id] = u16::MAX;
                }
            }
            if lanes[id].is_some() {
                active += 1;
            }
        }
        if active == 0 {
            break;
        }
        let mut vbl: [__m256i; C] = std::array::from_fn(|c| _mm256_loadu_si256(buf_lo[c].as_ptr() as *const __m256i));
        let mut vbh: [__m256i; C] = std::array::from_fn(|c| _mm256_loadu_si256(buf_hi[c].as_ptr() as *const __m256i));
        let mut vlive: [__m256i; C] = std::array::from_fn(|c| _mm256_loadu_si256(live[c].as_ptr() as *const __m256i));
        let mut vbyte: [__m256i; C] = std::array::from_fn(|c| _mm256_loadu_si256(bytep[c].as_ptr() as *const __m256i));
        let mut vtb: [__m256i; C] = std::array::from_fn(|c| _mm256_loadu_si256(tb[c].as_ptr() as *const __m256i));
        let vntb: [__m256i; C] = std::array::from_fn(|c| _mm256_loadu_si256(ntb[c].as_ptr() as *const __m256i));
        let mut vgl: [__m256i; C] = std::array::from_fn(|c| _mm256_loadu_si256(gl[c].as_ptr() as *const __m256i));
        let mut rows = [[_mm_setzero_si128(); 8]; C];
        for step in 0..8 {
            for c in 0..C {
                let low = _mm256_cmpgt_epi32(_mm256_set1_epi32(20), vlive[c]);
                if _mm256_movemask_ps(_mm256_castsi256_ps(low)) != 0 {
                    let (wl, wh) = if EMU {
                        let mut bp = [0u32; 8];
                        _mm256_storeu_si256(bp.as_mut_ptr() as *mut __m256i, vbyte[c]);
                        let w: [u64; 8] = std::array::from_fn(|j| {
                            u64::from_be((dp.add(bp[j] as usize) as *const u64).read_unaligned())
                        });
                        (
                            _mm256_setr_epi64x(w[0] as i64, w[2] as i64, w[4] as i64, w[6] as i64),
                            _mm256_setr_epi64x(w[1] as i64, w[3] as i64, w[5] as i64, w[7] as i64),
                        )
                    } else {
                        let pe = _mm256_permutevar8x32_epi32(vbyte[c], evod);
                        let il = _mm256_castsi256_si128(pe);
                        let ih = _mm256_extracti128_si256::<1>(pe);
                        (
                            _mm256_shuffle_epi8(_mm256_i32gather_epi64::<1>(dp as *const i64, il), bsw),
                            _mm256_shuffle_epi8(_mm256_i32gather_epi64::<1>(dp as *const i64, ih), bsw),
                        )
                    };
                    vbl[c] = _mm256_or_si256(vbl[c], _mm256_srlv_epi64(wl, _mm256_and_si256(vlive[c], lo32)));
                    vbh[c] = _mm256_or_si256(vbh[c], _mm256_srlv_epi64(wh, _mm256_srli_epi64::<32>(vlive[c])));
                    let k = _mm256_srli_epi32::<3>(_mm256_sub_epi32(_mm256_set1_epi32(63), vlive[c]));
                    vbyte[c] = _mm256_add_epi32(vbyte[c], k);
                    vlive[c] = _mm256_add_epi32(vlive[c], _mm256_slli_epi32::<3>(k));
                }
                let p = _mm256_or_si256(
                    _mm256_srli_epi64::<{ 64 - super::B as i32 }>(vbl[c]),
                    _mm256_slli_epi64::<32>(_mm256_srli_epi64::<{ 64 - super::B as i32 }>(vbh[c])),
                );
                let idx = _mm256_add_epi32(p, vtb[c]);
                let m16 = _mm256_set1_epi32(0xffff);
                let mut e = if EMU {
                    let mut ix = [0u32; 8];
                    _mm256_storeu_si256(ix.as_mut_ptr() as *mut __m256i, idx);
                    _mm256_setr_epi32(
                        *tp.add(ix[0] as usize) as i32,
                        *tp.add(ix[1] as usize) as i32,
                        *tp.add(ix[2] as usize) as i32,
                        *tp.add(ix[3] as usize) as i32,
                        *tp.add(ix[4] as usize) as i32,
                        *tp.add(ix[5] as usize) as i32,
                        *tp.add(ix[6] as usize) as i32,
                        *tp.add(ix[7] as usize) as i32,
                    )
                } else {
                    _mm256_and_si256(_mm256_i32gather_epi32::<2>(tp as *const i32, idx), m16)
                };
                let longm = _mm256_cmpgt_epi32(e, _mm256_set1_epi32(0x7fff));
                let lm = _mm256_movemask_ps(_mm256_castsi256_ps(longm));
                if lm != 0 {
                    let w = _mm256_and_si256(_mm256_srli_epi32::<11>(e), _mm256_set1_epi32(15));
                    let sh = _mm256_sub_epi32(_mm256_set1_epi32(64), w);
                    let ql = _mm256_srlv_epi64(_mm256_slli_epi64::<{ super::B as i32 }>(vbl[c]), _mm256_and_si256(sh, lo32));
                    let qh = _mm256_srlv_epi64(_mm256_slli_epi64::<{ super::B as i32 }>(vbh[c]), _mm256_srli_epi64::<32>(sh));
                    let q = _mm256_or_si256(ql, _mm256_slli_epi64::<32>(qh));
                    let idx2 = _mm256_add_epi32(
                        _mm256_add_epi32(vtb[c], _mm256_set1_epi32(ROOT as i32)),
                        _mm256_add_epi32(_mm256_and_si256(e, _mm256_set1_epi32(2047)), q),
                    );
                    if EMU {
                        let mut ix = [0u32; 8];
                        let mut ev = [0u32; 8];
                        _mm256_storeu_si256(ix.as_mut_ptr() as *mut __m256i, idx2);
                        _mm256_storeu_si256(ev.as_mut_ptr() as *mut __m256i, e);
                        let mut m = lm as u32;
                        while m != 0 {
                            let j = m.trailing_zeros() as usize;
                            ev[j] = *tp.add(ix[j] as usize) as u32;
                            m &= m - 1;
                        }
                        e = _mm256_loadu_si256(ev.as_ptr() as *const __m256i);
                    } else {
                        e = _mm256_and_si256(_mm256_mask_i32gather_epi32::<2>(e, tp as *const i32, idx2, longm), m16);
                    }
                }
                let len = _mm256_and_si256(_mm256_srli_epi32::<9>(e), _mm256_set1_epi32(31));
                let sym = _mm256_and_si256(e, _mm256_set1_epi32(511));
                vbl[c] = _mm256_sllv_epi64(vbl[c], _mm256_and_si256(len, lo32));
                vbh[c] = _mm256_sllv_epi64(vbh[c], _mm256_srli_epi64::<32>(len));
                vlive[c] = _mm256_sub_epi32(vlive[c], len);
                let pk = _mm256_packus_epi32(sym, sym);
                rows[c][step] = _mm256_castsi256_si128(_mm256_permute4x64_epi64::<0b00_00_10_00>(pk));
                // branch-free group switch
                vgl[c] = _mm256_sub_epi32(vgl[c], _mm256_set1_epi32(1));
                let z = _mm256_cmpeq_epi32(vgl[c], _mm256_setzero_si256());
                vtb[c] = _mm256_blendv_epi8(vtb[c], vntb[c], z);
                vgl[c] = _mm256_add_epi32(vgl[c], _mm256_and_si256(z, _mm256_set1_epi32(GROUP as i32)));
            }
        }
        for c in 0..C {
            let r = &rows[c];
            let a0 = _mm_unpacklo_epi16(r[0], r[1]);
            let a1 = _mm_unpackhi_epi16(r[0], r[1]);
            let a2 = _mm_unpacklo_epi16(r[2], r[3]);
            let a3 = _mm_unpackhi_epi16(r[2], r[3]);
            let a4 = _mm_unpacklo_epi16(r[4], r[5]);
            let a5 = _mm_unpackhi_epi16(r[4], r[5]);
            let a6 = _mm_unpacklo_epi16(r[6], r[7]);
            let a7 = _mm_unpackhi_epi16(r[6], r[7]);
            let b0 = _mm_unpacklo_epi32(a0, a2);
            let b1 = _mm_unpackhi_epi32(a0, a2);
            let b2 = _mm_unpacklo_epi32(a1, a3);
            let b3 = _mm_unpackhi_epi32(a1, a3);
            let b4 = _mm_unpacklo_epi32(a4, a6);
            let b5 = _mm_unpackhi_epi32(a4, a6);
            let b6 = _mm_unpacklo_epi32(a5, a7);
            let b7 = _mm_unpackhi_epi32(a5, a7);
            let cols = [
                _mm_unpacklo_epi64(b0, b4),
                _mm_unpackhi_epi64(b0, b4),
                _mm_unpacklo_epi64(b1, b5),
                _mm_unpackhi_epi64(b1, b5),
                _mm_unpacklo_epi64(b2, b6),
                _mm_unpackhi_epi64(b2, b6),
                _mm_unpacklo_epi64(b3, b7),
                _mm_unpackhi_epi64(b3, b7),
            ];
            for j in 0..8 {
                let id = c * 8 + j;
                match lanes[id].as_ref() {
                    Some(l) => {
                        let o = &mut outs[l.block];
                        _mm_storeu_si128(o.as_mut_ptr().add(l.pos) as *mut __m128i, cols[j]);
                        let m = _mm_movemask_epi8(_mm_cmpeq_epi16(cols[j], _mm_set1_epi16(eob[id] as i16)));
                        if m != 0 {
                            ended[id] = Some((m.trailing_zeros() / 2) as usize);
                        }
                    }
                    None => _mm_storeu_si128(sink.as_mut_ptr() as *mut __m128i, cols[j]),
                }
            }
            _mm256_storeu_si256(buf_lo[c].as_mut_ptr() as *mut __m256i, vbl[c]);
            _mm256_storeu_si256(buf_hi[c].as_mut_ptr() as *mut __m256i, vbh[c]);
            _mm256_storeu_si256(live[c].as_mut_ptr() as *mut __m256i, vlive[c]);
            _mm256_storeu_si256(bytep[c].as_mut_ptr() as *mut __m256i, vbyte[c]);
            _mm256_storeu_si256(tb[c].as_mut_ptr() as *mut __m256i, vtb[c]);
            _mm256_storeu_si256(gl[c].as_mut_ptr() as *mut __m256i, vgl[c]);
        }
        black_box(&sink);
    }
}
