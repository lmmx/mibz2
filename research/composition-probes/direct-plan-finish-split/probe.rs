//! Research-only probe module for `decoder-composition--direct-plan-finish-split`.
//! Staged into `src/placed/contiguous/split_probe.rs` on a clean copy of `29ce1ebc`
//! by `stage.py`. Zero `unsafe` code; never merged into `src/` without review.
#![forbid(unsafe_code)]

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Barrier;
use std::time::Instant;

/// Telemetry for one candidate block, measured without touching `dst` allocation noise
/// beyond a reusable warm block destination (so `finish_ns` isolates work, not faults;
/// fresh-output fault cost is measured separately in the end-to-end arms).
#[derive(Clone, Debug)]
pub struct BlockStat {
    pub index: usize,
    pub bit: u64,
    pub level: u32,
    pub in_bytes: usize,
    pub out_bytes: usize,
    pub is_program: bool,
    pub is_settled: bool,
    pub plan_ns: u64,
    pub finish_warm_ns: u64,
    pub finish_fresh_ns: u64,
    pub pre_len: usize,
    pub pre_cap: usize,
    pub runs_len: usize,
    pub prog_heap_bytes: usize,
    pub slots_bytes: usize,
    pub widths_bytes: usize,
    pub long_bytes: usize,
    pub segs_bytes: usize,
    pub arena_bytes: usize,
    pub tape_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinishSched {
    Atomic,
    Contiguous,
    Lpt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitMode {
    Strict,
    Elastic,
}

/// Measure every candidate block's Plan time, warm/fresh Finish time, and exact
/// Program / page-tape memory footprint on `29ce1ebc`.
pub fn measure_blocks(data: &[u8], workers: usize) -> Option<(Vec<BlockStat>, u64, usize)> {
    let t0 = Instant::now();
    let bits = candidates(data, workers.clamp(1, MAX_WORKERS))?;
    let scan_ns = t0.elapsed().as_nanos() as u64;
    let mut dec = Decode::new(data, &bits, 1)?;
    let shape = budget::budget_pub(data, &bits, &dec.levels, workers)?;
    let mut decoder = Decoder::default();
    let mut buf = Buffer::default();
    let mut warm_dst = vec![0u8; 2 * 1024 * 1024];
    let mut stats = Vec::with_capacity(bits.len());
    let mut plans = Vec::with_capacity(bits.len());
    let eof = (data.len() as u64).checked_mul(8)?;

    for i in 0..bits.len() {
        let start_bit = bits[i];
        let end_bit = bits.get(i + 1).copied().unwrap_or(eof);
        let in_bytes = ((end_bit - start_bit).div_ceil(8)) as usize;
        let tp = Instant::now();
        let plan = decoder.plan(data, start_bit, dec.levels[i], &mut buf, dec.k)?;
        let plan_ns = tp.elapsed().as_nanos() as u64;
        plans.push(Some(plan));

        let (is_program, slots_bytes, widths_bytes, long_bytes, segs_bytes, arena_bytes, tape_bytes) =
            buf.program_footprint();
        let prog_heap_bytes = slots_bytes + widths_bytes + long_bytes + segs_bytes + arena_bytes;
        let is_settled = buf.settled_crc.is_some();

        if warm_dst.len() < plan.len {
            warm_dst.resize(plan.len, 0);
        }
        let tfw = Instant::now();
        let crc_w = buf.finish(&mut warm_dst[..plan.len], dec.k)?;
        let finish_warm_ns = tfw.elapsed().as_nanos() as u64;
        if crc_w != plan.crc {
            return None;
        }

        let tff = Instant::now();
        let mut fresh_dst = crate::demand_zero::try_zeroed(plan.len)?;
        let crc_f = buf.finish(&mut fresh_dst[..plan.len], dec.k)?;
        let finish_fresh_ns = tff.elapsed().as_nanos() as u64;
        if crc_f != plan.crc {
            return None;
        }

        stats.push(BlockStat {
            index: i,
            bit: start_bit,
            level: plan.level,
            in_bytes,
            out_bytes: plan.len,
            is_program,
            is_settled,
            plan_ns,
            finish_warm_ns,
            finish_fresh_ns,
            pre_len: buf.pre.len(),
            pre_cap: buf.pre.capacity(),
            runs_len: buf.runs.len(),
            prog_heap_bytes,
            slots_bytes,
            widths_bytes,
            long_bytes,
            segs_bytes,
            arena_bytes,
            tape_bytes,
        });
    }
    if !valid(data, &bits, &plans) {
        return None;
    }
    Some((stats, scan_ns, shape.capacity))
}

/// Instrumented base arm: counts same-worker vs cross-worker `Plan -> Finish` handoffs
/// and peak live pending buffers, without changing behavior.
pub fn decode_base_traced(
    data: &[u8],
    workers: usize,
) -> Option<(Vec<u8>, usize, usize, usize, usize)> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget::budget_pub(data, &bits, &decode.levels, workers)?;
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let w = decode.decoders.len();
    let window = w * WINDOW_PER_WORKER;
    let count = bits.len();
    let same = AtomicUsize::new(0);
    let cross = AtomicUsize::new(0);
    let peak_pending = AtomicUsize::new(0);
    let live_pending = AtomicUsize::new(0);
    let owners: Vec<AtomicUsize> = (0..count).map(|_| AtomicUsize::new(usize::MAX)).collect();

    let dst_len = dst.len();
    let st_init = State::fresh(count);
    let pool = Pool {
        state: Mutex::new(st_init.rebind(&mut dst[..])),
        moved: Condvar::new(),
        window,
    };
    let run = |tid: usize, decoder: &mut Decoder| {
            let r = catch_unwind(AssertUnwindSafe(|| loop {
                let job = {
                    let mut st = pool.state.lock().unwrap();
                    loop {
                        let i = st.front;
                        if st.failed || st.need != 0 || i == st.pending.len() {
                            break None;
                        }
                        if st.pending[i].is_some() {
                            let plan = st.plans[i].unwrap();
                            if plan.len > st.tail.len() {
                                st.need = plan.len;
                                pool.moved.notify_all();
                                break None;
                            }
                            let buf = st.pending[i].take().unwrap();
                            let (d, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                            st.tail = tail;
                            st.front += 1;
                            pool.moved.notify_all();
                            break Some((Work::Finish(buf, d, plan.crc), i));
                        }
                        if st.next < st.pending.len() && st.next - i < pool.window {
                            let n = st.next;
                            st.next += 1;
                            let b = st.free.pop().unwrap_or_default();
                            break Some((Work::Plan(n, b), n));
                        }
                        st = pool.moved.wait(st).unwrap();
                    }
                };
                let Some((job, idx)) = job else { break Some(()) };
                match job {
                    Work::Plan(i, mut buf) => {
                        let plan = decoder.plan(data, bits[i], decode.levels[i], &mut buf, decode.k)?;
                        owners[i].store(tid, Ordering::Relaxed);
                        let cur = live_pending.fetch_add(1, Ordering::Relaxed) + 1;
                        peak_pending.fetch_max(cur, Ordering::Relaxed);
                        let mut st = pool.state.lock().unwrap();
                        st.plans[i] = Some(plan);
                        st.pending[i] = Some(buf);
                        if i == st.front {
                            pool.moved.notify_all();
                        }
                    }
                    Work::Finish(buf, d, stored) => {
                        live_pending.fetch_sub(1, Ordering::Relaxed);
                        let ow = owners[idx].load(Ordering::Relaxed);
                        if ow == tid {
                            same.fetch_add(1, Ordering::Relaxed);
                        } else {
                            cross.fetch_add(1, Ordering::Relaxed);
                        }
                        if buf.finish(d, decode.k)? != stored {
                            return None;
                        }
                        pool.state.lock().unwrap().free.push(buf);
                    }
                }
            }));
            if !matches!(r, Ok(Some(()))) {
                pool.cancel();
            }
        };
    std::thread::scope(|scope| {
        let (primary, others) = decode.decoders.split_first_mut().unwrap();
        let mut hs = Vec::new();
        for (k, decoder) in others.iter_mut().enumerate() {
            let tid = k + 1;
            hs.push(std::thread::Builder::new().spawn_scoped(scope, move || run(tid, decoder)).ok());
        }
        run(0, primary);
        for h in hs.into_iter().flatten() {
            let _ = h.join();
        }
    });
    let st = pool.state.into_inner().ok()?;
    if st.failed || st.need != 0 || st.front != count || !valid(data, &bits, &st.plans) {
        return None;
    }
    let at = dst_len - st.tail.len();
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((
        dst,
        same.load(Ordering::Relaxed),
        cross.load(Ordering::Relaxed),
        peak_pending.load(Ordering::Relaxed),
        count,
    ))
}

/// Exact unmodified production control.
pub fn decode_base(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
    budget::attempt_budget(data, workers, MAX_OUTPUT)
}

/// Ablation: fuse `candidates()` and `epoch()` into ONE `std::thread::scope` + Barrier
/// so worker threads are spawned and joined once instead of twice.
pub fn decode_fused_scan(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
    let workers = workers.clamp(1, MAX_WORKERS);
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    let width = last.div_ceil(workers).div_ceil(4).max(1) * 4;
    let barrier = Barrier::new(workers);
    let scan_ok = AtomicBool::new(true);
    let scan_parts: Vec<Mutex<Option<Vec<u64>>>> = (0..workers).map(|_| Mutex::new(None)).collect();
    let shared_init: Mutex<Option<(Vec<u64>, Vec<u32>, Vec<u8>, usize)>> = Mutex::new(None);
    let pool_slot: Mutex<Option<()>> = Mutex::new(None);
    let _ = pool_slot;

    // For a clean comparison with zero unsafe across the Barrier (dst lifetime),
    // allocate per-stripe candidates inside one scope, join via Barrier, let thread 0
    // build `dst` + `State`, then run `Pool` on the SAME already-spawned threads using
    // a safe `Option<Pool>` stored behind an Arc-free scoped channel — since `dst` must
    // be borrowed for `'scope`, we allocate `dst` using the budget upper bound? No,
    // we can construct `dst` INSIDE thread 0 and share disjoint raw slice? No unsafe!
    // Instead, allocate `Mutex<Option<...>>` isn't `'scope`-borrowed if created inside.
    // Clean safe solution: thread 0 builds `dst` and returns it to outer scope; workers
    // only borrow `&SharedState` that owns `Vec<u8>` segments? No, even cleaner:
    // keep `dst` allocated lazily from `data.len() * 24` cap? Wait: on x4 that's 1.1 GB
    // demand-zeroed mmap, almost identical to `budget`'s estimate (only ~838 MB-1 GB).
    // Check `attempt_budget`: for Wikidata x4 `budget` is `min(sum_share, data.len()*24)`.
    let est = data.len().saturating_mul(24).min(MAX_OUTPUT);
    let mut dst = crate::demand_zero::try_zeroed(est)?;
    let k = Kernels::detect();
    let mut decoders: Vec<Decoder> = (0..workers).map(|_| Decoder::default()).collect();
    let pool_box: Mutex<Option<State<'_>>> = Mutex::new(None);
    let moved = Condvar::new();
    let bits_box: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    let levels_box: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    let window_val = AtomicUsize::new(workers * WINDOW_PER_WORKER);
    let need_grow = AtomicBool::new(false);
    let dst_cell = Mutex::new(Some(&mut dst[..]));

    std::thread::scope(|scope| {
        let (primary, others) = decoders.split_first_mut().unwrap();
        let run = |tid: usize, decoder: &mut Decoder| {
            // Phase A: parallel magic scan on the same threads
            let mut v = Vec::new();
            let mut start = tid * width;
            let stop = (start + width).min(last);
            let mut ok = true;
            while start < stop {
                let end = (start + (64 << 10)).min(stop);
                find_blocks(data, start, end, &mut v);
                if v.len() > MAX_BLOCKS {
                    ok = false;
                    break;
                }
                start = end;
            }
            if ok {
                *scan_parts[tid].lock().unwrap() = Some(v);
            } else {
                scan_ok.store(false, Ordering::Release);
            }
            barrier.wait();
            if tid == 0 {
                let mut init_ok = scan_ok.load(Ordering::Acquire);
                let mut bits = Vec::new();
                if init_ok {
                    for p in &scan_parts {
                        match p.lock().unwrap().take() {
                            Some(part) if bits.len() + part.len() <= MAX_BLOCKS => bits.extend(part),
                            _ => {
                                init_ok = false;
                                break;
                            }
                        }
                    }
                }
                if init_ok && !bits.is_empty() {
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
                    if let Some(shape) = budget::budget_pub(data, &bits, &levels, workers) {
                        let tail = dst_cell.lock().unwrap().take().unwrap();
                        let len = tail.len();
                        let use_len = shape.capacity.min(len);
                        let (usable, _) = tail.split_at_mut(use_len);
                        let st = State::fresh(bits.len()).rebind(usable);
                        window_val.store(shape.workers * WINDOW_PER_WORKER, Ordering::Release);
                        *bits_box.lock().unwrap() = bits;
                        *levels_box.lock().unwrap() = levels;
                        *pool_box.lock().unwrap() = Some(st);
                        let _ = shared_init;
                    }
                }
            }
            barrier.wait();
            if pool_box.lock().unwrap().is_none() {
                return;
            }
            let (bits, levels) = {
                let b = bits_box.lock().unwrap().clone();
                let l = levels_box.lock().unwrap().clone();
                (b, l)
            };
            let window = window_val.load(Ordering::Acquire);
            if tid >= window / WINDOW_PER_WORKER {
                return;
            }
            // Phase B: exact same Pool loop on the ALREADY-SPAWNED threads
            let r = catch_unwind(AssertUnwindSafe(|| loop {
                let job = {
                    let mut guard = pool_box.lock().unwrap();
                    let st = guard.as_mut().unwrap();
                    loop {
                        let i = st.front;
                        if st.failed || st.need != 0 || i == st.pending.len() {
                            break None;
                        }
                        if st.pending[i].is_some() {
                            let plan = st.plans[i].unwrap();
                            if plan.len > st.tail.len() {
                                st.need = plan.len;
                                need_grow.store(true, Ordering::Release);
                                moved.notify_all();
                                break None;
                            }
                            let buf = st.pending[i].take().unwrap();
                            let (d, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                            st.tail = tail;
                            st.front += 1;
                            moved.notify_all();
                            break Some(Work::Finish(buf, d, plan.crc));
                        }
                        if st.next < st.pending.len() && st.next - i < window {
                            let n = st.next;
                            st.next += 1;
                            break Some(Work::Plan(n, st.free.pop().unwrap_or_default()));
                        }
                        guard = moved.wait(guard).unwrap();
                        let _ = guard.as_mut().unwrap();
                        // Re-borrow cleanly after wait
                        let st2 = guard.as_mut().unwrap();
                        let i2 = st2.front;
                        if st2.failed || st2.need != 0 || i2 == st2.pending.len() {
                            break None;
                        }
                        if st2.pending[i2].is_some() {
                            let plan = st2.plans[i2].unwrap();
                            if plan.len > st2.tail.len() {
                                st2.need = plan.len;
                                need_grow.store(true, Ordering::Release);
                                moved.notify_all();
                                break None;
                            }
                            let buf = st2.pending[i2].take().unwrap();
                            let (d, tail) = mem::take(&mut st2.tail).split_at_mut(plan.len);
                            st2.tail = tail;
                            st2.front += 1;
                            moved.notify_all();
                            break Some(Work::Finish(buf, d, plan.crc));
                        }
                        if st2.next < st2.pending.len() && st2.next - i2 < window {
                            let n = st2.next;
                            st2.next += 1;
                            break Some(Work::Plan(n, st2.free.pop().unwrap_or_default()));
                        }
                        // Avoid nested loop borrow: release and re-enter
                        drop(guard);
                        break Some(Work::Plan(usize::MAX, Buffer::default()));
                    }
                };
                let Some(job) = job else { break Some(()) };
                match job {
                    Work::Plan(usize::MAX, _) => continue,
                    Work::Plan(i, mut buf) => {
                        let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                        let mut guard = pool_box.lock().unwrap();
                        let st = guard.as_mut().unwrap();
                        st.plans[i] = Some(plan);
                        st.pending[i] = Some(buf);
                        if i == st.front {
                            moved.notify_all();
                        }
                    }
                    Work::Finish(buf, d, stored) => {
                        if buf.finish(d, k)? != stored {
                            return None;
                        }
                        pool_box.lock().unwrap().as_mut().unwrap().free.push(buf);
                    }
                }
            }));
            if !matches!(r, Ok(Some(()))) {
                if let Some(st) = pool_box.lock().unwrap().as_mut() {
                    st.failed = true;
                }
                moved.notify_all();
            }
        };
        let mut hs = Vec::new();
        for (idx, decoder) in others.iter_mut().enumerate() {
            let tid = idx + 1;
            hs.push(std::thread::Builder::new().spawn_scoped(scope, move || run(tid, decoder)).ok());
        }
        run(0, primary);
        for h in hs.into_iter().flatten() {
            let _ = h.join();
        }
    });
    if need_grow.load(Ordering::Acquire) {
        return budget::attempt_budget(data, workers, MAX_OUTPUT);
    }
    let st = pool_box.into_inner().ok()??;
    let bits = bits_box.into_inner().ok()?;
    if st.failed || st.need != 0 || st.front != bits.len() || !valid(data, &bits, &st.plans) {
        return None;
    }
    let at = st.tail.len();
    let shape = budget::budget_pub(data, &bits, &levels_box.into_inner().ok()?, workers)?;
    let used = shape.capacity.min(dst.len()) - at;
    dst.truncate(used);
    dst.shrink_to_fit();
    Some((dst, shape.workers))
}

/// Design 1: Role-split asymmetric pool (`plan_workers` Plan-only + `finish_workers`
/// zero-Decoder Finish-only threads).
///
/// Key property: peak `OpenCells` + `ScanScratch` + `SymBuf` + `Ranks` instances is
/// `plan_workers`, NOT `plan_workers + finish_workers`.
/// - At `T=10` (e.g. `7P+3F`, `8P+2F`, `6P+4F`): caps active `OpenCells` <= 8 (below
///   `pool-concurrency-sweep`'s L3 cliff).
/// - At `T=11..20` (`10P+F`): runs lightweight `Finish` on otherwise-idle SMT siblings
///   without `#3296`'s 19-`OpenCells` blowup.
pub fn decode_role_split(
    data: &[u8],
    plan_workers: usize,
    finish_workers: usize,
    window: usize,
    mode: SplitMode,
) -> Option<(Vec<u8>, usize)> {
    let p_req = plan_workers.clamp(1, MAX_WORKERS);
    let f_req = finish_workers.max(1);
    let scan_workers = p_req.min(MAX_WORKERS);
    let bits = candidates(data, scan_workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget::budget_pub(data, &bits, &decode.levels, p_req)?;
    let p_n = shape.workers.min(bits.len()).max(1);
    let f_n = f_req.min(bits.len()).max(1);
    let window = window.max(p_n);
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    decode.decoders.resize_with(p_n, Decoder::default);

    let dst_len = dst.len();
    let pool = Pool {
        state: Mutex::new(State::fresh(bits.len()).rebind(&mut dst[..])),
        moved: Condvar::new(),
        window,
    };
    let plan_done = AtomicBool::new(false);

    let take_finish = || -> Option<(Buffer, &mut [u8], u32)> {
            let mut st = pool.state.lock().unwrap();
            loop {
                let i = st.front;
                if st.failed || st.need != 0 || i == st.pending.len() {
                    return None;
                }
                if st.pending[i].is_some() {
                    let plan = st.plans[i].expect("buffer accompanies plan");
                    if plan.len > st.tail.len() {
                        st.need = plan.len;
                        pool.moved.notify_all();
                        return None;
                    }
                    let buf = st.pending[i].take().unwrap();
                    let (d, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                    st.tail = tail;
                    st.front += 1;
                    pool.moved.notify_all();
                    return Some((buf, d, plan.crc));
                }
                st = pool.moved.wait(st).unwrap();
            }
        };

    let take_plan = || -> Option<Work<'_>> {
            let mut st = pool.state.lock().unwrap();
            loop {
                let i = st.front;
                if st.failed || st.need != 0 || i == st.pending.len() {
                    return None;
                }
                if st.next < st.pending.len() && st.next - i < pool.window {
                    let n = st.next;
                    st.next += 1;
                    return Some(Work::Plan(n, st.free.pop().unwrap_or_default()));
                }
                if mode == SplitMode::Elastic && st.pending[i].is_some() {
                    let plan = st.plans[i].expect("buffer accompanies plan");
                    if plan.len > st.tail.len() {
                        st.need = plan.len;
                        pool.moved.notify_all();
                        return None;
                    }
                    let buf = st.pending[i].take().unwrap();
                    let (d, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                    st.tail = tail;
                    st.front += 1;
                    pool.moved.notify_all();
                    return Some(Work::Finish(buf, d, plan.crc));
                }
                if st.next == st.pending.len() {
                    return None;
                }
                st = pool.moved.wait(st).unwrap();
            }
        };

    let run_finish = || {
            let r = catch_unwind(AssertUnwindSafe(|| {
                while let Some((buf, d, stored)) = take_finish() {
                    if buf.finish(d, decode.k)? != stored {
                        return None;
                    }
                    let mut st = pool.state.lock().unwrap();
                    st.free.push(buf);
                    if st.next < st.pending.len() {
                        pool.moved.notify_one();
                    }
                }
                Some(())
            }));
            if !matches!(r, Ok(Some(()))) {
                pool.cancel();
            }
        };

    let run_plan = |decoder: &mut Decoder| {
            let r = catch_unwind(AssertUnwindSafe(|| {
                while let Some(job) = take_plan() {
                    match job {
                        Work::Plan(i, mut buf) => {
                            let plan =
                                decoder.plan(data, bits[i], decode.levels[i], &mut buf, decode.k)?;
                            let mut st = pool.state.lock().unwrap();
                            st.plans[i] = Some(plan);
                            st.pending[i] = Some(buf);
                            if i == st.front {
                                pool.moved.notify_all();
                            }
                        }
                        Work::Finish(buf, d, stored) => {
                            if buf.finish(d, decode.k)? != stored {
                                return None;
                            }
                            let mut st = pool.state.lock().unwrap();
                            st.free.push(buf);
                            if st.next < st.pending.len() {
                                pool.moved.notify_one();
                            }
                        }
                    }
                }
                Some(())
            }));
            if !matches!(r, Ok(Some(()))) {
                pool.cancel();
            }
        };

    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(p_n + f_n - 1);
        for decoder in &mut decode.decoders {
            handles.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, || run_plan(decoder))
                    .ok(),
            );
        }
        for _ in 1..f_n {
            handles.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, run_finish)
                    .ok(),
            );
        }
        run_finish();
        for h in handles.into_iter().flatten() {
            let _ = h.join();
        }
        plan_done.store(true, Ordering::Release);
    });

    let st = pool.state.into_inner().ok()?;
    if st.failed {
        return None;
    }
    if st.need != 0 {
        // Fallback through growth-capable production budget attempt for extreme run expansion.
        return budget::attempt_budget(data, p_req, MAX_OUTPUT);
    }
    if st.front != bits.len() || !valid(data, &bits, &st.plans) {
        return None;
    }
    let at = dst_len - st.tail.len();
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((dst, p_n + f_n))
}

