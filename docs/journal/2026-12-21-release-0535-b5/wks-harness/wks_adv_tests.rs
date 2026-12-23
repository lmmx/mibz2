//! Adversarial guard-page tests (B5 review scratch; not part of the repository).
use super::*;
use crate::open::out_tail_tour::{self, ChunkHit};

extern "C" {
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn mprotect(addr: *mut u8, len: usize, prot: i32) -> i32;
    fn munmap(addr: *mut u8, len: usize) -> i32;
}
const PG: usize = 4096;

/// `len` bytes ending exactly at a PROT_NONE page, preceded by a PROT_NONE page.
struct Guard { base: *mut u8, total: usize, ptr: *mut u8, len: usize }
impl Guard {
    fn new(len: usize) -> Self {
        let body = len.div_ceil(PG).max(1) * PG;
        let total = body + 2 * PG;
        unsafe {
            let base = mmap(std::ptr::null_mut(), total, 3, 0x22, -1, 0);
            assert!(!base.is_null() && base as isize != -1);
            assert_eq!(mprotect(base, PG, 0), 0);
            assert_eq!(mprotect(base.add(PG + body), PG, 0), 0);
            let ptr = base.add(PG + body - len);
            Guard { base, total, ptr, len }
        }
    }
    fn bytes(&mut self) -> &mut [u8] { unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) } }
    fn u32s(&mut self) -> &mut [u32] {
        assert_eq!(self.len % 4, 0);
        assert_eq!(self.ptr as usize % 4, 0);
        unsafe { std::slice::from_raw_parts_mut(self.ptr as *mut u32, self.len / 4) }
    }
    fn slots(&mut self) -> &mut [[u8; INLINE]] {
        assert_eq!(self.len % INLINE, 0);
        unsafe { std::slice::from_raw_parts_mut(self.ptr as *mut [u8; INLINE], self.len / INLINE) }
    }
}
impl Drop for Guard { fn drop(&mut self) { unsafe { munmap(self.base, self.total); } } }

struct Rng(u64);
impl Rng { fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize } }

#[cfg(all(target_arch = "x86_64", not(miri)))]
#[test]
fn adv_wire_band_avx2_guarded_exhaustive() {
    if !crate::Kernels::detect().avx2() { return; }
    #[target_feature(enable = "avx2")]
    unsafe fn call(edges: &mut [u32], cur: &[u8], dst: usize, span: usize, hi: u32) {
        let el = edges.len();
        wire_band_avx2(edges, cur, dst, span, hi, el);
    }
    let mut cases = 0u64;
    for span in 0..=70usize {
        for extra_cur in [0usize, 1, 2, 7, 14, 15, 16, 17, 30, 31, 32, 33, 64] {
            for edges_len in [span, span + 1, span + 7, span + 8, span + 15, span + 16, span + 40] {
                for dst in [0usize, edges_len.saturating_sub(span), (edges_len - span) / 2] {
                    if dst + span > edges_len { continue; }
                    let mut g_cur = Guard::new(2 * span + extra_cur);
                    let cur = g_cur.bytes();
                    for (i, b) in cur.iter_mut().enumerate() { *b = (i * 37 + span) as u8; }
                    let mut g_e = Guard::new(edges_len * 4);
                    let edges = g_e.u32s();
                    edges.fill(0xDEAD_BEEF);
                    let hi = 0x0123_0000u32;
                    let mut want = edges.to_vec();
                    outq::fill_fwd_overlap_branchless(&mut want[dst..dst + span], &cur[..2 * span], hi);
                    unsafe { call(edges, cur, dst, span, hi); }
                    assert_eq!(edges, &want[..], "span {span} extra {extra_cur} el {edges_len} dst {dst}");
                    cases += 1;
                }
            }
        }
    }
    eprintln!("wire cases {cases} cov {:?}", crate::wkscov::dump());
}

