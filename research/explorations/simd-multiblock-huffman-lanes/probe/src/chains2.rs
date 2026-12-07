//! Rescue of `chains.rs` (one distinct refinement, per the registration's rescue rule): the
//! same per-step kernel, but every chunk boundary is vector work too. Lane state stays in
//! registers across chunks; the next table base comes from a per-block flat array of
//! table bases by group (a masked gather at the boundary); EOB is an OR-accumulated 16-bit
//! compare per step; scalar code runs only for lanes that end (once a block).

use super::{be64, build, parse, GROUP, REGION, ROOT};
use std::arch::x86_64::*;

#[target_feature(enable = "avx2,bmi2")]
unsafe fn gather_or_emu<const EMU: bool>(src: __m256i, base: *const u32, idx: __m256i, mask: __m256i) -> __m256i {
    if EMU {
        let mut ix = [0u32; 8];
        let mut ev = [0u32; 8];
        _mm256_storeu_si256(ix.as_mut_ptr() as *mut __m256i, idx);
        _mm256_storeu_si256(ev.as_mut_ptr() as *mut __m256i, src);
        let mut m = _mm256_movemask_ps(_mm256_castsi256_ps(mask)) as u32;
        while m != 0 {
            let j = m.trailing_zeros() as usize;
            ev[j] = *base.add(ix[j] as usize);
            m &= m - 1;
        }
        _mm256_loadu_si256(ev.as_ptr() as *const __m256i)
    } else {
        _mm256_mask_i32gather_epi32::<4>(src, base as *const i32, idx, mask)
    }
}