/// Design 2A: Whole-input Two-Phase (`Plan all -> valid() -> exact alloc -> Finish all`).
/// Zero destination page faults / zeroing / write-allocate RFOs / streaming eviction
/// during Phase 1 (`Plan`). Exact `dst` size known before allocating (no overestimate,
/// no growth epochs, no `shrink_to_fit`). Zero `Mutex`/`Condvar`/HoL waits in Phase 2.
pub fn decode_two_phase(
    data: &[u8],
    plan_workers: usize,
    finish_workers: usize,
    drop_decoders: bool,
    sched: FinishSched,
    mem_cap: usize,
) -> Option<(Vec<u8>, usize)> {
    let p_n = plan_workers.clamp(1, MAX_WORKERS);
    let f_n = finish_workers.clamp(1, 20);
    let bits = candidates(data, p_n)?;
    let count = bits.len();
    if count == 0 || count > MAX_BLOCKS {
        return None;
    }
    let mut decode = Decode::new(data, &bits, 1)?;
    let p_n = p_n.min(count);
    let f_n = f_n.min(count);
    decode.decoders.resize_with(p_n, Decoder::default);
    let k = decode.k;

    // Phase 1: Plan ALL blocks with zero destination allocated.
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let used_mem = AtomicUsize::new(0);
    let plans: Vec<Mutex<Option<Plan>>> = (0..count).map(|_| Mutex::new(None)).collect();
    let pending: Vec<Mutex<Option<Buffer>>> = (0..count).map(|_| Mutex::new(None)).collect();

    let run = |decoder: &mut Decoder| {
            let r = catch_unwind(AssertUnwindSafe(|| loop {
                if failed.load(Ordering::Relaxed) {
                    break;
                }
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= count {
                    break;
                }
                let mut buf = Buffer::default();
                let Some(plan) = decoder.plan(data, bits[i], decode.levels[i], &mut buf, k) else {
                    failed.store(true, Ordering::Release);
                    break;
                };
                let add = buf.total_footprint();
                if used_mem.fetch_add(add, Ordering::Relaxed) + add > mem_cap {
                    failed.store(true, Ordering::Release);
                    break;
                }
                *plans[i].lock().unwrap() = Some(plan);
                *pending[i].lock().unwrap() = Some(buf);
            }));
            if r.is_err() {
                failed.store(true, Ordering::Release);
            }
        };
    std::thread::scope(|scope| {
        let (primary, others) = decode.decoders.split_first_mut().unwrap();
        let mut hs = Vec::with_capacity(others.len());
        for decoder in others {
            hs.push(std::thread::Builder::new().spawn_scoped(scope, || run(decoder)).ok());
        }
        run(primary);
        for h in hs.into_iter().flatten() {
            let _ = h.join();
        }
    });

    if failed.load(Ordering::Acquire) {
        return None;
    }
    let plans_vec: Vec<Option<Plan>> = plans.into_iter().map(|m| m.into_inner().ok()?).collect();
    if !valid(data, &bits, &plans_vec) {
        return None;
    }

    let mut total = 0usize;
    let mut lens = Vec::with_capacity(count);
    let mut crcs = Vec::with_capacity(count);
    for p in &plans_vec {
        let plan = (*p)?;
        total = total.checked_add(plan.len)?;
        lens.push(plan.len);
        crcs.push(plan.crc);
    }

    if drop_decoders {
        drop(decode);
    }

    // Exact destination allocation: zero budget overestimate, zero growth, zero shrink_to_fit.
    let mut dst = crate::demand_zero::try_zeroed(total)?;

    // Safe disjoint slice table built sequentially via `split_at_mut`.
    let mut slices: Vec<&mut [u8]> = Vec::with_capacity(count);
    let mut rest = &mut dst[..];
    for &len in &lens {
        let (head, tail) = rest.split_at_mut(len);
        slices.push(head);
        rest = tail;
    }
    let mut bufs: Vec<Option<Buffer>> = pending.into_iter().map(|m| m.into_inner().ok()?).collect();
    let jobs: Vec<Mutex<Option<(Buffer, &mut [u8], u32)>>> = bufs
        .drain(..)
        .zip(slices.into_iter())
        .zip(crcs.into_iter())
        .map(|((b, s), c)| Mutex::new(b.map(|buf| (buf, s, c))))
        .collect();

    // Phase 2: Finish ALL blocks with zero Decoder scratch and zero Plan interference.
    let f_failed = AtomicBool::new(false);
    match sched {
        FinishSched::Atomic => {
            let f_next = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                let run = || {
                    let r = catch_unwind(AssertUnwindSafe(|| loop {
                        if f_failed.load(Ordering::Relaxed) {
                            break;
                        }
                        let i = f_next.fetch_add(1, Ordering::Relaxed);
                        if i >= count {
                            break;
                        }
                        let Some((buf, slice, stored)) = jobs[i].lock().unwrap().take() else {
                            f_failed.store(true, Ordering::Release);
                            break;
                        };
                        if buf.finish(slice, k) != Some(stored) {
                            f_failed.store(true, Ordering::Release);
                            break;
                        }
                        drop(buf);
                    }));
                    if r.is_err() {
                        f_failed.store(true, Ordering::Release);
                    }
                };
                let mut hs = Vec::with_capacity(f_n - 1);
                for _ in 1..f_n {
                    hs.push(std::thread::Builder::new().spawn_scoped(scope, run).ok());
                }
                run();
                for h in hs.into_iter().flatten() {
                    let _ = h.join();
                }
            });
        }
        FinishSched::Contiguous => {
            // Byte-balanced contiguous ranges: adjacent blocks/pages belong to one worker.
            let target = total.div_ceil(f_n);
            let mut ranges = Vec::with_capacity(f_n);
            let mut start = 0usize;
            let mut acc = 0usize;
            for (i, &len) in lens.iter().enumerate() {
                acc += len;
                if acc >= target && ranges.len() + 1 < f_n {
                    ranges.push(start..=i);
                    start = i + 1;
                    acc = 0;
                }
            }
            if start < count {
                ranges.push(start..=count - 1);
            }
            std::thread::scope(|scope| {
                let run = |range: std::ops::RangeInclusive<usize>| {
                    let r = catch_unwind(AssertUnwindSafe(|| {
                        for i in range {
                            if f_failed.load(Ordering::Relaxed) {
                                break;
                            }
                            let Some((buf, slice, stored)) = jobs[i].lock().unwrap().take() else {
                                f_failed.store(true, Ordering::Release);
                                break;
                            };
                            if buf.finish(slice, k) != Some(stored) {
                                f_failed.store(true, Ordering::Release);
                                break;
                            }
                            drop(buf);
                        }
                    }));
                    if r.is_err() {
                        f_failed.store(true, Ordering::Release);
                    }
                };
                let (first, rest_r) = ranges.split_first().unwrap();
                let mut hs = Vec::with_capacity(rest_r.len());
                for r in rest_r.iter().cloned() {
                    hs.push(std::thread::Builder::new().spawn_scoped(scope, move || run(r)).ok());
                }
                run(first.clone());
                for h in hs.into_iter().flatten() {
                    let _ = h.join();
                }
            });
        }
        FinishSched::Lpt => {
            let mut order: Vec<usize> = (0..count).collect();
            order.sort_by_key(|&i| std::cmp::Reverse(lens[i]));
            let f_next = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                let run = || {
                    let r = catch_unwind(AssertUnwindSafe(|| loop {
                        if f_failed.load(Ordering::Relaxed) {
                            break;
                        }
                        let pos = f_next.fetch_add(1, Ordering::Relaxed);
                        if pos >= count {
                            break;
                        }
                        let i = order[pos];
                        let Some((buf, slice, stored)) = jobs[i].lock().unwrap().take() else {
                            f_failed.store(true, Ordering::Release);
                            break;
                        };
                        if buf.finish(slice, k) != Some(stored) {
                            f_failed.store(true, Ordering::Release);
                            break;
                        }
                        drop(buf);
                    }));
                    if r.is_err() {
                        f_failed.store(true, Ordering::Release);
                    }
                };
                let mut hs = Vec::with_capacity(f_n - 1);
                for _ in 1..f_n {
                    hs.push(std::thread::Builder::new().spawn_scoped(scope, run).ok());
                }
                run();
                for h in hs.into_iter().flatten() {
                    let _ = h.join();
                }
            });
        }
    }

    if f_failed.load(Ordering::Acquire) {
        return None;
    }
    Some((dst, p_n))
}

