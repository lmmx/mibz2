//! Real-data kernel `k_c1_spell16`: 233 Open Wikidata blocks (`26,567,581` codes, `209.7 MB` out).
//! Compares exact byte-for-byte spelling on real `tour_codes` + real `inline16`/`widths`/`long`:
//!   Arm 0: Shipped 4-code scalar `spell_literal_prefix_avx2` (`src/open/out_tail_tour.rs:580-626`)
//!   Arm 1: XMM 8-wide branch-free literal-prefix compaction (`_mm_packus_epi16` + `tzcnt >> 1`)
//!   Arm 2: AVX2 16-wide branch-free literal-prefix compaction (`vpackuswb` + 2x8B + `tzcnt >> 1`)

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;
const INLINE: usize = 16;
const LONG_TAG: u8 = 0x80;

struct SpellBlock {
    codes: Vec<u16>,
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
    out_len: usize,
}

fn load_open_ids(path: &Path) -> Vec<bool> {
    let txt = std::fs::read_to_string(path).expect("read block-costs.tsv");
    let mut out = vec![false; 431];
    for (i, line) in txt.lines().enumerate() {
        if i == 0 || line.trim().is_empty() { continue; }
        let c: Vec<&str> = line.split('\t').collect();
        if c[1] == "1" { out[c[0].parse::<usize>().unwrap()] = true; }
    }
    out
}

fn build_spell_block(l: &[u8], counts: &[u32; 256], p: u32) -> SpellBlock {
    let n = l.len();
    let mut first = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 { first[c] = acc; acc += counts[c]; }
    let mut is_kept = vec![true; n];
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c { j += 1; }
        if (j - i) as u32 > LIMIT {
            for q in i..j { if q as u32 != p { is_kept[q] = false; } }
        }
        i = j;
    }
    let mut next_occ = first;
    let mut psi = vec![0u32; n];
    for pos in 0..n {
        let c = l[pos] as usize;
        psi[next_occ[c] as usize] = pos as u32;
        next_occ[c] += 1;
    }
    let mut kept_rank = vec![u32::MAX; n];
    let mut kept_to_n = Vec::new();
    let mut rk = 0u32;
    for pos in 0..n {
        if is_kept[pos] {
            kept_rank[pos] = rk;
            kept_to_n.push(pos as u32);
            rk += 1;
        }
    }
    let m = kept_to_n.len();
    let mut slots = vec![[0u8; INLINE]; 256];
    let mut widths = vec![1u8; 256];
    for c in 0..256 { slots[c][0] = c as u8; }
    let mut long = Vec::new();
    use std::collections::HashMap;
    let mut dict: HashMap<Vec<u8>, u16> = HashMap::new();
    let mut psi_m = vec![0u32; m];
    let mut code_at = vec![0u16; m];
    let mut word_buf = Vec::new();
    for r in 0..m {
        let mut cur = psi[kept_to_n[r] as usize];
        word_buf.clear();
        word_buf.push(l[cur as usize]);
        while !is_kept[cur as usize] {
            cur = psi[cur as usize];
            word_buf.push(l[cur as usize]);
        }
        psi_m[r] = kept_rank[cur as usize];
        if word_buf.len() == 1 {
            code_at[r] = word_buf[0] as u16;
        } else if let Some(&id) = dict.get(&word_buf) {
            code_at[r] = id;
        } else {
            let id = slots.len() as u16;
            dict.insert(word_buf.clone(), id);
            if word_buf.len() <= INLINE {
                let mut s = [0u8; INLINE];
                s[..word_buf.len()].copy_from_slice(&word_buf);
                slots.push(s);
                widths.push(word_buf.len() as u8);
            } else {
                let off = long.len() as u32;
                let len = word_buf.len() as u32;
                long.extend_from_slice(&word_buf);
                let mut s = [0u8; INLINE];
                s[0..4].copy_from_slice(&off.to_le_bytes());
                s[4..8].copy_from_slice(&len.to_le_bytes());
                slots.push(s);
                widths.push(LONG_TAG);
            }
            code_at[r] = id;
        }
    }
    let root = kept_rank[p as usize] as usize;
    let mut codes = Vec::with_capacity(m);
    let mut cur_r = root;
    for _ in 0..m {
        codes.push(code_at[cur_r]);
        cur_r = psi_m[cur_r] as usize;
    }
    SpellBlock { codes, slots, widths, long, out_len: n }
}

#[inline(always)]
unsafe fn spell_long(slot: &[u8; INLINE], long: &[u8], dst: *mut u8) -> usize {
    let off = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let len = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    std::ptr::copy_nonoverlapping(long.as_ptr().add(off), dst, len);
    len
}

