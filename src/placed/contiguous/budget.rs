//! After one scan, select shape and capacity from already named spans.
//! Only the RLE1 plan and final chain ever establish a valid output.
use super::*;

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Budget {
    pub(super) capacity: usize,
    pub(super) workers: usize,
}

pub(super) fn budget(data: &[u8], bits: &[u64], levels: &[u32], workers: usize) -> Option<Budget> {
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
    // The estimate itself, never clamped to a reservation size: `attempt_within` bounds the
    // first reservation and grows past it only for a block whose exact size is known.
    let capacity = capacity.min(data.len().saturating_mul(24));
    let limit = if eof > weight as u64 { 8 } else { MAX_WORKERS };
    let workers = workers.clamp(1, limit).min(bits.len());
    Some(Budget { capacity, workers })
}

/// One speculative attempt into a single contiguous destination: the exact bytes of
/// `decode_parallel`, or `None` on any refusal (input, geometry, allocation, decode error),
/// whereupon the caller runs production for the result or the exact error.
///
/// The destination is first the whole estimate, reserved lazily zeroed (untouched pages cost
/// neither time nor resident memory), so an output past `reserve` (`MAX_OUTPUT` in
/// production, 1 GiB) is decoded in one epoch like any other. Only where that reservation
/// fails is the first one the estimate clamped to `reserve`, the reservation every attempt
/// accepted before had; the destination then grows past it for blocks of known size
/// (`attempt_within`). Either way an input accepted before is accepted with the same bytes.
pub(crate) fn attempt_budget(
    data: &[u8],
    workers: usize,
    reserve: usize,
) -> Option<(Vec<u8>, usize)> {
    attempt_with(
        data,
        workers,
        usize::MAX,
        |capacity| {
            crate::demand_zero::try_zeroed(capacity).or_else(|| {
                (capacity > reserve)
                    .then(|| crate::demand_zero::try_zeroed(reserve))
                    .flatten()
            })
        },
        reserve_past,
    )
}

/// `attempt_budget` with its first reservation the estimate clamped to `reserve` alone, and
/// a hard bound `limit` on the destination. The estimate is not compared with `limit`,
/// since a smaller output may still fit; the attempt is refused only when a block whose
/// exact size is known would end past it.
pub(crate) fn attempt_within(
    data: &[u8],
    workers: usize,
    reserve: usize,
    limit: usize,
) -> Option<(Vec<u8>, usize)> {
    attempt_with(
        data,
        workers,
        limit,
        |capacity| crate::demand_zero::try_zeroed(capacity.min(reserve).min(limit)),
        reserve_past,
    )
}

/// The attempt into a first destination `first(estimate)`, bounded by `limit`. Where the
/// next block does not fit it (the first reservation was clamped, or a run-heavy block
/// expanded past its share of the estimate), the epoch has joined with that block planned
/// and unwritten: the destination grows by a fallible reservation to at least the end of
/// that block (to the estimate where the estimate is larger, else by half, at most to the
/// output `State::projected` expects), and the next epoch continues from the same plans. No
/// block is decoded twice and no written prefix is discarded. Growth in place initialises its
/// new bytes on this thread, so it is the fallback, not the route: `attempt_budget` reserves the
/// whole estimate first, and where the output is expected to pass twice that (a highly
/// repetitive input, whose compressed bytes say little of its size) the destination goes
/// straight to the projection, lazily zeroed. `extend(dst, at, n)` makes `dst` `n` bytes by a
/// fallible reservation, keeping its first `at`, or leaves it unchanged on failure; where it
/// fails, `grow_toward` retries smaller, down to the end of the waiting block.
fn attempt_with(
    data: &[u8],
    workers: usize,
    limit: usize,
    first: impl FnOnce(usize) -> Option<Vec<u8>>,
    mut extend: impl FnMut(&mut Vec<u8>, usize, usize) -> Option<()>,
) -> Option<(Vec<u8>, usize)> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut slab = slab(workers, bits.len());
    let mut decode = Decode::new(data, &bits, 1, slab.frames())?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    let mut dst = first(shape.capacity.min(limit))?;
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let mut carry = State::fresh(bits.len());
    let mut at = 0;
    loop {
        #[cfg(all(test, not(miri)))]
        EPOCHS.with(|c| c.set(c.get() + 1));
        let end = dst.len();
        let state = decode.epoch(carry.rebind(&mut dst[at..]))?;
        at = end - state.tail.len();
        let need = state.need;
        // (no destination is referenced past this point: the joined epoch's plans and buffers
        // are carried, and the block waiting at `at` has not been written)
        carry = state.rebind(&mut []);
        if need == 0 {
            break;
        }
        let want = at.checked_add(need)?;
        if want > limit {
            return None;
        }
        let projected = at.saturating_add(carry.projected());
        let grown = if shape.capacity > end {
            shape.capacity
        } else if projected / 2 >= end {
            // (lazily zeroed by `reserve_past`, so a size past the output costs address space
            // alone, which this bounds)
            projected.min(end.saturating_mul(4).max(MAX_OUTPUT))
        } else {
            end.saturating_add(end / 2).min(projected)
        };
        grow_toward(&mut dst, at, want, grown.max(want).min(limit), &mut extend)?;
    }
    drop(carry);
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((dst, shape.workers))
}

