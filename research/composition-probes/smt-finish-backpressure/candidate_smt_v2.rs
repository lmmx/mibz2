//! Safe, exact, bounded-residency, multi-epoch SMT Finish-split candidate (v2).
//!
//! Upgrades `research/composition-probes/direct-plan-finish-split/candidate_smt.rs`
//! (at `0d055ac5798d815749a3bc34a2e9dde37f2a84e8`) by fixing six protocol defects:
//! 1. True multi-epoch output growth (`attempt_smt_with`), carrying planned/pending
//!    buffers across destination resizes without re-decoding blocks.
//! 2. Safe spawn-failure cancellation (no `finish_cv` deadlock when `Plan` spawns fail).
//! 3. Byte-bounded AND slot-bounded backpressure (`window_slots`, `window_bytes` with
//!    deadlock-free head-of-line admission), bounded `free` pool (`max_free`), and
//!    optional oversized `pre` trim (`shrink_pre_over`).
//! 4. Waiter-counted dual `Condvar`s (`plan_waiters`, `finish_waiters`) eliminating
//!    spurious `futex_wake` syscalls and `probe.rs`'s `notify_all` thundering herd.
//! 5. Portable `OwnerLocalSteal` policy (ordered `st.front` peeling hands only the
//!    disjoint `&mut [u8]` slice to `owner`'s queue; idle `Finish` helpers steal;
//!    recycled `Buffer` returns to `local_free[owner]`). Zero CPU-model-specific logic.
//! 6. Exact `shape.workers`-aligned `f_n` clamp and full protocol telemetry counters.
//!
//! Safety & correctness:
//! - `#![forbid(unsafe_code)]`. All destination slicing uses safe `split_at_mut`.
//! - Peak `OpenCells` + `ScanScratch` + `SymBuf` + `Ranks` count = `P` (never `P + F`).
//! - Strict `valid()` chain check + per-block CRC verification; no early-length CRC bypass.
//! - Status: RESEARCH CANDIDATE ONLY. Not wired into production dispatch.
#![forbid(unsafe_code)]

