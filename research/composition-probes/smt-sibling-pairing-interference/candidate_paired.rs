//! Research candidate: sibling-paired, ordered-offset `Plan -> Finish` handover pool
//! with zero-`Decoder` Finish helpers, multi-epoch output growth preservation, strict
//! cancellation, and optional tiny-block inline completion.
//!
//! Safety and correctness invariants:
//! - `#![forbid(unsafe_code)]`: every destination slice is peeled strictly sequentially
//!   from `st.tail` via `split_at_mut`.
//! - Peak `OpenCells` + `ScanScratch` + `SymBuf` + `Ranks` count equals `P` (never `P + F`).
//! - Zero early-length CRC bypass: `plan.len` comes strictly from completed `decoder.plan`,
//!   every block executes `buf.finish(dst, k)? == plan.crc`, and post-epoch `valid(...)`
//!   verifies every magic, level, bit offset, block CRC, and combined CRC.
//! - Multi-epoch output growth: when `plan.len > st.tail.len()`, `st.need` stops new `Plan`
//!   work and offset assignment while `Finish` drains all already-assigned blocks inside
//!   `dst[..at]`; the epoch joins cleanly with zero discarded `Plan` or `Finish` work,
//!   grows `dst` keeping `dst[..at]`, and rebinds for the next epoch.
//! - Deadlock freedom:
//!   - `finish_cv.notify_all()` on `failed`, on `front == total && assigned_count == 0`,
//!     on `need != 0 && assigned_count == 0`, and when multiple assigned jobs become ready.
//!   - `plan_cv.notify_all()` on `failed`, on `need != 0`, and on `next == total`.
//!   - Any `spawn_scoped` failure immediately calls `pool.cancel()` before any thread waits.
//! - No CPU-model-specific production dispatch: parameterized purely by `(plan_workers,
//!   finish_workers, window, mode, inline_tiny, recycle_policy)`. Core pinning is an optional
//!   caller-supplied `affinity` hook (not wired into production `decode_parallel`).
//!
//! Status: RESEARCH CANDIDATE ONLY. Not wired into production dispatch.
#![forbid(unsafe_code)]

use super::*;
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

