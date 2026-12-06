//! (research only, `explore--simd-multiblock-huffman-lanes`) Lane-parallel Huffman decoding of
//! several bzip2 blocks at once in one thread: every AVX2 lane is one block's decoder (bit
//! buffer, byte position, table base, group countdown), Knuth's broadword/SWAR representation
//! (TAOCP pf1a 7.1.3) lifted from fields of a word to lanes of a vector.
//!
//!     cargo run --release -- FILE.bz2 [REPEATS]
//!
//! Arms (see ../registration.md): P (shipped Scanner), S1 (own scalar single-chain decoder),
//! V8g (8 lanes, vpgatherdd), V8e (8 lanes, emulated gathers). Every arm's symbols are checked
//! against the shipped Scanner on every block.

mod chains;
mod chains2;
mod chains3;
use mibz2::stream::{Event, Scanner, SliceSource};
use std::arch::x86_64::*;
use std::hint::black_box;
use std::time::Instant;

const B: u32 = 10;
const ROOT: usize = 1 << B;
const SUB_MAX: usize = 2048;
const REGION: usize = 6 * (ROOT + SUB_MAX);
const GROUP: u32 = 50;
const MAX_SEL: usize = 18_002;
const PAD: usize = 128;

struct Hdr {
    data_bit: u64,
    eob: u16,
    sel: Vec<u8>,
    lens: Vec<[u8; 258]>,
    alpha: usize,
}

struct Br<'a> {
    d: &'a [u8],
    pos: u64,
}
impl Br<'_> {
    #[inline]
    fn bit(&mut self) -> u32 {
        let b = (self.d[(self.pos >> 3) as usize] >> (7 - (self.pos & 7))) & 1;
        self.pos += 1;
        b as u32
    }
    #[inline]
    fn bits(&mut self, n: u32) -> u32 {
        let mut v = 0;
        for _ in 0..n {
            v = (v << 1) | self.bit();
        }
        v
    }
}

fn parse(d: &[u8], bit: u64) -> Hdr {
    let mut r = Br { d, pos: bit };
    let m = ((r.bits(24) as u64) << 24) | r.bits(24) as u64;
    assert_eq!(m, 0x3141_5926_5359);
    r.bits(32);
    assert_eq!(r.bit(), 0, "randomised blocks are out of scope");
    r.bits(24);
    let in16 = r.bits(16);
    let mut n = 0usize;
    for i in 0..16 {
        if in16 & (0x8000 >> i) != 0 {
            n += r.bits(16).count_ones() as usize;
        }
    }
    let alpha = n + 2;
    let ng = r.bits(3) as usize;
    let ns = r.bits(15) as usize;
    let mut mtf: Vec<u8> = (0..ng as u8).collect();
    let mut sel = Vec::with_capacity(ns);
    for _ in 0..ns {
        let mut j = 0;
        while r.bit() == 1 {
            j += 1;
        }
        let v = mtf.remove(j);
        mtf.insert(0, v);
        sel.push(v);
    }
    sel.truncate(MAX_SEL);
    let mut lens = vec![[0u8; 258]; ng];
    for l in lens.iter_mut() {
        let mut c = r.bits(5) as i32;
        for s in l.iter_mut().take(alpha) {
            while r.bit() == 1 {
                if r.bit() == 0 {
                    c += 1
                } else {
                    c -= 1
                }
            }
            *s = c as u8;
        }
    }
    Hdr { data_bit: r.pos, eob: (alpha - 1) as u16, sel, lens, alpha }
}