/// Reference speller with the same stop semantics as `spell_inline_long_body`.
fn ref_spell(codes: &[u16], start: usize, d0: usize, slots: &[[u8; INLINE]], widths: &[u8], long: &[u8], end_max: usize, limit: usize, out: &mut Vec<u8>) -> ChunkHit {
    let mut d = d0;
    for wi in start..codes.len() {
        let w = codes[wi] as usize;
        if widths[w] == LONG {
            let v = long_word(&slots[w], long);
            let end = d + v.len();
            if end > end_max || end + (codes.len() - wi - 1) * INLINE > limit {
                return ChunkHit::Long { wi, w, d };
            }
            out[d..end].copy_from_slice(v);
            d = end;
        } else {
            let l = widths[w] as usize;
            out[d..d + l].copy_from_slice(&slots[w][..l]);
            d += l;
        }
    }
    ChunkHit::Done(d)
}

#[test]
fn adv_spell_codes_fast_guarded_random() {
    let modes: &[bool] = if crate::Kernels::detect().avx2() { &[false, true] } else { &[false] };
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut iters = 0u64;
    for round in 0..6000usize {
        let ncodes = 257 + rng.below(64);
        let mut g_slots = Guard::new(ncodes * INLINE);
        let mut g_w = Guard::new(ncodes);
        let mut longbuf = Vec::new();
        {
            let slots = g_slots.slots();
            let widths = g_w.bytes();
            for c in 0..ncodes {
                let mut s = [0u8; INLINE];
                if c < 256 { s[0] = c as u8; widths[c] = 1; }
                else if rng.below(3) == 0 {
                    // LONG of any length incl. tiny and 0 (copy routines must still be exact)
                    let l = match rng.below(5) { 0 => rng.below(17), 1 => 16 + rng.below(50), 2 => 64 + rng.below(3), _ => rng.below(300) };
                    let start = longbuf.len();
                    for j in 0..l { longbuf.push((j * 13 + c) as u8); }
                    s[..4].copy_from_slice(&(start as u32).to_le_bytes());
                    s[4..8].copy_from_slice(&(longbuf.len() as u32).to_le_bytes());
                    widths[c] = LONG;
                } else {
                    let l = rng.below(17);
                    for j in 0..INLINE { s[j] = (c * 7 + j) as u8; }
                    widths[c] = l as u8;
                }
                slots[c] = s;
            }
        }
        // place `long` at a guard boundary too
        let mut g_long = Guard::new(longbuf.len());
        g_long.bytes().copy_from_slice(&longbuf);
        let cnt = rng.below(80);
        let codes: Vec<u16> = (0..cnt).map(|_| if rng.below(3) == 0 { (256 + rng.below(ncodes - 256)) as u16 } else { rng.below(256) as u16 }).collect();
        let mut g_page = Guard::new(cnt * 2);
        for (i, c) in codes.iter().enumerate() { g_page.bytes()[2 * i..2 * i + 2].copy_from_slice(&c.to_le_bytes()); }
        let start = if cnt == 0 { 0 } else { rng.below(cnt + 1) };
        let d0 = rng.below(40);
        // limit exactly the precondition minimum, or a bit more
        let limit = d0 + (cnt - start) * INLINE + [0usize, 0, 1, 5, 100][round % 5];
        let end_max = match rng.below(4) { 0 => limit, 1 => rng.below(limit + 1), _ => limit + 1000 };
        for &avx2 in modes {
            let mut g_out = Guard::new(limit);
            g_out.bytes().fill(0xAA);
            let mut want = vec![0xAAu8; limit + 2000];
            let (slots, widths, long) = (unsafe { &*(g_slots.slots() as *const _) }, unsafe { &*(g_w.bytes() as *const [u8]) }, unsafe { &*(g_long.bytes() as *const [u8]) });
            let want_hit = ref_spell(&codes, start, d0, slots, widths, long, end_max, limit, &mut want);
            let page = unsafe { &*(g_page.bytes() as *const [u8]) };
            let got = unsafe { out_tail_tour::spell_codes_fast(avx2, page, start, cnt, g_out.ptr, d0, slots, widths, long, end_max, limit) };
            assert_eq!(got, want_hit, "round {round} avx2 {avx2}");
            let n = match got { ChunkHit::Done(d) => d, ChunkHit::Long { d, .. } => d };
            assert_eq!(&g_out.bytes()[d0..n], &want[d0..n], "round {round} avx2 {avx2}");
            assert!(g_out.bytes()[..d0].iter().all(|&b| b == 0xAA));
            iters += 1;
        }
    }
    eprintln!("spell iters {iters} cov {:?}", crate::wkscov::dump());
}