const INLINE_TINY_MAX_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairMode {
    /// Global FIFO ready queue (role-pinned control / unpinned baseline).
    GlobalFifo,
    /// `Finish_j` prefers already-offset-assigned blocks produced by `Plan_j`,
    /// stealing the oldest ready block from another owner only when its own queue is empty.
    SiblingPaired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecyclePolicy {
    /// Shared LIFO free list (matches `pooled-buffer-affinity-i9` finding: recency beats writer identity).
    SharedLifo,
    /// Per-owner LIFO free list with shared fallback (for controlled comparison only).
    OwnerLifo,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HandoffStats {
    pub same_owner_finishes: usize,
    pub stolen_finishes: usize,
    pub inline_tiny_finishes: usize,
    pub elastic_finishes: usize,
    pub open_same_owner: usize,
    pub open_stolen: usize,
    pub epochs: usize,
    pub peak_pending_blocks: usize,
    pub peak_pending_bytes: usize,
    pub peak_pre_cap_bytes: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct PairConfig {
    pub plan_workers: usize,
    pub finish_workers: usize,
    pub window: usize,
    pub mode: PairMode,
    pub elastic: bool,
    pub inline_tiny: bool,
    pub recycle: RecyclePolicy,
    /// When true, `window` bounds total in-flight blocks (`next - done_count < window`),
    /// preventing `assigned_by_owner` from growing unbounded when `Finish` lags (`F=4`: 559 blocks / 101 MiB).
    /// When false, `window` bounds only unassigned pending blocks (`next - front < window`).
    pub bound_assigned: bool,
    /// Initial reservation cap (defaults to `MAX_OUTPUT` or `usize::MAX`).
    /// Small values exercise multi-epoch growth recovery cleanly.
    pub first_reserve: usize,
    /// Hard output size cap (`usize::MAX` for unbounded).
    pub limit: usize,
}

impl Default for PairConfig {
    fn default() -> Self {
        Self {
            plan_workers: 4,
            finish_workers: 2,
            window: 16,
            mode: PairMode::SiblingPaired,
            elastic: true,
            inline_tiny: true,
            recycle: RecyclePolicy::SharedLifo,
            bound_assigned: true,
            first_reserve: MAX_OUTPUT,
            limit: usize::MAX,
        }
    }
}

struct AssignedJob<'a> {
    block_idx: usize,
    owner: usize,
    buf: Buffer,
    dst: &'a mut [u8],
    crc: u32,
    is_program: bool,
}

impl Buffer {
    fn live_bytes(&self) -> usize {
        let mut n = self.pre.len();
        #[cfg(feature = "out-scratch-flat")]
        if let Some(p) = &self.program {
            // Conservative upper-bound estimate of active heap slices if len > 0
            if p.len != 0 {
                n = n.saturating_add(65_536);
            }
        }
        n
    }

    fn is_tiny_non_program(&self, plan_len: usize) -> bool {
        if plan_len > INLINE_TINY_MAX_BYTES || self.settled_crc.is_some() {
            return false;
        }
        #[cfg(feature = "out-scratch-flat")]
        if let Some(p) = &self.program {
            if p.len != 0 {
                return false;
            }
        }
        true
    }
}

struct PairedState<'a> {
    total: usize,
    next: usize,
    front: usize,
    done_count: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    owners: Vec<usize>,
    pending: Vec<Option<Buffer>>,
    /// Per-owner queues of already-offset-assigned jobs ready to `Finish`.
    /// Every job in these queues holds a disjoint slice of `dst[..at]`, so `Finish`
    /// drains them cleanly even after `need != 0` stops new assignment.
    assigned_by_owner: Vec<VecDeque<AssignedJob<'a>>>,
    assigned_global: VecDeque<AssignedJob<'a>>,
    assigned_count: usize,
    free_shared: Vec<Buffer>,
    free_by_owner: Vec<Vec<Buffer>>,
    failed: bool,
    need: usize,
    waiting_plan: usize,
    waiting_finish: usize,
    pending_blocks: usize,
    pending_bytes: usize,
    pending_pre_cap: usize,
    stats: HandoffStats,
}

impl PairedState<'static> {
    fn fresh(total: usize, p_n: usize) -> Self {
        Self {
            total,
            next: 0,
            front: 0,
            done_count: 0,
            tail: &mut [],
            plans: vec![None; total],
            owners: vec![usize::MAX; total],
            pending: (0..total).map(|_| None).collect(),
            assigned_by_owner: (0..p_n).map(|_| VecDeque::new()).collect(),
            assigned_global: VecDeque::new(),
            assigned_count: 0,
            free_shared: Vec::new(),
            free_by_owner: (0..p_n).map(|_| Vec::new()).collect(),
            failed: false,
            need: 0,
            waiting_plan: 0,
            waiting_finish: 0,
            pending_blocks: 0,
            pending_bytes: 0,
            pending_pre_cap: 0,
            stats: HandoffStats::default(),
        }
    }
}