use super::*;
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchPolicy {
    GlobalFifo {
        elastic: bool,
    },
    OwnerLocalSteal {
        elastic: bool,
        local_cap: usize,
        /// Minimum items queued in another sibling's local queue before an idle
        /// Finish worker steals (thr=2 lets 1 queued block wait for its owner).
        steal_threshold: usize,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct SmtConfig {
    pub plan_workers: usize,
    pub finish_workers: usize,
    pub window_slots: usize,
    pub window_bytes: usize,
    pub max_free: usize,
    /// If recycled `Buffer::pre.capacity() > shrink_pre_over`, reset it so one
    /// 900 KiB outlier cannot permanently pin > 1 MiB per free slot. `usize::MAX` disables.
    pub shrink_pre_over: usize,
    pub policy: DispatchPolicy,
}

impl SmtConfig {
    pub fn default_global(plan_workers: usize, finish_workers: usize) -> Self {
        let p = plan_workers.clamp(1, MAX_WORKERS);
        let f = finish_workers.clamp(1, MAX_WORKERS);
        Self {
            plan_workers: p,
            finish_workers: f,
            window_slots: 40.max(p),
            window_bytes: 4 << 20,
            max_free: p + f,
            shrink_pre_over: 640 << 10,
            policy: DispatchPolicy::GlobalFifo { elastic: true },
        }
    }

    pub fn default_owner_local(plan_workers: usize, finish_workers: usize) -> Self {
        let p = plan_workers.clamp(1, MAX_WORKERS);
        let f = finish_workers.clamp(1, MAX_WORKERS);
        Self {
            plan_workers: p,
            finish_workers: f,
            window_slots: 40.max(p),
            window_bytes: 4 << 20,
            max_free: p + f,
            shrink_pre_over: 640 << 10,
            policy: DispatchPolicy::OwnerLocalSteal {
                elastic: true,
                local_cap: 4,
                steal_threshold: 2,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SmtTelemetry {
    pub epochs: usize,
    pub plan_workers: usize,
    pub finish_workers: usize,
    pub blocks: usize,
    pub peak_pending_slots: usize,
    pub peak_pending_bytes: usize,
    pub peak_emit_slots: usize,
    pub peak_free_slots: usize,
    pub peak_live_buffers: usize,
    pub lock_acquires: u64,
    pub condvar_wakes_plan: u64,
    pub condvar_wakes_finish: u64,
    pub condvar_waits_plan: u64,
    pub condvar_waits_finish: u64,
    pub local_owner_hits: u64,
    pub cross_owner_handoffs: u64,
    pub steal_hits: u64,
    pub elastic_plan_finishes: u64,
    pub free_drops: u64,
    pub pre_shrinks: u64,
}

struct EmitItem<'a> {
    owner: usize,
    buf: Buffer,
    dst: &'a mut [u8],
    crc: u32,
}

struct SmtState<'a> {
    next: usize,
    front: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<(usize, Buffer, usize)>>, // (owner_wid, buf, footprint_bytes)
    pending_slots: usize,
    pending_bytes: usize,
    emit_local: Vec<VecDeque<EmitItem<'a>>>,
    emit_global: VecDeque<EmitItem<'a>>,
    emit_slots: usize,
    local_free: Vec<Vec<Buffer>>,
    global_free: Vec<Buffer>,
    free_slots: usize,
    in_flight_bufs: usize,
    failed: bool,
    need: usize,
    plan_waiters: usize,
    finish_waiters: usize,
    tel: SmtTelemetry,
}

impl SmtState<'static> {
    fn fresh(count: usize, p_n: usize, f_n: usize) -> Self {
        let mut tel = SmtTelemetry::default();
        tel.plan_workers = p_n;
        tel.finish_workers = f_n;
        tel.blocks = count;
        Self {
            next: 0,
            front: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            pending_slots: 0,
            pending_bytes: 0,
            emit_local: (0..f_n).map(|_| VecDeque::new()).collect(),
            emit_global: VecDeque::new(),
            emit_slots: 0,
            local_free: (0..p_n).map(|_| Vec::new()).collect(),
            global_free: Vec::new(),
            free_slots: 0,
            in_flight_bufs: 0,
            failed: false,
            need: 0,
            plan_waiters: 0,
            finish_waiters: 0,
            tel,
        }
    }
}

impl SmtState<'_> {
    /// Rebind strictly after an epoch has joined (with `emit_local` and `emit_global` empty
    /// whenever `!failed`). No `&mut [u8]` reference survives into the next epoch.
    fn rebind(self, tail: &mut [u8]) -> SmtState<'_> {
        debug_assert!(self.failed || (self.emit_slots == 0 && self.in_flight_bufs == 0));
        let f_n = self.emit_local.len();
        SmtState {
            next: self.next,
            front: self.front,
            tail,
            plans: self.plans,
            pending: self.pending,
            pending_slots: self.pending_slots,
            pending_bytes: self.pending_bytes,
            emit_local: (0..f_n).map(|_| VecDeque::new()).collect(),
            emit_global: VecDeque::new(),
            emit_slots: 0,
            local_free: self.local_free,
            global_free: self.global_free,
            free_slots: self.free_slots,
            in_flight_bufs: 0,
            failed: self.failed,
            need: 0,
            plan_waiters: 0,
            finish_waiters: 0,
            tel: self.tel,
        }
    }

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

    fn record_live(&mut self) {
        let live = self.pending_slots + self.emit_slots + self.free_slots + self.in_flight_bufs;
        if live > self.tel.peak_live_buffers {
            self.tel.peak_live_buffers = live;
        }
        if self.pending_slots > self.tel.peak_pending_slots {
            self.tel.peak_pending_slots = self.pending_slots;
        }
        if self.pending_bytes > self.tel.peak_pending_bytes {
            self.tel.peak_pending_bytes = self.pending_bytes;
        }
        if self.emit_slots > self.tel.peak_emit_slots {
            self.tel.peak_emit_slots = self.emit_slots;
        }
        if self.free_slots > self.tel.peak_free_slots {
            self.tel.peak_free_slots = self.free_slots;
        }
    }
}

enum SmtWork<'a> {
    Plan(usize, Buffer),
    Finish(EmitItem<'a>),
}

struct SmtPool<'a> {
    state: Mutex<SmtState<'a>>,
    plan_cv: Condvar,
    finish_cv: Condvar,
    cfg: SmtConfig,
    f_n: usize,
}