#[test]
fn adv_spell_program_page_guarded_random() {
    let modes: &[bool] = if crate::Kernels::detect().avx2() { &[false, true] } else { &[false] };
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for round in 0..3000usize {
        let ncodes = 256 + 40;
        let mut slots = vec![[0u8; INLINE]; ncodes];
        let mut widths = vec![1u8; ncodes];
        let mut long = Vec::new();
        for c in 0..ncodes {
            if c < 256 { slots[c][0] = c as u8; continue; }
            if rng.below(2) == 0 {
                let l = 17 + rng.below(200);
                let s = long.len();
                for j in 0..l { long.push((j + c) as u8); }
                slots[c][..4].copy_from_slice(&(s as u32).to_le_bytes());
                slots[c][4..8].copy_from_slice(&(long.len() as u32).to_le_bytes());
                widths[c] = LONG;
            } else {
                widths[c] = rng.below(17) as u8;
                for j in 0..INLINE { slots[c][j] = (c + 3 * j) as u8; }
            }
        }
        let cnt = rng.below(120);
        let codes: Vec<u16> = (0..cnt).map(|_| rng.below(ncodes) as u16).collect();
        let mut want = Vec::new();
        for &c in &codes { let c = c as usize; if widths[c] == LONG { want.extend_from_slice(long_word(&slots[c], &long)); } else { want.extend_from_slice(&slots[c][..widths[c] as usize]); } }
        let page: Vec<u8> = codes.iter().flat_map(|c| c.to_le_bytes()).collect();
        let mut g_page = Guard::new(page.len());
        g_page.bytes().copy_from_slice(&page);
        // dst length: exact, slightly short (must return None, never write OOB), or generous
        let dlen = match round % 4 { 0 => want.len(), 1 => want.len().saturating_sub(1 + rng.below(20)), 2 => want.len() + rng.below(16), _ => want.len() + cnt * INLINE };
        for &avx2 in modes {
            let mut g = Guard::new(dlen);
            let page_s = unsafe { &*(g_page.bytes() as *const [u8]) };
            let r = out_tail_tour::spell_program_page(page_s, g.bytes(), &slots, &widths, &long, avx2);
            if dlen >= want.len() {
                assert_eq!(r, Some(want.len()), "round {round}");
                assert_eq!(&g.bytes()[..want.len()], &want[..]);
            } else {
                assert_eq!(r, None, "round {round} short dst must refuse");
            }
        }
    }
    eprintln!("program cov {:?}", crate::wkscov::dump());
}

/// Large-block coverage probe: does the default build reach const-BITS chase and the AVX2 wire?
#[test]
fn adv_cov_probe_large_blocks() {
    let before = crate::wkscov::dump();
    let mut seed = 0x5eed_u32;
    for &(nbytes, alpha) in &[(420_000usize, 64u32), (850_000, 200), (880_000, 26), (300_000, 4)] {
        let mut raw = Vec::with_capacity(nbytes);
        while raw.len() < nbytes {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let w = 1 + (seed >> 28) as usize;
            for k in 0..w { raw.push(b'a' + ((seed >> (k % 24)) % alpha) as u8); }
            if seed & 7 == 0 { raw.push(b'\n'); }
        }
        let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(9));
        std::io::Write::write_all(&mut e, &raw).unwrap();
        let bz = e.finish().unwrap();
        let b0 = crate::wkscov::dump();
        assert_eq!(crate::decode(&bz).unwrap(), raw);
        let b1 = crate::wkscov::dump();
        assert_eq!(crate::decode_parallel(&bz, 4).unwrap(), raw);
        let b2 = crate::wkscov::dump();
        assert_eq!(crate::decode_with::<OpenCells>(&bz, crate::Kernels::detect()).unwrap(), raw);
        let b3 = crate::wkscov::dump();
        assert_eq!(crate::decode_with::<OpenCells>(&bz, crate::Kernels::scalar()).unwrap(), raw);
        let b4 = crate::wkscov::dump();
        let d = |a: &Vec<u64>, b: &Vec<u64>| a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<_>>();
        eprintln!("n={nbytes} decode {:?}\n par4 {:?}\n open/detect {:?}\n open/scalar {:?}", d(&b1,&b0), d(&b2,&b1), d(&b3,&b2), d(&b4,&b3));
    }
    let after = crate::wkscov::dump();
    eprintln!("probe delta {:?}", after.iter().zip(&before).map(|(a, b)| a - b).collect::<Vec<_>>());
}

