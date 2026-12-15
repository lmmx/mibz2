//! Staged as `src/pooled/whole_pool.rs` by `stage.py` on top of unmodified HEAD sources.
//! Zero `unsafe` code; borrows `&[u8]`, enforces the scanner's `MAX_ITEM` cap and bounded
//! candidate table, validates the exact stream chain via shipped `Walk`, and assembles
//! into a fresh owned `Vec<u8>` via `whole::assemble` (or fallible online-guided growth).
#![forbid(unsafe_code)]

use super::{find_blocks, last_probe, Bits, Error, Fallback, Kernels, Pool, Walk};
use crate::{parallel, whole, ErrorKind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

const MIN_INPUT: usize = 8 << 20;
const SAMPLES: usize = 16;
const SAMPLE: usize = 32 << 10;
const MAX_ADVANCE_BITS: u64 = (crate::stream::MAX_ITEM as u64 - (1 << 20)) * 8;
/// Upper cap on any single fallible online growth jump (2 GiB), never aborting on failure.
const ECON_MAX_TARGET: usize = 2usize << 30;
/// Safety margin added to online output-size estimates (8%) to avoid a tiny trailing epoch.
const ECON_MARGIN_NUM: usize = 108;
const ECON_MARGIN_DEN: usize = 100;

/// Amortise starting a pool over four projected admission windows.
/// Purely a dispatch hint; never trusts candidate offsets or stream structure.
fn dense(data: &[u8]) -> bool {
    if data.len() < MIN_INPUT || !matches!(data, [b'B', b'Z', b'h', b'1'..=b'9', ..]) {
        return false;
    }
    let stride = data.len() / SAMPLES;
    let mut hits = Vec::with_capacity(parallel::POOL_WORKERS_FROM_TEN);
    for i in 0..SAMPLES {
        let start = i * stride;
        find_blocks(&data[start..start + SAMPLE], 0, SAMPLE, &mut hits);
        if hits.len() >= parallel::POOL_WORKERS_FROM_TEN {
            return true;
        }
    }
    false
}

fn workers_for(data: &[u8], threads: usize) -> Option<usize> {
    if threads < 10 || !dense(data) {
        return None;
    }
    parallel::pool_workers_here(threads, Kernels::detect())
}

/// Cap each speculative item view at the scanner's `MAX_ITEM` from its starting byte.
pub(super) fn item_bits(data: &[u8], bit: u64) -> Bits<'_> {
    let start = (bit / 8) as usize;
    let end = start
        .saturating_add(crate::stream::MAX_ITEM)
        .min(data.len());
    Bits::at(&data[..end], bit)
}

/// Bounded parallel block-magic discovery in disjoint stripes.
fn candidates(data: &[u8], workers: usize) -> Option<Vec<u64>> {
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    let stripe = last.div_ceil(workers).div_ceil(4).max(1) * 4;
    thread::scope(|scope| {
        let mut parts = Vec::with_capacity(workers);
        for t in 0..workers {
            let mut from = (t * stripe).min(last);
            let to = ((t + 1) * stripe).min(last);
            parts.push(
                thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        let limit = 64 + (to - from) / 1024;
                        let mut cands = Vec::new();
                        while from < to {
                            let end = (from + (64 << 10)).min(to);
                            find_blocks(data, from, end, &mut cands);
                            if cands.len() > limit {
                                return None;
                            }
                            from = end;
                        }
                        Some(cands)
                    })
                    .ok()?,
            );
        }
        let mut out = Vec::new();
        for part in parts {
            out.extend(part.join().ok()??);
        }
        Some(out)
    })
}

struct Halt<'p, 'd>(&'p Pool<&'d [u8]>);

impl Drop for Halt<'_, '_> {
    fn drop(&mut self) {
        self.0.halt();
    }
}

/// Estimate total decoded output bytes from observed progress `(emitted, consumed_bits, total_bytes)`.
/// Returns `None` if progress is too small to extrapolate reliably.
fn estimate_total_bytes(emitted: usize, consumed_bits: u64, total_bytes: usize) -> Option<usize> {
    let consumed_bytes = (consumed_bits / 8) as usize;
    if emitted == 0 || consumed_bytes < (64 << 10) || consumed_bytes >= total_bytes {
        return None;
    }
    let est = (emitted as u128)
        .saturating_mul(total_bytes as u128)
        .saturating_mul(ECON_MARGIN_NUM as u128)
        / ((consumed_bytes as u128).saturating_mul(ECON_MARGIN_DEN as u128));
    let est = usize::try_from(est).unwrap_or(ECON_MAX_TARGET);
    Some(est.min(ECON_MAX_TARGET))
}

