//! Research prototype (strictly outside `src/`) for output-memory reuse:
//! - Caller-owned 4 KiB & 2 MiB THP buffers (`OutputBuf`, `&mut [u8]`, `&mut Vec<u8>`)
//! - Process-local reclaimable 4 KiB & 2 MiB `MADV_HUGEPAGE` + `MADV_FREE` slab pools (`SlabPool` / `DecodedBuf`)
//!
//! Zero CPU-name gates, zero `src/` edits, strict error safety (never exposing unverified bytes).

pub mod slab;

use mibz2::placed::contiguous::try_decode_into;
use mibz2::Error;
use slab::{DecodedBuf, SlabBacking, SlabPool};
use std::fmt;
use std::sync::Arc;

/// Upper bound for speculative single-pass slab reservation (matches `src/placed/contiguous.rs`).
pub const MAX_SLAB_RESERVE: usize = 1 << 30;
const MIN_SLAB_RESERVE: usize = 2 << 20;

/// Estimate output reservation size from compressed input size.
/// Anonymous `mmap` demand-zeros lazily, so reserving headroom above actual decoded size
/// faults ONLY the pages actually written.
#[inline]
pub fn estimate_output_cap(data_len: usize) -> usize {
    data_len
        .saturating_mul(24)
        .max(MIN_SLAB_RESERVE)
        .min(MAX_SLAB_RESERVE)
}

/// Error returned when decoding into a fixed-capacity caller slice (`&mut [u8]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeSliceError {
    /// Destination slice was too small for the decoded output.
    /// Every byte written during the attempt has been scrubbed to zero.
    BufferTooSmall,
    /// Input was not a valid bzip2 stream (exact `Error` parity with `mibz2::decode`).
    /// Every byte written during the attempt has been scrubbed to zero.
    Decode(Error),
}

impl fmt::Display for DecodeSliceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeSliceError::BufferTooSmall => {
                write!(f, "destination slice is too small for decoded output")
            }
            DecodeSliceError::Decode(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for DecodeSliceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DecodeSliceError::BufferTooSmall => None,
            DecodeSliceError::Decode(e) => Some(e),
        }
    }
}

impl From<Error> for DecodeSliceError {
    fn from(e: Error) -> Self {
        DecodeSliceError::Decode(e)
    }
}

/// Decode a whole `.bz2` slice using a process-local reclaimable `SlabPool`,
/// returning a contiguous `DecodedBuf` (`Deref<Target = [u8]>`).
///
/// Error safety: on ANY error (corrupt block, bad block CRC, bad combined CRC, truncated,
/// trailing garbage), the speculative slab is dropped (`munmap`) immediately — never
/// returned to the caller or the pool — and the exact `mibz2::Error` is returned.
///
/// Returns `(buf, fallback_used)`.
pub fn decode_pooled(
    data: &[u8],
    threads: usize,
    pool: &Arc<SlabPool>,
) -> Result<(DecodedBuf, bool), Error> {
    let cap = estimate_output_cap(data.len());
    if let Some(mut slab) = pool.checkout(cap) {
        if let Some(n) = try_decode_into(data, slab.as_mut_slice(), threads) {
            return Ok((DecodedBuf::from_slab(slab, n, Arc::clone(pool)), false));
        }
        // Speculative placement failed (malformed input, false magic, >MAX_BLOCKS, or
        // expansion > cap). Drop (munmap) the slab immediately so zero unverified bytes
        // survive in the pool and untouched virtual pages are not faulted.
        drop(slab);
    }
    let out = mibz2::decode_parallel(data, threads)?;
    Ok((DecodedBuf::from_vec(out), true))
}

/// Decode a whole `.bz2` slice directly into a fixed-capacity caller slice `dst`.
///
/// Error safety: on ANY error (`BufferTooSmall` or `Decode(err)`), `dst` is scrubbed to
/// zero so no unverified bytes remain observable in `dst`.
pub fn decode_into_slice(
    data: &[u8],
    dst: &mut [u8],
    threads: usize,
) -> Result<(usize, bool), DecodeSliceError> {
    if let Some(n) = try_decode_into(data, dst, threads) {
        return Ok((n, false));
    }
    match mibz2::decode_parallel(data, threads) {
        Ok(out) => {
            if out.len() <= dst.len() {
                dst[..out.len()].copy_from_slice(&out);
                Ok((out.len(), true))
            } else {
                dst.fill(0);
                Err(DecodeSliceError::BufferTooSmall)
            }
        }
        Err(e) => {
            dst.fill(0);
            Err(DecodeSliceError::Decode(e))
        }
    }
}