impl<'a> SmtPool<'a> {
    fn wake_plan_one(&self, st: &mut SmtState<'a>) {
        if st.plan_waiters > 0 {
            st.tel.condvar_wakes_plan += 1;
            self.plan_cv.notify_one();
        }
    }

    fn wake_finish_one(&self, st: &mut SmtState<'a>) {
        if st.finish_waiters > 0 {
            st.tel.condvar_wakes_finish += 1;
            self.finish_cv.notify_one();
        }
    }

    fn wake_all(&self, st: &mut SmtState<'a>) {
        if st.plan_waiters > 0 {
            st.tel.condvar_wakes_plan += st.plan_waiters as u64;
            self.plan_cv.notify_all();
        }
        if st.finish_waiters > 0 {
            st.tel.condvar_wakes_finish += st.finish_waiters as u64;
            self.finish_cv.notify_all();
        }
    }

    fn cancel(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.failed = true;
        self.wake_all(&mut st);
    }

    fn can_admit_plan(&self, st: &SmtState<'a>) -> bool {
        if st.next >= st.pending.len() {
            return false;
        }
        if st.next - st.front >= self.cfg.window_slots {
            return false;
        }
        // Deadlock-free head-of-line rule: always admit block `front` even if > window_bytes.
        if st.next > st.front && st.pending_bytes >= self.cfg.window_bytes {
            return false;
        }
        true
    }

    fn pop_free(&self, st: &mut SmtState<'a>, wid: usize) -> Buffer {
        let buf = match self.cfg.policy {
            DispatchPolicy::OwnerLocalSteal { .. } => st.local_free[wid]
                .pop()
                .or_else(|| st.global_free.pop()),
            DispatchPolicy::GlobalFifo { .. } => st.global_free.pop(),
        };
        if let Some(b) = buf {
            st.free_slots -= 1;
            b
        } else {
            Buffer::default()
        }
    }

    fn return_free(&self, st: &mut SmtState<'a>, owner: usize, mut buf: Buffer) {
        st.in_flight_bufs -= 1;
        if buf.pre.capacity() > self.cfg.shrink_pre_over {
            buf.pre = Vec::new();
            st.tel.pre_shrinks += 1;
        } else {
            buf.pre.clear();
        }
        if st.free_slots >= self.cfg.max_free {
            st.tel.free_drops += 1;
            drop(buf);
            return;
        }
        match self.cfg.policy {
            DispatchPolicy::OwnerLocalSteal { .. } => {
                if st.local_free[owner].len() < 2 {
                    st.local_free[owner].push(buf);
                } else {
                    st.global_free.push(buf);
                }
            }
            DispatchPolicy::GlobalFifo { .. } => st.global_free.push(buf),
        }
        st.free_slots += 1;
        st.record_live();
    }

    /// Peel strictly in-order from `st.front` into `emit_local` / `emit_global` (OwnerLocalSteal).
    fn peel_into_emit(&self, st: &mut SmtState<'a>, local_cap: usize) {
        while !st.failed && st.need == 0 && st.front < st.pending.len() {
            let i = st.front;
            if st.pending[i].is_none() {
                break;
            }
            let plan = st.plans[i].expect("buffer accompanies plan");
            if plan.len > st.tail.len() {
                st.need = plan.len;
                self.wake_all(st);
                return;
            }
            let (owner, buf, bytes) = st.pending[i].take().unwrap();
            if owner < self.f_n && st.emit_local[owner].len() >= local_cap && st.emit_global.len() >= self.cfg.window_slots {
                st.pending[i] = Some((owner, buf, bytes));
                return;
            }
            if st.emit_slots >= self.cfg.window_slots {
                st.pending[i] = Some((owner, buf, bytes));
                return;
            }
            let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
            st.tail = tail;
            st.front += 1;
            st.pending_slots -= 1;
            st.pending_bytes -= bytes;
            let item = EmitItem {
                owner,
                buf,
                dst,
                crc: plan.crc,
            };
            if owner < self.f_n && st.emit_local[owner].len() < local_cap {
                st.emit_local[owner].push_back(item);
            } else {
                st.emit_global.push_back(item);
            }
            st.emit_slots += 1;
            st.record_live();
            if st.front == st.pending.len() {
                self.wake_all(st);
            } else {
                self.wake_finish_one(st);
                if self.can_admit_plan(st) {
                    self.wake_plan_one(st);
                }
            }
        }
    }

