//! Cache-eviction hints for completed dead output tiles on x86_64.
//!
//! Only compiled when the opt-in research feature `post-crc-clflushopt` is enabled.
//! Distinct from non-temporal stores (`_mm_stream_si128`, STOP #184): normal cacheable
//! stores and CRC reads remain 100% L1/L2-resident; only after a 32 KiB tile is written
//! and CRC-verified are its full, interior 64-byte cache lines hinted out of L1/L2/L3 so
//! dead write-once output does not evict reusable worker scratch past Comet Lake's
//! 2.0 MiB/worker L3 share.
//!
//! Uses stable `cpuid` (leaf 7, subleaf 0, EBX bit 23 = CLFLUSHOPT) and inline assembly
//! because Rust's `simd_x86_clflushopt` / `clflushopt_target_feature` are unstable on
//! Rust 1.99.1.

#[cfg(target_arch = "x86_64")]
use std::sync::atomic::{AtomicU8, Ordering};

#[cfg(target_arch = "x86_64")]
static CLFLUSHOPT_STATE: AtomicU8 = AtomicU8::new(0); // 0 = unknown, 1 = no, 2 = yes

/// Returns `true` when this CPU supports pipelined `clflushopt` at runtime.
#[cfg(target_arch = "x86_64")]
#[inline]
pub(crate) fn has_clflushopt() -> bool {
    match CLFLUSHOPT_STATE.load(Ordering::Relaxed) {
        2 => true,
        1 => false,
        _ => {
            let max_leaf = core::arch::x86_64::__cpuid(0).eax;
            // SAFETY: checked `max_leaf >= 7`; x86_64 guarantees CPUID availability.
            let supported = max_leaf >= 7
                && (core::arch::x86_64::__cpuid_count(7, 0).ebx & (1 << 23)) != 0;
            CLFLUSHOPT_STATE.store(if supported { 2 } else { 1 }, Ordering::Relaxed);
            supported
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
#[inline]
pub(crate) fn has_clflushopt() -> bool {
    false
}

/// Hints out all **full** 64-byte cache lines strictly contained inside `slice`.
///
/// Leading and trailing partial lines are deliberately skipped so adjacent tiles or
/// neighbouring blocks written concurrently by other workers are never flushed or
/// false-shared. Preserves architectural memory contents and coherence.
#[cfg(target_arch = "x86_64")]
#[inline]
pub(crate) fn flush_dead_lines(slice: &[u8]) {
    if slice.len() < 64 || !has_clflushopt() {
        return;
    }
    let start = slice.as_ptr() as usize;
    let end = start + slice.len();
    let aligned_start = (start + 63) & !63;
    let aligned_end = end & !63;
    if aligned_start >= aligned_end {
        return;
    }
    let mut p = aligned_start;
    while p < aligned_end {
        // SAFETY: `has_clflushopt()` verified CPUID.(EAX=7,ECX=0).EBX[23] == 1; `p` is
        // 64-byte aligned and `[p, p + 64)` lies strictly inside the live initialized
        // `&[u8]` slice. `clflushopt` preserves all memory bytes and cache coherence.
        // Omitting `readonly` keeps it ordered after the preceding tile writes and CRC reads.
        unsafe {
            core::arch::asm!(
                "clflushopt [{}]",
                in(reg) p as *const u8,
                options(nostack, preserves_flags),
            );
        }
        p += 64;
    }
}

#[cfg(not(target_arch = "x86_64"))]
#[inline]
pub(crate) fn flush_dead_lines(_slice: &[u8]) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flush_dead_lines_preserves_bytes_at_all_alignments() {
        let buf: Vec<u8> = (0..1024).map(|i| (i * 37 + 13) as u8).collect();
        let expected = buf.clone();
        for start in [0usize, 1, 31, 63, 64, 65] {
            for len in [0usize, 1, 63, 64, 65, 127, 128, 200, 512] {
                if start + len <= buf.len() {
                    flush_dead_lines(&buf[start..start + len]);
                }
            }
        }
        assert_eq!(buf, expected);
    }
}