impl PairedState<'_> {
    /// Rebind only after an epoch has joined with `assigned_count == 0`.
    /// No destination slice reference survives across epochs.
    fn rebind<'b>(self, tail: &'b mut [u8]) -> Option<PairedState<'b>> {
        if self.assigned_count != 0 {
            return None;
        }
        let p_n = self.assigned_by_owner.len();
        Some(PairedState {
            total: self.total,
            next: self.next,
            front: self.front,
            done_count: self.done_count,
            tail,
            plans: self.plans,
            owners: self.owners,
            pending: self.pending,
            assigned_by_owner: (0..p_n).map(|_| VecDeque::new()).collect(),
            assigned_global: VecDeque::new(),
            assigned_count: 0,
            free_shared: self.free_shared,
            free_by_owner: self.free_by_owner,
            failed: self.failed,
            need: 0,
            waiting_plan: 0,
            waiting_finish: 0,
            pending_blocks: self.pending_blocks,
            pending_bytes: self.pending_bytes,
            pending_pre_cap: self.pending_pre_cap,
            stats: self.stats,
        })
    }

    fn projected(&self) -> usize {
        let (mut sum, mut longest, mut unplanned) = (0usize, 0usize, 0usize);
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

    fn pop_free(&mut self, owner: usize, policy: RecyclePolicy) -> Buffer {
        match policy {
            RecyclePolicy::SharedLifo => self.free_shared.pop().unwrap_or_default(),
            RecyclePolicy::OwnerLifo => self.free_by_owner[owner]
                .pop()
                .or_else(|| self.free_shared.pop())
                .unwrap_or_default(),
        }
    }

    fn push_free(&mut self, owner: usize, buf: Buffer, policy: RecyclePolicy) {
        match policy {
            RecyclePolicy::SharedLifo => self.free_shared.push(buf),
            RecyclePolicy::OwnerLifo => self.free_by_owner[owner].push(buf),
        }
    }

    fn track_add(&mut self, buf: &Buffer) {
        self.pending_blocks += 1;
        self.pending_bytes += buf.live_bytes();
        self.pending_pre_cap += buf.pre.capacity();
        if self.pending_blocks > self.stats.peak_pending_blocks {
            self.stats.peak_pending_blocks = self.pending_blocks;
        }
        if self.pending_bytes > self.stats.peak_pending_bytes {
            self.stats.peak_pending_bytes = self.pending_bytes;
        }
        if self.pending_pre_cap > self.stats.peak_pre_cap_bytes {
            self.stats.peak_pre_cap_bytes = self.pending_pre_cap;
        }
    }

    fn track_sub(&mut self, live_bytes: usize, pre_cap: usize) {
        self.pending_blocks = self.pending_blocks.saturating_sub(1);
        self.pending_bytes = self.pending_bytes.saturating_sub(live_bytes);
        self.pending_pre_cap = self.pending_pre_cap.saturating_sub(pre_cap);
    }
}

struct PairedPool<'a> {
    state: Mutex<PairedState<'a>>,
    plan_cv: Condvar,
    finish_cv: Condvar,
    window: usize,
    mode: PairMode,
    elastic: bool,
    inline_tiny: bool,
    recycle: RecyclePolicy,
    bound_assigned: bool,
}

impl<'a> PairedPool<'a> {
    fn wake_all(&self) {
        self.plan_cv.notify_all();
        self.finish_cv.notify_all();
    }

    fn cancel(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.failed = true;
        drop(st);
        self.wake_all();
    }

    /// Advance `st.front` strictly in block order as long as `pending[front]` is ready
    /// and fits inside `st.tail`. Returns `(assigned_newly, hit_need_or_end)`.
    fn assign_front(&self, st: &mut PairedState<'a>) -> (usize, bool) {
        let mut pushed = 0usize;
        while !st.failed && st.need == 0 && st.front < st.total {
            let i = st.front;
            if st.pending[i].is_none() {
                break;
            }
            let plan = st.plans[i].expect("buffer accompanies its plan");
            if plan.len > st.tail.len() {
                st.need = plan.len;
                return (pushed, true);
            }
            let buf = st.pending[i].take().unwrap();
            let owner = st.owners[i];
            let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
            st.tail = tail;
            st.front += 1;
            let is_program = !buf.is_tiny_non_program(plan.len);
            let job = AssignedJob {
                block_idx: i,
                owner,
                buf,
                dst,
                crc: plan.crc,
                is_program,
            };
            match self.mode {
                PairMode::GlobalFifo => st.assigned_global.push_back(job),
                PairMode::SiblingPaired => st.assigned_by_owner[owner].push_back(job),
            }
            st.assigned_count += 1;
            pushed += 1;
        }
        let done_assign = st.front == st.total;
        (pushed, done_assign)
    }

