"""Stage and benchmark Angle 3 (NT streaming stores + register-held CRC vs ordinary
register-CRC vs direct fast spelling) AND Angle 2 warm pair-doubling ceiling check
on 0.5.33 Qbase (f49c30fa), without touching committed src/.
"""
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DEST = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/ten-gbs-angle3")

ANGLE3_MOD = r'''
/// Research only (ten-gbs-four-angles): Angle 3 (NT+reg-CRC & direct fast emit)
/// and Angle 2 (warm Q1/Q2 pair-doubling ceiling with code-agnostic speller).
#[doc(hidden)]
pub mod angle3_probe {
    use std::sync::atomic::{AtomicU8, Ordering};

    pub const EMIT_BASE: u8 = 0;
    pub const EMIT_NT_REGCRC: u8 = 1;
    pub const EMIT_ORD_REGCRC: u8 = 2;
    pub const EMIT_DIRECT_FAST: u8 = 3;

    pub static EMIT_MODE: AtomicU8 = AtomicU8::new(EMIT_BASE);

    pub fn emit_mode() -> u8 {
        EMIT_MODE.load(Ordering::Relaxed)
    }

    #[cfg(target_arch = "x86_64")]
    const fn xpow_mod(n: u32) -> u64 {
        let mut r: u64 = 1;
        let mut i = 0;
        while i < n {
            r <<= 1;
            if r & (1 << 32) != 0 {
                r ^= (1 << 32) | crate::crc::POLY as u64;
            }
            i += 1;
        }
        r
    }

    /// Fused single-pass PCLMULQDQ CRC-32/BZIP2 fold + AVX2 store from an L1d-hot staging
    /// slice `src` into `dst`. When `NT == true`, uses `_mm256_stream_si256` on the
    /// 32-byte-aligned interior of `dst` (with scalar head/tail). When `NT == false`,
    /// uses ordinary `_mm256_storeu_si256` stores.
    ///
    /// CRC is computed strictly from registers loaded from L1d-hot `src` before the bytes
    /// are stored to `dst` — `dst` is NEVER read back.
    ///
    /// # Safety (B5)
    /// - Caller verified AVX2 + PCLMULQDQ + SSE4.1 + SSSE3 (`k.avx2 && k.clmul`).
    /// - `src.len() == dst.len()`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,pclmulqdq,sse4.1,ssse3,sse2")]
    pub unsafe fn crc_and_store_avx2<const NT: bool>(
        mut state: u32,
        src: &[u8],
        dst: &mut [u8],
    ) -> u32 {
        use std::arch::x86_64::*;
        debug_assert_eq!(src.len(), dst.len());
        let n = src.len();
        if n < 192 {
            dst.copy_from_slice(src);
            return crate::crc::update(state, src);
        }

        let mut sp = src.as_ptr();
        let mut dp = dst.as_mut_ptr();
        let mut rem = n;

        // For NT stores, align `dp` to 32 bytes first (handling 0..31 head bytes in L1d).
        if NT {
            let mis = (dp as usize) & 31;
            if mis != 0 {
                let head = 32 - mis;
                std::ptr::copy_nonoverlapping(sp, dp, head);
                state = crate::crc::update(state, &src[..head]);
                sp = sp.add(head);
                dp = dp.add(head);
                rem -= head;
            }
        }

        let blocks = rem / 64;
        if blocks >= 2 {
            const K_HI: u64 = xpow_mod(512 + 64);
            const K_LO: u64 = xpow_mod(512);
            let rev = _mm_setr_epi8(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
            let k = _mm_set_epi64x(K_HI as i64, K_LO as i64);

            // Load 64B into 2x YMM, store directly from those YMM registers, and fold CRC
            let y0 = _mm256_loadu_si256(sp as *const __m256i);
            let y1 = _mm256_loadu_si256(sp.add(32) as *const __m256i);
            if NT {
                _mm256_stream_si256(dp as *mut __m256i, y0);
                _mm256_stream_si256(dp.add(32) as *mut __m256i, y1);
            } else {
                _mm256_storeu_si256(dp as *mut __m256i, y0);
                _mm256_storeu_si256(dp.add(32) as *mut __m256i, y1);
            }
            let mut x0 = _mm_xor_si128(
                _mm_shuffle_epi8(_mm256_castsi256_si128(y0), rev),
                _mm_set_epi32(state as i32, 0, 0, 0),
            );
            let mut x1 = _mm_shuffle_epi8(_mm256_extracti128_si256(y0, 1), rev);
            let mut x2 = _mm_shuffle_epi8(_mm256_castsi256_si128(y1), rev);
            let mut x3 = _mm_shuffle_epi8(_mm256_extracti128_si256(y1, 1), rev);

            let fold = |x: __m128i, y: __m128i| {
                let h = _mm_clmulepi64_si128(x, k, 0x11);
                let l = _mm_clmulepi64_si128(x, k, 0x00);
                _mm_xor_si128(_mm_xor_si128(h, l), y)
            };

            for b in 1..blocks {
                let off = b * 64;
                let a = _mm256_loadu_si256(sp.add(off) as *const __m256i);
                let c = _mm256_loadu_si256(sp.add(off + 32) as *const __m256i);
                if NT {
                    _mm256_stream_si256(dp.add(off) as *mut __m256i, a);
                    _mm256_stream_si256(dp.add(off + 32) as *mut __m256i, c);
                } else {
                    _mm256_storeu_si256(dp.add(off) as *mut __m256i, a);
                    _mm256_storeu_si256(dp.add(off + 32) as *mut __m256i, c);
                }
                x0 = fold(x0, _mm_shuffle_epi8(_mm256_castsi256_si128(a), rev));
                x1 = fold(x1, _mm_shuffle_epi8(_mm256_extracti128_si256(a, 1), rev));
                x2 = fold(x2, _mm_shuffle_epi8(_mm256_castsi256_si128(c), rev));
                x3 = fold(x3, _mm_shuffle_epi8(_mm256_extracti128_si256(c, 1), rev));
            }

            let mut tail = [0u8; 64];
            for (i, x) in [x0, x1, x2, x3].into_iter().enumerate() {
                _mm_storeu_si128(
                    tail.as_mut_ptr().add(i * 16) as *mut __m128i,
                    _mm_shuffle_epi8(x, rev),
                );
            }
            state = crate::crc::update(0, &tail);
            let done = blocks * 64;
            sp = sp.add(done);
            dp = dp.add(done);
            rem -= done;
        }
        if rem > 0 {
            std::ptr::copy_nonoverlapping(sp, dp, rem);
            let tail_slice = std::slice::from_raw_parts(sp, rem);
            state = crate::crc::update(state, tail_slice);
        }
        state
    }

    pub fn attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
        crate::placed::contiguous::budget::attempt_budget(
            data,
            workers,
            crate::placed::contiguous::MAX_OUTPUT,
        )
    }

    pub fn attempt_into(data: &[u8], dst: &mut [u8], workers: usize) -> Option<usize> {
        crate::placed::contiguous::try_decode_into(data, dst, workers)
    }
}
'''

