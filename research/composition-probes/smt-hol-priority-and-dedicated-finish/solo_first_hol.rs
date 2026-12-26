//! Research candidate: `solo-core-first` HoL-gap `Plan` index dispatch for `P + F` SMT Finish-split.
//!
//! Safety & correctness contract:
//! - `#![forbid(unsafe_code)]`: all output slices carved with safe `split_at_mut`.
//! - Fixes four concrete defects in `direct-plan-finish-split/candidate_smt.rs`:
//!   1. Thread-spawn failure safety: cancels immediately if any `Plan` or `Finish` spawn fails
//!      (prevents silent deadlock when `spawn_scoped().ok()` drops plan workers).
//!   2. Multi-epoch incremental output growth: preserves completed prefix bytes, `plans`,
//!      `pending`, `free`, and `Decoder`s across `STEP` extensions instead of discarding all
//!      work and restarting `budget::attempt_budget`.
//!   3. Eliminates serial wake cascade when a slow head-of-line block unblocks a ready prefix.
//!   4. Prevents SMT-shared `Plan` workers (when `F < P`) from grabbing head-of-line blocks
//!      ahead of solo physical-core `Plan` workers (`solo_first` + optional free `in_bytes` LPT).
//! - Full CRC verification on every block (`buf.finish(d, k)? == stored`) and full `valid()`
//!   chain verification before returning `Some`. NO early-length CRC bypass.
//! - NO CPU-model-specific production dispatch.
//! - Status: RESEARCH CANDIDATE ONLY (not wired into production default).
#![forbid(unsafe_code)]

use super::*;
use std::sync::{Condvar, Mutex};

/// Scheduling configuration for `solo-core-first` HoL-gap `Plan` dispatch.
#[derive(Clone, Copy, Debug)]
pub struct HolConfig {
    /// Number of full `Decoder` (`OpenCells`) planning workers (`1..=MAX_WORKERS`).
    pub plan_workers: usize,
    /// Number of lightweight zero-`Decoder` Finish-only workers (`1..=MAX_WORKERS`).
    pub finish_workers: usize,
    /// Maximum out-of-order `Plan` blocks ahead of `front` (`>= plan_workers`).
    pub window: usize,
    /// If true, `Plan` workers help drain `st.front` when the window is full (no `Decoder` ever allocated by `Finish`).
    pub elastic: bool,
    /// Minimum index gap past `front` that an SMT-shared `Plan` worker tries to skip when solo `Plan` workers exist.
    /// `0` recovers pure FIFO order.
    pub hol_gap: usize,
    /// If `> 0`, lookahead width for free compressed-size (`in_bytes`) LPT ordering on solo cores.
    /// `0` disables size ordering.
    pub lpt_lookahead: usize,
    /// Mark the first `solo_plan_count` plan workers as running on SMT-free physical cores.
    /// On a 10C/20T CPU with `10P + F` (`F < 10`), `solo_plan_count = 10 - F`.
    pub solo_plan_count: usize,
}

impl HolConfig {
    pub fn smt_solo_first(p: usize, f: usize, window: usize, gap: usize, lpt: usize) -> Self {
        let solo = p.saturating_sub(f);
        Self {
            plan_workers: p,
            finish_workers: f,
            window,
            elastic: true,
            hol_gap: gap,
            lpt_lookahead: lpt,
            solo_plan_count: solo,
        }
    }
}

/// Tag values for `HolState::tags`.
const TAG_UNASSIGNED: u8 = 0;
const TAG_PLANNING: u8 = 1;
const TAG_PLANNED: u8 = 2;
const TAG_FINISHED_OR_DISPATCHED: u8 = 3;

struct HolState<'a> {
    /// Smallest index that might still be `TAG_UNASSIGNED`.
    scan_lo: usize,
    /// Total blocks assigned to `Plan` so far (not necessarily contiguous when `hol_gap > 0`!).
    assigned: usize,
    /// Next block needing ordered offset assignment and `Finish`.
    front: usize,
    tail: &'a mut [u8],
    tags: Vec<u8>,
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<Buffer>>,
    free: Vec<Buffer>,
    failed: bool,
    need: usize,
    /// Count of `Finish` threads currently sleeping on `finish_cv`.
    fin_waiters: usize,
    /// Count of `Plan` threads currently sleeping on `plan_cv`.
    plan_waiters: usize,
}

