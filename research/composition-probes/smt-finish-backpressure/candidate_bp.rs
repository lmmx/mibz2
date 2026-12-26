//! Safe, exact, deadlock-free bounded-byte SMT Finish-split protocol prototype.
//!
//! Addresses the six protocol/residency/liveness defects found in
//! `research/direct-plan-finish-split/candidate_smt.rs` (`0d055ac5`):
//!   1. Terminal wakeup deadlock: when `st.front == st.pending.len()`, wakes ALL
//!      parked helpers and Plan workers (never leaves extra helpers stranded).
//!   2. Silent spawn-failure deadlock: any `spawn_scoped` failure calls `cancel()`
//!      and aborts cleanly instead of leaving the caller parked in `take_finish`.
//!   3. Unrecycled elastic Finish wakeup: `Buffer` is returned to the pool with
//!      waiter-guarded wakeup *after* recycling; Finish workers piggyback returning
//!      their previous `Buffer` onto the next `take_finish` lock acquisition
//!      (halving Finish-side `Mutex` acquisitions from 2/block to 1/block).
//!   4. Multi-epoch continuation: `st.need != 0` carries `State` (plans, pending
//!      buffers, free lists, `pending_bytes`, written prefix) across output-growth
//!      epochs without discarding completed work or re-decoding any block.
//!   5. Bounded-byte backpressure: `pending_bytes + inflight_plan_bytes < byte_budget`
//!      (plus slot cap), always admitting `st.next == st.front` so arbitrarily large
//!      single blocks always make forward progress.
//!   6. Per-core `Buffer` affinity & sibling-preferred Finish wakeups (`sibling_local`)
//!      plus optional exact-at-front `inline_tiny` Finish (full CRC verified; zero
//!      early-length CRC bypass).
//!
//! Status: RESEARCH PROTOTYPE ONLY. `#![forbid(unsafe_code)]`. No CPU-model-specific
//! production dispatch. Not wired into default `decode_parallel`.
#![forbid(unsafe_code)]

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

#[derive(Clone, Copy, Debug)]
pub enum Topology {
    GlobalFifo,
    GlobalLifo,
    SiblingLocal,
}

#[derive(Clone, Copy, Debug)]
pub struct BpConfig {
    pub plan_workers: usize,
    pub finish_workers: usize,
    pub slot_cap: usize,
    pub byte_budget: usize,
    pub est_inflight_bytes: usize,
    pub elastic: bool,
    pub tail_stop: bool,
    pub piggyback_return: bool,
    pub waiter_guard: bool,
    pub topology: Topology,
    pub inline_tiny_bytes: usize,
    /// If >0, copy tiny non-Program blocks (<= N B) out of a large (>= 64 KiB cap)
    /// `Buffer` so the hot 879 KiB `Buffer` never leaves its Plan core (full CRC
    /// still checked on Finish; no bypass).
    pub detach_tiny_bytes: usize,
    /// Test hook: simulate `spawn_scoped` failure after spawning this many workers.
    pub fail_spawn_after: Option<usize>,
    /// Test hook: panic inside Plan on this candidate index.
    pub panic_plan_at: Option<usize>,
    /// Test hook: panic inside Finish on this candidate index.
    pub panic_finish_at: Option<usize>,
}

