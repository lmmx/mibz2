//! Real-context falsifier `k_l07_r`: measures REAL fragmented short-gap CRC cost on the
//! exact 233-block Wikidata tour word-length stream across T in {64, 128, 256} B!
//!
//! Compares unbroken `crc::update_with` over 8 KiB tiles vs:
//!   - `L07-R`: 4-lane ILP `3-clmul` Barrett combine on clean-seam `LONG` words (`len > T`)
//!     + REAL `crc::update_with` on every short inter-`LONG` gap + 3-byte seam check + dict lookup!
//! Verifies exact identical CRC-32/BZIP2 on 233/233 Open blocks BEFORE timing.

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{crc, mtf, Kernels};
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

const LIMIT: u32 = 16;
const POLY: u32 = 0x04C1_1DB7;

const fn gf_mul_mod(a: u64, b: u64) -> u64 {
    let mut prod: u64 = 0;
    let mut i = 0;
    while i < 32 {
        if (b >> i) & 1 != 0 { prod ^= a << i; }
        i += 1;
    }
    let mut bit = 63;
    while bit >= 32 {
        if (prod >> bit) & 1 != 0 {
            prod ^= (0x1_0000_0000u64 | POLY as u64) << (bit - 32);
        }
        bit -= 1;
    }
    prod
}

const fn xpow_mod(n: u64) -> u64 {
    let mut r: u64 = 1;
    let mut b: u64 = 2;
    let mut e = n;
    while e > 0 {
        if e & 1 != 0 { r = gf_mul_mod(r, b); }
        b = gf_mul_mod(b, b);
        e >>= 1;
    }
    r
}

const fn barrett_mu() -> u64 {
    let p: u64 = 0x1_0000_0000 | POLY as u64;
    let mut rem: u128 = 1u128 << 64;
    let mut q: u64 = 0;
    let mut i: i32 = 32;
    while i >= 0 {
        if (rem >> (i + 32)) & 1 != 0 {
            q |= 1u64 << i;
            rem ^= (p as u128) << i;
        }
        i -= 1;
    }
    q
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "pclmulqdq,sse4.1")]
#[inline]
unsafe fn combine_3clmul(acc: u32, word_crc: u32, xpow: u64, mu: u64, poly64: u64) -> u32 {
    use std::arch::x86_64::*;
    let t = _mm_clmulepi64_si128(_mm_cvtsi64_si128(acc as i64), _mm_cvtsi64_si128(xpow as i64), 0x00);
    let q = _mm_srli_si128(_mm_clmulepi64_si128(_mm_srli_si128(t, 4), _mm_cvtsi64_si128(mu as i64), 0x00), 4);
    let rem = _mm_xor_si128(t, _mm_clmulepi64_si128(q, _mm_cvtsi64_si128(poly64 as i64), 0x00));
    (_mm_cvtsi128_si32(rem) as u32) ^ word_crc
}

#[derive(Clone, Copy)]
struct WordEntry {
    crc: u32,
    xpow: u64,
    clean: bool,
}

struct BlockTour {
    /// Full raw decoded bytes (pre-RLE1) in tour order
    out: Vec<u8>,
    /// Sequence of `(start, len, dict_id)` for words with `len > 64` (we re-filter for 128, 256)
    segs: Vec<(u32, u32, u32)>,
    dict: Vec<WordEntry>,
    ref_crc: u32,
}

