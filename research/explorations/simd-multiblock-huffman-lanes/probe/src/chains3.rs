//! Distinct rescue (`K`): the lane kernel of `chains2.rs` with multi-symbol root entries, up to
//! three symbols a lane a step (the shipped decoder's packing, census 2.08 symbols a lookup on
//! wikidata). Each table has a packed root (used while at least 3 symbols remain in the group)
//! and a single-symbol root (the group's last 1-2 symbols), so no step crosses a group boundary.
//! Raw entries are staged per step; after each 8-step chunk a scalar loop per lane expands them
//! (one `pdep`, one 8-byte store, a count add).
//!
//! Entry (u32): bit 31 long (root only): sub offset bits 0..10, sub width 11..14; otherwise
//! s1 bits 0..8, s2 9..16, s3 17..24, count 25..26, total bits 27..31.

use super::{be64, parse, Hdr, GROUP};
use std::arch::x86_64::*;

pub const R3: usize = 1024; // root entries
pub const TBL: usize = 2 * R3 + 2048; // packed root, single root, subs
pub const REGION3: usize = 6 * TBL;

fn ent(s1: u32, s2: u32, s3: u32, cnt: u32, len: u32) -> u32 {
    s1 | (s2 << 9) | (s3 << 17) | (cnt << 25) | (len << 27)
}

