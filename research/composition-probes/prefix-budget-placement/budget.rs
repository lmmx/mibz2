//! After one scan, select shape and capacity from already named spans.
//! Only the RLE1 plan and final chain ever establish a valid output.
use super::*;

#[derive(Debug, Eq, PartialEq)]
struct Budget {
    capacity: usize,
    workers: usize,
}

fn budget(data: &[u8], bits: &[u64], levels: &[u32], workers: usize) -> Option<Budget> {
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

fn attempt_budget(data: &[u8], workers: usize, limit: usize) -> Option<(Vec<u8>, usize)> {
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

/// Direct measurement and refusal tests. Zero workers in the result
/// denotes full recovery through the public API.
pub fn probe(
    data: &[u8],
    threads: usize,
    workers: usize,
    limit: usize,
) -> Result<(Vec<u8>, usize), Error> {
    if let Some(out) = attempt_budget(data, workers, limit) {
        return Ok(out);
    }
    crate::decode_parallel(data, threads).map(|out| (out, 0))
}

/// Production-compatible dispatch in this overlay only. No private
/// override is used by this entry point.
pub fn guarded(data: &[u8], threads: usize) -> Result<(Vec<u8>, usize), Error> {
    if crate::parallel::pool_workers_here(threads, Kernels::detect()).is_some() {
        probe(data, threads, threads, MAX_OUTPUT)
    } else {
        crate::decode_parallel(data, threads).map(|out| (out, 0))
    }
}

/// Separate, untimed check of the projections at any requested width.
pub fn projected(data: &[u8], workers: usize) -> Option<(usize, usize, usize)> {
    let bits = candidates(data, workers.clamp(1, MAX_WORKERS))?;
    let dec = Decode::new(data, &bits, 1)?;
    let v = budget(data, &bits, &dec.levels, workers)?;
    Some((bits.len(), v.capacity, v.workers))
}