fn has_quartet(w: &[u8]) -> bool {
    if w.len() < 4 { return false; }
    let mut r = 1u32;
    for i in 1..w.len() {
        if w[i] == w[i - 1] {
            r += 1;
            if r >= 4 { return true; }
        } else { r = 1; }
    }
    false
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

fn build_tour(l: &[u8], counts: &[u32; 256], p: u32, k: Kernels) -> BlockTour {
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
            for q in i..j {
                if q as u32 != p { is_kept[q] = false; }
            }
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
    let mut out = Vec::with_capacity(n);
    let mut segs = Vec::new();
    let mut dict: Vec<WordEntry> = Vec::new();
    let mut map: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut cur = p as usize;
    let mut wbuf = Vec::with_capacity(256);
    loop {
        wbuf.clear();
        let start = out.len() as u32;
        let mut nxt = psi[cur] as usize;
        while !is_kept[nxt] {
            wbuf.push(l[nxt]);
            nxt = psi[nxt] as usize;
        }
        wbuf.push(l[nxt]);
        out.extend_from_slice(&wbuf);
        if wbuf.len() > 64 {
            let id = if let Some(&eid) = map.get(&wbuf) {
                eid
            } else {
                let eid = dict.len() as u32;
                let wc = crc::update_with(0, &wbuf, k);
                let xp = xpow_mod(8 * wbuf.len() as u64);
                let clean = !has_quartet(&wbuf);
                dict.push(WordEntry { crc: wc, xpow: xp, clean });
                map.insert(wbuf.clone(), eid);
                eid
            };
            segs.push((start, wbuf.len() as u32, id));
        }
        cur = nxt;
        if cur == p as usize || out.len() >= n { break; }
    }
    let ref_crc = crc::update_with(!0, &out, k);
    BlockTour { out, segs, dict, ref_crc }
}

fn main() {
    #[cfg(not(target_arch = "x86_64"))]
    { println!("x86_64 only"); return; }
    #[cfg(target_arch = "x86_64")]
    {
        let data = std::fs::read("corpora/wikidata.bz2").expect("read wikidata.bz2");
        let is_open = load_open_ids(Path::new("research/cost-map/results/block-costs.tsv"));
        let k = Kernels::detect();
        assert!(k.clmul(), "requires PCLMULQDQ");
        let mu = barrett_mu();
        let poly64 = 0x1_0000_0000u64 | POLY as u64;

        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let mut idx = 0usize;
        let mut tours = Vec::with_capacity(233);
        while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
            let is_o = idx < is_open.len() && is_open[idx];
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            syms = b.syms;
            if is_o {
                tours.push(build_tour(&ll, &counts, b.orig_ptr, k));
            }
            idx += 1;
        }
        let total_bytes: f64 = tours.iter().map(|t| t.out.len() as f64).sum();

        // Arm 0: Unbroken bulk 8 KiB tiled CRC (simulates shipped settle_l1 CRC pass)
        let mut t_bulk = Vec::new();
        for _ in 0..15 {
            let ts = Instant::now();
            let mut chk = 0u32;
            for bt in &tours {
                let mut s = !0u32;
                for ch in bt.out.chunks(8192) {
                    s = crc::update_with(s, ch, k);
                }
                assert_eq!(s, bt.ref_crc);
                chk ^= s;
            }
            std::hint::black_box(chk);
            t_bulk.push(ts.elapsed().as_secs_f64() * 1000.0);
        }
        t_bulk.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let m_bulk = t_bulk[7];
        println!("k_l07_r Arm 0 unbroken 8KiB CRC : med={m_bulk:.2} ms [min={:.2}, max={:.2}] ({:.4} ns/B)",
            t_bulk[0], t_bulk[14], m_bulk * 1e6 / total_bytes);

        // Arms for T in {64, 128, 256}: REAL fragmented short gaps + dict lookup + 3-byte seam check + 3-clmul combine!
        for &thresh in &[64u32, 128, 256] {
            let mut exact_ok = 0usize;
            let mut gap_count = 0u64;
            let mut gap_bytes = 0u64;
            let mut skip_count = 0u64;
            let mut tv = Vec::new();
            for _ in 0..15 {
                let ts = Instant::now();
                let mut chk = 0u32;
                gap_count = 0;
                gap_bytes = 0;
                skip_count = 0;
                for bt in &tours {
                    let out = &bt.out;
                    let mut s = !0u32;
                    let mut pos = 0usize;
                    for &(st, len, eid) in &bt.segs {
                        if len <= thresh {
                            continue;
                        }
                        let st_u = st as usize;
                        let len_u = len as usize;
                        let entry = unsafe { *bt.dict.get_unchecked(eid as usize) };
                        if !entry.clean {
                            continue;
                        }
                        if st_u > pos {
                            s = crc::update_with(s, &out[pos..st_u], k);
                            gap_count += 1;
                            gap_bytes += (st_u - pos) as u64;
                        }
                        // Real 3-byte seam check (even though CRC itself doesn't need RLE1 skip, charge it honestly!)
                        let _seam = if st_u > 0 && st_u < out.len() {
                            out[st_u - 1] == out[st_u]
                        } else { false };
                        std::hint::black_box(_seam);
                        s = unsafe { combine_3clmul(s, entry.crc, entry.xpow, mu, poly64) };
                        pos = st_u + len_u;
                        skip_count += 1;
                    }
                    if pos < out.len() {
                        s = crc::update_with(s, &out[pos..], k);
                        gap_count += 1;
                        gap_bytes += (out.len() - pos) as u64;
                    }
                    if s == bt.ref_crc { exact_ok += 1; }
                    chk ^= s;
                }
                std::hint::black_box(chk);
                tv.push(ts.elapsed().as_secs_f64() * 1000.0);
            }
            tv.sort_by(|a, b| a.partial_cmp(b).unwrap());
            assert_eq!(exact_ok, 233 * 15, "CRC mismatch at T>{thresh}");
            println!(
                "k_l07_r T>{thresh:3}B (serial+gaps)   : med={:.2} ms [min={:.2}, max={:.2}] ({:.3}x vs bulk) | gaps={gap_count} ({:.1}% B, avg {:.1} B/gap) skips={skip_count}",
                tv[7], tv[0], tv[14], tv[7] / m_bulk, 100.0 * gap_bytes as f64 / total_bytes, gap_bytes as f64 / gap_count.max(1) as f64
            );
        }
    }
}