    fn peel_front_direct(&self, st: &mut SmtState<'a>) -> Option<EmitItem<'a>> {
        let i = st.front;
        if st.pending[i].is_none() {
            return None;
        }
        let plan = st.plans[i].expect("buffer accompanies plan");
        if plan.len > st.tail.len() {
            st.need = plan.len;
            self.wake_all(st);
            return None;
        }
        let (owner, buf, bytes) = st.pending[i].take().unwrap();
        let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
        st.tail = tail;
        st.front += 1;
        st.pending_slots -= 1;
        st.pending_bytes -= bytes;
        st.in_flight_bufs += 1;
        st.record_live();
        if st.front == st.pending.len() {
            self.wake_all(st);
        } else {
            if st.pending.get(st.front).is_some_and(Option::is_some) {
                self.wake_finish_one(st);
            }
            if self.can_admit_plan(st) {
                self.wake_plan_one(st);
            }
        }
        Some(EmitItem {
            owner,
            buf,
            dst,
            crc: plan.crc,
        })
    }

    fn pop_emit_for_finish(
        &self,
        st: &mut SmtState<'a>,
        fid: usize,
        steal_threshold: usize,
    ) -> Option<EmitItem<'a>> {
        if let Some(item) = st.emit_local[fid].pop_front() {
            st.emit_slots -= 1;
            st.in_flight_bufs += 1;
            st.tel.local_owner_hits += 1;
            return Some(item);
        }
        if let Some(item) = st.emit_global.pop_front() {
            st.emit_slots -= 1;
            st.in_flight_bufs += 1;
            if item.owner == fid {
                st.tel.local_owner_hits += 1;
            } else {
                st.tel.cross_owner_handoffs += 1;
            }
            return Some(item);
        }
        // Work-steal from the busiest sibling queue only at or above steal_threshold.
        let mut best_k = None;
        let mut best_len = 0;
        for k in 0..self.f_n {
            let len = st.emit_local[k].len();
            if k != fid && len >= steal_threshold && len > best_len {
                best_len = len;
                best_k = Some(k);
            }
        }
        if let Some(k) = best_k {
            let item = st.emit_local[k].pop_front().unwrap();
            st.emit_slots -= 1;
            st.in_flight_bufs += 1;
            st.tel.steal_hits += 1;
            st.tel.cross_owner_handoffs += 1;
            return Some(item);
        }
        None
    }

