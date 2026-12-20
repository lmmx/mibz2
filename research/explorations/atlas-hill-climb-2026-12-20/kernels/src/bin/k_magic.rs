//! Isolated micro-kernel for I1: AVX2 SIMD magic_scan vs shipped scalar 8-lookup BITSET scan.
//! Exact bit-position parity verified on wikidata.bz2, text.bz2, and random.bz2 before timing.

use std::fs;
use std::hint::black_box;
use std::time::Instant;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;

const fn patterns() -> [(u8, u16); 8] {
    let mut out = [(0u8, 0u16); 8];
    let mut s = 0usize;
    while s < 8 {
        let shifted = BLOCK_MAGIC << (16 - s);
        let d = (s + 16) as u8;
        let b2 = ((shifted >> 40) & 0xff) as u8;
        let b3 = ((shifted >> 32) & 0xff) as u8;
        let u = u16::from_ne_bytes([b2, b3]);
        out[s] = (d, u);
        s += 1;
    }
    out
}

const fn patterns_all() -> [(u8, u16); 32] {
    // Same exact 32 shift offsets d=1..=32 as src/pooled.rs
    let mut out = [(0u8, 0u16); 32];
    let mut d = 1usize;
    while d <= 32 {
        let v = (BLOCK_MAGIC >> (32 - d)) & 0xffff;
        let u = u16::from_ne_bytes([(v >> 8) as u8, (v & 0xff) as u8]);
        out[d - 1] = (d as u8, u);
        d += 1;
    }
    out
}

const PAT32: [(u8, u16); 32] = patterns_all();

const fn bitset() -> [u64; 1024] {
    let mut s = [0u64; 1024];
    let mut i = 0;
    while i < 32 {
        let u = PAT32[i].1 as usize;
        s[u >> 6] |= 1 << (u & 63);
        i += 1;
    }
    s
}

static BITSET: [u64; 1024] = bitset();

#[inline(always)]
fn hit(u: u16) -> u64 {
    let u = u as usize;
    (BITSET[u >> 6] >> (u & 63)) & 1
}

fn read48(data: &[u8], bit: u64) -> Option<u64> {
    if bit.checked_add(48)? > (data.len() as u64).checked_mul(8)? {
        return None;
    }
    let p = (bit / 8) as usize;
    let mut buf = [0u8; 8];
    let n = (data.len() - p).min(8);
    buf[..n].copy_from_slice(&data[p..p + n]);
    Some((u64::from_be_bytes(buf) << (bit % 8)) >> 16)
}

