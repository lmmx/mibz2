#![deny(unsafe_op_in_unsafe_fn)]
//! Variant 4: Parallel 48-bit magic-finder block dispatch composed with per-worker zero-`syms`
//! zero-`runs` fused block decoding (`Huff -> ChunkMtf -> OpenFold / SegmentedLL -> RLE1+CRC`)
//! and exact sequential chain verification.
//!
//! Reuses the 8-shift AVX2/scalar 48-bit magic `Finder` mechanism from `examples/par_scan.rs`
//! (proven exact on arbitrary payloads and false magics: the finder is a pure hint, and the
//! sequential joiner accepts a worker's result only at the exact bit offset and stream level
//! the sequential decoder reaches).

use crate::block_parse::{BLOCK_MAGIC, END_MAGIC};
use crate::decoder::{decode_one_item_fused, FusedConfig, ItemResult, WorkerScratch};
use mibz2::{Error, ErrorKind, Kernels};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

const MASK48: u64 = (1 << 48) - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) bit: u64,
    pub(crate) guessed_level: u32,
}

pub struct Finder {
    lo: [[u8; 16]; 3],
    hi: [[u8; 16]; 3],
    pair: Vec<u64>,
    avx2: bool,
}

impl Finder {
    pub fn detect() -> Self {
        let (mut lo, mut hi) = ([[0u8; 16]; 3], [[0u8; 16]; 3]);
        let mut pair = vec![0u64; 1 << 10];
        // We only need BLOCK_MAGIC candidates for worker dispatch (END_MAGIC is tiny and read
        // directly by the sequential chain verifier in nanoseconds).
        for s in 0..8u32 {
            let w = (BLOCK_MAGIC << (16 - s)).to_be_bytes();
            for j in 0..3 {
                lo[j][(w[j + 1] & 15) as usize] |= 1 << s;
                hi[j][(w[j + 1] >> 4) as usize] |= 1 << s;
            }
            let idx = (w[1] as usize) << 8 | w[2] as usize;
            pair[idx >> 6] |= 1 << (idx & 63);
        }
        #[cfg(target_arch = "x86_64")]
        let avx2 = std::is_x86_feature_detected!("avx2");
        #[cfg(not(target_arch = "x86_64"))]
        let avx2 = false;
        Self { lo, hi, pair, avx2 }
    }

    /// Scan `k in 0..limit` of `data` using AVX2 + scalar fallback, appending bit offsets to `out`.
    pub(crate) fn scan_prefix(&self, data: &[u8], limit: usize, out: &mut Vec<u64>) {
        if limit == 0 || data.len() < 6 {
            return;
        }
        let lim = limit.min(data.len() - 5);
        let mut pos = 0usize;
        #[cfg(target_arch = "x86_64")]
        if self.avx2 && lim > 35 {
            // SAFETY: `self.avx2` checked `is_x86_feature_detected!("avx2")`.
            pos = unsafe { self.scan_avx2(data, lim, out) };
        }
        self.scan_scalar(data, pos, lim, out);
    }

