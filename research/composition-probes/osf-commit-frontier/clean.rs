// A block of 64 clean start positions is also a block of 64 final bytes.
// The copy of the CRC constants and fold below is from src/crc.rs. The
// supplied test ARM and the ordinary reader keep the original CRC routine.
pub(crate) fn clean_prefix(state: u32, src: &[u8], k: Kernels) -> (usize, u32) {
    #[cfg(target_arch = "x86_64")]
    if k.avx2() && k.clmul() && src.len() >= 131 {
        // SAFETY: the two flags are Kernels guarantees for this CPU.
        return unsafe { clean_avx(state, src) };
    }
    let _ = (src, k);
    (0, state)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,pclmulqdq,sse4.1,ssse3,sse2")]
unsafe fn clean_avx(state: u32, src: &[u8]) -> (usize, u32) {
    use std::arch::x86_64::*;
    // q[i] = byte[i] == byte[i+1]. Test all four-byte equality
    // candidates starting in [p,p+64) with just two fresh masks.
    // The first two q values are carried in bits 62 and 63. At the
    // first group the scalar prefix provides them.
    let mut prev = (u64::from(src[0] == src[1]) << 62) | (u64::from(src[1] == src[2]) << 63);
    let mut p = 0usize;
    let mut acc = [_mm_setzero_si128(); 4];
    let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
    const HI: i64 = xpow_mod(576) as i64;
    const LO: i64 = xpow_mod(512) as i64;
    let k = _mm_set_epi64x(HI, LO);
    // SAFETY: each iterated window is 67 initialized bytes. The 32 byte
    // unaligned loads end at exclusive offsets 34,35,66,67. The checksum
    // loads end at 16,32,48,64. No pointer escapes the window.
    while let Some(window) = src[p..].first_chunk::<67>() {
        let z = window.as_ptr();
        let eq = |offset: usize| {
            let a = unsafe { _mm256_loadu_si256(z.add(offset).cast()) };
            let b = unsafe { _mm256_loadu_si256(z.add(offset + 1).cast()) };
            _mm256_movemask_epi8(_mm256_cmpeq_epi8(a, b)) as u32 as u64
        };
        let m = eq(2) | (eq(34) << 32);
        if m & ((m << 1) | (prev >> 63)) & ((m << 2) | (prev >> 62)) != 0 {
            break;
        }
        prev = m;
        let load = |off: usize| {
            let v = unsafe { _mm_loadu_si128(z.add(off).cast()) };
            _mm_shuffle_epi8(v, rev)
        };
        if p == 0 {
            acc = [load(0), load(16), load(32), load(48)];
            acc[0] = _mm_xor_si128(acc[0], _mm_set_epi32(state as i32, 0, 0, 0));
        } else {
            for (i, a) in acc.iter_mut().enumerate() {
                let hi = _mm_clmulepi64_si128(*a, k, 0x11);
                let lo = _mm_clmulepi64_si128(*a, k, 0x00);
                *a = _mm_xor_si128(_mm_xor_si128(hi, lo), load(16 * i));
            }
        }
        p += 64;
    }
    if p == 0 {
        return (0, state);
    }
    let mut tail = [0u8; 64];
    for (dst, a) in tail.chunks_exact_mut(16).zip(acc) {
        // SAFETY: every chunk is a distinct 16-byte destination. The
        // unaligned store initializes precisely that chunk.
        unsafe { _mm_storeu_si128(dst.as_mut_ptr().cast(), _mm_shuffle_epi8(a, rev)) }
    }
    (p, update(0, &tail))
}