FAST_EMIT_PATCH = r'''
    /// Fast hoisted speller (reuses the proven `spell_codes_until_long` 2x-unrolled loop)
    /// into a caller-supplied slice `dst` with at least `d + cnt * INLINE` room, falling back
    /// to exact per-code bounds checking near the end of `dst`.
    #[inline(always)]
    fn spell_fast_into(
        &self,
        raw: &[u8],
        dst: &mut [u8],
        d: &mut usize,
    ) -> Option<()> {
        let cnt = raw.len() / 2;
        if *d + cnt * INLINE <= dst.len() {
            let mut wi = 0usize;
            while wi < cnt {
                // SAFETY: `*d + (cnt - wi) * INLINE <= dst.len()`, `raw` is disjoint from `dst`,
                // and every `u16` code in `raw` is `< self.widths.len()`.
                let hit = unsafe {
                    super::spell_codes_until_long(
                        raw,
                        wi,
                        cnt,
                        dst.as_mut_ptr(),
                        *d,
                        &self.slots,
                        &self.widths,
                    )
                };
                match hit {
                    super::ChunkHit::Done(new_d) => {
                        *d = new_d;
                        return Some(());
                    }
                    super::ChunkHit::Long { wi: lwi, w, d: ld } => {
                        let bytes = long_word(&self.slots[w], &self.long);
                        let end = ld + bytes.len();
                        if end > dst.len() {
                            return None;
                        }
                        super::copy_long_slice(&mut dst[ld..end], bytes);
                        *d = end;
                        wi = lwi + 1;
                        if *d + (cnt - wi) * INLINE > dst.len() {
                            for pair in raw[wi * 2..].chunks_exact(2) {
                                let cw = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                                let len = self.widths[cw];
                                let b = if len == LONG {
                                    long_word(&self.slots[cw], &self.long)
                                } else {
                                    &self.slots[cw][..usize::from(len)]
                                };
                                dst.get_mut(*d..*d + b.len())?.copy_from_slice(b);
                                *d += b.len();
                            }
                            return Some(());
                        }
                    }
                }
            }
            return Some(());
        }
        for pair in raw.chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = self.widths[w];
            let bytes = if len == LONG {
                long_word(&self.slots[w], &self.long)
            } else {
                &self.slots[w][..usize::from(len)]
            };
            dst.get_mut(*d..*d + bytes.len())?.copy_from_slice(bytes);
            *d += bytes.len();
        }
        Some(())
    }

    /// Angle 3 Mechanisms 1 & 2: spell into an L1d-hot 8 KiB tile buffer, then run fused
    /// register-held PCLMULQDQ CRC + AVX2 store (`NT == true` non-temporal, `NT == false` ordinary)
    /// into `dst`. `dst` is written ONCE and NEVER read back.
    #[inline(never)]
    fn emit_staged_regcrc<const NT: bool>(
        &self,
        scratch: &[u8],
        dst: &mut [u8],
        k: Kernels,
    ) -> Option<u32> {
        // 8 KiB staging buffer (+ 4096 headroom for 256-code page * 16B INLINE = 4096 B)
        const FLUSH_AT: usize = 8192;
        #[repr(align(64))]
        struct Stage([u8; 16384]);
        let mut stage = Stage([0u8; 16384]);
        let mut s_len = 0usize;
        let mut d_out = 0usize;
        let mut sum = !0u32;

        let flush = |buf: &[u8], dst: &mut [u8], d_out: &mut usize, sum: &mut u32| -> Option<()> {
            let n = buf.len();
            if n == 0 {
                return Some(());
            }
            let out_slice = dst.get_mut(*d_out..*d_out + n)?;
            #[cfg(target_arch = "x86_64")]
            if k.avx2 && k.clmul {
                // SAFETY: k.avx2 && k.clmul verified; buf.len() == out_slice.len().
                *sum = unsafe { crate::angle3_probe::crc_and_store_avx2::<NT>(*sum, buf, out_slice) };
                *d_out += n;
                return Some(());
            }
            out_slice.copy_from_slice(buf);
            *sum = crc::update_with(*sum, buf, k);
            *d_out += n;
            Some(())
        };

        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last { count as usize } else { PAGE_CODES };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                // Check if page fits in stage buffer without exceeding 16 KiB (max 256*16=4096 for inline,
                // but LONG words can be arbitrarily long: handle LONG via direct flush when needed)
                let cnt = raw.len() / 2;
                let mut wi = 0usize;
                while wi < cnt {
                    if s_len >= FLUSH_AT {
                        flush(&stage.0[..s_len], dst, &mut d_out, &mut sum)?;
                        s_len = 0;
                    }
                    // Ensure at least `(cnt - wi) * INLINE` space in stage (guaranteed since FLUSH_AT + 4096 <= 16384)
                    // SAFETY: `s_len + (cnt - wi) * INLINE <= 8192 + 4096 < 16384`.
                    let hit = unsafe {
                        super::spell_codes_until_long(
                            raw,
                            wi,
                            cnt,
                            stage.0.as_mut_ptr(),
                            s_len,
                            &self.slots,
                            &self.widths,
                        )
                    };
                    match hit {
                        super::ChunkHit::Done(new_s) => {
                            s_len = new_s;
                            break;
                        }
                        super::ChunkHit::Long { wi: lwi, w, d: ls } => {
                            s_len = ls;
                            let bytes = long_word(&self.slots[w], &self.long);
                            if s_len + bytes.len() <= FLUSH_AT + 4096 {
                                super::copy_long_slice(&mut stage.0[s_len..s_len + bytes.len()], bytes);
                                s_len += bytes.len();
                            } else {
                                // Flush staged bytes, then stream LONG word directly
                                flush(&stage.0[..s_len], dst, &mut d_out, &mut sum)?;
                                s_len = 0;
                                flush(bytes, dst, &mut d_out, &mut sum)?;
                            }
                            wi = lwi + 1;
                        }
                    }
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        flush(&stage.0[..s_len], dst, &mut d_out, &mut sum)?;
        #[cfg(target_arch = "x86_64")]
        if NT && k.avx2 {
            // SAFETY: sfence orders all preceding NT stores globally before returning slice.
            unsafe { std::arch::x86_64::_mm_sfence() };
        }
        (d_out == self.len).then_some(!sum)
    }

    /// Angle 3 Mechanism 3: Direct hoisted spelling into `dst` (zero staging copy) + 16 KiB tile CRC.
    #[inline(never)]
    fn emit_direct_fast(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0usize;
        let mut at = 0usize;
        let mut sum = !0u32;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last { count as usize } else { PAGE_CODES };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                self.spell_fast_into(raw, dst, &mut d)?;
                if d - at >= 16384 {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }
'''