#[target_feature(enable = "avx2,bmi2")]
pub unsafe fn decode_chains2<const EMU: bool, const C: usize>(
    d: &[u8],
    starts: &[u64],
    outs: &mut [Vec<u16>],
    lens_out: &mut [usize],
    t: &mut [u16],
) {
    let nl = 8 * C;
    let nb = starts.len();
    // flat table-base-by-group arrays, one region per lane (selectors at most 18,002)
    const GCAP: usize = 18_002 + 4;
    let mut tbg = vec![0u32; nl * GCAP];
    let mut block_of = [usize::MAX; 64];
    let mut outp = [std::ptr::null_mut::<u16>(); 64];
    let mut pos = [0usize; 64];
    let mut stride = [0usize; 64];
    let mut sink = vec![0u16; 64 * 16];
    let mut next = 0usize;
    let lo32 = _mm256_set1_epi64x(0xffff_ffff);
    let bsw = _mm256_setr_epi8(
        7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13,
        12, 11, 10, 9, 8,
    );
    let evod = _mm256_setr_epi32(0, 2, 4, 6, 1, 3, 5, 7);
    let tp = t.as_ptr();
    let dp = d.as_ptr();
    let z = _mm256_setzero_si256();
    let mut vbl = [z; C];
    let mut vbh = [z; C];
    let mut vlive = [_mm256_set1_epi32(56); C];
    let mut vbyte = [z; C];
    let mut vtb = [z; C];
    let mut vntb = [z; C];
    let mut vgl = [_mm256_set1_epi32(i32::MAX / 2); C];
    let mut vg = [z; C]; // absolute index into tbg of the current group
    let mut veob = [_mm_set1_epi16(-1); C];
    let mut vact = [z; C]; // all-ones in lanes holding a block
    let mut active = 0usize;
    let mut dirty = u64::MAX; // lanes needing (re)admission
    loop {
        // admissions: spill, edit, reload only the chains that change
        if dirty != 0 {
            for c in 0..C {
                let cm = ((dirty >> (8 * c)) & 0xff) as u32;
                if cm == 0 {
                    continue;
                }
                let mut bl = [0u64; 4];
                let mut bh = [0u64; 4];
                let mut lv = [0u32; 8];
                let mut by = [0u32; 8];
                let mut tb = [0u32; 8];
                let mut nt = [0u32; 8];
                let mut gl = [0u32; 8];
                let mut g = [0u32; 8];
                let mut eo = [0u16; 8];
                let mut ac = [0u32; 8];
                _mm256_storeu_si256(ac.as_mut_ptr() as *mut __m256i, vact[c]);
                _mm256_storeu_si256(bl.as_mut_ptr() as *mut __m256i, vbl[c]);
                _mm256_storeu_si256(bh.as_mut_ptr() as *mut __m256i, vbh[c]);
                _mm256_storeu_si256(lv.as_mut_ptr() as *mut __m256i, vlive[c]);
                _mm256_storeu_si256(by.as_mut_ptr() as *mut __m256i, vbyte[c]);
                _mm256_storeu_si256(tb.as_mut_ptr() as *mut __m256i, vtb[c]);
                _mm256_storeu_si256(nt.as_mut_ptr() as *mut __m256i, vntb[c]);
                _mm256_storeu_si256(gl.as_mut_ptr() as *mut __m256i, vgl[c]);
                _mm256_storeu_si256(g.as_mut_ptr() as *mut __m256i, vg[c]);
                _mm_storeu_si128(eo.as_mut_ptr() as *mut __m128i, veob[c]);
                let mut m = cm;
                while m != 0 {
                    let j = m.trailing_zeros() as usize;
                    m &= m - 1;
                    let id = c * 8 + j;
                    if next < nb {
                        let h = parse(d, starts[next]);
                        let off = build(&h, &mut t[id * REGION..(id + 1) * REGION]);
                        let base = (id * REGION) as u32;
                        let gb = id * GCAP;
                        for (k, &s) in h.sel.iter().enumerate() {
                            tbg[gb + k] = base + off[s as usize];
                        }
                        let last = tbg[gb + h.sel.len() - 1];
                        tbg[gb + h.sel.len()] = last;
                        tbg[gb + h.sel.len() + 1] = last;
                        let bit = h.data_bit;
                        let bp = (bit >> 3) as usize;
                        let s0 = (bit & 7) as u32;
                        let bf = be64(d, bp) << s0;
                        if j & 1 == 0 {
                            bl[j >> 1] = bf
                        } else {
                            bh[j >> 1] = bf
                        }
                        lv[j] = 56 - s0;
                        by[j] = (bp + 7) as u32;
                        tb[j] = tbg[gb];
                        nt[j] = tbg[gb + 1];
                        g[j] = gb as u32;
                        gl[j] = GROUP;
                        eo[j] = h.eob;
                        ac[j] = u32::MAX;
                        block_of[id] = next;
                        outp[id] = outs[next].as_mut_ptr();
                        pos[id] = 0;
                        stride[id] = 8;
                        next += 1;
                        active += 1;
                    } else {
                        if j & 1 == 0 {
                            bl[j >> 1] = 0
                        } else {
                            bh[j >> 1] = 0
                        }
                        lv[j] = 56;
                        by[j] = 0;
                        tb[j] = (id * REGION) as u32;
                        nt[j] = tb[j];
                        g[j] = (id * GCAP) as u32;
                        gl[j] = i32::MAX as u32 / 2;
                        eo[j] = u16::MAX;
                        ac[j] = 0;
                        block_of[id] = usize::MAX;
                        outp[id] = sink.as_mut_ptr().add(id * 16);
                        pos[id] = 0;
                        stride[id] = 0;
                    }
                }
                vbl[c] = _mm256_loadu_si256(bl.as_ptr() as *const __m256i);
                vbh[c] = _mm256_loadu_si256(bh.as_ptr() as *const __m256i);
                vlive[c] = _mm256_loadu_si256(lv.as_ptr() as *const __m256i);
                vbyte[c] = _mm256_loadu_si256(by.as_ptr() as *const __m256i);
                vtb[c] = _mm256_loadu_si256(tb.as_ptr() as *const __m256i);
                vntb[c] = _mm256_loadu_si256(nt.as_ptr() as *const __m256i);
                vgl[c] = _mm256_loadu_si256(gl.as_ptr() as *const __m256i);
                vg[c] = _mm256_loadu_si256(g.as_ptr() as *const __m256i);
                veob[c] = _mm_loadu_si128(eo.as_ptr() as *const __m128i);
                vact[c] = _mm256_loadu_si256(ac.as_ptr() as *const __m256i);
            }
            dirty = 0;
        }
        if active == 0 {
            break;
        }
        let mut rows = [[_mm_setzero_si128(); 8]; C];
        let mut hit = [_mm_setzero_si128(); C];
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
                        (
                            _mm256_shuffle_epi8(_mm256_i32gather_epi64::<1>(dp as *const i64, _mm256_castsi256_si128(pe)), bsw),
                            _mm256_shuffle_epi8(_mm256_i32gather_epi64::<1>(dp as *const i64, _mm256_extracti128_si256::<1>(pe)), bsw),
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
                let row = _mm256_castsi256_si128(_mm256_permute4x64_epi64::<0b00_00_10_00>(pk));
                rows[c][step] = row;
                hit[c] = _mm_or_si128(hit[c], _mm_cmpeq_epi16(row, veob[c]));
                vgl[c] = _mm256_sub_epi32(vgl[c], _mm256_set1_epi32(1));
                let zz = _mm256_cmpeq_epi32(vgl[c], z);
                vtb[c] = _mm256_blendv_epi8(vtb[c], vntb[c], zz);
                vgl[c] = _mm256_add_epi32(vgl[c], _mm256_and_si256(zz, _mm256_set1_epi32(GROUP as i32)));
            }
        }
        for c in 0..C {
            // group switches in this chunk: countdown now above GROUP - 8
            let sw = _mm256_and_si256(vact[c], _mm256_cmpgt_epi32(vgl[c], _mm256_set1_epi32((GROUP - 8) as i32)));
            vg[c] = _mm256_sub_epi32(vg[c], sw);
            vntb[c] = gather_or_emu::<EMU>(vntb[c], tbg.as_ptr(), _mm256_add_epi32(vg[c], _mm256_set1_epi32(1)), sw);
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
                _mm_storeu_si128(outp[id].add(pos[id]) as *mut __m128i, cols[j]);
                pos[id] += stride[id];
            }
            // lanes that met EOB (16-bit lanes of `hit`, two mask bits each)
            let hm = _mm_movemask_epi8(hit[c]) as u32;
            if hm != 0 {
                let mut m = hm & 0x5555;
                while m != 0 {
                    let j = (m.trailing_zeros() / 2) as usize;
                    m &= m - 1;
                    let id = c * 8 + j;
                    if block_of[id] == usize::MAX {
                        continue;
                    }
                    let mut eo = [0u16; 8];
                    _mm_storeu_si128(eo.as_mut_ptr() as *mut __m128i, veob[c]);
                    let k = _mm_movemask_epi8(_mm_cmpeq_epi16(cols[j], _mm_set1_epi16(eo[j] as i16))).trailing_zeros() / 2;
                    lens_out[block_of[id]] = pos[id] - 8 + k as usize + 1;
                    active -= 1;
                    dirty |= 1u64 << id;
                }
            }
        }
    }
}