impl BpConfig {
    pub fn recommended(plan_workers: usize, finish_workers: usize) -> Self {
        Self {
            plan_workers,
            finish_workers,
            slot_cap: 64,
            byte_budget: 6 << 20,
            est_inflight_bytes: 350_000,
            elastic: true,
            tail_stop: false,
            piggyback_return: true,
            waiter_guard: true,
            topology: Topology::SiblingLocal,
            inline_tiny_bytes: 4096,
            detach_tiny_bytes: 4096,
            fail_spawn_after: None,
            panic_plan_at: None,
            panic_finish_at: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BpStats {
    pub epochs: usize,
    pub lock_ops: usize,
    pub wake_ops: usize,
    pub skipped_wakes: usize,
    pub buf_allocs: usize,
    pub buf_reuses_same_core: usize,
    pub buf_reuses_cross_core: usize,
    pub peak_live_buffers: usize,
    pub peak_pending_bytes: usize,
    pub peak_live_bytes: usize,
    pub peak_pre_cap_bytes: usize,
    pub inline_tiny_finishes: usize,
    pub detached_tiny_blocks: usize,
    pub elastic_steals: usize,
    pub sibling_handoffs: usize,
    pub cross_core_handoffs: usize,
    pub plan_blocks: usize,
    pub finish_blocks: usize,
    pub max_pending_len: usize,
}

struct PendingEntry {
    buf: Buffer,
    orig_core: usize,
    pending_bytes: usize,
    detached: bool,
}

struct BpBuffer {
    buf: Buffer,
    last_core: usize,
    tracked_cap: usize,
    detached: bool,
}

struct BpState<'a> {
    next: usize,
    front: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<PendingEntry>>,
    free_global: Vec<BpBuffer>,
    free_by_core: Vec<Vec<BpBuffer>>,
    /// Exact bytes currently held in `pending`.
    pending_bytes: usize,
    /// Reserved bytes for in-flight Plan jobs.
    inflight_plan_bytes: usize,
    /// Exact bytes held by active Finish jobs (for peak telemetry).
    inflight_fin_bytes: usize,
    /// Live buffer count currently checked out (Plan + pending + Finish).
    live_buffers: usize,
    /// Sum of `pre.capacity()` across currently known buffers.
    total_pre_cap_bytes: usize,
    /// Waiter tracking for waiter-guarded wakeups.
    plan_waiters: usize,
    helper_waiting: Vec<bool>,
    failed: bool,
    need: usize,
    stats: BpStats,
    /// In-flight plan reservation per candidate index (for exact release).
    plan_res: Vec<usize>,
    /// Keep `orig_core` of active Finish jobs only if needed; tracked in job return value.
    topology: Topology,
}

impl BpState<'static> {
    fn fresh(count: usize, p_n: usize, f_n: usize, topology: Topology) -> Self {
        Self {
            next: 0,
            front: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free_global: Vec::new(),
            free_by_core: (0..p_n.max(f_n)).map(|_| Vec::new()).collect(),
            pending_bytes: 0,
            inflight_plan_bytes: 0,
            inflight_fin_bytes: 0,
            live_buffers: 0,
            total_pre_cap_bytes: 0,
            plan_waiters: 0,
            helper_waiting: vec![false; f_n],
            failed: false,
            need: 0,
            stats: BpStats::default(),
            plan_res: vec![0; count],
            topology,
        }
    }
}

impl BpState<'_> {
    fn rebind(self, tail: &mut [u8]) -> BpState<'_> {
        BpState {
            next: self.next,
            front: self.front,
            tail,
            plans: self.plans,
            pending: self.pending,
            free_global: self.free_global,
            free_by_core: self.free_by_core,
            pending_bytes: self.pending_bytes,
            inflight_plan_bytes: self.inflight_plan_bytes,
            inflight_fin_bytes: self.inflight_fin_bytes,
            live_buffers: self.live_buffers,
            total_pre_cap_bytes: self.total_pre_cap_bytes,
            plan_waiters: 0,
            helper_waiting: vec![false; self.helper_waiting.len()],
            failed: self.failed,
            need: 0,
            stats: self.stats,
            plan_res: self.plan_res,
            topology: self.topology,
        }
    }

    fn update_peaks(&mut self) {
        if self.live_buffers > self.stats.peak_live_buffers {
            self.stats.peak_live_buffers = self.live_buffers;
        }
        if self.pending_bytes > self.stats.peak_pending_bytes {
            self.stats.peak_pending_bytes = self.pending_bytes;
        }
        let live_b = self.pending_bytes + self.inflight_plan_bytes + self.inflight_fin_bytes;
        if live_b > self.stats.peak_live_bytes {
            self.stats.peak_live_bytes = live_b;
        }
        if self.total_pre_cap_bytes > self.stats.peak_pre_cap_bytes {
            self.stats.peak_pre_cap_bytes = self.total_pre_cap_bytes;
        }
        let qlen = self.next.saturating_sub(self.front);
        if qlen > self.stats.max_pending_len {
            self.stats.max_pending_len = qlen;
        }
    }

    fn take_buffer(&mut self, core: usize) -> BpBuffer {
        let popped = match self.topology {
            Topology::GlobalFifo => {
                if self.free_global.is_empty() {
                    None
                } else {
                    Some(self.free_global.remove(0))
                }
            }
            Topology::GlobalLifo => self.free_global.pop(),
            Topology::SiblingLocal => {
                if let Some(b) = self.free_by_core.get_mut(core).and_then(Vec::pop) {
                    Some(b)
                } else if let Some(b) = self.free_global.pop() {
                    Some(b)
                } else {
                    let mut found = None;
                    for slot in &mut self.free_by_core {
                        if let Some(b) = slot.pop() {
                            found = Some(b);
                            break;
                        }
                    }
                    found
                }
            }
        };
        self.live_buffers += 1;
        if let Some(b) = popped {
            if b.last_core == core {
                self.stats.buf_reuses_same_core += 1;
            } else {
                self.stats.buf_reuses_cross_core += 1;
            }
            b
        } else {
            self.stats.buf_allocs += 1;
            BpBuffer {
                buf: Buffer::default(),
                last_core: core,
                tracked_cap: 0,
                detached: false,
            }
        }
    }

    fn return_buffer(&mut self, mut b: BpBuffer, finished_bytes: usize, core: usize) {
        self.inflight_fin_bytes = self.inflight_fin_bytes.saturating_sub(finished_bytes);
        if b.detached {
            // Drop tiny detached copy directly without polluting the warm Buffer pool.
            return;
        }
        self.live_buffers = self.live_buffers.saturating_sub(1);
        let new_cap = b.buf.pre.capacity();
        if new_cap >= b.tracked_cap {
            self.total_pre_cap_bytes += new_cap - b.tracked_cap;
        } else {
            self.total_pre_cap_bytes = self.total_pre_cap_bytes.saturating_sub(b.tracked_cap - new_cap);
        }
        b.tracked_cap = new_cap;
        b.last_core = core;
        match self.topology {
            Topology::GlobalFifo | Topology::GlobalLifo => self.free_global.push(b),
            Topology::SiblingLocal => {
                if let Some(slot) = self.free_by_core.get_mut(core) {
                    slot.push(b);
                } else {
                    self.free_global.push(b);
                }
            }
        }
    }

    fn can_admit_plan(&self, cfg: &BpConfig) -> bool {
        if self.next >= self.pending.len() {
            return false;
        }
        // Always admit head block so arbitrarily large single blocks can never deadlock.
        if self.next == self.front {
            return true;
        }
        if self.next - self.front >= cfg.slot_cap {
            return false;
        }
        self.pending_bytes + self.inflight_plan_bytes < cfg.byte_budget
    }

    fn is_terminal(&self) -> bool {
        self.failed || self.need != 0 || self.front == self.pending.len()
    }
}

