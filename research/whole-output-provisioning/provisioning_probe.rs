//! Staged research harness for `whole-output-provisioning` arms (a), (b), and (c).
//! Lives under `#![forbid(unsafe_code)]` (`src/placed.rs`); low-level OS helpers live
//! isolated in `crate::wop_os`.

use super::budget::budget;
use super::*;
use crate::wop_os::{
    align_down, align_up, madvise_interior, DisjointBuf, MADV_HUGEPAGE, MADV_POPULATE_WRITE,
};

pub fn probe_map_hugetlb(bytes: usize) -> (bool, i32) {
    crate::wop_os::probe_map_hugetlb(bytes)
}

/// Arm B0: unmodified shipped direct contiguous route (`attempt_budget`).
pub fn run_b0_direct(data: &[u8], workers: usize, limit: usize) -> Option<Vec<u8>> {
    super::budget::attempt_budget(data, workers, limit).map(|(v, _)| v)
}

/// Arm B0 fallback: unmodified shipped `decode_parallel_shaped` (`src/whole.rs`).
pub fn run_b0_fallback(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    crate::decode_parallel_shaped(data, threads, crate::whole::Shape::for_input(data.len()))
}

/// Arm A2: fixed-capacity `try_zeroed` + interior 2 MiB-aligned `MADV_HUGEPAGE` before `epoch`.
pub fn run_a2_madv_hp(data: &[u8], workers: usize, limit: usize) -> Option<Vec<u8>> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > limit {
        return None;
    }
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    let _ = madvise_interior(&dst, 2 << 20, MADV_HUGEPAGE);
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;
    if state.need != 0 {
        return None;
    }
    let len = shape.capacity - state.tail.len();
    drop(state);
    dst.truncate(len);
    dst.shrink_to_fit();
    Some(dst)
}

/// Arm B1: worker-side `MADV_POPULATE_WRITE` on each block's strictly interior 4 KiB pages
/// inside `Work::Finish`, right before `buf.finish(dst, k)`. Zero extra threads, zero over-fault.
pub fn run_b1_worker_mpw(data: &[u8], workers: usize, limit: usize) -> Option<Vec<u8>> {
    run_b1_worker_mpw_gated(data, workers, limit, 0)
}

/// Arm B1 (gated): enables worker-side `MADV_POPULATE_WRITE` only when `shape.capacity >= min_cap`,
/// leaving small streams (`random` 2 MB, `text` 7.9 MB) on the unmodified direct path.
pub fn run_b1_worker_mpw_gated(
    data: &[u8],
    workers: usize,
    limit: usize,
    min_cap: usize,
) -> Option<Vec<u8>> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > limit {
        return None;
    }
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let use_mpw = shape.capacity >= min_cap;
    let state = if use_mpw {
        epoch_worker_mpw(&mut decode, State::fresh(bits.len()).rebind(&mut dst))?
    } else {
        decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?
    };
    if state.need != 0 {
        return None;
    }
    let len = shape.capacity - state.tail.len();
    drop(state);
    dst.truncate(len);
    dst.shrink_to_fit();
    Some(dst)
}