impl HolState<'static> {
    fn fresh(count: usize) -> Self {
        Self {
            scan_lo: 0,
            assigned: 0,
            front: 0,
            tail: &mut [],
            tags: vec![TAG_UNASSIGNED; count],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free: Vec::new(),
            failed: false,
            need: 0,
            fin_waiters: 0,
            plan_waiters: 0,
        }
    }
}

impl HolState<'_> {
    /// Rebind after an epoch has joined for incremental multi-epoch output growth.
    /// Completed prefixes cannot be referenced; pending blocks hold no destination slice yet.
    fn rebind(self, tail: &mut [u8]) -> HolState<'_> {
        HolState {
            scan_lo: self.scan_lo,
            assigned: self.assigned,
            front: self.front,
            tail,
            tags: self.tags,
            plans: self.plans,
            pending: self.pending,
            free: self.free,
            failed: self.failed,
            need: 0,
            fin_waiters: 0,
            plan_waiters: 0,
        }
    }

    fn advance_scan_lo(&mut self) {
        let n = self.tags.len();
        while self.scan_lo < n && self.tags[self.scan_lo] != TAG_UNASSIGNED {
            self.scan_lo += 1;
        }
    }

    /// Count contiguous ready blocks starting at `self.front` (capped at `cap`).
    fn ready_prefix(&self, cap: usize) -> usize {
        let mut c = 0;
        while c < cap && self.front + c < self.pending.len() && self.pending[self.front + c].is_some()
        {
            c += 1;
        }
        c
    }
}

struct HolPool<'a> {
    state: Mutex<HolState<'a>>,
    plan_cv: Condvar,
    finish_cv: Condvar,
    window: usize,
    hol_gap: usize,
    lpt_lookahead: usize,
    has_solo: bool,
    elastic: bool,
    in_bytes: Vec<u64>,
}

/// Compute approximate compressed block byte lengths from `bits` (zero extra pass over input).
fn block_in_bytes(data_len: usize, bits: &[u64]) -> Vec<u64> {
    let end_bit = (data_len as u64).saturating_mul(8);
    let mut out = Vec::with_capacity(bits.len());
    for i in 0..bits.len() {
        let next = bits.get(i + 1).copied().unwrap_or(end_bit);
        out.push(next.saturating_sub(bits[i]) / 8);
    }
    out
}

impl<'a> HolPool<'a> {
    fn cancel(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.failed = true;
        self.plan_cv.notify_all();
        self.finish_cv.notify_all();
    }

    fn wake_finish(&self, st: &HolState<'a>) {
        if st.fin_waiters == 0 {
            return;
        }
        if st.failed || st.need != 0 || st.front >= st.pending.len() {
            self.finish_cv.notify_all();
            return;
        }
        let ready = st.ready_prefix(st.fin_waiters.min(2) + 1);
        if ready == 1 {
            self.finish_cv.notify_one();
        } else if ready > 1 {
            self.finish_cv.notify_all();
        }
    }

    fn wake_plan(&self, st: &HolState<'a>) {
        if st.plan_waiters == 0 {
            return;
        }
        if st.failed || st.need != 0 || st.front >= st.pending.len() || st.assigned >= st.tags.len() {
            self.plan_cv.notify_all();
            return;
        }
        if st.scan_lo < (st.front + self.window).min(st.tags.len()) {
            self.plan_cv.notify_one();
        }
    }

    fn claim_front_finish(&self, st: &mut HolState<'a>) -> Option<Result<(Buffer, &'a mut [u8], u32), ()>> {
        let i = st.front;
        if st.pending[i].is_none() {
            return None;
        }
        let plan = st.plans[i].expect("buffer accompanies its plan");
        if plan.len > st.tail.len() {
            st.need = plan.len;
            self.plan_cv.notify_all();
            self.finish_cv.notify_all();
            return Some(Err(()));
        }
        let buf = st.pending[i].take().unwrap();
        st.tags[i] = TAG_FINISHED_OR_DISPATCHED;
        let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
        st.tail = tail;
        st.front += 1;
        // Advancing front opens window room, exposes ready prefix blocks, or signals completion.
        self.wake_finish(st);
        self.wake_plan(st);
        Some(Ok((buf, dst, plan.crc)))
    }