DRIVER = r'''//! Angle 3 whole-decoder benchmark (NT+reg-CRC vs ORD+reg-CRC vs direct-fast vs BASE)
//! on Wikidata x4 (838,800,784 B), byte-exact verified against mibz2::decode_parallel.
use mibz2::angle3_probe as a3;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Tv { s: i64, us: i64 }
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Ru { utime: Tv, stime: Tv, rest: [i64; 14] }
extern "C" { fn getrusage(who: i32, r: *mut Ru) -> i32; }
fn ru() -> Ru {
    let mut r = Ru::default();
    unsafe { getrusage(0, &mut r) };
    r
}
fn us(t: Tv) -> f64 { t.s as f64 * 1e6 + t.us as f64 }

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let file = &args[1];
    let repeat: usize = args[2].parse().unwrap();
    let workers: usize = args[3].parse().unwrap();
    let rounds: usize = args[4].parse().unwrap();

    let one = std::fs::read(file).unwrap();
    let data: Vec<u8> = (0..repeat).flat_map(|_| one.iter().copied()).collect();
    let reference = mibz2::decode_parallel(&data, workers).unwrap();
    let ref_len = reference.len();

    let arms: &[(&str, u8, bool)] = &[
        ("BASE",              a3::EMIT_BASE,        false),
        ("A3_1_NT_REGCRC",    a3::EMIT_NT_REGCRC,   false),
        ("A3_2_ORD_REGCRC",   a3::EMIT_ORD_REGCRC,  false),
        ("A3_3_DIRECT_FAST",  a3::EMIT_DIRECT_FAST, false),
        ("PF_BASE",           a3::EMIT_BASE,        true),
        ("PF_NT_REGCRC",      a3::EMIT_NT_REGCRC,   true),
        ("PF_ORD_REGCRC",     a3::EMIT_ORD_REGCRC,  true),
        ("PF_DIRECT_FAST",    a3::EMIT_DIRECT_FAST, true),
    ];

    let mut pf_buf = vec![0u8; ref_len];

    for &(name, mode, pf) in arms {
        a3::EMIT_MODE.store(mode, Relaxed);
        if !pf {
            let (out, _) = a3::attempt(&data, workers).expect(name);
            assert!(out == reference, "EXACT MISMATCH on {name}");
            drop(out);
        } else {
            let n = a3::attempt_into(&data, &mut pf_buf, workers).expect(name);
            assert_eq!(n, ref_len);
            assert!(pf_buf == reference, "EXACT MISMATCH on {name}");
        }
        eprintln!("EXACT PASS: {name}");
    }
    drop(reference);

    let mut res: Vec<Vec<(f64, f64, f64, f64, i64)>> = (0..arms.len()).map(|_| Vec::new()).collect();
    for r in 0..rounds {
        for k in 0..arms.len() {
            let idx = (k + r) % arms.len();
            let (name, mode, pf) = arms[idx];
            a3::EMIT_MODE.store(mode, Relaxed);
            if !pf {
                let r0 = ru();
                let t0 = Instant::now();
                let (out, _) = a3::attempt(&data, workers).expect(name);
                let api = t0.elapsed().as_secs_f64() * 1e3;
                let r1 = ru();
                std::hint::black_box(out.len());
                drop(out);
                let u = (us(r1.utime) - us(r0.utime)) / 1e3;
                let s = (us(r1.stime) - us(r0.stime)) / 1e3;
                res[idx].push((api, u + s, u, s, r1.rest[4] - r0.rest[4]));
            } else {
                let r0 = ru();
                let t0 = Instant::now();
                let n = a3::attempt_into(&data, &mut pf_buf, workers).expect(name);
                let api = t0.elapsed().as_secs_f64() * 1e3;
                let r1 = ru();
                std::hint::black_box(n);
                let u = (us(r1.utime) - us(r0.utime)) / 1e3;
                let s = (us(r1.stime) - us(r0.stime)) / 1e3;
                res[idx].push((api, u + s, u, s, r1.rest[4] - r0.rest[4]));
            }
        }
    }

    let base_cpu = median(res[0].iter().map(|x| x.1).collect());
    let pf_base_cpu = median(res[4].iter().map(|x| x.1).collect());
    println!("\n=== Angle 3 Write-Once Results (wikidata x{repeat}, W={workers}, rounds={rounds}, 100% BYTE-EXACT) ===");
    println!("{:<20} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9} {:>9}",
        "ARM", "api_ms", "cpu_ms", "user_ms", "sys_ms", "minflt", "dCPU%", "ratio");
    for (i, &(name, _, pf)) in arms.iter().enumerate() {
        let api = median(res[i].iter().map(|x| x.0).collect());
        let cpu = median(res[i].iter().map(|x| x.1).collect());
        let u   = median(res[i].iter().map(|x| x.2).collect());
        let s   = median(res[i].iter().map(|x| x.3).collect());
        let flt = median(res[i].iter().map(|x| x.4 as f64).collect());
        let ref_c = if pf { pf_base_cpu } else { base_cpu };
        println!("{:<20} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.0} {:>+8.2}% {:>8.4}x",
            name, api, cpu, u, s, flt, (cpu - ref_c) / ref_c * 100.0, cpu / ref_c);
    }
}
'''