/// Entry (u16): short: sym bits 0..8, len bits 9..13; long (bit 15): sub offset bits 0..10,
/// sub width bits 11..14. Returns the six tables' offsets inside `slot`.
fn build(h: &Hdr, slot: &mut [u16]) -> [u32; 6] {
    let mut off = [0u32; 6];
    let mut at = 0usize;
    for (g, lens) in h.lens.iter().enumerate() {
        off[g] = at as u32;
        let (root, rest) = slot[at..].split_at_mut(ROOT);
        root.fill((20 << 9) | 511);
        let mut maxl = [0u8; ROOT];
        let mut codes = [(0u32, 0u8); 258];
        let mut code = 0u32;
        for l in 1..=20u8 {
            for s in 0..h.alpha {
                if lens[s] == l {
                    codes[s] = (code, l);
                    code += 1;
                }
            }
            code <<= 1;
        }
        for s in 0..h.alpha {
            let (c, l) = codes[s];
            if l as u32 > B {
                let p = (c >> (l as u32 - B)) as usize;
                maxl[p] = maxl[p].max(l);
            }
        }
        let mut used = 0usize;
        for p in 0..ROOT {
            if maxl[p] != 0 {
                let w = maxl[p] as u32 - B;
                root[p] = 0x8000 | ((w as u16) << 11) | used as u16;
                rest[used..used + (1 << w)].fill((20 << 9) | 511);
                used += 1 << w;
                assert!(used <= SUB_MAX);
            }
        }
        for s in 0..h.alpha {
            let (c, l) = codes[s];
            let l32 = l as u32;
            let e = (s as u16) | ((l as u16) << 9);
            if l32 <= B {
                let a = (c << (B - l32)) as usize;
                root[a..a + (1 << (B - l32))].fill(e);
            } else {
                let p = (c >> (l32 - B)) as usize;
                let w = maxl[p] as u32 - B;
                let so = (root[p] & 2047) as usize;
                let rem = c & ((1 << (l32 - B)) - 1);
                let a = so + ((rem << (w - (l32 - B))) as usize);
                rest[a..a + (1 << (w - (l32 - B)))].fill(e);
            }
        }
        at += ROOT + used;
    }
    off
}

#[inline(always)]
fn be64(d: &[u8], i: usize) -> u64 {
    u64::from_be_bytes(d[i..i + 8].try_into().unwrap())
}

/// S1: one block, one chain. Returns the symbol count (EOB included).
fn decode_scalar(d: &[u8], h: &Hdr, t: &[u16], off: &[u32; 6], out: &mut [u16]) -> usize {
    let mut bytep = (h.data_bit >> 3) as usize;
    let mut buf = 0u64;
    let mut live = 0u32;
    let refill = |buf: &mut u64, live: &mut u32, bytep: &mut usize| {
        *buf |= be64(d, *bytep) >> *live;
        let k = (63 - *live) >> 3;
        *bytep += k as usize;
        *live += k * 8;
    };
    refill(&mut buf, &mut live, &mut bytep);
    let s0 = (h.data_bit & 7) as u32;
    buf <<= s0;
    live -= s0;
    let mut n = 0usize;
    let mut g = 0usize;
    let mut tb = off[h.sel[0] as usize] as usize;
    let mut gleft = GROUP;
    loop {
        if live < 20 {
            refill(&mut buf, &mut live, &mut bytep);
        }
        let p = (buf >> (64 - B)) as usize;
        let mut e = t[tb + p] as u32;
        if e & 0x8000 != 0 {
            let w = (e >> 11) & 15;
            let q = ((buf << B) >> (64 - w)) as usize;
            e = t[tb + ROOT + (e & 2047) as usize + q] as u32;
        }
        let l = (e >> 9) & 31;
        let s = (e & 511) as u16;
        buf <<= l;
        live -= l;
        out[n] = s;
        n += 1;
        if s == h.eob {
            return n;
        }
        gleft -= 1;
        if gleft == 0 {
            g += 1;
            tb = off[h.sel[g] as usize] as usize;
            gleft = GROUP;
        }
    }
}

struct Lane {
    block: usize,
    g: usize,
    pos: usize,
    eob_at: Option<usize>,
    off: [u32; 6],
}