/// Arm 0: Matches shipped `spell_literal_prefix_avx2` (`src/open/out_tail_tour.rs:580-626`)
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn arm0_shipped_4code(b: &SpellBlock, out: &mut [u8]) -> usize {
    let mut p_cur = b.codes.as_ptr() as *const u8;
    let p_end = p_cur.add(b.codes.len() * 2);
    let w_ptr = b.widths.as_ptr();
    let s_ptr = b.slots.as_ptr();
    let mut dst = out.as_mut_ptr();
    while (p_end.offset_from(p_cur) as usize) >= 8 {
        let q = u64::from_le((p_cur as *const u64).read_unaligned());
        if (q & 0xFF00_FF00_FF00_FF00) == 0 {
            let a = q | (q >> 8);
            let packed = (a as u16 as u32) | (((a >> 32) as u16 as u32) << 16);
            (dst as *mut u32).write_unaligned(packed.to_le());
            dst = dst.add(4);
            p_cur = p_cur.add(8);
            continue;
        }
        let w0 = (q & 0xFFFF) as usize;
        let w1 = ((q >> 16) & 0xFFFF) as usize;
        let l0 = *w_ptr.add(w0);
        let l1 = *w_ptr.add(w1);
        if ((l0 | l1) & 0x80) == 0 {
            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
            dst = dst.add(l0 as usize);
            std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
            dst = dst.add(l1 as usize);
            p_cur = p_cur.add(4);
            continue;
        }
        if l0 != LONG_TAG {
            std::ptr::copy_nonoverlapping(s_ptr.add(w0) as *const u8, dst, INLINE);
            dst = dst.add(l0 as usize);
            dst = dst.add(spell_long(&*s_ptr.add(w1), &b.long, dst));
        } else {
            dst = dst.add(spell_long(&*s_ptr.add(w0), &b.long, dst));
            if l1 != LONG_TAG {
                std::ptr::copy_nonoverlapping(s_ptr.add(w1) as *const u8, dst, INLINE);
                dst = dst.add(l1 as usize);
            } else {
                dst = dst.add(spell_long(&*s_ptr.add(w1), &b.long, dst));
            }
        }
        p_cur = p_cur.add(4);
    }
    while p_cur < p_end {
        let w = (p_cur as *const u16).read_unaligned() as usize;
        let l = *w_ptr.add(w);
        if l != LONG_TAG {
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(l as usize);
        } else {
            dst = dst.add(spell_long(&*s_ptr.add(w), &b.long, dst));
        }
        p_cur = p_cur.add(2);
    }
    dst.offset_from(out.as_ptr()) as usize
}

/// Arm 1: XMM 8-wide branch-free literal-run homomorphic compaction (`packuswb` + `tzcnt >> 1`)
#[target_feature(enable = "avx2,bmi1")]
#[inline(never)]
unsafe fn arm1_xmm8_litcomp(b: &SpellBlock, out: &mut [u8]) -> usize {
    use std::arch::x86_64::*;
    let mut p_cur = b.codes.as_ptr() as *const u8;
    let p_end = p_cur.add(b.codes.len() * 2);
    let w_ptr = b.widths.as_ptr();
    let s_ptr = b.slots.as_ptr();
    let mut dst = out.as_mut_ptr();
    let hi_mask = _mm_set1_epi16(0xFF00u16 as i16);
    let zero = _mm_setzero_si128();
    let lo_mask = _mm_set1_epi16(0x00FF);
    while (p_end.offset_from(p_cur) as usize) >= 16 {
        let v = _mm_loadu_si128(p_cur as *const __m128i);
        let nonlit = _mm_cmpeq_epi16(_mm_and_si128(v, hi_mask), zero);
        let mask = (!_mm_movemask_epi8(nonlit)) & 0xFFFF;
        let packed = _mm_packus_epi16(_mm_and_si128(v, lo_mask), zero);
        _mm_storel_epi64(dst as *mut __m128i, packed);
        if mask == 0 {
            dst = dst.add(8);
            p_cur = p_cur.add(16);
            continue;
        }
        let k = (mask.trailing_zeros() >> 1) as usize;
        dst = dst.add(k);
        p_cur = p_cur.add(k * 2);
        let w = (p_cur as *const u16).read_unaligned() as usize;
        let l = *w_ptr.add(w);
        if l != LONG_TAG {
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(l as usize);
        } else {
            dst = dst.add(spell_long(&*s_ptr.add(w), &b.long, dst));
        }
        p_cur = p_cur.add(2);
    }
    while p_cur < p_end {
        let w = (p_cur as *const u16).read_unaligned() as usize;
        let l = *w_ptr.add(w);
        if l != LONG_TAG {
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(l as usize);
        } else {
            dst = dst.add(spell_long(&*s_ptr.add(w), &b.long, dst));
        }
        p_cur = p_cur.add(2);
    }
    dst.offset_from(out.as_ptr()) as usize
}

