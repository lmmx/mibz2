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
#[cfg(feature = "direct-persistent-scope")]
fn scan_stripe(data: &[u8], i: usize, width: usize, last: usize) -> Option<Vec<u64>> {
    let mut v = Vec::new();
    let mut start = i * width;
    let stop = (start + width).min(last);
    while start < stop {
        let end = (start + (64 << 10)).min(stop);
        find_blocks(data, start, end, &mut v);
        if v.len() > MAX_BLOCKS {
            return None;
        }
        start = end;
    }
    Some(v)
}

#[cfg(feature = "direct-persistent-scope")]
fn attempt_with(
    data: &[u8],
    workers: usize,
    limit: usize,
    first: impl FnOnce(usize) -> Option<Vec<u8>>,
    mut extend: impl FnMut(&mut Vec<u8>, usize, usize) -> Option<()>,
) -> Option<(Vec<u8>, usize)> {
    let workers = workers.clamp(1, MAX_WORKERS);
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    let width = last.div_ceil(workers).div_ceil(4).max(1) * 4;
    if workers == 1 {
        let bits = scan_stripe(data, 0, width, last)?;
        let mut decode = Decode::new(data, &bits, 1)?;
        let shape = budget(data, &bits, &decode.levels, 1)?;
        #[cfg(feature = "post-crc-clflushopt")]
        let flush_dead = shape.capacity >= FLUSH_FROM_BYTES;
        #[cfg(not(feature = "post-crc-clflushopt"))]
        let flush_dead = false;
        let mut dst = first(shape.capacity.min(limit))?;
        decode.decoders.resize_with(shape.workers, Decoder::default);
        let mut carry = State::fresh(bits.len());
        let mut at = 0;
        loop {
            #[cfg(all(test, not(miri)))]
            EPOCHS.with(|c| c.set(c.get() + 1));
            let end = dst.len();
            let state = decode.epoch_with_flush(carry.rebind(&mut dst[at..]), flush_dead)?;
            at = end - state.tail.len();
            let need = state.need;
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
                projected.min(end.saturating_mul(4).max(MAX_OUTPUT))
            } else {
                end.saturating_add(end / 2).min(projected)
            };
            grow_toward(&mut dst, at, want, grown.max(want).min(limit), &mut extend)?;
        }
        drop(carry);
        dst.truncate(at);
        dst.shrink_to_fit();
        return Some((dst, shape.workers));
    }

    // Run candidates() and epoch 0 inside one persistent thread scope (one spawn+join wave).
    // Reserve the upper bound of virtual space lazily (`demand_zero::try_zeroed` faults zero
    // untouched pages) so `Pool` borrows `&mut dst[..]` cleanly in 100% safe Rust without an
    // extra copy. If epoch 0 finishes with `need != 0` (rare destination growth fallback),
    // exit the scope cleanly and finish remaining epochs via `decode.epoch_with_flush`.
    let cap_est = data.len().saturating_mul(24).min(MAX_OUTPUT).min(limit);
    let mut dst = first(cap_est)?;
    #[cfg(feature = "post-crc-clflushopt")]
    let flush_dead = cap_est >= FLUSH_FROM_BYTES;
    #[cfg(not(feature = "post-crc-clflushopt"))]
    let flush_dead = false;
    let mut decoders: Vec<Decoder> = (0..workers).map(|_| Decoder::default()).collect();
    let dst_len = dst.len();
    let (res_bits, res_levels, res_shape, res_state) = {
        struct Shared<'a, 'o> {
            rem: usize,
            aborted: bool,
            ready: bool,
            parts: Vec<Option<Vec<u64>>>,
            bits: Vec<u64>,
            levels: Vec<u32>,
            shape: Option<Budget>,
            active_workers: usize,
            window: usize,
            #[cfg(feature = "direct-owner-affine")]
            soft_cap: usize,
            #[cfg(feature = "direct-owner-affine")]
            heavy_window: usize,
            #[cfg(any(feature = "direct-owner-affine", feature = "direct-scaling-stats"))]
            heavy: Vec<bool>,
            state: Option<State<'o>>,
            _m: std::marker::PhantomData<&'a ()>,
        }
        let shared = Mutex::new(Shared {
            rem: workers,
            aborted: false,
            ready: false,
            parts: (0..workers).map(|_| None).collect(),
            bits: Vec::new(),
            levels: Vec::new(),
            shape: None,
            active_workers: 0,
            window: 0,
            #[cfg(feature = "direct-owner-affine")]
            soft_cap: 0,
            #[cfg(feature = "direct-owner-affine")]
            heavy_window: 0,
            #[cfg(any(feature = "direct-owner-affine", feature = "direct-scaling-stats"))]
            heavy: Vec::new(),
            state: Some(State::fresh(0).rebind(&mut dst[..])),
            _m: std::marker::PhantomData,
        });
        let moved = Condvar::new();
        let k = Kernels::detect();
        #[cfg(feature = "direct-scaling-stats")]
        record_scope_wave();
        let run_shared = |wid: usize, decoder: &mut Decoder| {
            let scanned = catch_unwind(AssertUnwindSafe(|| scan_stripe(data, wid, width, last)));
            let Some(part) = (match scanned {
                Ok(Some(v)) => Some(v),
                _ => None,
            }) else {
                let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                sh.aborted = true;
                if let Some(st) = sh.state.as_mut() {
                    st.failed = true;
                }
                moved.notify_all();
                return;
            };
            // Store scan part and wait for primary thread to merge & compute budget.
            let (bits_ptr, levels_ptr, active_workers) = {
                let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                sh.parts[wid] = Some(part);
                sh.rem -= 1;
                if sh.rem == 0 && wid != 0 {
                    moved.notify_all();
                }
                if wid == 0 {
                    while sh.rem > 0 && !sh.aborted {
                        sh = moved.wait(sh).unwrap_or_else(|e| e.into_inner());
                    }
                    if sh.aborted {
                        return;
                    }
                    let mut bits = Vec::new();
                    for p in sh.parts.iter_mut() {
                        let part = p.take().unwrap();
                        if bits.len() + part.len() > MAX_BLOCKS {
                            sh.aborted = true;
                            moved.notify_all();
                            return;
                        }
                        bits.extend(part);
                    }
                    let mut level = 9;
                    let levels: Vec<u32> = bits
                        .iter()
                        .map(|&bit| {
                            if let Some(l) = header_level(data, bit) {
                                level = l;
                            }
                            level
                        })
                        .collect();
                    let Some(shape) = budget(data, &bits, &levels, workers) else {
                        sh.aborted = true;
                        moved.notify_all();
                        return;
                    };
                    let aw = shape.workers;
                    let count = bits.len();
                    let old_tail = mem::take(&mut sh.state.as_mut().unwrap().tail);
                    let mut fresh = State::fresh(count);
                    fresh.tail = &mut [];
                    // Rebind `old_tail` back into `fresh` (zero allocation beyond vectors).
                    let fresh_state = State {
                        tail: old_tail,
                        ..fresh
                    };
                    sh.state = Some(fresh_state);
                    sh.window = {
                        #[cfg(feature = "direct-owner-affine")]
                        {
                            aw * 6
                        }
                        #[cfg(not(feature = "direct-owner-affine"))]
                        {
                            aw * WINDOW_PER_WORKER
                        }
                    };
                    #[cfg(feature = "direct-owner-affine")]
                    {
                        sh.soft_cap = aw * 2;
                        sh.heavy_window = (aw * 2).max(16);
                    }
                    #[cfg(any(feature = "direct-owner-affine", feature = "direct-scaling-stats"))]
                    {
                        sh.heavy = heavy_flags(data, &bits);
                    }
                    sh.bits = bits;
                    sh.levels = levels;
                    sh.shape = Some(shape);
                    sh.active_workers = aw;
                    sh.ready = true;
                    moved.notify_all();
                } else {
                    while !sh.ready && !sh.aborted {
                        sh = moved.wait(sh).unwrap_or_else(|e| e.into_inner());
                    }
                    if sh.aborted {
                        return;
                    }
                }
                (
                    sh.bits.as_ptr(),
                    sh.levels.as_ptr(),
                    sh.active_workers,
                )
            };
            if wid >= active_workers {
                return;
            }
            let _ = (bits_ptr, levels_ptr);
            // Phase 2: worker loop using the SAME `shared` mutex & `moved` condvar!
            // Zero extra thread spawn, zero extra join, zero extra allocation.
            let mut local_buf: Option<Buffer> = None;
            loop {
                let job = {
                    let mut sh = shared.lock().unwrap();
                    #[cfg(feature = "direct-scaling-stats")]
                    {
                        sh.state.as_mut().unwrap().stats.mutex_locks += 1;
                    }
                    let can_admit = |sh: &Shared<'_, '_>, idx: usize| -> bool {
                        let st = sh.state.as_ref().unwrap();
                        if idx >= st.pending.len() || idx - st.front >= sh.window {
                            return false;
                        }
                        #[cfg(feature = "direct-owner-affine")]
                        if sh.heavy[idx] && st.pending_heavy >= sh.heavy_window {
                            return false;
                        }
                        true
                    };
                    loop {
                        let done = {
                            let st = sh.state.as_ref().unwrap();
                            st.failed || st.need != 0 || st.front == st.pending.len()
                        };
                        if done {
                            if let Some(b) = local_buf.take() {
                                let st = sh.state.as_mut().unwrap();
                                st.free.push(b);
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.buf_worker.push(wid);
                                    st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                                }
                            }
                            break None;
                        }
                        let i = sh.state.as_ref().unwrap().front;
                        let front_ready = sh.state.as_ref().unwrap().pending[i].is_some();
                        if front_ready {
                            #[cfg(feature = "direct-owner-affine")]
                            let defer = {
                                let st = sh.state.as_ref().unwrap();
                                st.owners[i] != wid
                                    && st.pending_count < sh.soft_cap
                                    && can_admit(&sh, st.next)
                            };
                            #[cfg(not(feature = "direct-owner-affine"))]
                            let defer = false;
                            if !defer {
                                #[cfg(any(feature = "direct-owner-affine", feature = "direct-scaling-stats"))]
                                let is_h = sh.heavy[i];
                                #[cfg(not(any(feature = "direct-owner-affine", feature = "direct-scaling-stats")))]
                                let is_h = false;
                                let st = sh.state.as_mut().unwrap();
                                let plan = st.plans[i].expect("buffer accompanies its plan");
                                if plan.len > st.tail.len() {
                                    st.need = plan.len;
                                    moved.notify_all();
                                    break None;
                                }
                                let buf = st.pending[i].take().unwrap();
                                #[cfg(feature = "direct-owner-affine")]
                                {
                                    st.pending_count -= 1;
                                    if is_h {
                                        st.pending_heavy -= 1;
                                    }
                                    #[cfg(feature = "direct-scaling-stats")]
                                    if st.owners[i] == wid {
                                        st.stats.owner_hits += 1;
                                    } else {
                                        st.stats.steals += 1;
                                    }
                                    st.owners[i] = usize::MAX;
                                }
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.pending_now -= 1;
                                    if is_h {
                                        st.pending_heavy_now -= 1;
                                    }
                                    let cap = buf.cap_bytes();
                                    st.pending_cap_bytes = st.pending_cap_bytes.saturating_sub(cap);
                                    st.stats.p2f_total += 1;
                                    if st.plan_worker[i] != wid {
                                        st.stats.p2f_diff += 1;
                                        st.stats.sum_p2f_diff_cap_bytes += cap as u64;
                                    }
                                }
                                let _ = is_h;
                                let (dst_s, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                                st.tail = tail;
                                st.front += 1;
                                #[cfg(feature = "direct-same-worker-sticky")]
                                let notify = st.waiters > 0;
                                #[cfg(not(feature = "direct-same-worker-sticky"))]
                                let notify = true;
                                if notify {
                                    #[cfg(feature = "direct-scaling-stats")]
                                    {
                                        st.stats.notify_calls += 1;
                                    }
                                    moved.notify_all();
                                } else {
                                    #[cfg(feature = "direct-scaling-stats")]
                                    {
                                        st.stats.notify_skipped += 1;
                                    }
                                }
                                break Some((Work::Finish(buf, dst_s, plan.crc), 0u64, 0u32));
                            }
                        }
                        let next = sh.state.as_ref().unwrap().next;
                        if can_admit(&sh, next) {
                            let bit = sh.bits[next];
                            let level = sh.levels[next];
                            let st = sh.state.as_mut().unwrap();
                            st.next += 1;
                            #[cfg(feature = "direct-same-worker-sticky")]
                            let buf = if let Some(b) = local_buf.take() {
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.stats.f2p_total += 1;
                                }
                                b
                            } else if let Some(b) = st.free.pop() {
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    let lw = st.buf_worker.pop().unwrap_or(wid);
                                    st.stats.f2p_total += 1;
                                    if lw != wid {
                                        st.stats.f2p_diff += 1;
                                    }
                                }
                                b
                            } else {
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.live_buffers += 1;
                                    st.stats.peak_live_buffers = st.stats.peak_live_buffers.max(st.live_buffers);
                                }
                                Buffer::default()
                            };
                            #[cfg(not(feature = "direct-same-worker-sticky"))]
                            let buf = if let Some(b) = st.free.pop() {
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    let lw = st.buf_worker.pop().unwrap_or(wid);
                                    st.stats.f2p_total += 1;
                                    if lw != wid {
                                        st.stats.f2p_diff += 1;
                                    }
                                }
                                b
                            } else {
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.live_buffers += 1;
                                    st.stats.peak_live_buffers = st.stats.peak_live_buffers.max(st.live_buffers);
                                }
                                Buffer::default()
                            };
                            break Some((Work::Plan(next, buf), bit, level));
                        }
                        #[cfg(feature = "direct-same-worker-sticky")]
                        {
                            sh.state.as_mut().unwrap().waiters += 1;
                        }
                        #[cfg(feature = "direct-scaling-stats")]
                        {
                            sh.state.as_mut().unwrap().stats.waits += 1;
                        }
                        sh = moved.wait(sh).unwrap();
                        #[cfg(feature = "direct-same-worker-sticky")]
                        {
                            sh.state.as_mut().unwrap().waiters -= 1;
                        }
                    }
                };
                let Some((work, bit, level)) = job else {
                    break;
                };
                match work {
                    Work::Plan(i, mut buf) => {
                        let planned = catch_unwind(AssertUnwindSafe(|| {
                            decoder.plan(data, bit, level, &mut buf, k)
                        }));
                        let Some(plan) = (match planned {
                            Ok(Some(p)) => Some(p),
                            _ => None,
                        }) else {
                            let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(st) = sh.state.as_mut() {
                                st.failed = true;
                            }
                            moved.notify_all();
                            break;
                        };
                        #[cfg(feature = "direct-same-worker-sticky")]
                        let imm = {
                            let mut sh = shared.lock().unwrap();
                            #[cfg(feature = "direct-scaling-stats")]
                            {
                                sh.state.as_mut().unwrap().stats.mutex_locks += 1;
                            }
                            let is_h = {
                                #[cfg(any(feature = "direct-owner-affine", feature = "direct-scaling-stats"))]
                                {
                                    sh.heavy[i]
                                }
                                #[cfg(not(any(feature = "direct-owner-affine", feature = "direct-scaling-stats")))]
                                {
                                    false
                                }
                            };
                            let st = sh.state.as_mut().unwrap();
                            st.plans[i] = Some(plan);
                            if !st.failed && st.need == 0 && i == st.front {
                                if plan.len <= st.tail.len() {
                                    let (dst_s, tail) =
                                        mem::take(&mut st.tail).split_at_mut(plan.len);
                                    st.tail = tail;
                                    st.front += 1;
                                    #[cfg(feature = "direct-scaling-stats")]
                                    {
                                        st.stats.p2f_total += 1;
                                        st.stats.fast_path += 1;
                                    }
                                    if st.waiters > 0 {
                                        #[cfg(feature = "direct-scaling-stats")]
                                        {
                                            st.stats.notify_calls += 1;
                                        }
                                        moved.notify_all();
                                    } else {
                                        #[cfg(feature = "direct-scaling-stats")]
                                        {
                                            st.stats.notify_skipped += 1;
                                        }
                                    }
                                    Some((buf, dst_s, plan.crc))
                                } else {
                                    #[cfg(feature = "direct-owner-affine")]
                                    {
                                        st.owners[i] = wid;
                                        st.pending_count += 1;
                                        if is_h {
                                            st.pending_heavy += 1;
                                        }
                                    }
                                    #[cfg(feature = "direct-scaling-stats")]
                                    {
                                        st.plan_worker[i] = wid;
                                        st.pending_now += 1;
                                        if is_h {
                                            st.pending_heavy_now += 1;
                                        }
                                        st.pending_cap_bytes += buf.cap_bytes();
                                        st.stats.peak_pending = st.stats.peak_pending.max(st.pending_now);
                                        st.stats.peak_pending_heavy = st.stats.peak_pending_heavy.max(st.pending_heavy_now);
                                        st.stats.peak_pending_cap_bytes = st.stats.peak_pending_cap_bytes.max(st.pending_cap_bytes);
                                    }
                                    let _ = is_h;
                                    st.pending[i] = Some(buf);
                                    if let Some(lb) = local_buf.take() {
                                        st.free.push(lb);
                                        #[cfg(feature = "direct-scaling-stats")]
                                        {
                                            st.buf_worker.push(wid);
                                            st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                                        }
                                    }
                                    st.need = plan.len;
                                    moved.notify_all();
                                    return;
                                }
                            } else {
                                #[cfg(feature = "direct-owner-affine")]
                                {
                                    st.owners[i] = wid;
                                    st.pending_count += 1;
                                    if is_h {
                                        st.pending_heavy += 1;
                                    }
                                }
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.plan_worker[i] = wid;
                                    st.pending_now += 1;
                                    if is_h {
                                        st.pending_heavy_now += 1;
                                    }
                                    st.pending_cap_bytes += buf.cap_bytes();
                                    st.stats.peak_pending = st.stats.peak_pending.max(st.pending_now);
                                    st.stats.peak_pending_heavy = st.stats.peak_pending_heavy.max(st.pending_heavy_now);
                                    st.stats.peak_pending_cap_bytes = st.stats.peak_pending_cap_bytes.max(st.pending_cap_bytes);
                                }
                                let _ = is_h;
                                st.pending[i] = Some(buf);
                                if i == st.front && st.waiters > 0 {
                                    #[cfg(feature = "direct-scaling-stats")]
                                    {
                                        st.stats.notify_calls += 1;
                                    }
                                    moved.notify_all();
                                }
                                None
                            }
                        };
                        #[cfg(feature = "direct-same-worker-sticky")]
                        if let Some((buf, dst_s, stored)) = imm {
                            let ok = matches!(
                                catch_unwind(AssertUnwindSafe(|| {
                                    buf.finish_with_hint(dst_s, k, flush_dead)
                                })),
                                Ok(Some(crc)) if crc == stored
                            );
                            if !ok {
                                let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                                if let Some(st) = sh.state.as_mut() {
                                    st.failed = true;
                                }
                                moved.notify_all();
                                break;
                            }
                            if let Some(old) = local_buf.replace(buf) {
                                let mut sh = shared.lock().unwrap();
                                let st = sh.state.as_mut().unwrap();
                                st.free.push(old);
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.stats.mutex_locks += 1;
                                    st.buf_worker.push(wid);
                                    st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                                }
                            }
                        }
                        #[cfg(not(feature = "direct-same-worker-sticky"))]
                        {
                            let mut sh = shared.lock().unwrap();
                            #[cfg(feature = "direct-scaling-stats")]
                            {
                                sh.state.as_mut().unwrap().stats.mutex_locks += 1;
                            }
                            let is_h = {
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    sh.heavy[i]
                                }
                                #[cfg(not(feature = "direct-scaling-stats"))]
                                {
                                    false
                                }
                            };
                            let st = sh.state.as_mut().unwrap();
                            st.plans[i] = Some(plan);
                            #[cfg(feature = "direct-scaling-stats")]
                            {
                                st.plan_worker[i] = wid;
                                st.pending_now += 1;
                                if is_h {
                                    st.pending_heavy_now += 1;
                                }
                                st.pending_cap_bytes += buf.cap_bytes();
                                st.stats.peak_pending = st.stats.peak_pending.max(st.pending_now);
                                st.stats.peak_pending_heavy = st.stats.peak_pending_heavy.max(st.pending_heavy_now);
                                st.stats.peak_pending_cap_bytes = st.stats.peak_pending_cap_bytes.max(st.pending_cap_bytes);
                            }
                            let _ = is_h;
                            st.pending[i] = Some(buf);
                            if i == st.front {
                                #[cfg(feature = "direct-scaling-stats")]
                                {
                                    st.stats.notify_calls += 1;
                                }
                                moved.notify_all();
                            }
                        }
                    }
                    Work::Finish(buf, dst_s, stored) => {
                        let ok = matches!(
                            catch_unwind(AssertUnwindSafe(|| {
                                buf.finish_with_hint(dst_s, k, flush_dead)
                            })),
                            Ok(Some(crc)) if crc == stored
                        );
                        if !ok {
                            let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(st) = sh.state.as_mut() {
                                st.failed = true;
                            }
                            moved.notify_all();
                            break;
                        }
                        #[cfg(feature = "direct-same-worker-sticky")]
                        if let Some(old) = local_buf.replace(buf) {
                            let mut sh = shared.lock().unwrap();
                            let st = sh.state.as_mut().unwrap();
                            st.free.push(old);
                            #[cfg(feature = "direct-scaling-stats")]
                            {
                                st.stats.mutex_locks += 1;
                                st.buf_worker.push(wid);
                                st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                            }
                        }
                        #[cfg(not(feature = "direct-same-worker-sticky"))]
                        {
                            let mut sh = shared.lock().unwrap();
                            let st = sh.state.as_mut().unwrap();
                            #[cfg(feature = "direct-scaling-stats")]
                            {
                                st.stats.mutex_locks += 1;
                                st.buf_worker.push(wid);
                            }
                            st.free.push(buf);
                            #[cfg(feature = "direct-scaling-stats")]
                            {
                                st.stats.peak_free = st.stats.peak_free.max(st.free.len());
                            }
                        }
                    }
                }
            }
        };
        std::thread::scope(|scope| {
            let (primary, others) = decoders.split_first_mut().unwrap();
            for (idx, decoder) in others.iter_mut().enumerate() {
                let wid = idx + 1;
                if std::thread::Builder::new()
                    .spawn_scoped(scope, move || run_shared(wid, decoder))
                    .is_err()
                {
                    let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                    sh.aborted = true;
                    if let Some(st) = sh.state.as_mut() {
                        st.failed = true;
                    }
                    moved.notify_all();
                    return;
                }
            }
            run_shared(0, primary);
        });
        let sh = shared.into_inner().ok()?;
        if sh.aborted {
            return None;
        }
        let st = sh.state?;
        #[cfg(feature = "direct-scaling-stats")]
        {
            let mut g = STATS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            g.p2f_total += st.stats.p2f_total;
            g.p2f_diff += st.stats.p2f_diff;
            g.f2p_total += st.stats.f2p_total;
            g.f2p_diff += st.stats.f2p_diff;
            g.fast_path += st.stats.fast_path;
            g.owner_hits += st.stats.owner_hits;
            g.steals += st.stats.steals;
            g.peak_pending = g.peak_pending.max(st.stats.peak_pending);
            g.peak_pending_heavy = g.peak_pending_heavy.max(st.stats.peak_pending_heavy);
            g.peak_free = g.peak_free.max(st.stats.peak_free);
            g.peak_live_buffers = g.peak_live_buffers.max(st.stats.peak_live_buffers);
            g.peak_pending_cap_bytes = g.peak_pending_cap_bytes.max(st.stats.peak_pending_cap_bytes);
            g.sum_p2f_diff_cap_bytes += st.stats.sum_p2f_diff_cap_bytes;
            g.notify_calls += st.stats.notify_calls;
            g.notify_skipped += st.stats.notify_skipped;
            g.mutex_locks += st.stats.mutex_locks;
            g.waits += st.stats.waits;
        }
        if st.failed {
            return None;
        }
        if st.need == 0 && (st.front != sh.bits.len() || !valid(data, &sh.bits, &st.plans)) {
            return None;
        }
        (sh.bits, sh.levels, sh.shape?, st)
    };
    #[cfg(all(test, not(miri)))]
    EPOCHS.with(|c| c.set(c.get() + 1));
    let mut at = dst_len - res_state.tail.len();
    let mut need = res_state.need;
    let mut carry = res_state.rebind(&mut []);
    if need != 0 {
        let mut decode = Decode {
            data,
            bits: &res_bits,
            levels: res_levels,
            decoders,
            k: Kernels::detect(),
        };
        decode.decoders.truncate(res_shape.workers);
        loop {
            let want = at.checked_add(need)?;
            if want > limit {
                return None;
            }
            let end = dst.len();
            let projected = at.saturating_add(carry.projected());
            let grown = if res_shape.capacity > end {
                res_shape.capacity
            } else if projected / 2 >= end {
                projected.min(end.saturating_mul(4).max(MAX_OUTPUT))
            } else {
                end.saturating_add(end / 2).min(projected)
            };
            grow_toward(&mut dst, at, want, grown.max(want).min(limit), &mut extend)?;
            #[cfg(all(test, not(miri)))]
            EPOCHS.with(|c| c.set(c.get() + 1));
            let end = dst.len();
            let state = decode.epoch_with_flush(carry.rebind(&mut dst[at..]), flush_dead)?;
            at = end - state.tail.len();
            need = state.need;
            carry = state.rebind(&mut []);
            if need == 0 {
                break;
            }
        }
    }
    drop(carry);
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((dst, res_shape.workers))
}

#[cfg(not(feature = "direct-persistent-scope"))]
fn attempt_with(
    data: &[u8],
    workers: usize,
    limit: usize,
    first: impl FnOnce(usize) -> Option<Vec<u8>>,
    mut extend: impl FnMut(&mut Vec<u8>, usize, usize) -> Option<()>,
) -> Option<(Vec<u8>, usize)> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    #[cfg(feature = "post-crc-clflushopt")]
    let flush_dead = shape.capacity >= FLUSH_FROM_BYTES;
    #[cfg(not(feature = "post-crc-clflushopt"))]
    let flush_dead = false;
    let mut dst = first(shape.capacity.min(limit))?;
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let mut carry = State::fresh(bits.len());
    let mut at = 0;
    loop {
        #[cfg(all(test, not(miri)))]
        EPOCHS.with(|c| c.set(c.get() + 1));
        let end = dst.len();
        let state = decode.epoch_with_flush(carry.rebind(&mut dst[at..]), flush_dead)?;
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

impl State<'_> {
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