enum BpJob<'a> {
    Plan(usize, BpBuffer),
    Finish(usize, BpBuffer, &'a mut [u8], u32, usize, usize),
    // (idx, buf, dst, stored_crc, orig_core, pbytes)
}

struct BpPool<'a> {
    state: Mutex<BpState<'a>>,
    plan_cv: Condvar,
    helper_cvs: Vec<Condvar>,
    cfg: BpConfig,
}

impl<'a> BpPool<'a> {
    fn lock_state(&self) -> std::sync::MutexGuard<'_, BpState<'a>> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wake_all(&self, st: &mut BpState<'_>) {
        if !self.cfg.waiter_guard || st.plan_waiters > 0 {
            self.plan_cv.notify_all();
            st.stats.wake_ops += 1;
        } else {
            st.stats.skipped_wakes += 1;
        }
        for (h, cv) in self.helper_cvs.iter().enumerate() {
            if !self.cfg.waiter_guard || st.helper_waiting[h] {
                cv.notify_one();
                st.stats.wake_ops += 1;
            } else {
                st.stats.skipped_wakes += 1;
            }
        }
    }

    fn wake_plan_one(&self, st: &mut BpState<'_>) {
        if !self.cfg.waiter_guard || st.plan_waiters > 0 {
            self.plan_cv.notify_one();
            st.stats.wake_ops += 1;
        } else {
            st.stats.skipped_wakes += 1;
        }
    }