fn assemble(
    data: &[u8],
    workers: usize,
    cands: Vec<u64>,
    shape: whole::Shape,
    econ: bool,
) -> Option<Vec<u8>> {
    let pool = Pool::from_candidates(data, workers, false, cands);
    let pool = &pool;
    let kernels = Kernels::detect();
    thread::scope(|s| {
        let _halt = Halt(pool);
        for worker in 0..workers {
            thread::Builder::new()
                .spawn_scoped(s, move || pool.worker(kernels, worker))
                .ok()?;
        }
        let mut walk = Walk::default();
        let consumed_bits = AtomicUsize::new(0);
        let next = |spent: Vec<u8>| {
            if spent.capacity() != 0 {
                pool.give_back(usize::MAX, spent);
            }
            let before = walk.bit;
            match walk.next(pool) {
                Ok(Some(done)) if done.end - before < MAX_ADVANCE_BITS => {
                    consumed_bits.store((walk.bit as usize).min(usize::MAX), Ordering::Relaxed);
                    Some(Ok(done.bytes))
                }
                Ok(None) => None,
                Ok(Some(_)) | Err(Fallback) => Some(Err(Error::new(ErrorKind::Cancelled))),
            }
        };
        if econ {
            let total = data.len();
            whole::assemble_guided(shape, next, |emitted| {
                estimate_total_bytes(emitted, consumed_bits.load(Ordering::Relaxed) as u64, total)
            })
            .ok()
        } else {
            whole::assemble(shape, next).ok()
        }
    })
}

/// Shipped dispatch predicate (no override): pools only on dense >= 8 MiB inputs at >= 10T
/// on the measured unpinned i9 cell; falls back cleanly to shipped `decode_parallel`.
pub fn decode(data: &[u8], threads: usize, econ: bool) -> Result<(Vec<u8>, bool), Error> {
    if let Some(bytes) = workers_for(data, threads).and_then(|workers| {
        let shape = whole::Shape::for_input(data.len());
        assemble(data, workers, candidates(data, workers)?, shape, econ)
    }) {
        return Ok((bytes, true));
    }
    crate::decode_parallel(data, threads).map(|v| (v, false))
}

/// Engineering/test helper with explicit worker and copier override (never used by physical
/// i9 arms; lets local VM tests and `RLIMIT_AS` probes exercise the pool path deterministically).
pub fn decode_forced(
    data: &[u8],
    threads: usize,
    force_workers: usize,
    force_copiers: Option<usize>,
    econ: bool,
) -> Result<(Vec<u8>, bool), Error> {
    let mut shape = whole::Shape::for_input(data.len());
    if let Some(c) = force_copiers {
        shape.copiers = c;
    }
    if let Some(bytes) = candidates(data, force_workers)
        .and_then(|cands| assemble(data, force_workers, cands, shape, econ))
    {
        return Ok((bytes, true));
    }
    crate::decode_parallel_shaped(data, threads, shape).map(|v| (v, false))
}