    fn pop_assigned(
        &self,
        st: &mut PairedState<'a>,
        preferred_owner: Option<usize>,
    ) -> Option<(AssignedJob<'a>, bool)> {
        if st.assigned_count == 0 {
            return None;
        }
        match self.mode {
            PairMode::GlobalFifo => {
                let job = st.assigned_global.pop_front()?;
                st.assigned_count -= 1;
                let same = preferred_owner == Some(job.owner);
                Some((job, same))
            }
            PairMode::SiblingPaired => {
                if let Some(pref) = preferred_owner {
                    if let Some(job) = st.assigned_by_owner[pref].pop_front() {
                        st.assigned_count -= 1;
                        return Some((job, true));
                    }
                }
                // Steal the oldest ready block across all owner queues (p_n <= 10).
                let mut best_owner: Option<usize> = None;
                let mut best_idx = usize::MAX;
                for (ow, q) in st.assigned_by_owner.iter().enumerate() {
                    if let Some(front) = q.front() {
                        if front.block_idx < best_idx {
                            best_idx = front.block_idx;
                            best_owner = Some(ow);
                        }
                    }
                }
                let ow = best_owner?;
                let job = st.assigned_by_owner[ow].pop_front()?;
                st.assigned_count -= 1;
                let same = preferred_owner == Some(job.owner);
                Some((job, same))
            }
        }
    }

    fn can_admit(&self, st: &PairedState<'a>) -> bool {
        if st.next >= st.total {
            return false;
        }
        if self.bound_assigned {
            st.next - st.done_count < self.window
        } else {
            st.next - st.front < self.window
        }
    }

    fn notify_after_state_change(&self, st: &PairedState<'a>, pushed: usize, terminal_for_assign: bool) {
        if st.failed || (terminal_for_assign && st.assigned_count == 0) {
            self.plan_cv.notify_all();
            self.finish_cv.notify_all();
            return;
        }
        if st.need != 0 || st.next == st.total {
            if st.waiting_plan > 0 {
                self.plan_cv.notify_all();
            }
        } else if st.waiting_plan > 0 && self.can_admit(st) {
            self.plan_cv.notify_one();
        }
        if st.waiting_finish > 0 && pushed > 0 {
            if pushed == 1 && st.assigned_count == 1 {
                self.finish_cv.notify_one();
            } else {
                self.finish_cv.notify_all();
            }
        }
    }

