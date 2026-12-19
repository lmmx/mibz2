//! After one scan, select shape and capacity from already named spans.
//! Only the RLE1 plan and final chain ever establish a valid output.
use super::*;

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Budget {
    pub(crate) capacity: usize,
    pub(crate) workers: usize,
}

pub(crate) fn budget(data: &[u8], bits: &[u64], levels: &[u32], workers: usize) -> Option<Budget> {
    if bits.is_empty() || bits.len() > MAX_BLOCKS || bits.len() != levels.len() {
        return None;
    }
    let eof = u64::try_from(data.len()).ok()?.checked_mul(8)?;
    let mut capacity = 0usize;
    let mut weight = 0usize;
    // Every offset is speculative, even if a plausible level precedes it.
    let mut first = header_level(data, bits[0]).is_some();
    for (i, (&start, &level)) in bits.iter().zip(levels).enumerate() {
        let end = bits.get(i + 1).copied().unwrap_or(eof);
        if end > eof || end <= start || !(1..=9).contains(&level) {
            return None;
        }
        let span = usize::try_from((end - start).div_ceil(8)).ok()?;
        let next = i + 1 == bits.len() || header_level(data, end).is_some();
        let estimate = if first && next { 4 } else { 24 };
        let share = (PER_BLOCK * level as usize).div_ceil(9);
        let charge = share.min(span.saturating_mul(estimate));
        capacity = capacity.saturating_add(charge);
        // Short or false magic cannot give a stream a full block's
        // weight. Weight in rows, compared with the compressed bits.
        weight = weight.saturating_add(charge.min(level as usize * 100_000));
        first = next;
    }
    let capacity = capacity.min(MAX_OUTPUT).min(data.len().saturating_mul(24));
    let limit = if eof > weight as u64 { 8 } else { MAX_WORKERS };
    let workers = workers.clamp(1, limit).min(bits.len());
    Some(Budget { capacity, workers })
}

/// One speculative attempt into a single contiguous destination: the exact bytes of
/// `decode_parallel`, or `None` on any refusal (input, geometry, allocation, decode error),
/// whereupon the caller runs production for the result or the exact error.
pub(crate) fn attempt_budget(
    data: &[u8],
    workers: usize,
    limit: usize,
) -> Option<(Vec<u8>, usize)> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > limit {
        return None;
    }
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;
    if state.need != 0 {
        return None;
    }
    let len = shape.capacity - state.tail.len();
    drop(state);
    dst.truncate(len);
    dst.shrink_to_fit();
    Some((dst, shape.workers))
}

/// Direct measurement and refusal tests (test builds only). Zero workers in the result
/// denotes full recovery through the public API.
#[cfg(all(test, not(miri)))]
fn probe(
    data: &[u8],
    threads: usize,
    workers: usize,
    limit: usize,
) -> Result<(Vec<u8>, usize), Error> {
    if let Some(out) = attempt_budget(data, workers, limit) {
        return Ok(out);
    }
    crate::decode_parallel_shaped(data, threads, crate::whole::Shape::for_input(data.len()))
        .map(|out| (out, 0))
}

/// The dispatch as the overlay had it (test builds only).
#[cfg(all(test, not(miri)))]
fn guarded(data: &[u8], threads: usize) -> Result<(Vec<u8>, usize), Error> {
    if crate::parallel::pool_workers_here(threads, Kernels::detect()).is_some() {
        probe(data, threads, threads, MAX_OUTPUT)
    } else {
        crate::decode_parallel(data, threads).map(|out| (out, 0))
    }
}

/// Separate, untimed check of the projections at any requested width (test builds only).
#[cfg(all(test, not(miri)))]
fn projected(data: &[u8], workers: usize) -> Option<(usize, usize, usize)> {
    let bits = candidates(data, workers.clamp(1, MAX_WORKERS))?;
    let dec = Decode::new(data, &bits, 1)?;
    let v = budget(data, &bits, &dec.levels, workers)?;
    Some((bits.len(), v.capacity, v.workers))
}

#[cfg(all(test, not(miri)))]
mod pooled_budget_tests;

#[cfg(all(test, not(miri)))]
mod tests {
    use super::*;
    use crate::placed::tests::{bzip2, text};

    fn production(data: &[u8]) -> Result<Vec<u8>, crate::Error> {
        crate::decode_parallel_shaped(data, 4, crate::whole::Shape::for_input(data.len()))
    }

    /// An accepted attempt is production's bytes exactly; a refused one leaves production
    /// to return its result or its exact error.
    fn same(data: &[u8], workers: usize) {
        if let Some((out, _)) = attempt_budget(data, workers, MAX_OUTPUT) {
            assert_eq!(
                Ok(out),
                production(data).map_err(|e| e.to_string()),
                "workers {workers}"
            );
        }
    }

    #[test]
    fn matches_production_across_widths_and_levels() {
        let raw = text(300_000);
        for level in ["-1", "-5", "-9"] {
            let enc = bzip2(&raw, level);
            for workers in [1, 2, 3, 4, 7, 10, 64] {
                let (out, _) = attempt_budget(&enc, workers, MAX_OUTPUT).expect("accepted");
                assert_eq!(out, raw);
            }
        }
        let mut two = bzip2(&raw, "-1");
        two.extend(bzip2(&raw[..1000], "-9"));
        let (out, _) = attempt_budget(&two, 4, MAX_OUTPUT).expect("two streams");
        assert_eq!(out.len(), raw.len() + 1000);
        assert!(out.ends_with(&raw[..1000]));
    }

    #[test]
    fn refuses_or_matches_on_malformed_input() {
        let raw = text(120_000);
        let enc = bzip2(&raw, "-1");
        assert!(attempt_budget(&[], 4, MAX_OUTPUT).is_none());
        assert!(attempt_budget(b"BZh9", 4, MAX_OUTPUT).is_none() || production(b"BZh9").is_ok());
        for cut in [1, 7, enc.len() / 3, enc.len() - 1] {
            assert!(attempt_budget(&enc[..enc.len() - cut], 4, MAX_OUTPUT).is_none());
        }
        for at in [10, enc.len() / 4, enc.len() / 2, enc.len() - 6] {
            let mut bad = enc.clone();
            bad[at] ^= 0x10;
            assert!(
                attempt_budget(&bad, 4, MAX_OUTPUT).is_none(),
                "flip at {at}"
            );
            same(&bad, 4);
        }
    }

    #[test]
    fn a_limit_below_the_output_refuses_whole() {
        let enc = bzip2(&text(400_000), "-9");
        assert!(attempt_budget(&enc, 4, 1024).is_none());
        assert!(attempt_budget(&enc, 4, 0).is_none());
    }
}