pub fn build3(h: &Hdr, slot: &mut [u32]) -> [u32; 6] {
    let mut off = [0u32; 6];
    for (g, lens) in h.lens.iter().enumerate() {
        let at = g * TBL;
        off[g] = at as u32;
        let tbl = &mut slot[at..at + TBL];
        // canonical codes
        let mut codes = [(0u32, 0u32); 258];
        let mut code = 0u32;
        for l in 1..=20u32 {
            for s in 0..h.alpha {
                if lens[s] as u32 == l {
                    codes[s] = (code, l);
                    code += 1;
                }
            }
            code <<= 1;
        }
        // single root + subs
        let (pk, rest) = tbl.split_at_mut(R3);
        let (single, subs) = rest.split_at_mut(R3);
        single.fill(ent(511, 0, 0, 1, 20));
        let mut maxl = [0u32; R3];
        for s in 0..h.alpha {
            let (c, l) = codes[s];
            if l > 10 {
                let p = (c >> (l - 10)) as usize;
                maxl[p] = maxl[p].max(l);
            }
        }
        let mut used = 0usize;
        for p in 0..R3 {
            if maxl[p] != 0 {
                let w = maxl[p] - 10;
                single[p] = 0x8000_0000 | (w << 11) | used as u32;
                subs[used..used + (1 << w)].fill(ent(511, 0, 0, 1, 20));
                used += 1 << w;
                assert!(used <= 2048);
            }
        }
        for s in 0..h.alpha {
            let (c, l) = codes[s];
            let e = ent(s as u32, 0, 0, 1, l);
            if l <= 10 {
                let a = (c << (10 - l)) as usize;
                single[a..a + (1 << (10 - l))].fill(e);
            } else {
                let p = (c >> (l - 10)) as usize;
                let w = maxl[p] - 10;
                let so = (single[p] & 2047) as usize;
                let rem = c & ((1 << (l - 10)) - 1);
                let a = so + ((rem << (w - (l - 10))) as usize);
                subs[a..a + (1 << (w - (l - 10)))].fill(e);
            }
        }
        // packed root: greedy up to 3 symbols inside 10 bits, none >= 256 or EOB after the first
        let ok = |e: u32| e & 0x8000_0000 == 0 && (e & 511) < 256 && (e & 511) as u16 != h.eob;
        for p in 0..R3 {
            let e1 = single[p];
            if e1 & 0x8000_0000 != 0 || (e1 & 511) >= 256 || (e1 & 511) as u16 == h.eob {
                pk[p] = e1;
                continue;
            }
            let l1 = e1 >> 27;
            let mut cnt = 1;
            let mut tot = l1;
            let mut s = [e1 & 511, 0, 0];
            let mut rem = (p << l1) & (R3 - 1);
            while cnt < 3 {
                let e2 = single[rem];
                let l2 = e2 >> 27;
                if !ok(e2) || tot + l2 > 10 {
                    break;
                }
                s[cnt] = e2 & 511;
                cnt += 1;
                tot += l2;
                rem = (rem << l2) & (R3 - 1);
            }
            pk[p] = ent(s[0], s[1], s[2], cnt as u32, tot);
        }
    }
    off
}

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
pub unsafe fn decode_chains3<const EMU: bool, const C: usize>(
    d: &[u8],
    starts: &[u64],
    outs: &mut [Vec<u16>],
    lens_out: &mut [usize],
    t: &mut [u32],
) {
    let nl = 8 * C;
    let nb = starts.len();
    const GCAP: usize = 18_002 + 4;
    let mut tbg = vec![0u32; nl * GCAP];
    let mut block_of = [usize::MAX; 64];
    let mut eobs = [u32::MAX; 64];
    let mut outp = [std::ptr::null_mut::<u16>(); 64];
    let mut pos = [0usize; 64];
    let mut sink = vec![0u16; 64 * 64];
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
    let mut vg = [z; C];
    let mut veob = [_mm256_set1_epi32(-1); C];
    let mut vact = [z; C];
    let mut active = 0usize;
    let mut dirty = u64::MAX;
    let mut stage = [[[0u32; 8]; 8]; C];
    const SYMS: u64 = 0x0000_00FF_00FF_01FF;
    loop {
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
                let mut eo = [0u32; 8];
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
                _mm256_storeu_si256(eo.as_mut_ptr() as *mut __m256i, veob[c]);
                let mut m = cm;
                while m != 0 {
                    let j = m.trailing_zeros() as usize;
                    m &= m - 1;
                    let id = c * 8 + j;
                    if next < nb {
                        let h = parse(d, starts[next]);
                        let off = build3(&h, &mut t[id * REGION3..(id + 1) * REGION3]);
                        let base = (id * REGION3) as u32;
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
                        eo[j] = h.eob as u32;
                        eobs[id] = h.eob as u32;
                        ac[j] = u32::MAX;
                        block_of[id] = next;
                        outp[id] = outs[next].as_mut_ptr();
                        pos[id] = 0;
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
                        tb[j] = (id * REGION3) as u32;
                        nt[j] = tb[j];
                        g[j] = (id * GCAP) as u32;
                        gl[j] = i32::MAX as u32 / 2;
                        eo[j] = u32::MAX;
                        eobs[id] = u32::MAX;
                        ac[j] = 0;
                        block_of[id] = usize::MAX;
                        outp[id] = sink.as_mut_ptr().add(id * 64);
                        pos[id] = 0;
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
                veob[c] = _mm256_loadu_si256(eo.as_ptr() as *const __m256i);
                vact[c] = _mm256_loadu_si256(ac.as_ptr() as *const __m256i);
            }
            dirty = 0;
        }
        if active == 0 {
            break;
        }
        let mut hit = [z; C];
        let mut swc = [z; C];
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
                    _mm256_srli_epi64::<54>(vbl[c]),
                    _mm256_slli_epi64::<32>(_mm256_srli_epi64::<54>(vbh[c])),
                );
                // the single-symbol root for a group's last two symbols
                let tail = _mm256_and_si256(_mm256_cmpgt_epi32(_mm256_set1_epi32(3), vgl[c]), _mm256_set1_epi32(R3 as i32));
                let idx = _mm256_add_epi32(_mm256_add_epi32(p, vtb[c]), tail);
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
                    _mm256_i32gather_epi32::<4>(tp as *const i32, idx)
                };
                let lm = _mm256_movemask_ps(_mm256_castsi256_ps(e));
                if lm != 0 {
                    let longm = _mm256_cmpgt_epi32(z, e);
                    let w = _mm256_and_si256(_mm256_srli_epi32::<11>(e), _mm256_set1_epi32(15));
                    let sh = _mm256_sub_epi32(_mm256_set1_epi32(64), w);
                    let ql = _mm256_srlv_epi64(_mm256_slli_epi64::<10>(vbl[c]), _mm256_and_si256(sh, lo32));
                    let qh = _mm256_srlv_epi64(_mm256_slli_epi64::<10>(vbh[c]), _mm256_srli_epi64::<32>(sh));
                    let q = _mm256_or_si256(ql, _mm256_slli_epi64::<32>(qh));
                    let idx2 = _mm256_add_epi32(
                        _mm256_add_epi32(vtb[c], _mm256_set1_epi32(2 * R3 as i32)),
                        _mm256_add_epi32(_mm256_and_si256(e, _mm256_set1_epi32(2047)), q),
                    );
                    e = gather_or_emu::<EMU>(e, tp, idx2, longm);
                }
                let len = _mm256_srli_epi32::<27>(e);
                let cnt = _mm256_and_si256(_mm256_srli_epi32::<25>(e), _mm256_set1_epi32(3));
                vbl[c] = _mm256_sllv_epi64(vbl[c], _mm256_and_si256(len, lo32));
                vbh[c] = _mm256_sllv_epi64(vbh[c], _mm256_srli_epi64::<32>(len));
                vlive[c] = _mm256_sub_epi32(vlive[c], len);
                _mm256_storeu_si256(stage[c][step].as_mut_ptr() as *mut __m256i, e);
                hit[c] = _mm256_or_si256(hit[c], _mm256_cmpeq_epi32(_mm256_and_si256(e, _mm256_set1_epi32(511)), veob[c]));
                vgl[c] = _mm256_sub_epi32(vgl[c], cnt);
                let zz = _mm256_cmpeq_epi32(vgl[c], z);
                vtb[c] = _mm256_blendv_epi8(vtb[c], vntb[c], zz);
                vgl[c] = _mm256_add_epi32(vgl[c], _mm256_and_si256(zz, _mm256_set1_epi32(GROUP as i32)));
                swc[c] = _mm256_sub_epi32(swc[c], zz);
            }
        }
        for c in 0..C {
            let sw = _mm256_and_si256(vact[c], _mm256_cmpgt_epi32(swc[c], z));
            vg[c] = _mm256_add_epi32(vg[c], _mm256_and_si256(sw, swc[c]));
            vntb[c] = gather_or_emu::<EMU>(vntb[c], tbg.as_ptr(), _mm256_add_epi32(vg[c], _mm256_set1_epi32(1)), sw);
            let hm = (_mm256_movemask_ps(_mm256_castsi256_ps(hit[c])) as u32) & (_mm256_movemask_ps(_mm256_castsi256_ps(vact[c])) as u32);
            let st = &stage[c];
            for j in 0..8 {
                let id = c * 8 + j;
                let o = outp[id];
                let mut ps = pos[id];
                if hm & (1 << j) == 0 {
                    for row in st.iter() {
                        let e = row[j];
                        (o.add(ps) as *mut u64).write_unaligned(_pdep_u64(e as u64, SYMS));
                        ps += ((e >> 25) & 3) as usize;
                    }
                    pos[id] = if block_of[id] == usize::MAX { 0 } else { ps };
                } else {
                    for row in st.iter() {
                        let e = row[j];
                        (o.add(ps) as *mut u64).write_unaligned(_pdep_u64(e as u64, SYMS));
                        ps += ((e >> 25) & 3) as usize;
                        if e & 511 == eobs[id] {
                            break;
                        }
                    }
                    lens_out[block_of[id]] = ps;
                    active -= 1;
                    dirty |= 1u64 << id;
                }
            }
        }
    }
}