#[test]
fn zzz_dump_last() { eprintln!("GLOBAL cov {:?}", crate::wkscov::dump()); }

/// Miri-friendly: exact-length heap allocations instead of guard pages; AVX2 mode when the
/// build statically enables avx2 (`-C target-feature=+avx2`).
#[test]
fn adv_miri_spell_exact() {
    let modes: &[bool] = if cfg!(target_feature = "avx2") || (!cfg!(miri) && crate::Kernels::detect().avx2()) { &[false, true] } else { &[false] };
    let mut rng = Rng(0xabcdef0123456789);
    let rounds = if cfg!(miri) { 120 } else { 3000 };
    for round in 0..rounds {
        let ncodes = 257 + rng.below(8);
        let mut slots = vec![[0u8; INLINE]; ncodes].into_boxed_slice();
        let mut widths = vec![1u8; ncodes].into_boxed_slice();
        let mut longv = Vec::new();
        for c in 0..ncodes {
            if c < 256 { slots[c][0] = c as u8; continue; }
            if rng.below(2) == 0 {
                let l = match rng.below(4) { 0 => rng.below(17), 1 => 16 + rng.below(50), _ => 60 + rng.below(80) };
                let s = longv.len();
                for j in 0..l { longv.push((j * 5 + c) as u8); }
                slots[c][..4].copy_from_slice(&(s as u32).to_le_bytes());
                slots[c][4..8].copy_from_slice(&(longv.len() as u32).to_le_bytes());
                widths[c] = LONG;
            } else { widths[c] = rng.below(17) as u8; for j in 0..INLINE { slots[c][j] = (c + j) as u8; } }
        }
        let long = longv.into_boxed_slice();
        let cnt = rng.below(24);
        let codes: Vec<u16> = (0..cnt).map(|_| if rng.below(2) == 0 { (256 + rng.below(ncodes - 256)) as u16 } else { rng.below(256) as u16 }).collect();
        let page: Box<[u8]> = codes.iter().flat_map(|c| c.to_le_bytes()).collect();
        let start = if cnt == 0 { 0 } else { rng.below(cnt + 1) };
        let d0 = rng.below(20);
        let limit = d0 + (cnt - start) * INLINE + [0usize, 0, 3][round % 3];
        let end_max = match rng.below(3) { 0 => limit, 1 => rng.below(limit + 1), _ => limit + 500 };
        for &avx2 in modes {
            let mut out = vec![0xAAu8; limit].into_boxed_slice();
            let mut want = vec![0xAAu8; limit + 1000];
            let want_hit = ref_spell(&codes, start, d0, &slots, &widths, &long, end_max, limit, &mut want);
            let got = unsafe { out_tail_tour::spell_codes_fast(avx2, &page, start, cnt, out.as_mut_ptr(), d0, &slots, &widths, &long, end_max, limit) };
            assert_eq!(got, want_hit);
            let n = match got { ChunkHit::Done(d) => d, ChunkHit::Long { d, .. } => d };
            assert_eq!(&out[d0..n], &want[d0..n]);
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[test]
fn adv_miri_wire_band_exact() {
    if !(cfg!(target_feature = "avx2") || (!cfg!(miri) && crate::Kernels::detect().avx2())) { return; }
    #[cfg(not(miri))]
    { return; } // wire_band_avx2 is cfg(not(miri)); this body only documents the gap
}