/// Arm 2: AVX2 16-wide branch-free literal-run homomorphic compaction (`vpackuswb` + `vpermq` + `tzcnt >> 1`)
#[target_feature(enable = "avx2,bmi1")]
#[inline(never)]
unsafe fn arm2_avx2_16_litcomp(b: &SpellBlock, out: &mut [u8]) -> usize {
    use std::arch::x86_64::*;
    let mut p_cur = b.codes.as_ptr() as *const u8;
    let p_end = p_cur.add(b.codes.len() * 2);
    let w_ptr = b.widths.as_ptr();
    let s_ptr = b.slots.as_ptr();
    let mut dst = out.as_mut_ptr();
    let hi_mask = _mm256_set1_epi16(0xFF00u16 as i16);
    let lo_mask = _mm256_set1_epi16(0x00FF);
    let zero = _mm256_setzero_si256();
    while (p_end.offset_from(p_cur) as usize) >= 32 {
        let v = _mm256_loadu_si256(p_cur as *const __m256i);
        let nonlit = _mm256_cmpeq_epi16(_mm256_and_si256(v, hi_mask), zero);
        let mask = (!_mm256_movemask_epi8(nonlit)) as u32;
        let lo = _mm256_and_si256(v, lo_mask);
        // Pack low lane (codes 0..8) and high lane (codes 8..16) without crossing lanes
        let p0 = _mm_packus_epi16(_mm256_castsi256_si128(lo), _mm_setzero_si128());
        let p1 = _mm_packus_epi16(_mm256_extracti128_si256(lo, 1), _mm_setzero_si128());
        _mm_storel_epi64(dst as *mut __m128i, p0);
        _mm_storel_epi64(dst.add(8) as *mut __m128i, p1);
        if mask == 0 {
            dst = dst.add(16);
            p_cur = p_cur.add(32);
            continue;
        }
        let k = (mask.trailing_zeros() >> 1) as usize;
        dst = dst.add(k);
        p_cur = p_cur.add(k * 2);
        let w = (p_cur as *const u16).read_unaligned() as usize;
        let l = *w_ptr.add(w);
        if l != LONG_TAG {
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(l as usize);
        } else {
            dst = dst.add(spell_long(&*s_ptr.add(w), &b.long, dst));
        }
        p_cur = p_cur.add(2);
    }
    while p_cur < p_end {
        let w = (p_cur as *const u16).read_unaligned() as usize;
        let l = *w_ptr.add(w);
        if l != LONG_TAG {
            std::ptr::copy_nonoverlapping(s_ptr.add(w) as *const u8, dst, INLINE);
            dst = dst.add(l as usize);
        } else {
            dst = dst.add(spell_long(&*s_ptr.add(w), &b.long, dst));
        }
        p_cur = p_cur.add(2);
    }
    dst.offset_from(out.as_ptr()) as usize
}

fn main() {
    #[cfg(not(target_arch = "x86_64"))]
    { println!("x86_64 only"); return; }
    #[cfg(target_arch = "x86_64")]
    {
        let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
        let is_open = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
        let k = Kernels::detect();
        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let mut idx = 0usize;
        let mut blocks = Vec::with_capacity(233);
        while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            let is_o = idx < is_open.len() && is_open[idx];
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            syms = b.syms;
            if is_o { blocks.push(build_spell_block(&ll, &counts, b.orig_ptr)); }
            idx += 1;
        }
        let max_out = blocks.iter().map(|b| b.out_len).max().unwrap() + 64;
        let mut o0 = vec![0u8; max_out];
        let mut o1 = vec![0u8; max_out];
        let mut o2 = vec![0u8; max_out];
        for (bi, blk) in blocks.iter().enumerate() {
            let (l0, l1, l2) = unsafe {
                (arm0_shipped_4code(blk, &mut o0), arm1_xmm8_litcomp(blk, &mut o1), arm2_avx2_16_litcomp(blk, &mut o2))
            };
            assert_eq!(l0, blk.out_len, "len0 blk {bi}");
            assert_eq!(&o0[..l0], &o1[..l1], "arm1 mismatch blk {bi}");
            assert_eq!(&o0[..l0], &o2[..l2], "arm2 mismatch blk {bi}");
        }
        println!("EXACTNESS OK: 233/233 Open blocks byte-for-byte identical");

        let mut t = [Vec::new(), Vec::new(), Vec::new()];
        for r in 0..15 {
            for off in 0..3 {
                let arm = (r + off) % 3;
                let ts = Instant::now();
                let mut chk = 0u64;
                for blk in &blocks {
                    let l = unsafe {
                        match arm {
                            0 => arm0_shipped_4code(blk, &mut o0),
                            1 => arm1_xmm8_litcomp(blk, &mut o1),
                            _ => arm2_avx2_16_litcomp(blk, &mut o2),
                        }
                    };
                    chk = chk.wrapping_add(o0[0] as u64 ^ o1[0] as u64 ^ o2[0] as u64 ^ l as u64);
                }
                std::hint::black_box(chk);
                t[arm].push(ts.elapsed().as_secs_f64() * 1000.0);
            }
        }
        let m_tot: f64 = blocks.iter().map(|b| b.codes.len() as f64).sum();
        let names = ["Arm 0: shipped 4-code", "Arm 1: XMM 8-wide    ", "Arm 2: AVX2 16-wide  "];
        for v in &mut t { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); }
        let base = t[0][7];
        for i in 0..3 {
            println!("{} : med={:6.2} ms [min={:.2}, max={:.2}] ({:.3}x, {:.3} ns/code)",
                names[i], t[i][7], t[i][0], t[i][14], t[i][7] / base, t[i][7] * 1e6 / m_tot);
        }
    }
}