fn epoch_worker_mpw<'b>(decode: &mut Decode<'_>, state: State<'b>) -> Option<State<'b>> {
    let pool = Pool {
        state: Mutex::new(state),
        moved: Condvar::new(),
        window: decode.decoders.len() * WINDOW_PER_WORKER,
    };
    let run = |decoder: &mut Decoder| {
        let ok = catch_unwind(AssertUnwindSafe(|| {
            while let Some(job) = pool.take() {
                match job {
                    Work::Plan(i, mut buf) => {
                        let plan = decoder.plan(
                            decode.data,
                            decode.bits[i],
                            decode.levels[i],
                            &mut buf,
                            decode.k,
                        )?;
                        let mut st = pool.state.lock().unwrap();
                        st.plans[i] = Some(plan);
                        st.pending[i] = Some(buf);
                        if i == st.front {
                            pool.moved.notify_all();
                        }
                    }
                    Work::Finish(buf, dst, stored) => {
                        let _ = madvise_interior(dst, PAGE, MADV_POPULATE_WRITE);
                        if buf.finish(dst, decode.k)? != stored {
                            return None;
                        }
                        pool.state.lock().unwrap().free.push(buf);
                    }
                }
            }
            Some(())
        }));
        if !matches!(ok, Ok(Some(()))) {
            pool.cancel();
        }
    };
    std::thread::scope(|scope| {
        let (primary, others) = decode.decoders.split_first_mut().unwrap();
        for decoder in others {
            if std::thread::Builder::new()
                .spawn_scoped(scope, || run(decoder))
                .is_err()
            {
                pool.cancel();
                return;
            }
        }
        run(primary);
    });
    let st = pool.state.into_inner().ok()?;
    if st.failed {
        return None;
    }
    if st.need == 0 && (st.front != decode.bits.len() || !valid(decode.data, decode.bits, &st.plans))
    {
        return None;
    }
    Some(st)
}

/// Arm B4: synchronous parallel `MADV_POPULATE_WRITE` across `shape.workers` threads on
/// `dst[..shape.capacity]` immediately after `try_zeroed(shape.capacity)` and before `epoch`.
pub fn run_b4_sync_par_mpw(data: &[u8], workers: usize, limit: usize) -> Option<Vec<u8>> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > limit {
        return None;
    }
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    if shape.capacity >= PAGE {
        let n_threads = shape.workers.max(1);
        let chunk = align_up(shape.capacity.div_ceil(n_threads), PAGE).max(PAGE);
        std::thread::scope(|scope| {
            let mut rest: &[u8] = &dst;
            let mut handles = Vec::new();
            while !rest.is_empty() {
                let take = rest.len().min(chunk);
                let (part, tail) = rest.split_at(take);
                rest = tail;
                if rest.is_empty() {
                    let _ = madvise_interior(part, PAGE, MADV_POPULATE_WRITE);
                } else if let Ok(h) = std::thread::Builder::new().spawn_scoped(scope, move || {
                    let _ = madvise_interior(part, PAGE, MADV_POPULATE_WRITE);
                }) {
                    handles.push(h);
                } else {
                    let _ = madvise_interior(part, PAGE, MADV_POPULATE_WRITE);
                }
            }
            for h in handles {
                let _ = h.join();
            }
        });
    }
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;
    if state.need != 0 {
        return None;
    }
    let len = shape.capacity - state.tail.len();
    drop(state);
    dst.truncate(len);
    dst.shrink_to_fit();
    Some(dst)
}

/// Prefault mechanism for async helper threads (Arms B2 and B3).
#[derive(Clone, Copy)]
pub enum AsyncMode {
    MadvPopulateWrite,
    Touch4k,
}

const ASYNC_CHUNK: usize = 2 << 20;

struct AsyncState {
    next: usize,
    front: usize,
    assigned: usize,
    cap: usize,
    planned_bytes: usize,
    prefault_next: usize,
    in_flight: Vec<(usize, usize)>,
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<Buffer>>,
    free: Vec<Buffer>,
    failed: bool,
    need: usize,
}

enum AsyncWork {
    Plan(usize, Buffer),
    Finish(Buffer, usize, usize, u32),
}

struct AsyncPool {
    state: Mutex<AsyncState>,
    moved: Condvar,
    window: usize,
}