/// Design 2B: Bounded alternating waves (`wave_k` blocks Plan with 0 Finish, then
/// `wave_k` blocks Finish with 0 Plan). Keeps buffered `Program`+tape bounded at
/// `wave_k * ~250 KB` while separating L3-sensitive Plan from write-allocate Finish.
pub fn decode_wave(data: &[u8], workers: usize, wave_k: usize) -> Option<(Vec<u8>, usize)> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let wave_k = wave_k.max(workers);
    let bits = candidates(data, workers)?;
    let count = bits.len();
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget::budget_pub(data, &bits, &decode.levels, workers)?;
    let w = shape.workers.min(count).max(1);
    decode.decoders.resize_with(w, Decoder::default);
    let k = decode.k;
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    let dst_len = dst.len();
    let mut tail = &mut dst[..];
    let mut plans = vec![None; count];
    let mut free: Vec<Buffer> = Vec::with_capacity(wave_k);
    let mut front = 0usize;

    while front < count {
        let stop = (front + wave_k).min(count);
        let n = stop - front;
        let mut wave_bufs: Vec<Option<Buffer>> = (0..n).map(|_| None).collect();
        let mut wave_plans: Vec<Option<Plan>> = (0..n).map(|_| None).collect();

        // Take reusable buffers for the wave.
        let taken: Vec<Mutex<Buffer>> = (0..n)
            .map(|_| Mutex::new(free.pop().unwrap_or_default()))
            .collect();
        let out_p: Vec<Mutex<Option<Plan>>> = (0..n).map(|_| Mutex::new(None)).collect();
        let out_b: Vec<Mutex<Option<Buffer>>> = (0..n).map(|_| Mutex::new(None)).collect();
        let next = AtomicUsize::new(0);
        let failed = AtomicBool::new(false);

        // Plan wave (0 Finish runs concurrently)
        let run = |decoder: &mut Decoder| {
                let r = catch_unwind(AssertUnwindSafe(|| loop {
                    if failed.load(Ordering::Relaxed) {
                        break;
                    }
                    let j = next.fetch_add(1, Ordering::Relaxed);
                    if j >= n {
                        break;
                    }
                    let i = front + j;
                    let mut buf = mem::take(&mut *taken[j].lock().unwrap());
                    let Some(plan) = decoder.plan(data, bits[i], decode.levels[i], &mut buf, k)
                    else {
                        failed.store(true, Ordering::Release);
                        break;
                    };
                    *out_p[j].lock().unwrap() = Some(plan);
                    *out_b[j].lock().unwrap() = Some(buf);
                }));
                if r.is_err() {
                    failed.store(true, Ordering::Release);
                }
            };
        std::thread::scope(|scope| {
            let (primary, others) = decode.decoders.split_first_mut().unwrap();
            let mut hs = Vec::with_capacity(others.len());
            for decoder in others {
                hs.push(std::thread::Builder::new().spawn_scoped(scope, || run(decoder)).ok());
            }
            run(primary);
            for h in hs.into_iter().flatten() {
                let _ = h.join();
            }
        });
        if failed.load(Ordering::Acquire) {
            return None;
        }

        for j in 0..n {
            wave_plans[j] = out_p[j].lock().unwrap().take();
            wave_bufs[j] = out_b[j].lock().unwrap().take();
            plans[front + j] = wave_plans[j];
        }

        // Check destination room; on overflow fall back to growth-capable budget attempt.
        let mut need = 0usize;
        for p in &wave_plans {
            need = need.checked_add((*p)?.len)?;
        }
        if need > tail.len() {
            return budget::attempt_budget(data, workers, MAX_OUTPUT);
        }

        // Peel disjoint slices sequentially before Finish wave.
        let (wave_dst, rest) = tail.split_at_mut(need);
        tail = rest;
        let mut slices = Vec::with_capacity(n);
        let mut cur = wave_dst;
        for p in &wave_plans {
            let (s, r) = cur.split_at_mut(p.unwrap().len);
            slices.push(s);
            cur = r;
        }
        let f_jobs: Vec<Mutex<Option<(Buffer, &mut [u8], u32)>>> = wave_bufs
            .into_iter()
            .zip(slices.into_iter())
            .zip(wave_plans.into_iter())
            .map(|((b, s), p)| Mutex::new(Some((b.unwrap(), s, p.unwrap().crc))))
            .collect();
        let f_next = AtomicUsize::new(0);
        let f_failed = AtomicBool::new(false);
        let done_bufs: Vec<Mutex<Option<Buffer>>> = (0..n).map(|_| Mutex::new(None)).collect();

        // Finish wave (0 Plan runs concurrently)
        std::thread::scope(|scope| {
            let run = || {
                let r = catch_unwind(AssertUnwindSafe(|| loop {
                    if f_failed.load(Ordering::Relaxed) {
                        break;
                    }
                    let j = f_next.fetch_add(1, Ordering::Relaxed);
                    if j >= n {
                        break;
                    }
                    let Some((buf, slice, stored)) = f_jobs[j].lock().unwrap().take() else {
                        f_failed.store(true, Ordering::Release);
                        break;
                    };
                    if buf.finish(slice, k) != Some(stored) {
                        f_failed.store(true, Ordering::Release);
                        break;
                    }
                    *done_bufs[j].lock().unwrap() = Some(buf);
                }));
                if r.is_err() {
                    f_failed.store(true, Ordering::Release);
                }
            };
            let mut hs = Vec::with_capacity(w - 1);
            for _ in 1..w {
                hs.push(std::thread::Builder::new().spawn_scoped(scope, run).ok());
            }
            run();
            for h in hs.into_iter().flatten() {
                let _ = h.join();
            }
        });
        if f_failed.load(Ordering::Acquire) {
            return None;
        }
        for m in done_bufs {
            if let Some(b) = m.into_inner().ok()? {
                free.push(b);
            }
        }
        front = stop;
    }

    if !valid(data, &bits, &plans) {
        return None;
    }
    let at = dst_len - tail.len();
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((dst, w))
}