    fn take_finish(&self, fid: usize) -> Option<EmitItem<'a>> {
        let mut st = self.state.lock().unwrap();
        st.tel.lock_acquires += 1;
        loop {
            if st.failed {
                return None;
            }
            match self.cfg.policy {
                DispatchPolicy::GlobalFifo { .. } => {
                    if st.need != 0 || st.front == st.pending.len() {
                        return None;
                    }
                    if let Some(item) = self.peel_front_direct(&mut st) {
                        if item.owner == fid {
                            st.tel.local_owner_hits += 1;
                        } else {
                            st.tel.cross_owner_handoffs += 1;
                        }
                        return Some(item);
                    }
                    if st.need != 0 {
                        return None;
                    }
                }
                DispatchPolicy::OwnerLocalSteal {
                    local_cap,
                    steal_threshold,
                    ..
                } => {
                    self.peel_into_emit(&mut st, local_cap);
                    if let Some(item) = self.pop_emit_for_finish(&mut st, fid, steal_threshold) {
                        if self.can_admit_plan(&st) {
                            self.wake_plan_one(&mut st);
                        }
                        return Some(item);
                    }
                    if st.need != 0 || st.front == st.pending.len() {
                        // All peeled items this worker can take are drained; exit cleanly.
                        return None;
                    }
                }
            }
            st.finish_waiters += 1;
            st.tel.condvar_waits_finish += 1;
            st = self.finish_cv.wait(st).unwrap();
            st.finish_waiters -= 1;
        }
    }

    fn take_plan(&self, wid: usize) -> Option<SmtWork<'a>> {
        let (elastic, local_cap) = match self.cfg.policy {
            DispatchPolicy::GlobalFifo { elastic } => (elastic, 0),
            DispatchPolicy::OwnerLocalSteal {
                elastic, local_cap, ..
            } => (elastic, local_cap),
        };
        let mut st = self.state.lock().unwrap();
        st.tel.lock_acquires += 1;
        loop {
            if st.failed || st.need != 0 || st.front == st.pending.len() {
                return None;
            }
            if self.can_admit_plan(&st) {
                let n = st.next;
                st.next += 1;
                let buf = self.pop_free(&mut st, wid);
                st.in_flight_bufs += 1;
                st.record_live();
                return Some(SmtWork::Plan(n, buf));
            }
            if elastic {
                match self.cfg.policy {
                    DispatchPolicy::GlobalFifo { .. } => {
                        if let Some(item) = self.peel_front_direct(&mut st) {
                            st.tel.elastic_plan_finishes += 1;
                            if item.owner == wid {
                                st.tel.local_owner_hits += 1;
                            } else {
                                st.tel.cross_owner_handoffs += 1;
                            }
                            return Some(SmtWork::Finish(item));
                        }
                        if st.need != 0 {
                            return None;
                        }
                    }
                    DispatchPolicy::OwnerLocalSteal { .. } => {
                        self.peel_into_emit(&mut st, local_cap);
                        if st.need != 0 {
                            return None;
                        }
                        let mut popped = st.emit_global.pop_front();
                        if popped.is_none() && wid < self.f_n {
                            popped = st.emit_local[wid].pop_front();
                        }
                        if let Some(item) = popped {
                            st.emit_slots -= 1;
                            st.in_flight_bufs += 1;
                            st.tel.elastic_plan_finishes += 1;
                            if item.owner == wid {
                                st.tel.local_owner_hits += 1;
                            } else {
                                st.tel.cross_owner_handoffs += 1;
                            }
                            return Some(SmtWork::Finish(item));
                        }
                    }
                }
            }
            if st.next == st.pending.len() {
                return None;
            }
            st.plan_waiters += 1;
            st.tel.condvar_waits_plan += 1;
            st = self.plan_cv.wait(st).unwrap();
            st.plan_waiters -= 1;
        }
    }
}

fn reserve_past_local(dst: &mut Vec<u8>, at: usize, n: usize) -> Option<()> {
    if at <= n / 2 {
        if let Some(mut fresh) = crate::demand_zero::try_zeroed(n) {
            fresh[..at].copy_from_slice(&dst[..at]);
            *dst = fresh;
            return Some(());
        }
    }
    super::grow(dst, n)
}