/// Caller-owned reusable output buffer (either 4 KiB demand-zeroed or 2 MiB THP `SlabBacking`),
/// avoiding re-zeroing (`memset`) and page faults on repeat decodes while never exposing
/// unverified bytes on error.
pub struct OutputBuf {
    backing: OutputBacking,
    valid_len: usize,
}

enum OutputBacking {
    Slab {
        slot: Option<SlabBacking>,
        hugepage: bool,
    },
    Vec(Vec<u8>),
}

impl OutputBuf {
    pub fn new_4k() -> Self {
        Self {
            backing: OutputBacking::Slab {
                slot: None,
                hugepage: false,
            },
            valid_len: 0,
        }
    }

    pub fn new_thp() -> Self {
        Self {
            backing: OutputBacking::Slab {
                slot: None,
                hugepage: true,
            },
            valid_len: 0,
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        match &self.backing {
            OutputBacking::Slab { slot: Some(s), .. } => &s.as_slice()[..self.valid_len],
            OutputBacking::Slab { slot: None, .. } => &[],
            OutputBacking::Vec(v) => &v[..self.valid_len],
        }
    }

    pub fn len(&self) -> usize {
        self.valid_len
    }

    pub fn is_empty(&self) -> bool {
        self.valid_len == 0
    }

    pub fn clear(&mut self) {
        self.valid_len = 0;
    }

    fn ensure_cap(&mut self, min_cap: usize) -> Option<&mut [u8]> {
        match &mut self.backing {
            OutputBacking::Slab { slot, hugepage } => {
                let need_new = slot.as_ref().map_or(true, |s| s.capacity() < min_cap);
                if need_new {
                    *slot = SlabBacking::alloc(min_cap, *hugepage);
                }
                slot.as_mut().map(SlabBacking::as_mut_slice)
            }
            OutputBacking::Vec(v) => {
                if v.len() < min_cap {
                    v.resize(min_cap, 0);
                }
                Some(v.as_mut_slice())
            }
        }
    }

    fn scrub_and_reset(&mut self) {
        self.valid_len = 0;
        match &mut self.backing {
            OutputBacking::Slab { slot, .. } => {
                // Drop (munmap) on error so unverified bytes never survive and untouched
                // virtual pages are not faulted.
                *slot = None;
            }
            OutputBacking::Vec(v) => v.fill(0),
        }
    }
}

/// Decode a whole `.bz2` slice into a reusable caller-owned `OutputBuf`.
///
/// On repeat calls, warm pages are overwritten directly with zero `memset` and zero
/// output page faults. On ANY error, `out.as_slice()` is empty and dirty bytes are scrubbed.
pub fn decode_into_buf(
    data: &[u8],
    out: &mut OutputBuf,
    threads: usize,
) -> Result<(usize, bool), Error> {
    out.valid_len = 0;
    let cap = estimate_output_cap(data.len());
    if let Some(slice) = out.ensure_cap(cap) {
        if let Some(n) = try_decode_into(data, slice, threads) {
            out.valid_len = n;
            return Ok((n, false));
        }
    }
    match mibz2::decode_parallel(data, threads) {
        Ok(vec) => {
            let n = vec.len();
            if let Some(slice) = out.ensure_cap(n) {
                slice[..n].copy_from_slice(&vec);
                out.valid_len = n;
                Ok((n, true))
            } else {
                out.backing = OutputBacking::Vec(vec);
                out.valid_len = n;
                Ok((n, true))
            }
        }
        Err(e) => {
            out.scrub_and_reset();
            Err(e)
        }
    }
}

/// Decode a whole `.bz2` slice, appending verified bytes to `out: &mut Vec<u8>`.
/// On ANY error, `out` is truncated back to its original length; pre-existing bytes are untouched.
pub fn decode_into_vec(
    data: &[u8],
    out: &mut Vec<u8>,
    threads: usize,
) -> Result<(usize, bool), Error> {
    let initial_len = out.len();
    let cap = estimate_output_cap(data.len());
    if let Some(new_len) = initial_len.checked_add(cap) {
        if out.try_reserve(cap).is_ok() {
            out.resize(new_len, 0);
            if let Some(n) = try_decode_into(data, &mut out[initial_len..], threads) {
                out.truncate(initial_len + n);
                return Ok((n, false));
            }
            out.truncate(initial_len);
        }
    }
    match mibz2::decode_parallel(data, threads) {
        Ok(vec) => {
            let n = vec.len();
            out.extend_from_slice(&vec);
            Ok((n, true))
        }
        Err(e) => {
            out.truncate(initial_len);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    fn bzip2_encode(raw: &[u8], level: &str) -> Vec<u8> {
        let mut child = Command::new("bzip2")
            .args([level, "-c"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("bzip2 binary must be installed for tests");
        child.stdin.as_mut().unwrap().write_all(raw).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        out.stdout
    }

    fn synth_text(len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        let words = [
            b"the " as &[u8],
            b"quick ",
            b"brown ",
            b"fox ",
            b"jumps ",
            b"over ",
            b"lazy ",
            b"dog.\n",
            b"Q12345678 ",
            b"{\"id\":\"Q42\",\"type\":\"item\"}\n",
        ];
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        while out.len() < len {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let w = words[(seed as usize) % words.len()];
            out.extend_from_slice(w);
        }
        out.truncate(len);
        out
    }

    fn read_smaps_kb(key: &str) -> u64 {
        let text = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix(key) {
                if let Some(num) = rest.split_whitespace().next() {
                    if let Ok(v) = num.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
        0
    }

    #[test]
    fn exact_parity_across_all_reuse_modes_and_threads() {
        let a = synth_text(180_000);
        let b = synth_text(350_000);
        let empty = bzip2_encode(&[], "-9");
        let mut multi = bzip2_encode(&a, "-1");
        multi.extend_from_slice(&empty);
        multi.extend_from_slice(&bzip2_encode(&b, "-2"));
        let want_multi = [a.as_slice(), b.as_slice()].concat();

        let pools = [
            SlabPool::new(false, true, 512 << 20),
            SlabPool::new(true, true, 512 << 20),
            SlabPool::new(true, false, 512 << 20),
        ];

        for &(enc, want) in &[(&empty, &[][..]), (&multi, want_multi.as_slice())] {
            assert_eq!(mibz2::decode(enc).unwrap(), want);
            for t in [1, 2, 4] {
                for pool in &pools {
                    // First and repeat decode in same pool
                    for _ in 0..3 {
                        let (buf, _fb) = decode_pooled(enc, t, pool).unwrap();
                        assert_eq!(buf.as_slice(), want);
                        drop(buf);
                    }
                }
                // OutputBuf 4k and THP
                for mut ob in [OutputBuf::new_4k(), OutputBuf::new_thp()] {
                    for _ in 0..3 {
                        let (n, _) = decode_into_buf(enc, &mut ob, t).unwrap();
                        assert_eq!(n, want.len());
                        assert_eq!(ob.as_slice(), want);
                    }
                }
                // Caller slice
                let mut dst = vec![0xaa; want.len() + 64];
                let (n, _) = decode_into_slice(enc, &mut dst, t).unwrap();
                assert_eq!(n, want.len());
                assert_eq!(&dst[..n], want);
                // Caller vec with prefix
                let mut v = b"PREFIX:".to_vec();
                let (n, _) = decode_into_vec(enc, &mut v, t).unwrap();
                assert_eq!(n, want.len());
                assert_eq!(&v[..7], b"PREFIX:");
                assert_eq!(&v[7..], want);
            }
        }
    }

    #[test]
    fn adversarial_errors_never_expose_unverified_bytes() {
        let raw = synth_text(220_000);
        let enc = bzip2_encode(&raw, "-1");
        let mut two_stream = enc.clone();
        two_stream.extend_from_slice(&enc);

        let mut bad_inputs: Vec<Vec<u8>> = vec![
            vec![],
            b"not bzip2".to_vec(),
            b"BZh9".to_vec(),
            enc[..enc.len() / 2].to_vec(),
            enc[..enc.len() - 1].to_vec(),
        ];
        // Trailing garbage
        let mut trailing = enc.clone();
        trailing.extend_from_slice(b"GARBAGE");
        bad_inputs.push(trailing);
        // Corrupt mid-stream & tail CRC in 1-stream and 2-stream inputs
        for &off in &[12usize, enc.len() / 2, enc.len() - 2] {
            let mut d = enc.clone();
            d[off] ^= 0x40;
            bad_inputs.push(d);
        }
        let mut bad_stream2_crc = two_stream.clone();
        let last = bad_stream2_crc.len() - 2;
        bad_stream2_crc[last] ^= 0x40;
        bad_inputs.push(bad_stream2_crc);

        let pool = SlabPool::new(true, true, 512 << 20);
        let mut ob_4k = OutputBuf::new_4k();
        let mut ob_thp = OutputBuf::new_thp();

        // Prime pools and buffers with a valid decode first
        assert_eq!(decode_pooled(&enc, 4, &pool).unwrap().0.as_slice(), raw.as_slice());
        assert_eq!(decode_into_buf(&enc, &mut ob_4k, 4).unwrap().0, raw.len());
        assert_eq!(decode_into_buf(&enc, &mut ob_thp, 4).unwrap().0, raw.len());

        let needle = &raw[1024..1056];

        for (idx, bad) in bad_inputs.iter().enumerate() {
            let expected_err = mibz2::decode(bad).unwrap_err();

            // 1. Slab pool: exact Error parity, no DecodedBuf returned
            let err = decode_pooled(bad, 4, &pool).err().expect("must fail");
            assert_eq!(err, expected_err, "pooled case {idx}");

            // 2. OutputBuf 4k & THP: exact Error parity, as_slice() empty
            let err = decode_into_buf(bad, &mut ob_4k, 4).unwrap_err();
            assert_eq!(err, expected_err, "ob_4k case {idx}");
            assert!(ob_4k.as_slice().is_empty());

            let err = decode_into_buf(bad, &mut ob_thp, 4).unwrap_err();
            assert_eq!(err, expected_err, "ob_thp case {idx}");
            assert!(ob_thp.as_slice().is_empty());

            // 3. Fixed slice: exact Error parity, dst scrubbed (no plaintext needle survives)
            let mut dst = vec![0x5a; raw.len() * 2 + 1024];
            let err = decode_into_slice(bad, &mut dst, 4).unwrap_err();
            assert_eq!(err, DecodeSliceError::Decode(expected_err.clone()), "slice case {idx}");
            assert!(
                !dst.windows(needle.len()).any(|w| w == needle),
                "unverified plaintext survived in dst after error case {idx}"
            );
            assert!(dst.iter().all(|&b| b == 0), "dst not scrubbed on error case {idx}");

            // 4. Vec: exact Error parity, pre-existing prefix untouched, len unchanged
            let mut v = b"KEEP_PREFIX".to_vec();
            let err = decode_into_vec(bad, &mut v, 4).unwrap_err();
            assert_eq!(err, expected_err, "vec case {idx}");
            assert_eq!(v, b"KEEP_PREFIX");
        }

        // BufferTooSmall tests at multiple sizes: must scrub dst to zero
        for &cap in &[0usize, 1, 1024, raw.len() / 2, raw.len() - 1] {
            let mut dst = vec![0x77; cap];
            let err = decode_into_slice(&enc, &mut dst, 4).unwrap_err();
            assert_eq!(err, DecodeSliceError::BufferTooSmall);
            assert!(dst.iter().all(|&b| b == 0), "dst not scrubbed on BufferTooSmall({cap})");
        }

        // Pool and buffers remain completely healthy after all errors
        assert_eq!(decode_pooled(&enc, 4, &pool).unwrap().0.as_slice(), raw.as_slice());
        assert_eq!(decode_into_buf(&enc, &mut ob_4k, 4).unwrap().0, raw.len());
        assert_eq!(ob_4k.as_slice(), raw.as_slice());
        assert_eq!(decode_into_buf(&enc, &mut ob_thp, 4).unwrap().0, raw.len());
        assert_eq!(ob_thp.as_slice(), raw.as_slice());
    }

    #[test]
    fn madv_free_marks_lazy_free_in_smaps_rollup() {
        let pool = SlabPool::new(true, true, 256 << 20);
        let mut slab = pool.checkout(32 << 20).expect("alloc 32 MiB THP slab");
        // Touch every page so pages are resident
        for chunk in slab.as_mut_slice().chunks_mut(4096) {
            chunk[0] = 0x42;
        }
        let buf = DecodedBuf::from_slab(slab, 32 << 20, Arc::clone(&pool));
        drop(buf);
        let lazy_free_kb = read_smaps_kb("LazyFree:");
        assert!(
            lazy_free_kb >= 16_000,
            "expected LazyFree >= 16000 kB after MADV_FREE drop, got {lazy_free_kb} kB"
        );
        pool.shrink_to_fit();
    }
}