    fn take_finish(&self, preferred_owner: Option<usize>) -> Option<AssignedJob<'a>> {
        let mut st = self.state.lock().unwrap();
        loop {
            if st.failed {
                return None;
            }
            // Always drain already-assigned jobs even after `st.need != 0` so no `&mut`
            // destination slice survives across a multi-epoch growth join.
            if let Some((job, same)) = self.pop_assigned(&mut st, preferred_owner) {
                st.stats.same_owner_finishes += usize::from(same);
                st.stats.stolen_finishes += usize::from(!same);
                if job.is_program {
                    st.stats.open_same_owner += usize::from(same);
                    st.stats.open_stolen += usize::from(!same);
                }
                if (st.need != 0 || st.front == st.total) && st.assigned_count == 0 {
                    self.plan_cv.notify_all();
                    self.finish_cv.notify_all();
                }
                return Some(job);
            }
            if st.need != 0 || st.front == st.total {
                return None;
            }
            st.waiting_finish += 1;
            st = self.finish_cv.wait(st).unwrap();
            st.waiting_finish -= 1;
        }
    }

    fn take_plan(&self, owner: usize) -> Option<PlanWork<'a>> {
        let mut st = self.state.lock().unwrap();
        loop {
            if st.failed || st.need != 0 || st.front == st.total {
                return None;
            }
            if self.can_admit(&st) {
                let idx = st.next;
                st.next += 1;
                if st.next == st.total && st.waiting_plan > 0 {
                    self.plan_cv.notify_all();
                }
                let buf = st.pop_free(owner, self.recycle);
                return Some(PlanWork::Plan(idx, buf));
            }
            if self.elastic {
                if let Some((job, same)) = self.pop_assigned(&mut st, Some(owner)) {
                    st.stats.elastic_finishes += 1;
                    st.stats.same_owner_finishes += usize::from(same);
                    st.stats.stolen_finishes += usize::from(!same);
                    if job.is_program {
                        st.stats.open_same_owner += usize::from(same);
                        st.stats.open_stolen += usize::from(!same);
                    }
                    if (st.need != 0 || st.front == st.total) && st.assigned_count == 0 {
                        self.plan_cv.notify_all();
                        self.finish_cv.notify_all();
                    }
                    return Some(PlanWork::Finish(job));
                }
            }
            if st.next == st.total {
                return None;
            }
            st.waiting_plan += 1;
            st = self.plan_cv.wait(st).unwrap();
            st.waiting_plan -= 1;
        }
    }

    fn finish_plan_block(
        &self,
        owner: usize,
        idx: usize,
        plan: Plan,
        buf: Buffer,
    ) -> Option<AssignedJob<'a>> {
        let mut st = self.state.lock().unwrap();
        if st.failed {
            return None;
        }
        st.track_add(&buf);
        // Inline tiny-block fast path: avoids waking/handing off a 45-byte block to a sibling,
        // while still requiring exact completed `plan.len`, ordered `st.front`, and full CRC.
        if self.inline_tiny
            && st.need == 0
            && idx == st.front
            && buf.is_tiny_non_program(plan.len)
            && plan.len <= st.tail.len()
        {
            let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
            st.tail = tail;
            st.plans[idx] = Some(plan);
            st.owners[idx] = owner;
            st.front += 1;
            st.stats.inline_tiny_finishes += 1;
            st.stats.same_owner_finishes += 1;
            let (pushed, terminal) = self.assign_front(&mut st);
            self.notify_after_state_change(&st, pushed, terminal);
            return Some(AssignedJob {
                block_idx: idx,
                owner,
                buf,
                dst,
                crc: plan.crc,
                is_program: false,
            });
        }
        st.plans[idx] = Some(plan);
        st.owners[idx] = owner;
        st.pending[idx] = Some(buf);
        let (pushed, terminal) = self.assign_front(&mut st);
        self.notify_after_state_change(&st, pushed, terminal);
        None
    }

    fn return_finished(&self, owner: usize, buf: Buffer, live_bytes: usize, pre_cap: usize) {
        let mut st = self.state.lock().unwrap();
        st.done_count += 1;
        st.track_sub(live_bytes, pre_cap);
        st.push_free(owner, buf, self.recycle);
        if st.waiting_plan > 0 {
            if st.failed || st.need != 0 || st.next == st.total {
                self.plan_cv.notify_all();
            } else if self.can_admit(&st) {
                self.plan_cv.notify_one();
            }
        }
    }
}

enum PlanWork<'a> {
    Plan(usize, Buffer),
    Finish(AssignedJob<'a>),
}