    fn pick_plan_index(&self, st: &HolState<'a>, is_solo: bool) -> Option<usize> {
        let n = st.tags.len();
        let limit = n.min(st.front.saturating_add(self.window));
        if st.scan_lo >= limit {
            return None;
        }
        if !self.has_solo || (self.hol_gap == 0 && self.lpt_lookahead == 0) {
            return Some(st.scan_lo);
        }
        if is_solo {
            if self.lpt_lookahead > 0 {
                let hi = limit.min(st.front.saturating_add(self.lpt_lookahead.max(self.hol_gap + 1)));
                let mut best_i = st.scan_lo;
                let mut best_sz = self.in_bytes[st.scan_lo];
                for i in (st.scan_lo + 1)..hi {
                    if st.tags[i] == TAG_UNASSIGNED {
                        let sz = self.in_bytes[i];
                        if sz > 55_000 && sz.saturating_mul(4) > best_sz.saturating_mul(5) {
                            best_i = i;
                            best_sz = sz;
                        }
                    }
                }
                return Some(best_i);
            }
            return Some(st.scan_lo);
        }
        // SMT-shared Plan worker: skip ahead past `front + hol_gap` when possible so solo
        // physical cores finish head-of-line blocks without SMT slowdown.
        let skip_start = st.scan_lo.max(st.front.saturating_add(self.hol_gap));
        if self.lpt_lookahead > 0 {
            let mut best_i = None;
            let mut best_sz = u64::MAX;
            for i in skip_start..limit {
                if st.tags[i] == TAG_UNASSIGNED {
                    let sz = self.in_bytes[i];
                    if sz < best_sz {
                        best_i = Some(i);
                        best_sz = sz;
                        if sz < 46_000 {
                            break;
                        }
                    }
                }
            }
            if best_i.is_some() {
                return best_i;
            }
        } else {
            for i in skip_start..limit {
                if st.tags[i] == TAG_UNASSIGNED {
                    return Some(i);
                }
            }
        }
        // Fallback: never starve or deadlock if only `scan_lo..skip_start` remains unassigned.
        Some(st.scan_lo)
    }

    fn take_finish(&self) -> Option<(Buffer, &'a mut [u8], u32)> {
        let mut st = self.state.lock().unwrap();
        loop {
            let i = st.front;
            if st.failed || st.need != 0 || i == st.pending.len() {
                return None;
            }
            if let Some(res) = self.claim_front_finish(&mut st) {
                return res.ok();
            }
            st.fin_waiters += 1;
            st = self.finish_cv.wait(st).unwrap();
            st.fin_waiters -= 1;
        }
    }

    fn take_plan(&self, is_solo: bool) -> Option<Work<'a>> {
        let mut st = self.state.lock().unwrap();
        loop {
            let i = st.front;
            if st.failed || st.need != 0 || i == st.pending.len() {
                return None;
            }
            st.advance_scan_lo();
            if let Some(idx) = self.pick_plan_index(&st, is_solo) {
                st.tags[idx] = TAG_PLANNING;
                st.assigned += 1;
                if idx == st.scan_lo {
                    st.advance_scan_lo();
                }
                let buf = st.free.pop().unwrap_or_default();
                return Some(Work::Plan(idx, buf));
            }
            // Window full or all blocks assigned: help drain front if elastic.
            if self.elastic && st.pending[i].is_some() {
                return match self.claim_front_finish(&mut st)? {
                    Ok((buf, dst, crc)) => Some(Work::Finish(buf, dst, crc)),
                    Err(()) => None,
                };
            }
            if st.assigned == st.tags.len() {
                return None;
            }
            st.plan_waiters += 1;
            st = self.plan_cv.wait(st).unwrap();
            st.plan_waiters -= 1;
        }
    }
}

