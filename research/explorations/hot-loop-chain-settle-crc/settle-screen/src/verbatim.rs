//! Arm A kernels: verbatim copies of `src/crc.rs` (`update_with`, `update`, `clmul_update`,
//! `has_rle1_quartet`, `try_update_clean_rle1_with`, `clmul_update_clean_rle1_avx2`) and
//! `src/rle.rs` (`find_runs`, `find_runs_avx2`, `find_runs_scalar`) at origin/master a3dff72abe,
//! x86_64 branches only, `Kernels` reduced to the two flags these read.
#![allow(clippy::all)]

#[derive(Clone, Copy)]
pub struct Kernels {
    pub avx2: bool,
    pub clmul: bool,
}

pub type Run = (u32, u8, u8);

pub const POLY: u32 = 0x04C1_1DB7;

const fn tables() -> [[u32; 256]; 16] {
    let mut t = [[0u32; 256]; 16];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000_0000 != 0 {
                (c << 1) ^ POLY
            } else {
                c << 1
            };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut j = 1;
    while j < 16 {
        let mut i = 0;
        while i < 256 {
            let p = t[j - 1][i];
            t[j][i] = (p << 8) ^ t[0][(p >> 24) as usize];
            i += 1;
        }
        j += 1;
    }
    t
}

pub static TABLES: [[u32; 256]; 16] = tables();

pub fn update_with(s: u32, data: &[u8], k: Kernels) -> u32 {
    {
        if k.clmul && data.len() >= 128 {
            return unsafe { clmul_update(s, data) };
        }
    }
    let _ = k;
    update(s, data)
}

pub fn update(mut s: u32, data: &[u8]) -> u32 {
    let t = &TABLES;
    let mut chunks = data.chunks_exact(16);
    for c in &mut chunks {
        let hi = s ^ u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        let a = (t[15][(hi >> 24) as usize] ^ t[14][((hi >> 16) & 0xff) as usize])
            ^ (t[13][((hi >> 8) & 0xff) as usize] ^ t[12][(hi & 0xff) as usize]);
        let b = (t[11][c[4] as usize] ^ t[10][c[5] as usize])
            ^ (t[9][c[6] as usize] ^ t[8][c[7] as usize]);
        let d = (t[7][c[8] as usize] ^ t[6][c[9] as usize])
            ^ (t[5][c[10] as usize] ^ t[4][c[11] as usize]);
        let e = (t[3][c[12] as usize] ^ t[2][c[13] as usize])
            ^ (t[1][c[14] as usize] ^ t[0][c[15] as usize]);
        s = (a ^ b) ^ (d ^ e);
    }
    let rem = chunks.remainder();
    let tail = if rem.len() >= 8 {
        let c = &rem[..8];
        let hi = s ^ u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        s = (t[7][(hi >> 24) as usize] ^ t[6][((hi >> 16) & 0xff) as usize])
            ^ (t[5][((hi >> 8) & 0xff) as usize] ^ t[4][(hi & 0xff) as usize])
            ^ (t[3][c[4] as usize] ^ t[2][c[5] as usize])
            ^ (t[1][c[6] as usize] ^ t[0][c[7] as usize]);
        &rem[8..]
    } else {
        rem
    };
    for &b in tail {
        s = (s << 8) ^ t[0][((s >> 24) as u8 ^ b) as usize];
    }
    s
}

pub fn update_bytewise(mut s: u32, data: &[u8]) -> u32 {
    for &b in data {
        s = (s << 8) ^ TABLES[0][((s >> 24) as u8 ^ b) as usize];
    }
    s
}

pub const fn xpow_mod(n: u32) -> u64 {
    let mut r: u64 = 1;
    let mut i = 0;
    while i < n {
        r <<= 1;
        if r & (1 << 32) != 0 {
            r ^= (1 << 32) | POLY as u64;
        }
        i += 1;
    }
    r
}