/// Cachegrind-friendly single-threaded interleaving harness at i9-10900K L3 geometry
/// (`20 MiB, 20-way, 64 B`). Runs actual `29ce1ebc` `Plan` and `Finish` machine code on
/// real blocks in either:
/// - `homo(P)`: `P` `Decoder`s interleaved round-robin, each block followed by `Finish`
///   into a fresh output slice (`limit` blocks).
/// - `split(P, F)`: `P` `Decoder`s interleaved, with `Finish` running on separate
///   blocks every `P/F` ratio (no `Plan` decoder touches `Finish` hot dictionary).
/// - `wave(P, K)`: `K` blocks of `Plan` across `P` `Decoder`s, then `K` blocks of `Finish`.
/// - `two_phase(P)`: ALL blocks of `Plan` across `P` `Decoder`s, then ALL `Finish`.
pub fn cache_model_run(
    data: &[u8],
    mode: &str,
    p_workers: usize,
    wave_k: usize,
    max_blocks: usize,
) -> Option<(usize, usize)> {
    let bits = candidates(data, 4)?;
    let count = bits.len().min(max_blocks);
    let dec = Decode::new(data, &bits, 1)?;
    let k = dec.k;
    let p_n = p_workers.clamp(1, MAX_WORKERS);
    let mut decoders: Vec<Decoder> = (0..p_n).map(|_| Decoder::default()).collect();
    let mut out_total = 0usize;
    let mut acc_crc = 0u32;

    match mode {
        "homo" => {
            let mut free: Vec<Buffer> = (0..p_n).map(|_| Buffer::default()).collect();
            let mut dst = vec![0u8; count * (1 << 20)];
            let mut off = 0usize;
            for i in 0..count {
                let d = &mut decoders[i % p_n];
                let mut buf = free.pop().unwrap_or_default();
                let plan = d.plan(data, bits[i], dec.levels[i], &mut buf, k)?;
                let c = buf.finish(&mut dst[off..off + plan.len], k)?;
                if c != plan.crc {
                    return None;
                }
                acc_crc ^= c;
                off += plan.len;
                free.push(buf);
                out_total += plan.len;
            }
        }
        "wave" => {
            let mut dst = vec![0u8; count * (1 << 20)];
            let mut off = 0usize;
            let mut free: Vec<Buffer> = Vec::with_capacity(wave_k);
            let mut i = 0usize;
            while i < count {
                let stop = (i + wave_k).min(count);
                let mut pending = Vec::with_capacity(stop - i);
                for j in i..stop {
                    let d = &mut decoders[j % p_n];
                    let mut buf = free.pop().unwrap_or_default();
                    let plan = d.plan(data, bits[j], dec.levels[j], &mut buf, k)?;
                    pending.push((buf, plan));
                }
                for (buf, plan) in pending {
                    let c = buf.finish(&mut dst[off..off + plan.len], k)?;
                    if c != plan.crc {
                        return None;
                    }
                    acc_crc ^= c;
                    off += plan.len;
                    free.push(buf);
                    out_total += plan.len;
                }
                i = stop;
            }
        }
        "two_phase" => {
            let mut pending = Vec::with_capacity(count);
            for i in 0..count {
                let d = &mut decoders[i % p_n];
                let mut buf = Buffer::default();
                let plan = d.plan(data, bits[i], dec.levels[i], &mut buf, k)?;
                pending.push((buf, plan));
            }
            drop(decoders);
            let mut dst = vec![0u8; pending.iter().map(|(_, p)| p.len).sum()];
            let mut off = 0usize;
            for (buf, plan) in pending {
                let c = buf.finish(&mut dst[off..off + plan.len], k)?;
                if c != plan.crc {
                    return None;
                }
                acc_crc ^= c;
                off += plan.len;
                out_total += plan.len;
            }
        }
        _ => return None,
    }
    let _ = acc_crc;
    Some((count, out_total))
}