/// V8: 8 blocks at once, lanes rolling to the next block at 8-step chunk boundaries.
/// `EMU` replaces both gathers with scalar loads.
#[target_feature(enable = "avx2,bmi2")]
unsafe fn decode_lanes<const EMU: bool>(
    d: &[u8],
    starts: &[u64],
    outs: &mut [Vec<u16>],
    lens_out: &mut [usize],
    t: &mut [u16],
) {
    let nb = starts.len();
    let mut hdrs: Vec<Option<Hdr>> = (0..8).map(|_| None).collect();
    let mut lanes: Vec<Option<Lane>> = (0..8).map(|_| None).collect();
    let mut next = 0usize;
    let mut sink = [0u16; 64];
    // spilled vector state
    let mut buf_lo = [0u64; 4];
    let mut buf_hi = [0u64; 4];
    let mut live = [0u32; 8];
    let mut bytep = [0u32; 8];
    let mut tbase = [0u32; 8];
    let mut gleft = [u32::MAX; 8];
    let mut eobv = [u32::MAX; 8];
    let lo32 = _mm256_set1_epi64x(0xffff_ffff);
    let bsw = _mm256_setr_epi8(
        7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13,
        12, 11, 10, 9, 8,
    );
    let evod = _mm256_setr_epi32(0, 2, 4, 6, 1, 3, 5, 7);
    let tp = t.as_ptr();
    let dp = d.as_ptr();
    loop {
        // chunk boundary: retire finished lanes, admit new blocks
        let mut active = 0;
        for j in 0..8 {
            let retire = match &lanes[j] {
                Some(l) => l.eob_at.is_some(),
                None => true,
            };
            if retire {
                if let Some(l) = lanes[j].take() {
                    lens_out[l.block] = l.pos + l.eob_at.unwrap() + 1;
                }
                if next < nb {
                    let h = parse(d, starts[next]);
                    let slot = &mut t[j * REGION..(j + 1) * REGION];
                    let off = build(&h, slot);
                    // scalar lane init
                    let bit = h.data_bit;
                    let mut bp = (bit >> 3) as usize;
                    let mut bf = be64(d, bp);
                    bp += 7;
                    let s0 = (bit & 7) as u32;
                    bf <<= s0;
                    let lv = 56 - s0;
                    if j & 1 == 0 {
                        buf_lo[j >> 1] = bf
                    } else {
                        buf_hi[j >> 1] = bf
                    }
                    live[j] = lv;
                    bytep[j] = bp as u32;
                    tbase[j] = (j * REGION) as u32 + off[h.sel[0] as usize];
                    gleft[j] = GROUP;
                    eobv[j] = h.eob as u32;
                    lanes[j] = Some(Lane { block: next, g: 0, pos: 0, eob_at: None, off });
                    hdrs[j] = Some(h);
                    next += 1;
                } else {
                    // idle: decode garbage from a safe place
                    if j & 1 == 0 {
                        buf_lo[j >> 1] = 0
                    } else {
                        buf_hi[j >> 1] = 0
                    }
                    live[j] = 56;
                    bytep[j] = 0;
                    tbase[j] = (j * REGION) as u32;
                    gleft[j] = u32::MAX;
                    eobv[j] = u32::MAX;
                }
            }
            if lanes[j].is_some() {
                active += 1;
            }
        }
        if active == 0 {
            break;
        }
        let mut vbl = _mm256_loadu_si256(buf_lo.as_ptr() as *const __m256i);
        let mut vbh = _mm256_loadu_si256(buf_hi.as_ptr() as *const __m256i);
        let mut vlive = _mm256_loadu_si256(live.as_ptr() as *const __m256i);
        let mut vbyte = _mm256_loadu_si256(bytep.as_ptr() as *const __m256i);
        let mut vtb = _mm256_loadu_si256(tbase.as_ptr() as *const __m256i);
        let mut vgl = _mm256_loadu_si256(gleft.as_ptr() as *const __m256i);
        let veob = _mm256_loadu_si256(eobv.as_ptr() as *const __m256i);
        let mut rows = [_mm_setzero_si128(); 8];
        let mut newly = 0u32; // lanes that met EOB in this chunk
        for step in 0..8 {
            // refill
            let low = _mm256_cmpgt_epi32(_mm256_set1_epi32(20), vlive);
            if _mm256_movemask_ps(_mm256_castsi256_ps(low)) != 0 {
                let (wl, wh) = if EMU {
                    let mut bp = [0u32; 8];
                    _mm256_storeu_si256(bp.as_mut_ptr() as *mut __m256i, vbyte);
                    let w: [u64; 8] = std::array::from_fn(|j| {
                        u64::from_be((dp.add(bp[j] as usize) as *const u64).read_unaligned())
                    });
                    (
                        _mm256_setr_epi64x(w[0] as i64, w[2] as i64, w[4] as i64, w[6] as i64),
                        _mm256_setr_epi64x(w[1] as i64, w[3] as i64, w[5] as i64, w[7] as i64),
                    )
                } else {
                    let pe = _mm256_permutevar8x32_epi32(vbyte, evod);
                    let il = _mm256_castsi256_si128(pe);
                    let ih = _mm256_extracti128_si256::<1>(pe);
                    (
                        _mm256_shuffle_epi8(_mm256_i32gather_epi64::<1>(dp as *const i64, il), bsw),
                        _mm256_shuffle_epi8(_mm256_i32gather_epi64::<1>(dp as *const i64, ih), bsw),
                    )
                };
                vbl = _mm256_or_si256(vbl, _mm256_srlv_epi64(wl, _mm256_and_si256(vlive, lo32)));
                vbh = _mm256_or_si256(vbh, _mm256_srlv_epi64(wh, _mm256_srli_epi64::<32>(vlive)));
                let k = _mm256_srli_epi32::<3>(_mm256_sub_epi32(_mm256_set1_epi32(63), vlive));
                vbyte = _mm256_add_epi32(vbyte, k);
                vlive = _mm256_add_epi32(vlive, _mm256_slli_epi32::<3>(k));
            }
            // peek and look up
            let p = _mm256_or_si256(
                _mm256_srli_epi64::<{ 64 - B as i32 }>(vbl),
                _mm256_slli_epi64::<32>(_mm256_srli_epi64::<{ 64 - B as i32 }>(vbh)),
            );
            let idx = _mm256_add_epi32(p, vtb);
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
                let ql = _mm256_srlv_epi64(_mm256_slli_epi64::<{ B as i32 }>(vbl), _mm256_and_si256(sh, lo32));
                let qh = _mm256_srlv_epi64(_mm256_slli_epi64::<{ B as i32 }>(vbh), _mm256_srli_epi64::<32>(sh));
                let q = _mm256_or_si256(ql, _mm256_slli_epi64::<32>(qh));
                let idx2 = _mm256_add_epi32(
                    _mm256_add_epi32(vtb, _mm256_set1_epi32(ROOT as i32)),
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
                    e = _mm256_and_si256(
                        _mm256_mask_i32gather_epi32::<2>(e, tp as *const i32, idx2, longm),
                        m16,
                    );
                }
            }
            let len = _mm256_and_si256(_mm256_srli_epi32::<9>(e), _mm256_set1_epi32(31));
            let sym = _mm256_and_si256(e, _mm256_set1_epi32(511));
            vbl = _mm256_sllv_epi64(vbl, _mm256_and_si256(len, lo32));
            vbh = _mm256_sllv_epi64(vbh, _mm256_srli_epi64::<32>(len));
            vlive = _mm256_sub_epi32(vlive, len);
            let pk = _mm256_packus_epi32(sym, sym);
            rows[step] = _mm256_castsi256_si128(_mm256_permute4x64_epi64::<0b00_00_10_00>(pk));
            let eq = _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpeq_epi32(sym, veob))) as u32;
            let fresh = eq & !newly;
            if fresh != 0 {
                let mut m = fresh;
                while m != 0 {
                    let j = m.trailing_zeros() as usize;
                    if let Some(l) = lanes[j].as_mut() {
                        if l.eob_at.is_none() {
                            l.eob_at = Some(step);
                        }
                    }
                    m &= m - 1;
                }
                newly |= fresh;
            }
            vgl = _mm256_sub_epi32(vgl, _mm256_set1_epi32(1));
            let gz = _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpeq_epi32(vgl, _mm256_setzero_si256()))) as u32;
            if gz != 0 {
                _mm256_storeu_si256(tbase.as_mut_ptr() as *mut __m256i, vtb);
                _mm256_storeu_si256(gleft.as_mut_ptr() as *mut __m256i, vgl);
                let mut m = gz;
                while m != 0 {
                    let j = m.trailing_zeros() as usize;
                    m &= m - 1;
                    gleft[j] = GROUP;
                    if let (Some(l), Some(h)) = (lanes[j].as_mut(), hdrs[j].as_ref()) {
                        if l.eob_at.is_none() && l.g + 1 < h.sel.len() {
                            l.g += 1;
                            tbase[j] = (j * REGION) as u32 + l.off[h.sel[l.g] as usize];
                        }
                    }
                }
                vtb = _mm256_loadu_si256(tbase.as_ptr() as *const __m256i);
                vgl = _mm256_loadu_si256(gleft.as_ptr() as *const __m256i);
            }
        }
        // transpose 8 steps x 8 lanes of u16 and write each lane's 8 symbols
        let a0 = _mm_unpacklo_epi16(rows[0], rows[1]);
        let a1 = _mm_unpackhi_epi16(rows[0], rows[1]);
        let a2 = _mm_unpacklo_epi16(rows[2], rows[3]);
        let a3 = _mm_unpackhi_epi16(rows[2], rows[3]);
        let a4 = _mm_unpacklo_epi16(rows[4], rows[5]);
        let a5 = _mm_unpackhi_epi16(rows[4], rows[5]);
        let a6 = _mm_unpacklo_epi16(rows[6], rows[7]);
        let a7 = _mm_unpackhi_epi16(rows[6], rows[7]);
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
            match lanes[j].as_mut() {
                Some(l) => {
                    let o = &mut outs[l.block];
                    _mm_storeu_si128(o.as_mut_ptr().add(l.pos) as *mut __m128i, cols[j]);
                    if l.eob_at.is_none() {
                        l.pos += 8;
                    }
                }
                None => _mm_storeu_si128(sink.as_mut_ptr() as *mut __m128i, cols[j]),
            }
        }
        _mm256_storeu_si256(buf_lo.as_mut_ptr() as *mut __m256i, vbl);
        _mm256_storeu_si256(buf_hi.as_mut_ptr() as *mut __m256i, vbh);
        _mm256_storeu_si256(live.as_mut_ptr() as *mut __m256i, vlive);
        _mm256_storeu_si256(bytep.as_mut_ptr() as *mut __m256i, vbyte);
        _mm256_storeu_si256(tbase.as_mut_ptr() as *mut __m256i, vtb);
        _mm256_storeu_si256(gleft.as_mut_ptr() as *mut __m256i, vgl);
        black_box(&sink);
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = &args[1];
    let reps: usize = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(11);
    let raw = std::fs::read(path).unwrap();
    let mut d = raw.clone();
    d.extend_from_slice(&[0u8; PAD]);

    // oracle: shipped Scanner
    let mut starts = Vec::new();
    let mut want: Vec<Vec<u16>> = Vec::new();
    {
        let mut sc = Scanner::new(SliceSource(&raw));
        loop {
            match sc.next(Vec::new()).unwrap() {
                Event::Block { bit, symbols, .. } => {
                    starts.push(bit);
                    want.push(symbols.syms);
                }
                Event::Done => break,
            }
        }
    }
    let nb = starts.len();
    let nsym: usize = want.iter().map(|w| w.len()).sum();
    let hdrs: Vec<Hdr> = starts.iter().map(|&b| parse(&d, b)).collect();
    let mut long_syms = 0usize;
    let mut used_tables = 0usize;
    for (h, w) in hdrs.iter().zip(&want) {
        let mut seen = [false; 6];
        for (i, &s) in w.iter().enumerate() {
            let g = h.sel[i / 50] as usize;
            seen[g] = true;
            if h.lens[g][s as usize] as u32 > B {
                long_syms += 1;
            }
        }
        used_tables += seen.iter().filter(|&&x| x).count();
    }
    let cap: Vec<usize> = hdrs.iter().map(|h| h.sel.len() * 50 + 16).collect();
    println!(
        "input {} B, {} blocks, {} symbols, {:.3}% codes longer than B={} bits, {:.2} used tables/block",
        raw.len(),
        nb,
        nsym,
        100.0 * long_syms as f64 / nsym as f64,
        B,
        used_tables as f64 / nb as f64
    );

    let mut t = vec![0u16; 24 * REGION + PAD];
    let mut t3 = vec![0u32; 24 * chains3::REGION3 + PAD];
    let mut outs: Vec<Vec<u16>> = cap.iter().map(|&c| vec![0u16; c]).collect();
    let mut lens_out = vec![0usize; nb];

    if std::env::var("CENSUS").is_ok() {
        // greedy multi-symbol packing census: symbols per root lookup (window B bits)
        for &(kmax, bb) in &[(1usize, 10u32), (2, 10), (3, 10), (3, 11), (3, 12), (4, 12)] {
            let mut lookups = 0usize;
            for (h, w) in hdrs.iter().zip(&want) {
                let mut i = 0;
                while i < w.len() {
                    let g = i / 50;
                    let tl = &h.lens[h.sel[g] as usize];
                    let mut k = 1;
                    let mut bits = tl[w[i] as usize] as u32;
                    if w[i] < 256 && bits <= bb {
                        while k < kmax && i + k < w.len() && (i + k) / 50 == g && w[i + k] < 256 {
                            let l = tl[w[i + k] as usize] as u32;
                            if bits + l > bb { break; }
                            bits += l;
                            k += 1;
                        }
                    }
                    lookups += 1;
                    i += k;
                }
            }
            println!("census K<={kmax} B={bb}: {lookups} lookups, {:.3} symbols/lookup", nsym as f64 / lookups as f64);
        }
        return;
    }
    if let Ok(v) = std::env::var("ONLY") {
        let c: usize = v.parse().unwrap();
        for _ in 0..reps {
            unsafe {
                match c {
                    1 => chains::decode_chains::<true, 1>(&d, &starts, &mut outs, &mut lens_out, &mut t),
                    2 => chains::decode_chains::<true, 2>(&d, &starts, &mut outs, &mut lens_out, &mut t),
                    3 => chains::decode_chains::<true, 3>(&d, &starts, &mut outs, &mut lens_out, &mut t),
                    12 => chains2::decode_chains2::<true, 1>(&d, &starts, &mut outs, &mut lens_out, &mut t),
                    22 => chains2::decode_chains2::<true, 2>(&d, &starts, &mut outs, &mut lens_out, &mut t),
                    32 => chains2::decode_chains2::<true, 3>(&d, &starts, &mut outs, &mut lens_out, &mut t),
                    42 => chains3::decode_chains3::<true, 2>(&d, &starts, &mut outs, &mut lens_out, &mut t3),
                    _ => chains3::decode_chains3::<true, 3>(&d, &starts, &mut outs, &mut lens_out, &mut t3),
                }
            }
        }
        return;
    }
    // exactness, once per arm
    let check = |name: &str, outs: &[Vec<u16>], lens: &[usize]| {
        let mut bad = 0;
        for b in 0..nb {
            if lens[b] != want[b].len() || outs[b][..lens[b]] != want[b][..] {
                bad += 1;
            }
        }
        println!("exact {name}: {}/{} blocks", nb - bad, nb);
        assert_eq!(bad, 0, "{name} mismatched");
    };
    for b in 0..nb {
        let off = build(&hdrs[b], &mut t[..REGION]);
        lens_out[b] = decode_scalar(&d, &hdrs[b], &t[..REGION], &off, &mut outs[b]);
    }
    check("S1", &outs, &lens_out);
    for o in outs.iter_mut() {
        o.fill(0);
    }
    unsafe { decode_lanes::<false>(&d, &starts, &mut outs, &mut lens_out, &mut t) };
    check("V8g", &outs, &lens_out);
    for o in outs.iter_mut() {
        o.fill(0);
    }
    unsafe { decode_lanes::<true>(&d, &starts, &mut outs, &mut lens_out, &mut t) };
    check("V8e", &outs, &lens_out);
    macro_rules! run_check {
        ($name:expr, $emu:expr, $c:expr) => {{
            for o in outs.iter_mut() { o.fill(0); }
            unsafe { chains::decode_chains::<$emu, $c>(&d, &starts, &mut outs, &mut lens_out, &mut t) };
            check($name, &outs, &lens_out);
        }};
    }
    run_check!("C1g", false, 1);
    run_check!("C1e", true, 1);
    run_check!("C2g", false, 2);
    run_check!("C2e", true, 2);
    run_check!("C3g", false, 3);
    run_check!("C3e", true, 3);
    macro_rules! run_check2 {
        ($name:expr, $emu:expr, $c:expr) => {{
            for o in outs.iter_mut() { o.fill(0); }
            unsafe { chains2::decode_chains2::<$emu, $c>(&d, &starts, &mut outs, &mut lens_out, &mut t) };
            check($name, &outs, &lens_out);
        }};
    }
    run_check2!("R1g", false, 1);
    run_check2!("R1e", true, 1);
    run_check2!("R2g", false, 2);
    run_check2!("R2e", true, 2);
    run_check2!("R3g", false, 3);
    run_check2!("R3e", true, 3);
    macro_rules! run_check3 {
        ($name:expr, $emu:expr, $c:expr) => {{
            for o in outs.iter_mut() { o.fill(0); }
            unsafe { chains3::decode_chains3::<$emu, $c>(&d, &starts, &mut outs, &mut lens_out, &mut t3) };
            check($name, &outs, &lens_out);
        }};
    }
    run_check3!("K1g", false, 1);
    run_check3!("K1e", true, 1);
    run_check3!("K2g", false, 2);
    run_check3!("K2e", true, 2);
    run_check3!("K3g", false, 3);
    run_check3!("K3e", true, 3);

    // timing, interleaved
    let names = ["P", "S1paid", "S1dec", "build", "V8g", "V8e", "C1g", "C1e", "C2g", "C2e", "C3g", "C3e", "R1g", "R1e", "R2g", "R2e", "R3g", "R3e", "K1g", "K1e", "K2g", "K2e", "K3g", "K3e", "build3"];
    let mut ms: Vec<Vec<f64>> = vec![Vec::new(); names.len()];
    for _ in 0..reps {
        for (a, row) in ms.iter_mut().enumerate() {
            let t0 = Instant::now();
            match a {
                0 => {
                    let mut sc = Scanner::new(SliceSource(&raw));
                    let mut spare = Vec::new();
                    loop {
                        match sc.next(spare).unwrap() {
                            Event::Block { symbols, .. } => spare = black_box(symbols).syms,
                            Event::Done => break,
                        }
                    }
                }
                1 => {
                    for b in 0..nb {
                        let h = parse(&d, starts[b]);
                        let off = build(&h, &mut t[..REGION]);
                        lens_out[b] = decode_scalar(&d, &h, &t[..REGION], &off, &mut outs[b]);
                    }
                }
                2 => {
                    // decode-only: tables prebuilt per block outside the clock is not possible in
                    // one slot, so subtract the build arm instead (reported below); here: paid
                    for b in 0..nb {
                        let off = build(&hdrs[b], &mut t[..REGION]);
                        lens_out[b] = decode_scalar(&d, &hdrs[b], &t[..REGION], &off, &mut outs[b]);
                    }
                }
                3 => {
                    for b in 0..nb {
                        let h = parse(&d, starts[b]);
                        black_box(build(&h, &mut t[..REGION]));
                    }
                }
                4 => unsafe { decode_lanes::<false>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                5 => unsafe { decode_lanes::<true>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                6 => unsafe { chains::decode_chains::<false, 1>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                7 => unsafe { chains::decode_chains::<true, 1>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                8 => unsafe { chains::decode_chains::<false, 2>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                9 => unsafe { chains::decode_chains::<true, 2>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                10 => unsafe { chains::decode_chains::<false, 3>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                11 => unsafe { chains::decode_chains::<true, 3>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                12 => unsafe { chains2::decode_chains2::<false, 1>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                13 => unsafe { chains2::decode_chains2::<true, 1>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                14 => unsafe { chains2::decode_chains2::<false, 2>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                15 => unsafe { chains2::decode_chains2::<true, 2>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                16 => unsafe { chains2::decode_chains2::<false, 3>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                17 => unsafe { chains2::decode_chains2::<true, 3>(&d, &starts, &mut outs, &mut lens_out, &mut t) },
                18 => unsafe { chains3::decode_chains3::<false, 1>(&d, &starts, &mut outs, &mut lens_out, &mut t3) },
                19 => unsafe { chains3::decode_chains3::<true, 1>(&d, &starts, &mut outs, &mut lens_out, &mut t3) },
                20 => unsafe { chains3::decode_chains3::<false, 2>(&d, &starts, &mut outs, &mut lens_out, &mut t3) },
                21 => unsafe { chains3::decode_chains3::<true, 2>(&d, &starts, &mut outs, &mut lens_out, &mut t3) },
                22 => unsafe { chains3::decode_chains3::<false, 3>(&d, &starts, &mut outs, &mut lens_out, &mut t3) },
                23 => unsafe { chains3::decode_chains3::<true, 3>(&d, &starts, &mut outs, &mut lens_out, &mut t3) },
                _ => {
                    for b in 0..nb {
                        let h = parse(&d, starts[b]);
                        black_box(chains3::build3(&h, &mut t3[..chains3::REGION3]));
                    }
                }
            }
            row.push(t0.elapsed().as_secs_f64() * 1e3);
            black_box(&outs);
        }
    }
    let p = median(&mut ms[0].clone());
    let build_ms = median(&mut ms[3].clone());
    println!("arm\tmedian_ms\tmin_ms\tmax_ms\tns_per_sym\tvs_P\tdecode_only_ms(paid-build)");
    for (a, row) in ms.iter().enumerate() {
        let mut r = row.clone();
        let med = median(&mut r);
        let mn = r[0];
        let mx = r[r.len() - 1];
        let b3 = median(&mut ms[ms.len() - 1].clone());
        let dec = if a >= 18 && a <= 23 { format!("{:.3}", med - b3) } else if a == 1 || (a >= 4 && a < 18) { format!("{:.3}", med - build_ms) } else { "-".into() };
        println!(
            "{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{}",
            names[a],
            med,
            mn,
            mx,
            med * 1e6 / nsym as f64,
            med / p,
            dec
        );
    }
    println!("raw_ms\t{}", names.iter().zip(&ms).map(|(n, r)| format!("{n}={:?}", r.iter().map(|x| (x * 1000.0).round() / 1000.0).collect::<Vec<_>>())).collect::<Vec<_>>().join("\t"));
}