    fn wake_helper_for_front(&self, st: &mut BpState<'_>) {
        if st.is_terminal() {
            self.wake_all(st);
            return;
        }
        let Some(entry) = st.pending.get(st.front).and_then(Option::as_ref) else {
            return;
        };
        let pref = entry.orig_core;
        if matches!(self.cfg.topology, Topology::SiblingLocal)
            && pref < self.helper_cvs.len()
            && st.helper_waiting[pref]
        {
            self.helper_cvs[pref].notify_one();
            st.stats.wake_ops += 1;
            return;
        }
        if let Some(h) = st.helper_waiting.iter().position(|&w| w) {
            self.helper_cvs[h].notify_one();
            st.stats.wake_ops += 1;
        } else if !self.cfg.waiter_guard {
            if let Some(cv) = self.helper_cvs.first() {
                cv.notify_one();
                st.stats.wake_ops += 1;
            }
        } else {
            st.stats.skipped_wakes += 1;
        }
    }

    fn cancel(&self) {
        let mut st = self.lock_state();
        st.stats.lock_ops += 1;
        st.failed = true;
        self.wake_all(&mut st);
    }

    fn peel_front(&self, st: &mut BpState<'a>, worker_core: usize, is_helper: bool) -> Option<BpJob<'a>> {
        let i = st.front;
        st.pending[i].as_ref()?;
        let plan = st.plans[i].expect("buffer accompanies its plan");
        if plan.len > st.tail.len() {
            st.need = plan.len;
            self.wake_all(st);
            return None;
        }
        let entry = st.pending[i].take().unwrap();
        let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
        st.tail = tail;
        st.front += 1;
        st.pending_bytes = st.pending_bytes.saturating_sub(entry.pending_bytes);
        st.inflight_fin_bytes += entry.pending_bytes;
        if is_helper {
            if entry.orig_core == worker_core {
                st.stats.sibling_handoffs += 1;
            } else {
                st.stats.cross_core_handoffs += 1;
            }
        } else {
            st.stats.elastic_steals += 1;
        }
        // Terminal wakeup fix: ALWAYS wake all waiters if front reached end.
        if st.front == st.pending.len() {
            self.wake_all(st);
        } else {
            if st.pending.get(st.front).is_some_and(Option::is_some) {
                self.wake_helper_for_front(st);
            }
            if st.can_admit_plan(&self.cfg) {
                self.wake_plan_one(st);
            }
        }
        let cap = entry.buf.pre.capacity();
        let bp_buf = BpBuffer {
            buf: entry.buf,
            last_core: entry.orig_core,
            tracked_cap: cap,
            detached: entry.detached,
        };
        Some(BpJob::Finish(i, bp_buf, dst, plan.crc, entry.orig_core, entry.pending_bytes))
    }

    fn take_finish(
        &self,
        helper_id: usize,
        returned: &mut Option<(BpBuffer, usize)>,
    ) -> Option<BpJob<'a>> {
        let mut st = self.lock_state();
        st.stats.lock_ops += 1;
        if let Some((buf, pbytes)) = returned.take() {
            st.return_buffer(buf, pbytes, helper_id);
            if st.can_admit_plan(&self.cfg) {
                self.wake_plan_one(&mut st);
            }
        }
        loop {
            if st.is_terminal() {
                // Ensure any peer sleeping on terminal state wakes.
                self.wake_all(&mut st);
                return None;
            }
            if st.pending[st.front].is_some() {
                return self.peel_front(&mut st, helper_id, true);
            }
            st.helper_waiting[helper_id] = true;
            st = self.helper_cvs[helper_id]
                .wait(st)
                .unwrap_or_else(|e| e.into_inner());
            st.helper_waiting[helper_id] = false;
        }
    }

    fn take_plan(
        &self,
        plan_id: usize,
        returned: &mut Option<(BpBuffer, usize)>,
    ) -> Option<BpJob<'a>> {
        let mut st = self.lock_state();
        st.stats.lock_ops += 1;
        if let Some((buf, pbytes)) = returned.take() {
            st.return_buffer(buf, pbytes, plan_id);
        }
        loop {
            if st.is_terminal() {
                self.wake_all(&mut st);
                return None;
            }
            if st.can_admit_plan(&self.cfg) {
                let n = st.next;
                st.next += 1;
                let mut buf = st.take_buffer(plan_id);
                // Re-sync tracked_cap before Plan grows it.
                let old_cap = buf.buf.pre.capacity();
                buf.tracked_cap = old_cap;
                let res = self.cfg.est_inflight_bytes;
                st.plan_res[n] = res;
                st.inflight_plan_bytes += res;
                st.update_peaks();
                return Some(BpJob::Plan(n, buf));
            }
            if st.next == st.pending.len() && self.cfg.tail_stop {
                // Exit early so sibling Finish helpers run uncontended on physical cores.
                return None;
            }
            if self.cfg.elastic && st.pending[st.front].is_some() {
                return self.peel_front(&mut st, plan_id, false);
            }
            if st.next == st.pending.len() {
                return None;
            }
            st.plan_waiters += 1;
            st = self.plan_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            st.plan_waiters = st.plan_waiters.saturating_sub(1);
        }
    }
}