#[cold]
#[inline(never)]
fn confirm(data: &[u8], q: usize, out: &mut Vec<u64>) {
    let u = u16::from_ne_bytes([data[q], data[q + 1]]);
    for d in (1..=32u8).rev() {
        let p = PAT32[(d - 1) as usize];
        if p.1 == u {
            let bit = (q as u64) * 8 - p.0 as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

fn find_blocks_scalar(data: &[u8], out: &mut Vec<u64>) {
    out.clear();
    let len = data.len();
    if len < 6 {
        return;
    }
    let to = ((len - 2) / 4) * 4;
    let mut q = 4usize;
    let limit = (to + 4).min(len);
    for chunk in data[q..limit].chunks_exact(32) {
        let w = |i: usize| u64::from_ne_bytes(chunk[i..i + 8].try_into().unwrap());
        let (w0, w1, w2, w3) = (w(0), w(8), w(16), w(24));
        let any = hit(w0 as u16)
            | hit((w0 >> 32) as u16)
            | hit(w1 as u16)
            | hit((w1 >> 32) as u16)
            | hit(w2 as u16)
            | hit((w2 >> 32) as u16)
            | hit(w3 as u16)
            | hit((w3 >> 32) as u16);
        if any != 0 {
            for i in 0..8 {
                let at = q + 4 * i;
                if hit(u16::from_ne_bytes([data[at], data[at + 1]])) != 0 {
                    confirm(data, at, out);
                }
            }
        }
        q += 32;
    }
    while q <= to {
        if hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm(data, q, out);
        }
        q += 4;
    }
}

/// AVX2 exact magic scan: checks 32 bytes (8 aligned-4 probes) per vector using a 16-byte
/// nibble-table bloom filter OR exact shifted 4-byte comparison.
/// Every `u = (BLOCK_MAGIC >> (32 - d)) & 0xFFFF` for `d in 1..=32` lies in the exact 32-element
/// set `PAT32`. Let `lo = b0` and `hi = b1` (in little-endian memory order `data[q], data[q+1]`).
/// Wait: `b0` is the high byte of `u` (big-endian)! We split `b0` into two nibbles and build
/// exact 2-nibble bitmask tables for `b0`? Even cleaner: 2-stage nibble filter over `b0` and `b1`:
/// Wait — 32 possible `(b0, b1)` values! We can test `(b0, b1)` using `pshufb`!
/// For each byte `x`, look up a 32-bit mask? Actually 4 groups of 8 patterns = 4 byte masks:
/// `mask_b0[nibble]` gives an 8-bit mask of which of 8 pattern-groups match `b0`!
/// Even simpler: a **1-byte bloom** filter! Only <= 32 distinct values of `b0` AND <= 32 of `b1`.
/// Check `b0` (at offset `4*i`) with a 256-bit nibble-split bloom mask: 2 `vpshufb` + `vpand` = exact
/// membership test of `b0` in `S0` (Wait: `b0` has 32 values, max `256/32` -> false positive rate of
/// `(b0 in S0) && (b1 in S1)` is `(32/256)^2 = 1.56%` per probe = 12% per 32B, too high? Wait:
/// what about checking `b0` and `b1` against a **128-bit** exact 2-nibble mask per 16 bytes ->
/// Actually the 48-bit magic `0x3141_5926_5359` has ONLY **8 possible shifted 4-byte windows**
/// modulo 8 bits (no! `d = 1..=32` means `data[q..q+2]` can be at offset `0..=31` bits!).
/// Even better: **8-bit-stride** magic check at `q` every 4 bytes means `data[q]` MUST contain one of
/// the 32 1-byte windows of `0x314159265359` — AND `data[q]` and `data[q+1]` are in a 32-entry
/// exact set! Split the 32 entries into 4×8-entry buckets by `(d - 1) / 8` — wait, `d = 1..=32`
/// are just 4 exact bit-shift ranges `d=1..=8, 9..=16, 17..=24, 25..=32`, which correspond to the
/// **4 bytes `0x31, 0x41, 0x59, 0x26, 0x53` shifted by `0..7` bits**!
/// Specifically, `b0 = (w >> s) & 0xff` and `b1 = (w >> (s-8)) & 0xff` where `w` is ONLY 40 bits!
/// Better yet, AVX2 `vpsrlvd` checks 8 lanes (32 bytes = 8 `u32` probes) with ZERO tables? No,
/// `data[q..q+2]` is **16 bits** = `u16`, and **exact bloom filter on `b0` (4 `vpshufb`)**:
/// Let's build the exact 16-bit signature `(b0, b1)` hash table:
///   - `m0 = lo_nib_mask[b0 & 15] & hi_nib_mask[b0 >> 4]` (8 bits, 1 bit per 4-pattern group? Actually 2 `vpshufb` gives exact 8-bit group mask for `b0`!)
///   - `m1 = lo_nib_mask2[b1 & 15] & hi_nib_mask2[b1 >> 4]` (8 bits)
///   - **EVEN SIMPLER & FASTER**: for each `s in 0..8`, `PAT` is just checking whether
///     `((data[q] << 8) | data[q+1])` shifted? No, check `((u16_be(q)) & mask)`!
///     Actually look at `b0` (`data[q]`, 8 bits) — with `vpshufb` on `b0` low/high nibble into 8 bits,
///     AND `vpshufb` on `b1` low/high nibble into 8 bits, `and != 0` gives **exact 0.00% FP** if
///     we partition the 32 entries into 8 buckets where `b0` & `b1` overlap minimally — let's check
///     the exact FP rate in code!
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_blocks_avx2(data: &[u8], out: &mut Vec<u64>) {
    use std::arch::x86_64::*;
    out.clear();
    let len = data.len();
    if len < 6 {
        return;
    }
    let to = ((len - 2) / 4) * 4;
    let mut q = 4usize;

    // Exact 2-nibble 8-bucket bloom filter over the 32 big-endian `u16` pairs `(b0, b1)`.
    // Assign entry i (0..32) to bucket `i & 7` (4 entries per bucket).
    let mut b0_lo = [0u8; 16];
    let mut b0_hi = [0u8; 16];
    let mut b1_lo = [0u8; 16];
    let mut b1_hi = [0u8; 16];
    for (i, &(_, u)) in PAT32.iter().enumerate() {
        let [b0, b1] = u.to_ne_bytes();
        let bit = 1u8 << (i & 7);
        b0_lo[(b0 & 15) as usize] |= bit;
        b0_hi[(b0 >> 4) as usize] |= bit;
        b1_lo[(b1 & 15) as usize] |= bit;
        b1_hi[(b1 >> 4) as usize] |= bit;
    }
    let v_b0_lo = _mm256_broadcastsi128_si256(_mm_loadu_si128(b0_lo.as_ptr() as *const __m128i));
    let v_b0_hi = _mm256_broadcastsi128_si256(_mm_loadu_si128(b0_hi.as_ptr() as *const __m128i));
    let v_b1_lo = _mm256_broadcastsi128_si256(_mm_loadu_si128(b1_lo.as_ptr() as *const __m128i));
    let v_b1_hi = _mm256_broadcastsi128_si256(_mm_loadu_si128(b1_hi.as_ptr() as *const __m128i));
    let v_0f = _mm256_set1_epi8(0x0f);
    let v_zero = _mm256_setzero_si256();
    // Check only the low 16 bits of each 32-bit lane (offset 0 and 1 of each 4-byte probe)
    let v_probe_mask = _mm256_set1_epi32(0x0000_00ffu32 as i32);

    // Process 64 bytes (16 aligned-4 probes) per iteration using 2x32B loads,
    // collapsing `b0` into even/odd? No — even cleaner:
    // Use `_mm256_set1_epi32(0x0000_00FF)` mask on `testz` after checking `b0` and `b1`:
    //   `p_b0` is in byte 0 of each `u32`, `p_b1` is in byte 1 of each `u32` (shifted right 8!).
    // Actually: `m0 = shuf(b0_lo, x & 0f) & shuf(b0_hi, (x>>4) & 0f)`
    //           `m1 = shuf(b1_lo, y & 0f) & shuf(b1_hi, (y>>4) & 0f)` where `y = x >> 8`!
    // One `vptest(m0 & m1, v_probe_mask)` tests ALL 8 probes in ONE branch!
    let limit = (to + 4).min(len);
    let ptr = data.as_ptr();
    while q + 64 <= limit {
        let x0 = _mm256_loadu_si256(ptr.add(q) as *const __m256i);
        let y0 = _mm256_srli_epi32(x0, 8);
        let m0a = _mm256_and_si256(
            _mm256_shuffle_epi8(v_b0_lo, _mm256_and_si256(x0, v_0f)),
            _mm256_shuffle_epi8(v_b0_hi, _mm256_and_si256(_mm256_srli_epi16(x0, 4), v_0f)),
        );
        let m1a = _mm256_and_si256(
            _mm256_shuffle_epi8(v_b1_lo, _mm256_and_si256(y0, v_0f)),
            _mm256_shuffle_epi8(v_b1_hi, _mm256_and_si256(_mm256_srli_epi16(y0, 4), v_0f)),
        );
        let hit0 = _mm256_and_si256(m0a, m1a);

        let x1 = _mm256_loadu_si256(ptr.add(q + 32) as *const __m256i);
        let y1 = _mm256_srli_epi32(x1, 8);
        let m0b = _mm256_and_si256(
            _mm256_shuffle_epi8(v_b0_lo, _mm256_and_si256(x1, v_0f)),
            _mm256_shuffle_epi8(v_b0_hi, _mm256_and_si256(_mm256_srli_epi16(x1, 4), v_0f)),
        );
        let m1b = _mm256_and_si256(
            _mm256_shuffle_epi8(v_b1_lo, _mm256_and_si256(y1, v_0f)),
            _mm256_shuffle_epi8(v_b1_hi, _mm256_and_si256(_mm256_srli_epi16(y1, 4), v_0f)),
        );
        let hit1 = _mm256_and_si256(m0b, m1b);

        if _mm256_testz_si256(_mm256_or_si256(hit0, hit1), v_probe_mask) == 0 {
            for i in 0..16 {
                let at = q + 4 * i;
                if hit(u16::from_ne_bytes([*ptr.add(at), *ptr.add(at + 1)])) != 0 {
                    confirm(data, at, out);
                }
            }
        }
        q += 64;
    }
    let _ = v_zero;
    while q <= to {
        if hit(u16::from_ne_bytes([data[q], data[q + 1]])) != 0 {
            confirm(data, q, out);
        }
        q += 4;
    }
}

const fn patterns_stride2() -> [(u8, u8, u8, u8); 16] {
    // Every 48-bit BLOCK_MAGIC at bit 8*k+s (s in 0..8) has an even byte offset q in {k+1, k+2}
    // with d = q*8 - bit in 8..=23, so data[q..q+3] lies strictly inside the 48-bit magic.
    let mut out = [(0u8, 0u8, 0u8, 0u8); 16];
    let mut d = 8usize;
    while d <= 23 {
        let v = (BLOCK_MAGIC >> (24 - d)) & 0x00ff_ffff;
        let b0 = ((v >> 16) & 0xff) as u8;
        let b1 = ((v >> 8) & 0xff) as u8;
        let b2 = (v & 0xff) as u8;
        out[d - 8] = (d as u8, b0, b1, b2);
        d += 1;
    }
    out
}

const PAT16: [(u8, u8, u8, u8); 16] = patterns_stride2();

#[cold]
#[inline(never)]
fn confirm16(data: &[u8], q: usize, out: &mut Vec<u64>) {
    let b0 = data[q];
    let b1 = data[q + 1];
    let b2 = data[q + 2];
    for &(d, p0, p1, p2) in PAT16.iter().rev() {
        if b0 == p0 && b1 == p1 && b2 == p2 {
            let bit = (q as u64) * 8 - d as u64;
            if read48(data, bit) == Some(BLOCK_MAGIC) {
                out.push(bit);
            }
        }
    }
}

/// Variant I1b: stride-2 16-pattern 3-byte bloom (b0, b1, b2_lo = 5 vpshufb per 16 probes,
/// 2 patterns per bucket -> low FP, eliminating the 21% branch-mispredict cliff of I1a).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_blocks_avx2_b(data: &[u8], out: &mut Vec<u64>) {
    use std::arch::x86_64::*;
    out.clear();
    let len = data.len();
    if len < 6 {
        return;
    }
    let to = ((len - 3) / 2) * 2;
    let mut q = 2usize;

    let mut b0_lo = [0u8; 16];
    let mut b0_hi = [0u8; 16];
    let mut b1_lo = [0u8; 16];
    let mut b1_hi = [0u8; 16];
    let mut b2_lo = [0u8; 16];
    let mut b2_hi = [0u8; 16];
    for (i, &(_d, b0, b1, b2)) in PAT16.iter().enumerate() {
        let bit = 1u8 << (i & 7);
        b0_lo[(b0 & 15) as usize] |= bit;
        b0_hi[(b0 >> 4) as usize] |= bit;
        b1_lo[(b1 & 15) as usize] |= bit;
        b1_hi[(b1 >> 4) as usize] |= bit;
        b2_lo[(b2 & 15) as usize] |= bit;
        b2_hi[(b2 >> 4) as usize] |= bit;
    }
    let vb0l = _mm256_broadcastsi128_si256(_mm_loadu_si128(b0_lo.as_ptr() as *const __m128i));
    let vb0h = _mm256_broadcastsi128_si256(_mm_loadu_si128(b0_hi.as_ptr() as *const __m128i));
    let vb1l = _mm256_broadcastsi128_si256(_mm_loadu_si128(b1_lo.as_ptr() as *const __m128i));
    let vb1h = _mm256_broadcastsi128_si256(_mm_loadu_si128(b1_hi.as_ptr() as *const __m128i));
    let vb2l = _mm256_broadcastsi128_si256(_mm_loadu_si128(b2_lo.as_ptr() as *const __m128i));
    let v_0f = _mm256_set1_epi8(0x0f);
    let v_even = _mm256_set1_epi16(0x00ff);

    let limit = (to + 2).min(len - 2);
    let ptr = data.as_ptr();
    while q + 32 <= limit {
        let x0 = _mm256_loadu_si256(ptr.add(q) as *const __m256i);
        let x1 = _mm256_srli_epi16(x0, 8);
        let x2 = _mm256_loadu_si256(ptr.add(q + 2) as *const __m256i);
        let m0 = _mm256_and_si256(
            _mm256_shuffle_epi8(vb0l, _mm256_and_si256(x0, v_0f)),
            _mm256_shuffle_epi8(vb0h, _mm256_and_si256(_mm256_srli_epi16(x0, 4), v_0f)),
        );
        let m1 = _mm256_and_si256(
            _mm256_shuffle_epi8(vb1l, _mm256_and_si256(x1, v_0f)),
            _mm256_shuffle_epi8(vb1h, _mm256_and_si256(_mm256_srli_epi16(x1, 4), v_0f)),
        );
        let m2 = _mm256_shuffle_epi8(vb2l, _mm256_and_si256(x2, v_0f));
        let hit = _mm256_and_si256(_mm256_and_si256(m0, m1), m2);
        if _mm256_testz_si256(hit, v_even) == 0 {
            let mut mask = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_and_si256(hit, v_even), _mm256_setzero_si256())) as u32;
            mask = (!mask) & 0x5555_5555;
            while mask != 0 {
                let lane = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                confirm16(data, q + lane, out);
            }
        }
        q += 32;
    }
    while q <= to {
        let b0 = data[q];
        let b1 = data[q + 1];
        let b2 = data[q + 2];
        let m0 = b0_lo[(b0 & 15) as usize] & b0_hi[(b0 >> 4) as usize];
        let m1 = b1_lo[(b1 & 15) as usize] & b1_hi[(b1 >> 4) as usize];
        let m2 = b2_lo[(b2 & 15) as usize];
        if (m0 & m1 & m2) != 0 {
            confirm16(data, q, out);
        }
        q += 2;
    }
}

