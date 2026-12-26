//! Runnable candidate for physical i9-10900K qualification:
//! Asymmetric SMT Finish pool (`P` Plan-only workers holding `OpenCells` + `F`
//! zero-Decoder Finish-only threads on idle SMT siblings), with dual `Condvar`s
//! (`plan_cv`, `finish_cv`) to eliminate cross-role spurious wakeups.
//!
//! Safety & correctness:
//! - `#![forbid(unsafe_code)]` (all destination slicing uses safe `split_at_mut`).
//! - Peak `OpenCells` + `ScanScratch` + `SymBuf` + `Ranks` count = `P` (never `P + F`),
//!   avoiding `#3296`'s 19-decoder L3/RSS blowup (192.89 ms, 1.709x RSS).
//! - Elastic `Plan` fallback: if the reorder window fills, a `Plan` worker helps drain
//!   `st.front` instead of blocking; `Finish` workers NEVER allocate a `Decoder`.
//! - Any refusal, error, panic, or growth need falls back whole through production
//!   `budget::attempt_budget` / `decode_parallel_shaped` so output bytes and malformed
//!   errors match `mibz2::decode_parallel` identically.
//!
//! Status: RESEARCH CANDIDATE ONLY. Not wired into default dispatch until validated
//! on a physical 10C/20T i9-10900K (see `PLAN_I9.md`).
#![forbid(unsafe_code)]

use super::*;
use std::sync::{Condvar, Mutex};

struct SplitPool<'a> {
    state: Mutex<State<'a>>,
    plan_cv: Condvar,
    finish_cv: Condvar,
    window: usize,
}

impl<'a> SplitPool<'a> {
    fn cancel(&self) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).failed = true;
        self.plan_cv.notify_all();
        self.finish_cv.notify_all();
    }

    fn take_finish(&self) -> Option<(Buffer, &'a mut [u8], u32)> {
        let mut st = self.state.lock().unwrap();
        loop {
            let i = st.front;
            if st.failed || st.need != 0 || i == st.pending.len() {
                return None;
            }
            if st.pending[i].is_some() {
                let plan = st.plans[i].expect("buffer accompanies its plan");
                if plan.len > st.tail.len() {
                    st.need = plan.len;
                    self.plan_cv.notify_all();
                    self.finish_cv.notify_all();
                    return None;
                }
                let buf = st.pending[i].take().unwrap();
                let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                st.tail = tail;
                st.front += 1;
                if st.pending.get(st.front).is_some_and(Option::is_some) {
                    self.finish_cv.notify_one();
                }
                if st.next < st.pending.len() && st.next - st.front < self.window {
                    self.plan_cv.notify_one();
                }
                return Some((buf, dst, plan.crc));
            }
            st = self.finish_cv.wait(st).unwrap();
        }
    }

    fn take_plan(&self, elastic: bool) -> Option<Work<'a>> {
        let mut st = self.state.lock().unwrap();
        loop {
            let i = st.front;
            if st.failed || st.need != 0 || i == st.pending.len() {
                return None;
            }
            if st.next < st.pending.len() && st.next - i < self.window {
                let n = st.next;
                st.next += 1;
                return Some(Work::Plan(n, st.free.pop().unwrap_or_default()));
            }
            if elastic && st.pending[i].is_some() {
                let plan = st.plans[i].expect("buffer accompanies its plan");
                if plan.len > st.tail.len() {
                    st.need = plan.len;
                    self.plan_cv.notify_all();
                    self.finish_cv.notify_all();
                    return None;
                }
                let buf = st.pending[i].take().unwrap();
                let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                st.tail = tail;
                st.front += 1;
                if st.pending.get(st.front).is_some_and(Option::is_some) {
                    self.finish_cv.notify_one();
                }
                if st.next < st.pending.len() && st.next - st.front < self.window {
                    self.plan_cv.notify_one();
                }
                return Some(Work::Finish(buf, dst, plan.crc));
            }
            if st.next == st.pending.len() {
                return None;
            }
            st = self.plan_cv.wait(st).unwrap();
        }
    }
}

/// Qualified candidate entry point: `plan_workers` physical-core `Decoder`s (`<= MAX_WORKERS`),
/// `finish_workers` zero-`Decoder` Finish threads (intended for otherwise-idle SMT siblings).
pub fn attempt_smt_finish_split(
    data: &[u8],
    plan_workers: usize,
    finish_workers: usize,
    window: usize,
    elastic: bool,
) -> Option<(Vec<u8>, usize)> {
    let p_req = plan_workers.clamp(1, MAX_WORKERS);
    let f_req = finish_workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, p_req)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget::budget_pub(data, &bits, &decode.levels, p_req)?;
    let p_n = shape.workers.min(bits.len()).max(1);
    let f_n = f_req.min(bits.len()).max(1);
    let window = window.max(p_n);
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    let dst_len = dst.len();
    decode.decoders.resize_with(p_n, Decoder::default);

    let pool = SplitPool {
        state: Mutex::new(State::fresh(bits.len()).rebind(&mut dst[..])),
        plan_cv: Condvar::new(),
        finish_cv: Condvar::new(),
        window,
    };

    let run_finish = || {
        let r = catch_unwind(AssertUnwindSafe(|| {
            while let Some((buf, d, stored)) = pool.take_finish() {
                if buf.finish(d, decode.k)? != stored {
                    return None;
                }
                let mut st = pool.state.lock().unwrap();
                st.free.push(buf);
                if st.next < st.pending.len() && st.next - st.front < pool.window {
                    pool.plan_cv.notify_one();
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
            while let Some(job) = pool.take_plan(elastic) {
                match job {
                    Work::Plan(i, mut buf) => {
                        let plan =
                            decoder.plan(data, bits[i], decode.levels[i], &mut buf, decode.k)?;
                        let mut st = pool.state.lock().unwrap();
                        st.plans[i] = Some(plan);
                        st.pending[i] = Some(buf);
                        if i == st.front {
                            pool.finish_cv.notify_one();
                            if elastic && st.next < st.pending.len() && st.next - st.front >= pool.window {
                                pool.plan_cv.notify_one();
                            }
                        }
                    }
                    Work::Finish(buf, d, stored) => {
                        if buf.finish(d, decode.k)? != stored {
                            return None;
                        }
                        let mut st = pool.state.lock().unwrap();
                        st.free.push(buf);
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
    });

    let st = pool.state.into_inner().ok()?;
    if st.failed {
        return None;
    }
    if st.need != 0 {
        return budget::attempt_budget(data, p_req, MAX_OUTPUT);
    }
    if st.front != bits.len() || !valid(data, &bits, &st.plans) {
        return None;
    }
    let at = dst_len - st.tail.len();
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((dst, p_n))
}