#[target_feature(enable = "pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn clmul_update(state: u32, data: &[u8]) -> u32 {
    use std::arch::x86_64::*;
    const K_HI: u64 = xpow_mod(512 + 64);
    const K_LO: u64 = xpow_mod(512);
    debug_assert!(data.len() >= 128);
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let p = data.as_ptr();
    let ld = |q: *const u8| _mm_shuffle_epi8(_mm_loadu_si128(q as *const __m128i), rev);
    let blocks = data.len() / 64;
    let mut x0 = ld(p);
    let mut x1 = ld(p.add(16));
    let mut x2 = ld(p.add(32));
    let mut x3 = ld(p.add(48));
    x0 = _mm_xor_si128(x0, _mm_set_epi32(state as i32, 0, 0, 0));
    let k = _mm_set_epi64x(K_HI as i64, K_LO as i64);
    let fold = |x: __m128i, y: __m128i| {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), y)
    };
    for b in 1..blocks {
        let q = p.add(b * 64);
        x0 = fold(x0, ld(q));
        x1 = fold(x1, ld(q.add(16)));
        x2 = fold(x2, ld(q.add(32)));
        x3 = fold(x3, ld(q.add(48)));
    }
    let mut tail = [0u8; 64];
    for (i, x) in [x0, x1, x2, x3].into_iter().enumerate() {
        _mm_storeu_si128(
            tail.as_mut_ptr().add(i * 16) as *mut __m128i,
            _mm_shuffle_epi8(x, rev),
        );
    }
    let s = update(0, &tail);
    update(s, &data[blocks * 64..])
}

#[inline]
pub fn has_rle1_quartet(data: &[u8]) -> bool {
    let n = data.len();
    if n < 4 {
        return false;
    }
    let mut i = 0;
    while i + 3 < n {
        let b = data[i];
        if data[i + 1] == b && data[i + 2] == b && data[i + 3] == b {
            return true;
        }
        i += 1;
    }
    false
}

#[inline]
pub fn try_update_clean_rle1_with(s: u32, data: &[u8], k: Kernels) -> Option<u32> {
    {
        if k.avx2 && k.clmul && data.len() >= 129 {
            return unsafe { clmul_update_clean_rle1_avx2(s, data) };
        }
    }
    let _ = k;
    if has_rle1_quartet(data) {
        None
    } else {
        Some(update(s, data))
    }
}