/// Run one incremental epoch with `solo-core-first` HoL-gap dispatch.
/// Preserves completed prefixes across output growth epochs via `carry`.
fn epoch_hol<'a, 'b>(
    decode: &mut Decode<'a>,
    cfg: HolConfig,
    in_bytes: &[u64],
    carry: HolState<'b>,
) -> Option<HolState<'b>> {
    let p_n = decode.decoders.len();
    let f_n = cfg.finish_workers.clamp(1, MAX_WORKERS).min(decode.bits.len().max(1));
    let window = cfg.window.max(p_n);
    let has_solo = cfg.solo_plan_count > 0 && cfg.solo_plan_count < p_n;

    let pool = HolPool {
        state: Mutex::new(carry),
        plan_cv: Condvar::new(),
        finish_cv: Condvar::new(),
        window,
        hol_gap: cfg.hol_gap,
        lpt_lookahead: cfg.lpt_lookahead,
        has_solo,
        elastic: cfg.elastic,
        in_bytes: in_bytes.to_vec(),
    };

    let run_finish = || {
        let r = catch_unwind(AssertUnwindSafe(|| {
            while let Some((buf, d, stored)) = pool.take_finish() {
                if buf.finish(d, decode.k)? != stored {
                    return None;
                }
                pool.state.lock().unwrap().free.push(buf);
            }
            Some(())
        }));
        if !matches!(r, Ok(Some(()))) {
            pool.cancel();
        }
    };

    let run_plan = |decoder: &mut Decoder, is_solo: bool| {
        let r = catch_unwind(AssertUnwindSafe(|| {
            while let Some(job) = pool.take_plan(is_solo) {
                match job {
                    Work::Plan(i, mut buf) => {
                        let plan =
                            decoder.plan(decode.data, decode.bits[i], decode.levels[i], &mut buf, decode.k)?;
                        let mut st = pool.state.lock().unwrap();
                        st.plans[i] = Some(plan);
                        st.pending[i] = Some(buf);
                        st.tags[i] = TAG_PLANNED;
                        if i == st.front {
                            pool.wake_finish(&st);
                            if pool.elastic
                                && st.assigned < st.tags.len()
                                && st.scan_lo >= (st.front + pool.window).min(st.tags.len())
                            {
                                pool.plan_cv.notify_one();
                            }
                        }
                    }
                    Work::Finish(buf, d, stored) => {
                        if buf.finish(d, decode.k)? != stored {
                            return None;
                        }
                        pool.state.lock().unwrap().free.push(buf);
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
        let mut spawn_ok = true;
        for (idx, decoder) in decode.decoders.iter_mut().enumerate() {
            let is_solo = idx < cfg.solo_plan_count;
            match std::thread::Builder::new().spawn_scoped(scope, move || run_plan(decoder, is_solo)) {
                Ok(h) => handles.push(h),
                Err(_) => {
                    spawn_ok = false;
                    pool.cancel();
                    break;
                }
            }
        }
        if spawn_ok {
            for _ in 1..f_n {
                match std::thread::Builder::new().spawn_scoped(scope, run_finish) {
                    Ok(h) => handles.push(h),
                    Err(_) => {
                        spawn_ok = false;
                        pool.cancel();
                        break;
                    }
                }
            }
        }
        if spawn_ok {
            run_finish();
        }
        for h in handles {
            let _ = h.join();
        }
    });

    let st = pool.state.into_inner().ok()?;
    if st.failed {
        return None;
    }
    if st.need == 0 && (st.front != decode.bits.len() || !valid(decode.data, decode.bits, &st.plans)) {
        return None;
    }
    Some(st)
}

/// Multi-epoch safe entry point with configurable `step` and `limit` (for testing multi-epoch growth).
pub fn attempt_solo_first_hol_limited(
    data: &[u8],
    cfg: HolConfig,
    step: usize,
    limit: usize,
) -> Option<(Vec<u8>, usize, usize)> {
    let p_req = cfg.plan_workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, p_req)?;
    let cap = data
        .len()
        .saturating_mul(24)
        .min(bits.len().saturating_mul(PER_BLOCK))
        .min(limit);
    let mut decode = Decode::new(data, &bits, p_req)?;
    let p_n = decode.decoders.len();
    let in_bytes = block_in_bytes(data.len(), &bits);
    let mut carry = HolState::fresh(bits.len());
    let mut dst = Vec::new();
    let mut at = 0usize;
    let mut epochs = 0usize;
    let mut end = data
        .len()
        .saturating_mul(4)
        .max(PER_BLOCK)
        .min(step)
        .min(cap);

    loop {
        if end > limit {
            return None;
        }
        grow(&mut dst, end)?;
        epochs += 1;
        let st = epoch_hol(&mut decode, cfg, &in_bytes, carry.rebind(&mut dst[at..]))?;
        at = end - st.tail.len();
        let need = st.need;
        if need == 0 {
            dst.truncate(at);
            dst.shrink_to_fit();
            return Some((dst, p_n, epochs));
        }
        if need > cap.saturating_sub(at) {
            return None;
        }
        carry = st.rebind(&mut []);
        let advance = step.min(at.saturating_add(need)).max(need);
        end = at.saturating_add(advance).min(cap);
    }
}

/// Default entry point matching `contiguous::STEP` and `MAX_OUTPUT`.
pub fn attempt_solo_first_hol(data: &[u8], cfg: HolConfig) -> Option<(Vec<u8>, usize)> {
    let (out, p_n, _) = attempt_solo_first_hol_limited(data, cfg, STEP, MAX_OUTPUT)?;
    Some((out, p_n))
}