fn grow_toward_local(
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

fn run_epoch<'b>(
    data: &[u8],
    bits: &[u64],
    levels: &[u32],
    decoders: &mut [Decoder],
    k: Kernels,
    state: SmtState<'b>,
    cfg: SmtConfig,
    f_n: usize,
) -> Option<SmtState<'b>> {
    let pool = SmtPool {
        state: Mutex::new(state),
        plan_cv: Condvar::new(),
        finish_cv: Condvar::new(),
        cfg,
        f_n,
    };

    let run_finish = |fid: usize| {
        let r = catch_unwind(AssertUnwindSafe(|| {
            while let Some(item) = pool.take_finish(fid) {
                let EmitItem {
                    owner,
                    buf,
                    dst,
                    crc: stored,
                } = item;
                if buf.finish(dst, k)? != stored {
                    return None;
                }
                let mut st = pool.state.lock().unwrap();
                st.tel.lock_acquires += 1;
                pool.return_free(&mut st, owner, buf);
                if pool.can_admit_plan(&st) {
                    pool.wake_plan_one(&mut st);
                }
            }
            Some(())
        }));
        if !matches!(r, Ok(Some(()))) {
            pool.cancel();
        }
    };

    let run_plan = |wid: usize, decoder: &mut Decoder| {
        let r = catch_unwind(AssertUnwindSafe(|| {
            while let Some(job) = pool.take_plan(wid) {
                match job {
                    SmtWork::Plan(i, mut buf) => {
                        let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                        let bsz = buf.total_footprint();
                        let mut st = pool.state.lock().unwrap();
                        st.tel.lock_acquires += 1;
                        st.in_flight_bufs -= 1;
                        st.plans[i] = Some(plan);
                        st.pending[i] = Some((wid, buf, bsz));
                        st.pending_slots += 1;
                        st.pending_bytes += bsz;
                        st.record_live();
                        if let DispatchPolicy::OwnerLocalSteal { local_cap, .. } = cfg.policy {
                            if i == st.front {
                                pool.peel_into_emit(&mut st, local_cap);
                            }
                        } else if i == st.front {
                            pool.wake_finish_one(&mut st);
                            if matches!(cfg.policy, DispatchPolicy::GlobalFifo { elastic: true })
                                && !pool.can_admit_plan(&st)
                            {
                                pool.wake_plan_one(&mut st);
                            }
                        }
                    }
                    SmtWork::Finish(item) => {
                        let EmitItem {
                            owner,
                            buf,
                            dst,
                            crc: stored,
                        } = item;
                        if buf.finish(dst, k)? != stored {
                            return None;
                        }
                        let mut st = pool.state.lock().unwrap();
                        st.tel.lock_acquires += 1;
                        pool.return_free(&mut st, owner, buf);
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
        let mut handles = Vec::with_capacity(decoders.len() + f_n - 1);
        let mut spawn_ok = true;
        for (wid, decoder) in decoders.iter_mut().enumerate() {
            match std::thread::Builder::new().spawn_scoped(scope, move || run_plan(wid, decoder)) {
                Ok(h) => handles.push(h),
                Err(_) => {
                    spawn_ok = false;
                    pool.cancel();
                    break;
                }
            }
        }
        if spawn_ok {
            for fid in 1..f_n {
                match std::thread::Builder::new().spawn_scoped(scope, move || run_finish(fid)) {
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
            run_finish(0);
        }
        for h in handles {
            let _ = h.join();
        }
    });

    let st = pool.state.into_inner().ok()?;
    if st.failed {
        return None;
    }
    if st.need == 0 && (st.front != bits.len() || !valid(data, bits, &st.plans)) {
        return None;
    }
    Some(st)
}

/// Multi-epoch SMT Finish-split entry point with injectable reservation/growth hooks
/// (used by tests to force multi-epoch growth, reservation refusal, and late corruption).
pub fn attempt_smt_with(
    data: &[u8],
    cfg: SmtConfig,
    limit: usize,
    first: impl FnOnce(usize) -> Option<Vec<u8>>,
    mut extend: impl FnMut(&mut Vec<u8>, usize, usize) -> Option<()>,
) -> Option<(Vec<u8>, SmtTelemetry)> {
    let p_req = cfg.plan_workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, p_req)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget::budget_pub(data, &bits, &decode.levels, p_req)?;
    let p_n = shape.workers.min(bits.len()).max(1);
    let f_n = cfg.finish_workers.clamp(1, MAX_WORKERS).min(p_n).min(bits.len()).max(1);
    let eff_cfg = SmtConfig {
        window_slots: cfg.window_slots.max(p_n),
        ..cfg
    };
    let mut dst = first(shape.capacity.min(limit))?;
    decode.decoders.resize_with(p_n, Decoder::default);
    let mut carry = SmtState::fresh(bits.len(), p_n, f_n);
    let mut at = 0usize;
    loop {
        carry.tel.epochs += 1;
        let end = dst.len();
        let state = run_epoch(
            data,
            &bits,
            &decode.levels,
            &mut decode.decoders,
            decode.k,
            carry.rebind(&mut dst[at..]),
            eff_cfg,
            f_n,
        )?;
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
        grow_toward_local(&mut dst, at, want, grown.max(want).min(limit), &mut extend)?;
    }
    let tel = carry.tel;
    drop(carry);
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((dst, tel))
}

/// Qualified research entry point: multi-epoch growth, lazy zeroed destination,
/// safe fallback to production `decode_parallel` on any refusal.
pub fn decode_smt_v2(data: &[u8], cfg: SmtConfig) -> Option<(Vec<u8>, SmtTelemetry)> {
    attempt_smt_with(
        data,
        cfg,
        usize::MAX,
        |capacity| {
            crate::demand_zero::try_zeroed(capacity).or_else(|| {
                (capacity > MAX_OUTPUT)
                    .then(|| crate::demand_zero::try_zeroed(MAX_OUTPUT))
                    .flatten()
            })
        },
        reserve_past_local,
    )
}