/// `dst` made `n` bytes, its first `at` (all that is written) kept: where that is at most half
/// of `n`, a fresh lazily zeroed reservation with the prefix copied into it (each copy follows
/// at least a doubling, so together they stay linear in the output), else, or where that
/// fails, `grow`. Unchanged where the reservation fails.
fn reserve_past(dst: &mut Vec<u8>, at: usize, n: usize) -> Option<()> {
    if at <= n / 2 {
        if let Some(mut fresh) = crate::demand_zero::try_zeroed(n) {
            fresh[..at].copy_from_slice(&dst[..at]);
            *dst = fresh;
            return Some(());
        }
    }
    super::grow(dst, n)
}

/// Make `dst`, written up to `at`, `target` bytes long or, where that fallible reservation
/// fails, the largest size that succeeds as the extension past `want` (the end of the waiting block, at most
/// `target`) is halved. The fallback is reached when the whole estimate could not be
/// reserved, which is where growing straight back to the estimate is likely to fail too:
/// an address space with room for the output but not the estimate then completes the
/// decode over more epochs instead of refusing it whole and decoding it again. `None` only
/// where `want` itself cannot be reserved, with `dst` unchanged; at most one reservation
/// attempt per bit of the extension.
fn grow_toward(
    dst: &mut Vec<u8>,
    at: usize,
    want: usize,
    mut target: usize,
    extend: &mut impl FnMut(&mut Vec<u8>, usize, usize) -> Option<()>,
) -> Option<()> {
    loop {
        if extend(dst, at, target).is_some() {
            return Some(());
        }
        if target <= want {
            return None;
        }
        target = want + (target - want) / 2;
    }
}

impl State<'_, '_> {
    /// The bytes expected from the first unassigned block on: the exact lengths of the blocks
    /// planned, and for each one not yet planned the longest of those
    fn projected(&self) -> usize {
        let (mut sum, mut longest, mut unplanned) = (0usize, 0, 0);
        for plan in &self.plans[self.front..] {
            match plan {
                Some(p) => {
                    sum = sum.saturating_add(p.len);
                    longest = longest.max(p.len);
                }
                None => unplanned += 1,
            }
        }
        sum.saturating_add(longest.saturating_mul(unplanned))
    }
}

/// `attempt_within` (no hard limit) whose growth reservations succeed only up to `cap`
/// bytes, as in an address space too small for the estimate (tests only)
#[cfg(all(test, not(miri)))]
fn attempt_capped(
    data: &[u8],
    workers: usize,
    reserve: usize,
    cap: usize,
) -> Option<(Vec<u8>, usize)> {
    attempt_with(
        data,
        workers,
        usize::MAX,
        |capacity| crate::demand_zero::try_zeroed(capacity.min(reserve)),
        |dst, at, n| (n <= cap).then(|| reserve_past(dst, at, n)).flatten(),
    )
}