#[target_feature(enable = "avx2,pclmulqdq,sse4.1,ssse3,sse2")]
pub unsafe fn clmul_update_clean_rle1_avx2(state: u32, data: &[u8]) -> Option<u32> {
    use std::arch::x86_64::*;
    const K_HI: u64 = xpow_mod(512 + 64);
    const K_LO: u64 = xpow_mod(512);
    debug_assert!(data.len() >= 129);
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    let p = data.as_ptr();
    let blocks = (data.len() - 1) / 64;

    let y0 = _mm256_loadu_si256(p as *const __m256i);
    let y0s = _mm256_loadu_si256(p.add(1) as *const __m256i);
    let y1 = _mm256_loadu_si256(p.add(32) as *const __m256i);
    let y1s = _mm256_loadu_si256(p.add(33) as *const __m256i);
    let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y0, y0s)) as u32 as u64;
    let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y1, y1s)) as u32 as u64;
    let m_init = m0 | (m1 << 32);
    if (m_init & (m_init >> 1) & (m_init >> 2)) != 0 {
        return None;
    }
    let mut prev_top2 = m_init >> 62;

    let mut x0 = _mm_xor_si128(
        _mm_shuffle_epi8(_mm256_castsi256_si128(y0), rev),
        _mm_set_epi32(state as i32, 0, 0, 0),
    );
    let mut x1 = _mm_shuffle_epi8(_mm256_extracti128_si256(y0, 1), rev);
    let mut x2 = _mm_shuffle_epi8(_mm256_castsi256_si128(y1), rev);
    let mut x3 = _mm_shuffle_epi8(_mm256_extracti128_si256(y1, 1), rev);

    let k = _mm_set_epi64x(K_HI as i64, K_LO as i64);
    let fold = |x: __m128i, y: __m128i| {
        let h = _mm_clmulepi64_si128(x, k, 0x11);
        let l = _mm_clmulepi64_si128(x, k, 0x00);
        _mm_xor_si128(_mm_xor_si128(h, l), y)
    };

    for b in 1..blocks {
        let q = p.add(b * 64);
        let y0 = _mm256_loadu_si256(q as *const __m256i);
        let y0s = _mm256_loadu_si256(q.add(1) as *const __m256i);
        let y1 = _mm256_loadu_si256(q.add(32) as *const __m256i);
        let y1s = _mm256_loadu_si256(q.add(33) as *const __m256i);

        let m0 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y0, y0s)) as u32 as u64;
        let m1 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(y1, y1s)) as u32 as u64;
        let m = m0 | (m1 << 32);
        let cross = (m << 2) | prev_top2;
        if ((m & (m >> 1) & (m >> 2)) | ((cross & (cross >> 1) & (cross >> 2)) & 3)) != 0 {
            return None;
        }
        prev_top2 = m >> 62;

        x0 = fold(x0, _mm_shuffle_epi8(_mm256_castsi256_si128(y0), rev));
        x1 = fold(x1, _mm_shuffle_epi8(_mm256_extracti128_si256(y0, 1), rev));
        x2 = fold(x2, _mm_shuffle_epi8(_mm256_castsi256_si128(y1), rev));
        x3 = fold(x3, _mm_shuffle_epi8(_mm256_extracti128_si256(y1, 1), rev));
    }

    let done = blocks * 64;
    if has_rle1_quartet(&data[done - 2..]) {
        return None;
    }

    let mut tail = [0u8; 64];
    for (i, x) in [x0, x1, x2, x3].into_iter().enumerate() {
        _mm_storeu_si128(
            tail.as_mut_ptr().add(i * 16) as *mut __m128i,
            _mm_shuffle_epi8(x, rev),
        );
    }
    let s = update(0, &tail);
    Some(update(s, &data[done..]))
}

pub fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ()> {
    runs.clear();
    {
        if k.avx2 {
            return unsafe { find_runs_avx2(rle, runs) };
        }
    }
    let _ = k;
    find_runs_scalar(rle, runs, 0)
}

fn find_runs_scalar(rle: &[u8], runs: &mut Vec<Run>, mut i: usize) -> Result<(), ()> {
    let n = rle.len();
    while i + 3 < n {
        let c = rle[i];
        if rle[i + 1] == c && rle[i + 2] == c && rle[i + 3] == c {
            let Some(&extra) = rle.get(i + 4) else {
                return Err(());
            };
            runs.push((i as u32, c, extra));
            i += 5;
        } else {
            i += 1;
        }
    }
    Ok(())
}

#[target_feature(enable = "avx2,bmi1")]
unsafe fn find_runs_avx2(rle: &[u8], runs: &mut Vec<Run>) -> Result<(), ()> {
    use std::arch::x86_64::*;
    let n = rle.len();
    let p = rle.as_ptr();
    let mut i = 0;
    while i + 35 <= n {
        let v0 = _mm256_loadu_si256(p.add(i) as *const __m256i);
        let v1 = _mm256_loadu_si256(p.add(i + 1) as *const __m256i);
        let v2 = _mm256_loadu_si256(p.add(i + 2) as *const __m256i);
        let v3 = _mm256_loadu_si256(p.add(i + 3) as *const __m256i);
        let eq = _mm256_and_si256(
            _mm256_cmpeq_epi8(v0, v1),
            _mm256_and_si256(_mm256_cmpeq_epi8(v0, v2), _mm256_cmpeq_epi8(v0, v3)),
        );
        let m = _mm256_movemask_epi8(eq) as u32;
        if m == 0 {
            i += 32;
            continue;
        }
        let j = i + m.trailing_zeros() as usize;
        let Some(&extra) = rle.get(j + 4) else {
            return Err(());
        };
        runs.push((j as u32, rle[j], extra));
        i = j + 5;
    }
    find_runs_scalar(rle, runs, i)
}