impl AsyncPool {
    fn cancel(&self) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).failed = true;
        self.moved.notify_all();
    }

    fn take_work(&self) -> Option<AsyncWork> {
        let mut st = self.state.lock().unwrap();
        loop {
            let i = st.front;
            if st.failed || st.need != 0 || i == st.pending.len() {
                return None;
            }
            if st.pending[i].is_some() {
                let plan = st.plans[i].expect("buffer accompanies its plan");
                if plan.len > st.cap - st.assigned {
                    st.need = plan.len;
                    self.moved.notify_all();
                    return None;
                }
                let start = st.assigned;
                let end = start + plan.len;
                if st.in_flight.iter().any(|&(lo, hi)| lo < end && start < hi) {
                    st = self.moved.wait(st).unwrap();
                    continue;
                }
                let buf = st.pending[i].take().unwrap();
                st.assigned = end;
                st.prefault_next = st.prefault_next.max(align_up(end, PAGE));
                st.front += 1;
                self.moved.notify_all();
                return Some(AsyncWork::Finish(buf, start, plan.len, plan.crc));
            }
            if st.next < st.pending.len() && st.next - i < self.window {
                let n = st.next;
                st.next += 1;
                return Some(AsyncWork::Plan(n, st.free.pop().unwrap_or_default()));
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn take_prefault(&self, base_addr: usize) -> Option<(usize, usize)> {
        let mut st = self.state.lock().unwrap();
        loop {
            if st.failed || st.need != 0 || st.front == st.pending.len() {
                return None;
            }
            let horizon = st.planned_bytes.min(st.cap);
            let raw_lo = st.prefault_next.max(align_up(st.assigned, PAGE));
            let lo = align_up(base_addr + raw_lo, PAGE) - base_addr;
            let hi_cap = align_down(base_addr + horizon, PAGE).saturating_sub(base_addr);
            let avail = hi_cap.saturating_sub(lo);
            let all_planned = st.next == st.pending.len();
            if avail >= ASYNC_CHUNK || (all_planned && avail >= PAGE) {
                let hi = lo + avail.min(ASYNC_CHUNK);
                st.prefault_next = hi;
                st.in_flight.push((lo, hi));
                return Some((lo, hi));
            }
            if all_planned && st.plans.iter().all(|p| p.is_some()) {
                return None;
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn finish_prefault(&self, lo: usize, hi: usize) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pos) = st.in_flight.iter().position(|&r| r == (lo, hi)) {
            st.in_flight.swap_remove(pos);
        }
        self.moved.notify_all();
    }
}

/// Arms B2 (`MadvPopulateWrite`) and B3 (`Touch4k`): rolling-horizon parallel prefaulting
/// across `helpers` threads on disjoint 2 MiB chunks strictly bounded by `planned_bytes`.
pub fn run_b_async_prefault(
    data: &[u8],
    workers: usize,
    helpers: usize,
    mode: AsyncMode,
    limit: usize,
) -> Option<Vec<u8>> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > limit {
        return None;
    }
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    decode.decoders.resize_with(shape.workers, Decoder::default);

    let count = bits.len();
    let cap = dst.len();
    let buf_view = DisjointBuf::new(&mut dst);
    let base_addr = buf_view.base_addr();
    let pool = AsyncPool {
        state: Mutex::new(AsyncState {
            next: 0,
            front: 0,
            assigned: 0,
            cap,
            planned_bytes: 0,
            prefault_next: 0,
            in_flight: Vec::with_capacity(helpers.max(1)),
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free: Vec::new(),
            failed: false,
            need: 0,
        }),
        moved: Condvar::new(),
        window: decode.decoders.len() * WINDOW_PER_WORKER,
    };

    let run_worker = |decoder: &mut Decoder| {
        let ok = catch_unwind(AssertUnwindSafe(|| {
            while let Some(job) = pool.take_work() {
                match job {
                    AsyncWork::Plan(i, mut buf) => {
                        let plan = decoder.plan(
                            decode.data,
                            decode.bits[i],
                            decode.levels[i],
                            &mut buf,
                            decode.k,
                        )?;
                        let mut st = pool.state.lock().unwrap();
                        st.planned_bytes = st.planned_bytes.saturating_add(plan.len);
                        st.plans[i] = Some(plan);
                        st.pending[i] = Some(buf);
                        pool.moved.notify_all();
                    }
                    AsyncWork::Finish(buf, start, len, stored) => {
                        let crc =
                            buf_view.with_mut_slice(start, len, |slice| buf.finish(slice, decode.k))?;
                        if crc != stored {
                            return None;
                        }
                        pool.state.lock().unwrap().free.push(buf);
                    }
                }
            }
            Some(())
        }));
        if !matches!(ok, Ok(Some(()))) {
            pool.cancel();
        }
    };

    let run_helper = || {
        while let Some((lo, hi)) = pool.take_prefault(base_addr) {
            match mode {
                AsyncMode::MadvPopulateWrite => buf_view.prefault_mpw(lo, hi),
                AsyncMode::Touch4k => buf_view.prefault_touch4k(lo, hi),
            }
            pool.finish_prefault(lo, hi);
        }
    };

    std::thread::scope(|scope| {
        for _ in 0..helpers {
            let _ = std::thread::Builder::new().spawn_scoped(scope, || run_helper());
        }
        let (primary, others) = decode.decoders.split_first_mut().unwrap();
        for decoder in others {
            if std::thread::Builder::new()
                .spawn_scoped(scope, || run_worker(decoder))
                .is_err()
            {
                pool.cancel();
                return;
            }
        }
        run_worker(primary);
    });

    let st = pool.state.into_inner().ok()?;
    if st.failed || st.need != 0 || st.front != count || !valid(decode.data, decode.bits, &st.plans)
    {
        return None;
    }
    let len = st.assigned;
    drop(st);
    dst.truncate(len);
    dst.shrink_to_fit();
    Some(dst)
}

/// Arm C1: Reusable caller-owned 4 KiB output buffer (`OutputBuf`-style, zero `memset` on repeat).
pub struct ReusableBuf {
    backing: Vec<u8>,
    valid_len: usize,
}

impl ReusableBuf {
    pub fn new() -> Self {
        Self {
            backing: Vec::new(),
            valid_len: 0,
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.backing[..self.valid_len]
    }

    pub fn decode_direct(&mut self, data: &[u8], workers: usize, limit: usize) -> Option<usize> {
        self.valid_len = 0;
        let workers = workers.clamp(1, MAX_WORKERS);
        let bits = candidates(data, workers)?;
        let mut decode = Decode::new(data, &bits, 1)?;
        let shape = budget(data, &bits, &decode.levels, workers)?;
        if shape.capacity > limit {
            return None;
        }
        if self.backing.len() < shape.capacity {
            self.backing = crate::demand_zero::try_zeroed(shape.capacity)?;
        }
        decode.decoders.resize_with(shape.workers, Decoder::default);
        let target_len = shape.capacity;
        let state = decode.epoch(State::fresh(bits.len()).rebind(&mut self.backing[..target_len]));
        match state {
            Some(st) if st.need == 0 => {
                let len = target_len - st.tail.len();
                self.valid_len = len;
                Some(len)
            }
            _ => {
                self.backing.clear();
                self.valid_len = 0;
                None
            }
        }
    }
}

/// Arm C2: Reusable plain `&mut Vec<u8>` using safe `clear()` + `resize(cap, 0)` re-zeroing.
pub fn run_c2_reuse_vec_clear(
    data: &[u8],
    out: &mut Vec<u8>,
    workers: usize,
    limit: usize,
) -> Option<usize> {
    out.clear();
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > limit {
        return None;
    }
    if out.capacity() < shape.capacity {
        out.try_reserve_exact(shape.capacity - out.len()).ok()?;
    }
    out.resize(shape.capacity, 0);
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let state = decode.epoch(State::fresh(bits.len()).rebind(out.as_mut_slice()));
    match state {
        Some(st) if st.need == 0 => {
            let len = shape.capacity - st.tail.len();
            drop(st);
            out.truncate(len);
            Some(len)
        }
        _ => {
            out.clear();
            None
        }
    }
}