/// Paired candidate entry point with exact multi-epoch growth recovery and `HandoffStats`.
/// Returns `None` on any refusal/parse/CRC/panic/spawn error (caller falls back to production),
/// or `Some((bytes, stats))` when completely decoded and validated.
pub fn attempt_paired_split(
    data: &[u8],
    cfg: PairConfig,
) -> Option<(Vec<u8>, HandoffStats)> {
    let p_req = cfg.plan_workers.clamp(1, MAX_WORKERS);
    let f_req = cfg.finish_workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, p_req)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget::budget_pub(data, &bits, &decode.levels, p_req)?;
    let p_n = shape.workers.min(bits.len()).max(1);
    let f_n = f_req.min(bits.len()).max(1);
    let window = cfg.window.max(p_n);

    let first_cap = shape.capacity.min(cfg.first_reserve).min(cfg.limit);
    let mut dst = crate::demand_zero::try_zeroed(first_cap)?;
    decode.decoders.resize_with(p_n, Decoder::default);

    let mut carry = PairedState::fresh(bits.len(), p_n);
    let mut at = 0usize;

    loop {
        carry.stats.epochs += 1;
        let end = dst.len();
        let pool = PairedPool {
            state: Mutex::new(carry.rebind(&mut dst[at..])?),
            plan_cv: Condvar::new(),
            finish_cv: Condvar::new(),
            window,
            mode: cfg.mode,
            elastic: cfg.elastic,
            inline_tiny: cfg.inline_tiny,
            recycle: cfg.recycle,
            bound_assigned: cfg.bound_assigned,
        };
        // Assign any carried pending plans from the previous epoch before spawning workers
        // (essential when `st.next == st.total`, so no Plan thread will call `finish_plan_block`).
        {
            let mut st = pool.state.lock().unwrap();
            let (pushed, terminal) = pool.assign_front(&mut st);
            pool.notify_after_state_change(&st, pushed, terminal);
        }

        let run_finish = |f_idx: usize| {
            let pref = match cfg.mode {
                PairMode::GlobalFifo => None,
                PairMode::SiblingPaired => (f_idx < p_n).then_some(f_idx),
            };
            let r = catch_unwind(AssertUnwindSafe(|| {
                while let Some(job) = pool.take_finish(pref) {
                    let live = job.buf.live_bytes();
                    let cap = job.buf.pre.capacity();
                    if job.buf.finish(job.dst, decode.k)? != job.crc {
                        return None;
                    }
                    pool.return_finished(job.owner, job.buf, live, cap);
                }
                Some(())
            }));
            if !matches!(r, Ok(Some(()))) {
                pool.cancel();
            }
        };

        let run_plan = |owner: usize, decoder: &mut Decoder| {
            let r = catch_unwind(AssertUnwindSafe(|| {
                while let Some(work) = pool.take_plan(owner) {
                    match work {
                        PlanWork::Plan(idx, mut buf) => {
                            let plan = decoder.plan(
                                data,
                                bits[idx],
                                decode.levels[idx],
                                &mut buf,
                                decode.k,
                            )?;
                            if let Some(inline_job) = pool.finish_plan_block(owner, idx, plan, buf) {
                                let live = inline_job.buf.live_bytes();
                                let cap = inline_job.buf.pre.capacity();
                                if inline_job.buf.finish(inline_job.dst, decode.k)? != inline_job.crc {
                                    return None;
                                }
                                pool.return_finished(owner, inline_job.buf, live, cap);
                            }
                        }
                        PlanWork::Finish(job) => {
                            let live = job.buf.live_bytes();
                            let cap = job.buf.pre.capacity();
                            if job.buf.finish(job.dst, decode.k)? != job.crc {
                                return None;
                            }
                            pool.return_finished(job.owner, job.buf, live, cap);
                        }
                    }
                }
                Some(())
            }));
            if !matches!(r, Ok(Some(()))) {
                pool.cancel();
            }
        };

        let spawn_ok = std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(p_n + f_n - 1);
            for (owner, decoder) in decode.decoders.iter_mut().enumerate() {
                match std::thread::Builder::new()
                    .spawn_scoped(scope, move || run_plan(owner, decoder))
                {
                    Ok(h) => handles.push(h),
                    Err(_) => {
                        pool.cancel();
                        for h in handles {
                            let _ = h.join();
                        }
                        return false;
                    }
                }
            }
            for f_idx in 1..f_n {
                match std::thread::Builder::new()
                    .spawn_scoped(scope, move || run_finish(f_idx))
                {
                    Ok(h) => handles.push(h),
                    Err(_) => {
                        pool.cancel();
                        for h in handles {
                            let _ = h.join();
                        }
                        return false;
                    }
                }
            }
            run_finish(0);
            for h in handles {
                let _ = h.join();
            }
            true
        });

        let st = pool.state.into_inner().ok()?;
        if !spawn_ok || st.failed || st.assigned_count != 0 {
            return None;
        }
        at = end - st.tail.len();
        let need = st.need;
        carry = st.rebind(&mut [])?;
        if need == 0 {
            break;
        }
        let want = at.checked_add(need)?;
        if want > cfg.limit {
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
        let mut target = grown.max(want).min(cfg.limit);
        loop {
            let ok = (at <= target / 2)
                .then(|| crate::demand_zero::try_zeroed(target))
                .flatten()
                .map(|mut fresh| {
                    fresh[..at].copy_from_slice(&dst[..at]);
                    dst = fresh;
                })
                .or_else(|| grow(&mut dst, target));
            if ok.is_some() {
                break;
            }
            if target <= want {
                return None;
            }
            target = want + (target - want) / 2;
        }
    }

    if carry.front != bits.len() || !valid(data, &bits, &carry.plans) {
        return None;
    }
    let stats = carry.stats;
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((dst, stats))
}