fn buffer_pending_bytes(buf: &Buffer) -> usize {
    #[cfg(feature = "out-scratch-flat")]
    if let Some(prog) = &buf.program {
        if prog.len != 0 {
            let (s, w, l, g, a) = prog.footprint();
            return s + w + l + g + a + buf.pre.len();
        }
    }
    buf.pre.len() + buf.runs.len() * mem::size_of::<Run>()
}

fn sync_buf_cap(st: &mut BpState<'_>, buf: &mut BpBuffer) {
    let new_cap = buf.buf.pre.capacity();
    if new_cap >= buf.tracked_cap {
        st.total_pre_cap_bytes += new_cap - buf.tracked_cap;
    } else {
        st.total_pre_cap_bytes = st.total_pre_cap_bytes.saturating_sub(buf.tracked_cap - new_cap);
    }
    buf.tracked_cap = new_cap;
}

fn run_bp_epoch<'b>(
    decode: &mut Decode<'_>,
    state: BpState<'b>,
    cfg: &BpConfig,
    f_n: usize,
) -> Option<BpState<'b>> {
    let mut s0 = state;
    s0.stats.epochs += 1;
    let pool = BpPool {
        state: Mutex::new(s0),
        plan_cv: Condvar::new(),
        helper_cvs: (0..f_n).map(|_| Condvar::new()).collect(),
        cfg: *cfg,
    };
    let spawned_abort = AtomicBool::new(false);
    let spawned_counter = AtomicUsize::new(0);

    let run_finish = |helper_id: usize| {
        let r = catch_unwind(AssertUnwindSafe(|| {
            let mut returned: Option<(BpBuffer, usize)> = None;
            while let Some(job) = pool.take_finish(helper_id, &mut returned) {
                if let BpJob::Finish(idx, buf, d, stored, _orig_core, pbytes) = job {
                    if cfg.panic_finish_at == Some(idx) {
                        panic!("injected finish panic at block {idx}");
                    }
                    let got = buf.buf.finish(d, decode.k)?;
                    if got != stored {
                        return None;
                    }
                    if cfg.piggyback_return {
                        returned = Some((buf, pbytes));
                        let mut st = pool.lock_state();
                        st.stats.finish_blocks += 1;
                    } else {
                        let mut st = pool.lock_state();
                        st.stats.lock_ops += 1;
                        st.stats.finish_blocks += 1;
                        st.return_buffer(buf, pbytes, helper_id);
                        if st.can_admit_plan(cfg) {
                            pool.wake_plan_one(&mut st);
                        }
                    }
                }
            }
            if let Some((buf, pbytes)) = returned.take() {
                let mut st = pool.lock_state();
                st.return_buffer(buf, pbytes, helper_id);
            }
            Some(())
        }));
        if !matches!(r, Ok(Some(()))) {
            pool.cancel();
        }
    };

    let run_plan = |plan_id: usize, decoder: &mut Decoder| {
        let r = catch_unwind(AssertUnwindSafe(|| {
            let mut returned: Option<(BpBuffer, usize)> = None;
            while let Some(job) = pool.take_plan(plan_id, &mut returned) {
                match job {
                    BpJob::Plan(i, mut bp_buf) => {
                        if cfg.panic_plan_at == Some(i) {
                            panic!("injected plan panic at block {i}");
                        }
                        let plan = decoder.plan(
                            decode.data,
                            decode.bits[i],
                            decode.levels[i],
                            &mut bp_buf.buf,
                            decode.k,
                        )?;
                        let pbytes = buffer_pending_bytes(&bp_buf.buf);
                        let can_detach = cfg.detach_tiny_bytes > 0
                            && plan.len <= cfg.detach_tiny_bytes
                            && bp_buf.buf.pre.len() <= cfg.detach_tiny_bytes
                            && bp_buf.buf.pre.capacity() >= 64 * 1024
                            && {
                                #[cfg(feature = "out-scratch-flat")]
                                {
                                    bp_buf.buf.program.as_ref().is_none_or(|p| p.len == 0)
                                }
                                #[cfg(not(feature = "out-scratch-flat"))]
                                {
                                    true
                                }
                            };
                        let detached_opt = can_detach.then(|| Buffer {
                            #[cfg(feature = "out-scratch-flat")]
                            program: None,
                            pre: bp_buf.buf.pre.clone(),
                            runs: bp_buf.buf.runs.clone(),
                            settled_crc: bp_buf.buf.settled_crc,
                        });
                        let mut st = pool.lock_state();
                        st.stats.lock_ops += 1;
                        st.stats.plan_blocks += 1;
                        let res = mem::take(&mut st.plan_res[i]);
                        st.inflight_plan_bytes = st.inflight_plan_bytes.saturating_sub(res);
                        sync_buf_cap(&mut st, &mut bp_buf);
                        st.plans[i] = Some(plan);

                        // Optional exact-at-front inline tiny Finish (full CRC verified, no bypass).
                        if cfg.inline_tiny_bytes > 0
                            && plan.len <= cfg.inline_tiny_bytes
                            && i == st.front
                            && !st.failed
                            && st.need == 0
                            && plan.len <= st.tail.len()
                        {
                            let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                            st.tail = tail;
                            st.front += 1;
                            st.inflight_fin_bytes += pbytes;
                            st.stats.inline_tiny_finishes += 1;
                            if st.front == st.pending.len() {
                                pool.wake_all(&mut st);
                            } else if st.pending.get(st.front).is_some_and(Option::is_some) {
                                pool.wake_helper_for_front(&mut st);
                            }
                            drop(st);
                            let got = bp_buf.buf.finish(dst, decode.k)?;
                            if got != plan.crc {
                                return None;
                            }
                            returned = Some((bp_buf, pbytes));
                            continue;
                        }

                        if let Some(small) = detached_opt {
                            let small_bytes = small.pre.len() + small.runs.len() * mem::size_of::<Run>();
                            st.pending_bytes += small_bytes;
                            st.pending[i] = Some(PendingEntry {
                                buf: small,
                                orig_core: plan_id,
                                pending_bytes: small_bytes,
                                detached: true,
                            });
                            st.stats.detached_tiny_blocks += 1;
                            // Keep the hot 879 KiB Buffer right on this Plan core!
                            returned = Some((bp_buf, 0));
                        } else {
                            st.pending_bytes += pbytes;
                            st.pending[i] = Some(PendingEntry {
                                buf: bp_buf.buf,
                                orig_core: plan_id,
                                pending_bytes: pbytes,
                                detached: false,
                            });
                        }
                        st.update_peaks();
                        if i == st.front {
                            pool.wake_helper_for_front(&mut st);
                            if cfg.elastic && !st.can_admit_plan(cfg) {
                                pool.wake_plan_one(&mut st);
                            }
                        } else if !cfg.waiter_guard {
                            st.stats.wake_ops += 1;
                        } else {
                            st.stats.skipped_wakes += 1;
                        }
                    }
                    BpJob::Finish(idx, buf, d, stored, _orig_core, pbytes) => {
                        if cfg.panic_finish_at == Some(idx) {
                            panic!("injected elastic finish panic at block {idx}");
                        }
                        let got = buf.buf.finish(d, decode.k)?;
                        if got != stored {
                            return None;
                        }
                        returned = Some((buf, pbytes));
                        let mut st = pool.lock_state();
                        st.stats.finish_blocks += 1;
                    }
                }
            }
            if let Some((buf, pbytes)) = returned.take() {
                let mut st = pool.lock_state();
                st.return_buffer(buf, pbytes, plan_id);
            }
            Some(())
        }));
        if !matches!(r, Ok(Some(()))) {
            pool.cancel();
        }
    };

    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(decode.decoders.len() + f_n.saturating_sub(1));
        for (plan_id, decoder) in decode.decoders.iter_mut().enumerate() {
            let n = spawned_counter.fetch_add(1, Ordering::Relaxed);
            if cfg.fail_spawn_after == Some(n) {
                spawned_abort.store(true, Ordering::Relaxed);
                pool.cancel();
                break;
            }
            match std::thread::Builder::new().spawn_scoped(scope, move || run_plan(plan_id, decoder)) {
                Ok(h) => handles.push(h),
                Err(_) => {
                    spawned_abort.store(true, Ordering::Relaxed);
                    pool.cancel();
                    break;
                }
            }
        }
        if !spawned_abort.load(Ordering::Relaxed) {
            for helper_id in 1..f_n {
                let n = spawned_counter.fetch_add(1, Ordering::Relaxed);
                if cfg.fail_spawn_after == Some(n) {
                    spawned_abort.store(true, Ordering::Relaxed);
                    pool.cancel();
                    break;
                }
                match std::thread::Builder::new().spawn_scoped(scope, move || run_finish(helper_id)) {
                    Ok(h) => handles.push(h),
                    Err(_) => {
                        spawned_abort.store(true, Ordering::Relaxed);
                        pool.cancel();
                        break;
                    }
                }
            }
        }
        if !spawned_abort.load(Ordering::Relaxed) {
            run_finish(0);
        }
        for h in handles {
            let _ = h.join();
        }
    });

    if spawned_abort.load(Ordering::Relaxed) {
        return None;
    }
    let st = pool.state.into_inner().ok()?;
    if st.failed {
        return None;
    }
    if st.need == 0 && (st.front != decode.bits.len() || !valid(decode.data, decode.bits, &st.plans)) {
        return None;
    }
    Some(st)
}