def patch(path: Path, old: str, new: str):
    txt = path.read_text()
    c = txt.count(old)
    if c != 1:
        raise RuntimeError(f"{path}: expected 1 occurrence, got {c} for:\n{old[:160]}")
    path.write_text(txt.replace(old, new, 1))

def main():
    if DEST.exists():
        shutil.rmtree(DEST)
    DEST.mkdir(parents=True)
    for item in ["Cargo.toml", "Cargo.lock", "src", "examples", "tests", "benches", "rust-toolchain.toml"]:
        src = ROOT / item
        dst = DEST / item
        if src.is_dir():
            shutil.copytree(src, dst)
        elif src.exists():
            shutil.copy2(src, dst)
    (DEST / "examples" / "angle3.rs").write_text(DRIVER)

    patch(DEST / "src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + ANGLE3_MOD)
    patch(DEST / "src/open/out_tail_tour/program.rs", "#![forbid(unsafe_code)]\n", "// staged research: B5 unsafe\n")
    patch(DEST / "src/open/out_tail_tour.rs", "fn copy_long_slice(", "pub(super) fn copy_long_slice(")
    patch(DEST / "src/open/out_tail_tour.rs", "pub(super) struct Arena {\n    next_page: Vec<u16>,\n}", "pub(super) struct Arena {\n    pub(super) next_page: Vec<u16>,\n}")
    patch(
        DEST / "src/open/out_tail_tour/program.rs",
        '''    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        self.emit(scratch, dst, kernels)
    }''',
        '''    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        match crate::angle3_probe::emit_mode() {
            crate::angle3_probe::EMIT_NT_REGCRC => self.emit_staged_regcrc::<true>(scratch, dst, kernels),
            crate::angle3_probe::EMIT_ORD_REGCRC => self.emit_staged_regcrc::<false>(scratch, dst, kernels),
            crate::angle3_probe::EMIT_DIRECT_FAST => self.emit_direct_fast(scratch, dst, kernels),
            _ => self.emit(scratch, dst, kernels),
        }
    }''' + FAST_EMIT_PATCH
    )
    print(f"Staged Angle 3 at {DEST}")

if __name__ == "__main__":
    main()