    /// Find all bit positions of `BLOCK_MAGIC` in `data`, guessing stream level from preceding
    /// `"BZh1..9"` headers as we scan in order.
    pub(crate) fn find_block_candidates(&self, data: &[u8]) -> Vec<Candidate> {
        if data.len() < 6 {
            return Vec::new();
        }
        let mut bits: Vec<u64> = Vec::new();
        let limit = data.len() - 5;
        self.scan_prefix(data, limit, &mut bits);

        // Assign guessed level from nearest preceding valid "BZh1..9" header right before a
        // byte-aligned block magic, carrying forward across blocks in a stream.
        let mut level = match data {
            [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => (l - b'0') as u32,
            _ => 9,
        };
        let mut cands = Vec::with_capacity(bits.len());
        for bit in bits {
            if bit >= 32 && (bit & 7) == 0 {
                let b = (bit / 8) as usize;
                if b >= 4
                    && data[b - 4] == b'B'
                    && data[b - 3] == b'Z'
                    && data[b - 2] == b'h'
                    && (b'1'..=b'9').contains(&data[b - 1])
                {
                    level = (data[b - 1] - b'0') as u32;
                }
            }
            cands.push(Candidate {
                bit,
                guessed_level: level,
            });
        }
        cands
    }

    #[inline(always)]
    fn verify_at(&self, data: &[u8], k: usize, out: &mut Vec<u64>) {
        // Read up to 7 bytes starting at k into a u64 (big-endian top 56 bits)
        let mut w = 0u64;
        let take = (data.len() - k).min(7);
        for i in 0..take {
            w |= (data[k + i] as u64) << (56 - 8 * i);
        }
        for s in 0..8u32 {
            if (k * 8 + s as usize) + 48 <= data.len() * 8
                && ((w >> (16 - s)) & MASK48) == BLOCK_MAGIC
            {
                out.push((k as u64) * 8 + s as u64);
            }
        }
    }

    pub(crate) fn scan_scalar(&self, data: &[u8], start: usize, limit: usize, out: &mut Vec<u64>) {
        for k in start..limit {
            let idx = (data[k + 1] as usize) << 8 | data[k + 2] as usize;
            if (self.pair[idx >> 6] >> (idx & 63)) & 1 != 0 {
                self.verify_at(data, k, out);
            }
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn scan_avx2(&self, data: &[u8], limit: usize, out: &mut Vec<u64>) -> usize {
        use std::arch::x86_64::*;
        let mask_lo = _mm256_set1_epi8(0x0f);
        let load_lut = |t: &[u8; 16]| -> __m256i {
            // SAFETY: t is 16 bytes.
            let v128 = unsafe { _mm_loadu_si128(t.as_ptr() as *const __m128i) };
            _mm256_broadcastsi128_si256(v128)
        };
        let lo0 = load_lut(&self.lo[0]);
        let hi0 = load_lut(&self.hi[0]);
        let lo1 = load_lut(&self.lo[1]);
        let hi1 = load_lut(&self.hi[1]);
        let lo2 = load_lut(&self.lo[2]);
        let hi2 = load_lut(&self.hi[2]);
        let zero = _mm256_setzero_si256();

        let mut k = 0usize;
        let ptr = data.as_ptr();
        while k + 35 <= data.len() && k + 32 <= limit {
            // SAFETY: k + 35 <= data.len(), so k+1..k+35 is in bounds.
            let b1 = unsafe { _mm256_loadu_si256(ptr.add(k + 1) as *const __m256i) };
            let b2 = unsafe { _mm256_loadu_si256(ptr.add(k + 2) as *const __m256i) };
            let b3 = unsafe { _mm256_loadu_si256(ptr.add(k + 3) as *const __m256i) };

            let m1 = _mm256_and_si256(
                _mm256_shuffle_epi8(lo0, _mm256_and_si256(b1, mask_lo)),
                _mm256_shuffle_epi8(hi0, _mm256_and_si256(_mm256_srli_epi16::<4>(b1), mask_lo)),
            );
            let m2 = _mm256_and_si256(
                _mm256_shuffle_epi8(lo1, _mm256_and_si256(b2, mask_lo)),
                _mm256_shuffle_epi8(hi1, _mm256_and_si256(_mm256_srli_epi16::<4>(b2), mask_lo)),
            );
            let m3 = _mm256_and_si256(
                _mm256_shuffle_epi8(lo2, _mm256_and_si256(b3, mask_lo)),
                _mm256_shuffle_epi8(hi2, _mm256_and_si256(_mm256_srli_epi16::<4>(b3), mask_lo)),
            );
            let m = _mm256_and_si256(_mm256_and_si256(m1, m2), m3);
            let mut hits = !(_mm256_movemask_epi8(_mm256_cmpeq_epi8(m, zero)) as u32);
            while hits != 0 {
                let tz = hits.trailing_zeros() as usize;
                hits &= hits - 1;
                self.verify_at(data, k + tz, out);
            }
            k += 32;
        }
        k
    }
}

enum WorkerOutcome {
    Ok {
        level: u32,
        end_bit: u64,
        crc: u32,
        bytes: Vec<u8>,
    },
    Err {
        level: u32,
        kind: ErrorKind,
    },
}

struct SharedMap {
    /// Completed speculative decodes keyed by `start_bit`.
    results: Mutex<HashMap<u64, WorkerOutcome>>,
    /// Signals main thread whenever a worker deposits a block or finishes.
    cv: Condvar,
    /// Number of active worker threads remaining.
    active_workers: AtomicUsize,
}

/// Parallel whole-stream `.bz2` decode using `threads` workers, AVX2 magic `Finder`,
/// per-worker zero-`syms` zero-`runs` fused block decode, and exact sequential chain verification.
/// Timing hook: run the serial finder once, return (candidates, elapsed ns).
pub fn time_finder(data: &[u8]) -> (usize, u64) {
    let f = Finder::detect();
    let t = std::time::Instant::now();
    let c = f.find_block_candidates(data);
    (c.len(), t.elapsed().as_nanos() as u64)
}

pub fn decode_parallel_fused<const CHUNK_POW2: usize>(
    data: &[u8],
    threads: usize,
    k: Kernels,
    cfg: FusedConfig,
) -> Result<Vec<u8>, Error> {
    decode_parallel_impl::<CHUNK_POW2, 1>(data, threads, k, cfg)
}

/// Matched parallel control using identical `Finder`, worker pool, and `OpenCells`,
/// but unfused per-worker `Vec<u16> syms` + `runs::front`.
pub fn decode_parallel_unfused(data: &[u8], threads: usize, k: Kernels) -> Result<Vec<u8>, Error> {
    decode_parallel_impl::<1024, 0>(data, threads, k, FusedConfig::default())
}

/// V7b equal-core parallel pool: V7b adaptive `u16` Runs + fused post-walk RLE1/CRC kernels
/// with bounded reorder window (`n_workers * 4`) and recycled `block_out` buffers.
pub fn decode_parallel_v7b<const CHUNK_POW2: usize>(
    data: &[u8],
    threads: usize,
    k: Kernels,
) -> Result<Vec<u8>, Error> {
    decode_parallel_impl::<CHUNK_POW2, 2>(data, threads, k, FusedConfig::default())
}

fn decode_parallel_impl<const CHUNK_POW2: usize, const MODE: u8>(
    data: &[u8],
    threads: usize,
    k: Kernels,
    cfg: FusedConfig,
) -> Result<Vec<u8>, Error> {
    let n_threads = threads.max(1);
    if n_threads == 1 || data.len() < 4096 {
        return match MODE {
            0 => crate::decoder::decode_stream_unfused_local(data, k, None),
            1 => crate::decoder::decode_stream_fused::<CHUNK_POW2>(data, k, cfg, None),
            _ => crate::decoder::decode_stream_v7::<CHUNK_POW2, true>(data, k, false, None),
        };
    }

    // Validate stream 0 header upfront before launching workers (matches exact Empty / NotBz2 errors).
    if data.is_empty() {
        return Err(Error {
            kind: ErrorKind::Empty,
            block: None,
            bit: Some(0),
        });
    }
    if !matches!(data, [b'B', b'Z', b'h', b'1'..=b'9', ..]) {
        return Err(Error {
            kind: ErrorKind::NotBz2,
            block: None,
            bit: Some(0),
        });
    }

    let finder = Finder::detect();
    let cands = finder.find_block_candidates(data);
    if cands.len() <= 1 {
        return match MODE {
            0 => crate::decoder::decode_stream_unfused_local(data, k, None),
            1 => crate::decoder::decode_stream_fused::<CHUNK_POW2>(data, k, cfg, None),
            _ => crate::decoder::decode_stream_v7::<CHUNK_POW2, true>(data, k, false, None),
        };
    }

    let n_workers = n_threads.min(cands.len());
    let next_idx = AtomicUsize::new(0);
    let joiner_idx = AtomicUsize::new(0);
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let window = if MODE == 2 {
        (n_workers * 4).max(8)
    } else {
        (n_workers * 8).max(16)
    };
    let shared = SharedMap {
        results: Mutex::new(HashMap::with_capacity(cands.len().min(window * 2))),
        cv: Condvar::new(),
        active_workers: AtomicUsize::new(n_workers),
    };
    let free_bufs: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

    let mut out = Vec::with_capacity(data.len().saturating_mul(4));

    std::thread::scope(|scope| {
        for _ in 0..n_workers {
            let cands_ref = &cands;
            let next_ref = &next_idx;
            let joiner_ref = &joiner_idx;
            let cancel_ref = &cancelled;
            let shared_ref = &shared;
            let free_ref = &free_bufs;
            scope.spawn(move || {
                let mut ws = WorkerScratch::default();
                loop {
                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                    if i >= cands_ref.len() || cancel_ref.load(Ordering::Acquire) {
                        break;
                    }
                    if i > joiner_ref.load(Ordering::Acquire) + window {
                        let mut guard = shared_ref.results.lock().unwrap();
                        while i > joiner_ref.load(Ordering::Acquire) + window
                            && !cancel_ref.load(Ordering::Acquire)
                        {
                            guard = shared_ref.cv.wait(guard).unwrap();
                        }
                        if cancel_ref.load(Ordering::Acquire) {
                            break;
                        }
                    }
                    let cand = cands_ref[i];
                    let mut block_out = if MODE == 2 {
                        let mut b = free_ref
                            .lock()
                            .unwrap()
                            .pop()
                            .unwrap_or_default();
                        b.clear();
                        b
                    } else {
                        Vec::new()
                    };
                    let decoded = match MODE {
                        0 => crate::decoder::decode_one_item_unfused_local(
                            data,
                            cand.bit,
                            cand.guessed_level,
                            k,
                            &mut ws,
                            &mut block_out,
                        ),
                        1 => decode_one_item_fused::<CHUNK_POW2>(
                            data,
                            cand.bit,
                            cand.guessed_level,
                            k,
                            cfg,
                            &mut ws,
                            &mut block_out,
                            None,
                        ),
                        _ => crate::decoder::decode_one_item_v7::<CHUNK_POW2, true>(
                            data,
                            cand.bit,
                            cand.guessed_level,
                            k,
                            false,
                            &mut ws,
                            &mut block_out,
                            None,
                        ),
                    };
                    let outcome = match decoded {
                        Ok(ItemResult::Block { end_bit, crc }) => WorkerOutcome::Ok {
                            level: cand.guessed_level,
                            end_bit,
                            crc,
                            bytes: block_out,
                        },
                        Ok(ItemResult::End { .. }) => WorkerOutcome::Err {
                            level: cand.guessed_level,
                            kind: ErrorKind::BadBlockMagic,
                        },
                        Err(kind) => WorkerOutcome::Err {
                            level: cand.guessed_level,
                            kind,
                        },
                    };
                    let mut guard = shared_ref.results.lock().unwrap();
                    guard.insert(cand.bit, outcome);
                    shared_ref.cv.notify_all();
                }
                shared_ref.active_workers.fetch_sub(1, Ordering::AcqRel);
                let _g = shared_ref.results.lock().unwrap();
                shared_ref.cv.notify_all();
            });
        }

        // Sequential chain verifier on main thread (exact stream/block/CRC/error order).
        let mut fallback_ws: Option<WorkerScratch> = None;
        let mut bit: u64 = 0;
        let mut first = true;
        let mut blocks: u64 = 0;
        let cand_bits: HashMap<u64, usize> =
            cands.iter().enumerate().map(|(i, c)| (c.bit, i)).collect();

        let res: Result<(), Error> = (|| {
            loop {
                let byte_pos = (bit / 8) as usize;
                let rem = data.get(byte_pos..).unwrap_or(&[]);
                if rem.is_empty() {
                    if first {
                        return Err(Error {
                            kind: ErrorKind::Empty,
                            block: None,
                            bit: Some(bit),
                        });
                    }
                    return Ok(());
                }
                let level = match rem {
                    [b'B', b'Z', b'h', l @ b'1'..=b'9', ..] => (l - b'0') as u32,
                    _ => {
                        return Err(Error {
                            kind: if first {
                                ErrorKind::NotBz2
                            } else {
                                ErrorKind::TrailingData
                            },
                            block: None,
                            bit: Some(bit),
                        });
                    }
                };
                first = false;
                bit += 32;
                let mut combined: u32 = 0;

                loop {
                    let at = bit;
                    let index = blocks;
                    // Check if `at` is an END_MAGIC directly (avoids waiting on any worker).
                    if at_magic(data, at, END_MAGIC) {
                        let base = (at / 8) as usize;
                        let slice = data.get(base..).unwrap_or(&[]);
                        let mut br = crate::bits::Bits::at(slice, at % 8);
                        let _m = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
                        let stored_crc = br.bits(32);
                        if br.overran() {
                            return Err(Error {
                                kind: ErrorKind::Truncated,
                                block: Some(index),
                                bit: Some(at),
                            });
                        }
                        if stored_crc != combined {
                            return Err(Error {
                                kind: ErrorKind::StreamCrc {
                                    stored: stored_crc,
                                    computed: combined,
                                },
                                block: Some(index),
                                bit: Some(at),
                            });
                        }
                        let end_bit = at + (br.bit_pos() - at % 8);
                        bit = end_bit.div_ceil(8) * 8;
                        break;
                    }

                    // If `at` was found by the Finder, wait for the worker's speculative result
                    // (also prune any stale false-magic results at bits < at to free memory).
                    let spec = if let Some(&ci) = cand_bits.get(&at) {
                        joiner_idx.store(ci, Ordering::Release);
                        let mut guard = shared.results.lock().unwrap();
                        shared.cv.notify_all();
                        loop {
                            if let Some(v) = guard.remove(&at) {
                                guard.retain(|&k_bit, _| k_bit >= at);
                                joiner_idx.store(ci + 1, Ordering::Release);
                                shared.cv.notify_all();
                                break Some(v);
                            }
                            if shared.active_workers.load(Ordering::Acquire) == 0 {
                                break None;
                            }
                            guard = shared.cv.wait(guard).unwrap();
                        }
                    } else {
                        None
                    };

                    match spec {
                        Some(WorkerOutcome::Ok {
                            level: w_level,
                            end_bit,
                            crc,
                            mut bytes,
                        }) if w_level == level => {
                            out.extend_from_slice(&bytes);
                            if MODE == 2 && bytes.capacity() <= (2 << 20) {
                                bytes.clear();
                                let mut f = free_bufs.lock().unwrap();
                                if f.len() < window {
                                    f.push(bytes);
                                }
                            }
                            combined = combined.rotate_left(1) ^ crc;
                            bit = end_bit;
                            blocks += 1;
                        }
                        Some(WorkerOutcome::Err {
                            level: w_level,
                            kind,
                        }) if w_level == level => {
                            return Err(Error {
                                kind,
                                block: Some(index),
                                bit: Some(at),
                            });
                        }
                        _ => {
                            // Missed candidate or mismatched guessed level: decode sequentially.
                            let ws = fallback_ws.get_or_insert_with(WorkerScratch::default);
                            match decode_one_item_fused::<CHUNK_POW2>(
                                data, at, level, k, cfg, ws, &mut out, None,
                            ) {
                                Ok(ItemResult::Block { end_bit, crc }) => {
                                    combined = combined.rotate_left(1) ^ crc;
                                    bit = end_bit;
                                    blocks += 1;
                                }
                                Ok(ItemResult::End {
                                    end_bit,
                                    stored_crc,
                                }) => {
                                    if stored_crc != combined {
                                        return Err(Error {
                                            kind: ErrorKind::StreamCrc {
                                                stored: stored_crc,
                                                computed: combined,
                                            },
                                            block: Some(index),
                                            bit: Some(at),
                                        });
                                    }
                                    bit = end_bit.div_ceil(8) * 8;
                                    break;
                                }
                                Err(kind) => {
                                    return Err(Error {
                                        kind,
                                        block: Some(index),
                                        bit: Some(at),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        })();

        // Signal any waiting workers to finish cleanly on completion or early error.
        cancelled.store(true, Ordering::Release);
        next_idx.store(cands.len(), Ordering::Relaxed);
        {
            let mut guard = shared.results.lock().unwrap();
            guard.clear();
            shared.cv.notify_all();
        }
        res
    })?;

    Ok(out)
}

#[inline(always)]
fn at_magic(data: &[u8], bit: u64, magic: u64) -> bool {
    if bit + 48 > (data.len() as u64) * 8 {
        return false;
    }
    let k = (bit / 8) as usize;
    let s = (bit % 8) as u32;
    let mut w = 0u64;
    let take = (data.len() - k).min(7);
    for i in 0..take {
        w |= (data[k + i] as u64) << (56 - 8 * i);
    }
    ((w >> (16 - s)) & MASK48) == magic
}