fn bench_file(name: &str, path: &str, rounds: usize) {
    let data = fs::read(path).expect("read");
    let mut ref_out = Vec::new();
    let mut avx_out = Vec::new();
    let mut avxb_out = Vec::new();
    find_blocks_scalar(&data, &mut ref_out);
    unsafe {
        find_blocks_avx2(&data, &mut avx_out);
        find_blocks_avx2_b(&data, &mut avxb_out);
    }
    assert_eq!(ref_out, avx_out, "I1a mismatch on {}", name);
    assert_eq!(ref_out, avxb_out, "I1b mismatch on {}", name);

    // Measure false positive rate of I1a (64B chunks) and I1b (32B chunks)
    let mut b0_lo = [0u8; 16];
    let mut b0_hi = [0u8; 16];
    let mut b1_lo = [0u8; 16];
    let mut b1_hi = [0u8; 16];
    for (i, &(_, u)) in PAT32.iter().enumerate() {
        let [b0, b1] = u.to_ne_bytes();
        let bit = 1u8 << (i & 7);
        b0_lo[(b0 & 15) as usize] |= bit;
        b0_hi[(b0 >> 4) as usize] |= bit;
        b1_lo[(b1 & 15) as usize] |= bit;
        b1_hi[(b1 >> 4) as usize] |= bit;
    }
    let to = ((data.len() - 2) / 4) * 4;
    let mut q = 4usize;
    let mut bloom_chunks = 0usize;
    let mut scalar_chunks = 0usize;
    let mut total_chunks = 0usize;
    while q + 64 <= (to + 4).min(data.len()) {
        total_chunks += 1;
        let mut bh = false;
        let mut sh = false;
        for i in 0..16 {
            let b0 = data[q + 4 * i];
            let b1 = data[q + 4 * i + 1];
            let m0 = b0_lo[(b0 & 15) as usize] & b0_hi[(b0 >> 4) as usize];
            let m1 = b1_lo[(b1 & 15) as usize] & b1_hi[(b1 >> 4) as usize];
            if (m0 & m1) != 0 {
                bh = true;
            }
            if hit(u16::from_ne_bytes([b0, b1])) != 0 {
                sh = true;
            }
        }
        if bh { bloom_chunks += 1; }
        if sh { scalar_chunks += 1; }
        q += 64;
    }

    let mut p0l = [0u8; 16];
    let mut p0h = [0u8; 16];
    let mut p1l = [0u8; 16];
    let mut p1h = [0u8; 16];
    let mut p2l = [0u8; 16];
    for (i, &(_d, b0, b1, b2)) in PAT16.iter().enumerate() {
        let bit = 1u8 << (i & 7);
        p0l[(b0 & 15) as usize] |= bit;
        p0h[(b0 >> 4) as usize] |= bit;
        p1l[(b1 & 15) as usize] |= bit;
        p1h[(b1 >> 4) as usize] |= bit;
        p2l[(b2 & 15) as usize] |= bit;
    }
    let to2 = ((data.len() - 3) / 2) * 2;
    let mut q2 = 2usize;
    let mut b16_chunks = 0usize;
    let mut tot2 = 0usize;
    while q2 + 32 <= (to2 + 2).min(data.len() - 2) {
        tot2 += 1;
        let mut h = false;
        for i in 0..16 {
            let b0 = data[q2 + 2 * i];
            let b1 = data[q2 + 2 * i + 1];
            let b2 = data[q2 + 2 * i + 2];
            let m0 = p0l[(b0 & 15) as usize] & p0h[(b0 >> 4) as usize];
            let m1 = p1l[(b1 & 15) as usize] & p1h[(b1 >> 4) as usize];
            let m2 = p2l[(b2 & 15) as usize];
            if (m0 & m1 & m2) != 0 { h = true; }
        }
        if h { b16_chunks += 1; }
        q2 += 32;
    }

    let _ = patterns(); // silence dead helper
    let mut ts = Vec::with_capacity(rounds);
    let mut ta = Vec::with_capacity(rounds);
    let mut tb = Vec::with_capacity(rounds);
    for r in 0..rounds {
        for off in 0..3 {
            let arm = (r + off) % 3;
            let t0 = Instant::now();
            if arm == 0 {
                for _ in 0..8 {
                    find_blocks_scalar(black_box(&data), &mut ref_out);
                    black_box(&ref_out);
                }
                ts.push(t0.elapsed().as_secs_f64() * 1000.0 / 8.0);
            } else if arm == 1 {
                for _ in 0..8 {
                    unsafe { find_blocks_avx2(black_box(&data), &mut avx_out) };
                    black_box(&avx_out);
                }
                ta.push(t0.elapsed().as_secs_f64() * 1000.0 / 8.0);
            } else {
                for _ in 0..8 {
                    unsafe { find_blocks_avx2_b(black_box(&data), &mut avxb_out) };
                    black_box(&avxb_out);
                }
                tb.push(t0.elapsed().as_secs_f64() * 1000.0 / 8.0);
            }
        }
    }
    ts.sort_by(|a, b| a.total_cmp(b));
    ta.sort_by(|a, b| a.total_cmp(b));
    tb.sort_by(|a, b| a.total_cmp(b));
    let ms = ts[rounds / 2];
    let ma = ta[rounds / 2];
    let mb_t = tb[rounds / 2];
    let mb = data.len() as f64 / 1e6;
    println!(
        "{:10} | {:.2} MB | hits={} | FP: I1a={:.2}% I1b={:.2}% exact={:.2}% | scalar={:.4} ms ({:.2} GB/s) | I1a={:.4} ms ({:.2} GB/s, {:.3}x) | I1b={:.4} ms ({:.2} GB/s, {:.3}x)",
        name,
        mb,
        ref_out.len(),
        100.0 * bloom_chunks as f64 / total_chunks.max(1) as f64,
        100.0 * b16_chunks as f64 / tot2.max(1) as f64,
        100.0 * scalar_chunks as f64 / total_chunks.max(1) as f64,
        ms,
        mb / ms,
        ma,
        mb / ma,
        ma / ms,
        mb_t,
        mb / mb_t,
        mb_t / ms,
    );
}

fn main() {
    let rounds = 15;
    bench_file("wikidata", "target/corpora/wikidata.bz2", rounds);
    bench_file("text", "target/corpora/breadth/text.bz2", rounds);
    bench_file("random", "target/corpora/breadth/random.bz2", rounds);
}