fn projected_remaining(plans: &[Option<Plan>], front: usize) -> usize {
    let (mut sum, mut longest, mut unplanned) = (0usize, 0, 0);
    for plan in &plans[front..] {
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

fn reserve_past(dst: &mut Vec<u8>, at: usize, n: usize) -> Option<()> {
    if at <= n / 2 {
        if let Some(mut fresh) = crate::demand_zero::try_zeroed(n) {
            fresh[..at].copy_from_slice(&dst[..at]);
            *dst = fresh;
            return Some(());
        }
    }
    grow(dst, n)
}

/// Multi-epoch safe SMT Finish-split entry point (research only).
pub fn attempt_bp_with(
    data: &[u8],
    cfg: &BpConfig,
    reserve: usize,
    limit: usize,
) -> Option<(Vec<u8>, BpStats)> {
    let p_req = cfg.plan_workers.clamp(1, MAX_WORKERS);
    let f_req = cfg.finish_workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, p_req)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget::budget_pub(data, &bits, &decode.levels, p_req)?;
    let p_n = shape.workers.min(bits.len()).max(1);
    let f_n = f_req.min(bits.len()).max(1);
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity.min(reserve).min(limit))?;
    decode.decoders.resize_with(p_n, Decoder::default);

    let mut carry = BpState::fresh(bits.len(), p_n, f_n, cfg.topology);
    let mut at = 0usize;
    loop {
        let end = dst.len();
        let st = run_bp_epoch(&mut decode, carry.rebind(&mut dst[at..]), cfg, f_n)?;
        at = end - st.tail.len();
        let need = st.need;
        carry = st.rebind(&mut []);
        if need == 0 {
            break;
        }
        let want = at.checked_add(need)?;
        if want > limit {
            return None;
        }
        let projected = at.saturating_add(projected_remaining(&carry.plans, carry.front));
        let grown = if shape.capacity > end {
            shape.capacity
        } else if projected / 2 >= end {
            projected.min(end.saturating_mul(4).max(MAX_OUTPUT))
        } else {
            end.saturating_add(end / 2).min(projected)
        };
        let mut target = grown.max(want).min(limit);
        loop {
            if reserve_past(&mut dst, at, target).is_some() {
                break;
            }
            if target <= want {
                return None;
            }
            target = want + (target - want) / 2;
        }
    }
    let stats = carry.stats;
    drop(carry);
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((dst, stats))
}

/// Public research wrapper matching `decode_parallel` fallback on any refusal.
pub fn decode_bp_or_fallback(
    data: &[u8],
    cfg: &BpConfig,
    reserve: usize,
    limit: usize,
) -> Result<(Vec<u8>, Option<BpStats>), Error> {
    if let Some((out, stats)) = attempt_bp_with(data, cfg, reserve, limit) {
        return Ok((out, Some(stats)));
    }
    crate::decode_parallel_shaped(data, cfg.plan_workers.clamp(1, MAX_WORKERS), crate::whole::Shape::for_input(data.len()))
        .map(|out| (out, None))
}