/// Benchmarks: the direct contiguous attempt wherever this runs, whatever the dispatch would
/// admit, with production (`decode_parallel_shaped`) deciding any refusal, as
/// `decode_parallel_direct` and `decode_parallel` do together; `reserve` and `limit` as
/// `attempt_within`. Returns the output and whether production decoded it after a refusal.
/// `limit = reserve = MAX_OUTPUT` is the attempt before growth (a refusal at the first block
/// past the first reservation); `limit = usize::MAX` with `reserve = MAX_OUTPUT` forces the
/// growth fallback; `reserve = limit = usize::MAX` is `attempt_budget` where the estimate
/// can be reserved. `limit = 0` skips the attempt: production alone.
#[doc(hidden)]
pub fn decode_direct_within(
    data: &[u8],
    threads: usize,
    reserve: usize,
    limit: usize,
) -> Result<(Vec<u8>, bool), Error> {
    let attempt = (limit > 0).then(|| attempt_within(data, threads, reserve, limit));
    match attempt.flatten() {
        Some((out, _)) => Ok((out, false)),
        None => {
            crate::decode_parallel_shaped(data, threads, crate::whole::Shape::for_input(data.len()))
                .map(|out| (out, true))
        }
    }
}

#[cfg(all(test, not(miri)))]
thread_local! {
    /// The epochs `attempt_within` ran on this thread (tests only)
    static EPOCHS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `f`'s result and the epochs `attempt_within` ran on this thread while it ran (tests only)
#[cfg(all(test, not(miri)))]
fn epochs<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = EPOCHS.with(|c| c.get());
    let t = f();
    (t, EPOCHS.with(|c| c.get()) - before)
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
    if let Some(out) = attempt_within(data, workers, MAX_OUTPUT, limit) {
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
    let mut none = Slab::new(0);
    let dec = Decode::new(data, &bits, 1, none.frames())?;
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

    /// A hard limit refuses only an output that does not fit, wherever the estimate lies,
    /// and refuses it whole after writing a prefix.
    #[test]
    fn a_limit_below_the_output_refuses_whole() {
        let raw = text(400_000);
        let enc = bzip2(&raw, "-9");
        for reserve in [MAX_OUTPUT, 1024, 0] {
            assert!(attempt_within(&enc, 4, reserve, raw.len() - 1).is_none());
            assert!(attempt_within(&enc, 4, reserve, 0).is_none());
            let (out, _) = attempt_within(&enc, 4, reserve, raw.len()).expect("fits exactly");
            assert_eq!(out, raw);
        }
    }

    /// Owner direction, 17 December 2026: an output larger than the first reservation
    /// (1 GiB in production, `MAX_OUTPUT`) was decoded into it, discarded at the first block
    /// that did not fit, and decoded again by production. With a small injected reservation
    /// the attempt is now accepted, byte for byte, within the one decode: production reserves
    /// the whole estimate at once (one epoch), and the clamped reservation, its fallback,
    /// grows over more than one epoch of the same plans. Nothing falls back to production.
    #[test]
    fn a_small_reservation_grows_within_one_decode() {
        let raw = text(450_000);
        let mut runs = raw.clone();
        // a run-heavy block expands far past its share of the estimate
        runs.extend(vec![b'x'; 3 << 20]);
        runs.extend_from_slice(&raw[..12_345]);
        for (raw, level) in [(&raw, "-1"), (&raw, "-9"), (&runs, "-1"), (&runs, "-9")] {
            let enc = bzip2(raw, level);
            let heavy = raw.len() > 450_000;
            for reserve in [0, 1, 4096, 150_000, raw.len() / 2, raw.len() - 1] {
                for workers in [1, 3, 10] {
                    let what = format!("{level} reserve {reserve} workers {workers}");
                    let (got, n) = epochs(|| attempt_within(&enc, workers, reserve, usize::MAX));
                    let (out, _) = got.expect("accepted after growing");
                    assert!(out == *raw, "{what}");
                    assert!(n >= 2, "{what}: {n} epochs");
                    let (got, n) = epochs(|| attempt_budget(&enc, workers, reserve));
                    assert!(got.expect("accepted").0 == *raw, "{what}");
                    // the estimate is an upper bound except past a run-heavy block's share
                    assert!(heavy || n == 1, "{what}: {n} epochs");
                }
            }
        }
    }

    /// Below 1 GiB too the estimate can fall short, and the shipped attempt was then refused
    /// and the input decoded again. A repetitive input's (many short blocks, each expanding
    /// far past 24 times its compressed bytes) holds none or few of its blocks: the
    /// projection from the planned blocks reserves the rest at once, in one growth. One whose
    /// last blocks pass their share grows only by what those blocks need.
    #[test]
    fn an_estimate_below_the_output_grows_to_the_projection() {
        let pattern: Vec<u8> = b"abcdefghij"
            .iter()
            .copied()
            .cycle()
            .take(900_000)
            .collect();
        let one = bzip2(&pattern, "-1");
        let block = 100_000 - 19;
        // once, the estimate is shorter than a block; repeated, it holds one or two
        for (copies, holds) in [(1, 0), (40, 1)] {
            let (pattern, enc) = (pattern.repeat(copies), one.repeat(copies));
            for workers in [1, 3, 10] {
                let (_, capacity, _) = projected(&enc, workers).expect("a budget");
                assert_eq!((capacity / block).min(1), holds, "capacity {capacity}");
                let (got, n) = epochs(|| attempt_budget(&enc, workers, MAX_OUTPUT));
                assert!(got.expect("accepted").0 == pattern, "workers {workers}");
                assert_eq!(n, 2, "workers {workers}");
                // refused at the projection, it still completes at the output's own size
                let cap = pattern.len();
                let (out, _) = attempt_capped(&enc, workers, 0, cap).expect("retried");
                assert!(out == pattern, "workers {workers} capped");
            }
        }
    }

    /// A growth reservation that fails (an address space with room for the output but not
    /// for the estimate) is retried at halving sizes down to the end of the waiting block:
    /// the decode completes byte for byte whenever the output itself can be reserved, and
    /// is refused whole only when it cannot.
    #[test]
    fn a_refused_growth_retries_down_to_the_waiting_block() {
        let raw = text(450_000);
        let mut runs = raw.clone();
        runs.extend(vec![b'x'; 3 << 20]);
        runs.extend_from_slice(&raw[..12_345]);
        for (raw, level) in [(&raw, "-1"), (&raw, "-9"), (&runs, "-1"), (&runs, "-9")] {
            let enc = bzip2(raw, level);
            for workers in [1, 3, 10] {
                let Some((_, capacity, _)) = projected(&enc, workers) else {
                    continue;
                };
                for reserve in [0, 4096, raw.len() / 3] {
                    let what = format!("{level} workers {workers} reserve {reserve}");
                    let caps = [raw.len(), raw.len() + 1, raw.len() + 70_000, capacity - 1];
                    for cap in caps.into_iter().filter(|&c| c >= raw.len()) {
                        let (got, n) = epochs(|| attempt_capped(&enc, workers, reserve, cap));
                        let (out, _) = got.unwrap_or_else(|| panic!("{what} cap {cap}"));
                        assert!(out == *raw, "{what} cap {cap}");
                        assert!(n >= 2, "{what} cap {cap}: {n} epochs");
                    }
                    assert!(attempt_capped(&enc, workers, reserve, raw.len() - 1).is_none());
                }
            }
        }
    }

    /// Every input the attempt accepted before (the estimate clamped to the reservation, a
    /// refusal at the first block that did not fit) is accepted now with the same first
    /// reservation, in the same single epoch, with the same bytes.
    #[test]
    fn inputs_accepted_before_keep_their_single_epoch() {
        let raw = text(300_000);
        let mut cases = Vec::new();
        for level in ["-1", "-5", "-9"] {
            cases.push(bzip2(&raw, level));
        }
        let mut two = bzip2(&raw, "-1");
        two.extend(bzip2(&raw[..1000], "-9"));
        cases.push(two);
        for enc in &cases {
            for workers in [1, 2, 4, 10] {
                let Some((_, capacity, _)) = projected(enc, workers) else {
                    continue;
                };
                for reserve in [MAX_OUTPUT, capacity, raw.len() + 1000] {
                    // the former attempt: one destination of min(estimate, reserve), no growth
                    let first = capacity.min(reserve);
                    let Some((before, w)) = attempt_within(enc, workers, reserve, first) else {
                        continue;
                    };
                    let (now, n) = epochs(|| attempt_budget(enc, workers, reserve));
                    assert_eq!(now, Some((before, w)));
                    assert_eq!(n, 1, "workers {workers} reserve {reserve}");
                }
            }
        }
    }
}