/// Streaming `decode_parallel` paired with the same fallible online-estimated growth,
/// using compressed bytes fed to the decoder as the progress numerator.
pub fn decode_stock_econ(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    let shape = whole::Shape::for_input(data.len());
    let dec = crate::StreamDecoder::new(
        threads,
        parallel::SLOTS_PER_THREAD * threads.max(1),
        Kernels::detect(),
    );
    let fed = AtomicUsize::new(0);
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
                fed.fetch_add(c.len(), Ordering::Relaxed);
            }
            dec.close();
        });
        let total = data.len();
        let res = whole::assemble_guided(
            shape,
            |spent| dec.read_block(spent).transpose(),
            |emitted| {
                // `fed` leads decoded blocks by up to the in-flight queue, so this is a
                // conservative lower bound on expansion ratio; fallible try_reserve_exact
                // still avoids intermediate doubling steps without risking OOM aborts.
                let consumed = fed.load(Ordering::Relaxed);
                estimate_total_bytes(emitted, (consumed as u64) * 8, total)
            },
        );
        dec.cancel();
        res
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn bz2(data: &[u8], level: u32) -> Vec<u8> {
        let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn estimate_bounds_and_monotonicity() {
        assert_eq!(estimate_total_bytes(0, 1 << 20, 10 << 20), None);
        assert_eq!(estimate_total_bytes(1 << 20, 1000, 10 << 20), None);
        assert_eq!(
            estimate_total_bytes(1 << 20, (10 << 20) * 8, 10 << 20),
            None
        );
        // 189.7 MB emitted after 22.6% of 47.4 MB -> ~905 MB with 8% margin
        let est = estimate_total_bytes(189_678_928, (10_716_000u64) * 8, 47_419_732).unwrap();
        assert!(est > 850_000_000 && est < 960_000_000, "est={est}");
        // Huge expansion ratio clamps cleanly at ECON_MAX_TARGET
        assert_eq!(
            estimate_total_bytes(100 << 20, (100 << 10) * 8, 100 << 20),
            Some(ECON_MAX_TARGET)
        );
    }

    #[test]
    fn forced_pool_and_econ_match_decode_on_mixed_and_corrupt() {
        let mut raw = Vec::new();
        for i in 0..350_000usize {
            raw.push(b"wikidata json entity label Q42 "[i % 31]);
        }
        let mut z = bz2(&raw, 1);
        z.extend_from_slice(&bz2(&raw[..120_000], 9));
        z.extend_from_slice(&bz2(b"", 9));
        z.extend_from_slice(&bz2(&vec![b'A'; 180_000], 1));
        let want = crate::decode(&z).unwrap();

        for econ in [false, true] {
            let (got, used) = decode_forced(&z, 2, 2, Some(2), econ).unwrap();
            assert!(used, "econ={econ} should use pool");
            assert_eq!(got, want, "econ={econ} bytes mismatch");
            assert_eq!(got.capacity(), got.len(), "econ={econ} should shrink");
        }
        let got_stock_econ = decode_stock_econ(&z, 2).unwrap();
        assert_eq!(got_stock_econ, want);

        // Corrupt middle byte must return exact same ErrorKind and block as decode()
        let mut bad = z.clone();
        let mid = bad.len() / 2;
        bad[mid] ^= 0x20;
        let seq_err = crate::decode(&bad).unwrap_err();
        for econ in [false, true] {
            let (err, _) = match decode_forced(&bad, 2, 2, Some(2), econ) {
                Err(e) => (e, false),
                Ok(_) => panic!("corrupt input must fail"),
            };
            assert_eq!(
                std::mem::discriminant(&err.kind),
                std::mem::discriminant(&seq_err.kind)
            );
            assert_eq!(err.block, seq_err.block);
        }
        let stock_err = decode_stock_econ(&bad, 2).unwrap_err();
        assert_eq!(
            std::mem::discriminant(&stock_err.kind),
            std::mem::discriminant(&seq_err.kind)
        );
        assert_eq!(stock_err.block, seq_err.block);
    }

    #[test]
    fn econ_underestimate_and_overestimate_recover_exact_bytes() {
        // First half incompressible (ratio ~1x), second half all zeros (ratio >100x):
        // triggers a severe online underestimate after epoch 1.
        let mut r = 0x1234_5678_9abc_def0u64;
        let mut first = Vec::with_capacity(200_000);
        for _ in 0..200_000 {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            first.push((r >> 24) as u8);
        }
        let mut z = bz2(&first, 1);
        z.extend_from_slice(&bz2(&vec![0u8; 2_500_000], 9));
        let want = crate::decode(&z).unwrap();
        let (got, _) = decode_forced(&z, 2, 2, Some(2), true).unwrap();
        assert_eq!(got, want);
        assert_eq!(got.capacity(), got.len());

        // Reverse: highly compressible first half -> overestimate -> shrink_to_fit.
        let mut z2 = bz2(&vec![0u8; 2_500_000], 9);
        z2.extend_from_slice(&bz2(&first, 1));
        let want2 = crate::decode(&z2).unwrap();
        let (got2, _) = decode_forced(&z2, 2, 2, Some(2), true).unwrap();
        assert_eq!(got2, want2);
        assert_eq!(got2.capacity(), got2.len());
    }
}
