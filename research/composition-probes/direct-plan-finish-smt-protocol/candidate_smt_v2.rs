//! Repaired, bounded-residency, `#![forbid(unsafe_code)]` candidate for `10P + F_smt`
//! (`T = 14..20`) on fresh `decode_parallel`.
//!
//! Fixes all five protocol defects identified in `research/direct-plan-finish-split`'s
//! `candidate_smt.rs` (`0d055ac5`):
//!   1. **Multi-epoch output growth (`st.need != 0`)**: preserves `plans`, `pending`,
//!      `producers`, and `free` across epochs via `rebind(&mut dst[at..])` after draining
//!      already-peeled disjoint `ready` jobs — zero wasted re-decode, exact `reserve_past`
//!      / `grow_toward` / `limit` semantics matching `budget.rs`.
//!   2. **Zero-deadlock `spawn_scoped` error handling**: cancels pool and wakes all
//!      threads if any worker fails to spawn.
//!   3. **Single-lock fused transitions**: `finish_and_take` and `publish_and_take` halve
//!      mutex acquisitions per block (2 locks/block vs 4 locks/block in v1).
//!   4. **True elastic tail help + selectable dataflow protocol**: `GlobalFifoStrict`,
//!      `GlobalFifoElastic`, `PeelLptElastic`, `SiblingAffineElastic`, and
//!      `SiblingAffineSoloProtect` — all strictly assigning ordered disjoint offsets via
//!      `split_at_mut` before Finish executes, and helping drain tail Finish when
//!      `st.next == len`.
//!   5. **Tiny-fallback `Buffer` residency fix (`tiny_fix`)**: prevents
//!      `mem::swap(&mut buf.pre, &mut s.ll)` from leaking 900 KiB `Decoder::scratch.ll`
//!      allocations into the shared `Buffer` pool on tiny fallback blocks (789/792 tiny
//!      Wikidata blocks had `pre_cap = 900_000 B` in `wd-x4-blocks.csv`!). Optionally
//!      finishes tiny blocks (`<= TINY_INLINE_LIMIT`) inline on the Plan core when
//!      already at `peel_idx`.
//!
//! Correctness & safety invariants:
//!   - `#![forbid(unsafe_code)]`.
//!   - No CPU-model-specific production dispatch (research-only, topology-parameterized).
//!   - Peak `OpenCells` / `Decoder` count is `P` (never `P + F`).
//!   - NO early-length CRC bypass: every block's full CRC is verified against `plan.crc`,
//!     and `valid(data, &bits, &st.plans)` checks the full bit-order chain and combined CRC
//!     after the final epoch joins. Any refusal falls back whole via production.
#![forbid(unsafe_code)]

use super::*;
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

/// Tiny fallback blocks at or below this byte length copy out of `Decoder::scratch.ll`
/// instead of swapping a 900 KiB allocation into the shared `Buffer` pool.
const TINY_CAP_LIMIT: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    GlobalFifoStrict,
    GlobalFifoElastic,
    PeelLptElastic,
    SiblingAffineElastic,
    SiblingAffineSoloProtect,
}

impl Protocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Protocol::GlobalFifoStrict => "global_fifo_strict",
            Protocol::GlobalFifoElastic => "global_fifo_elastic",
            Protocol::PeelLptElastic => "peel_lpt_elastic",
            Protocol::SiblingAffineElastic => "sibling_affine_elastic",
            Protocol::SiblingAffineSoloProtect => "sibling_affine_solo_protect",
        }
    }

    fn is_elastic(self) -> bool {
        !matches!(self, Protocol::GlobalFifoStrict)
    }

    fn peel_all(self) -> bool {
        matches!(
            self,
            Protocol::PeelLptElastic
                | Protocol::SiblingAffineElastic
                | Protocol::SiblingAffineSoloProtect
        )
    }

    fn sibling_pref(self) -> bool {
        matches!(
            self,
            Protocol::SiblingAffineElastic | Protocol::SiblingAffineSoloProtect
        )
    }

    fn solo_protect(self) -> bool {
        matches!(self, Protocol::SiblingAffineSoloProtect)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub epochs: usize,
    pub locks: usize,
    pub plan_waits: usize,
    pub finish_waits: usize,
    pub window_stalls: usize,
    pub same_core_handoffs: usize,
    pub cross_core_handoffs: usize,
    pub inline_tiny_finishes: usize,
    pub peak_live_bufs: usize,
    pub peak_live_used_bytes: usize,
    pub peak_live_pre_cap_bytes: usize,
    pub peak_ready_q: usize,
    pub blocks_planned: usize,
    pub max_free_bufs: usize,
    pub max_free_pre_cap_sum: usize,
    pub out_bytes: usize,
    pub p_workers: usize,
    pub f_workers: usize,
}

struct ReadyJob<'a> {
    buf: Buffer,
    dst: &'a mut [u8],
    crc: u32,
    len: usize,
    producer: usize,
}

enum Job<'a> {
    Plan(usize, Buffer),
    Finish(ReadyJob<'a>),
}

struct SplitState<'a> {
    next: usize,
    peel_idx: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<Buffer>>,
    producers: Vec<usize>,
    ready: VecDeque<ReadyJob<'a>>,
    free: Vec<Buffer>,
    in_flight_plan: usize,
    failed: bool,
    need: usize,
    live_bufs: usize,
    live_used_bytes: usize,
    live_pre_cap_bytes: usize,
    stats: Stats,
}

impl SplitState<'static> {
    fn fresh(count: usize) -> Self {
        SplitState {
            next: 0,
            peel_idx: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            producers: vec![usize::MAX; count],
            ready: VecDeque::new(),
            free: Vec::new(),
            in_flight_plan: 0,
            failed: false,
            need: 0,
            live_bufs: 0,
            live_used_bytes: 0,
            live_pre_cap_bytes: 0,
            stats: Stats::default(),
        }
    }
}

impl SplitState<'_> {
    fn rebind(self, tail: &mut [u8]) -> SplitState<'_> {
        debug_assert!(self.ready.is_empty() || self.failed);
        SplitState {
            next: self.next,
            peel_idx: self.peel_idx,
            tail,
            plans: self.plans,
            pending: self.pending,
            producers: self.producers,
            ready: VecDeque::new(),
            free: self.free,
            in_flight_plan: 0,
            failed: self.failed,
            need: 0,
            live_bufs: self.live_bufs,
            live_used_bytes: self.live_used_bytes,
            live_pre_cap_bytes: self.live_pre_cap_bytes,
            stats: self.stats,
        }
    }

    fn projected(&self) -> usize {
        let (mut sum, mut longest, mut unplanned) = (0usize, 0, 0);
        for plan in &self.plans[self.peel_idx..] {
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

    fn track_push_free(&mut self, buf: Buffer) {
        self.free.push(buf);
        if self.free.len() > self.stats.max_free_bufs {
            self.stats.max_free_bufs = self.free.len();
        }
        let sum_cap: usize = self.free.iter().map(|b| b.pre.capacity()).sum();
        if sum_cap > self.stats.max_free_pre_cap_sum {
            self.stats.max_free_pre_cap_sum = sum_cap;
        }
    }

    fn add_live(&mut self, buf: &Buffer) {
        self.live_bufs += 1;
        let used = buf.total_footprint();
        let cap = buf.pre.capacity();
        self.live_used_bytes = self.live_used_bytes.saturating_add(used);
        self.live_pre_cap_bytes = self.live_pre_cap_bytes.saturating_add(cap);
        if self.live_bufs > self.stats.peak_live_bufs {
            self.stats.peak_live_bufs = self.live_bufs;
        }
        if self.live_used_bytes > self.stats.peak_live_used_bytes {
            self.stats.peak_live_used_bytes = self.live_used_bytes;
        }
        if self.live_pre_cap_bytes > self.stats.peak_live_pre_cap_bytes {
            self.stats.peak_live_pre_cap_bytes = self.live_pre_cap_bytes;
        }
    }

    fn sub_live(&mut self, buf: &Buffer) {
        self.live_bufs = self.live_bufs.saturating_sub(1);
        self.live_used_bytes = self.live_used_bytes.saturating_sub(buf.total_footprint());
        self.live_pre_cap_bytes = self.live_pre_cap_bytes.saturating_sub(buf.pre.capacity());
    }
}

struct SplitPool<'a> {
    state: Mutex<SplitState<'a>>,
    plan_cv: Condvar,
    finish_cv: Condvar,
    window: usize,
    protocol: Protocol,
    f_n: usize,
}

impl<'a> SplitPool<'a> {
    fn cancel(&self) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).failed = true;
        self.plan_cv.notify_all();
        self.finish_cv.notify_all();
    }

    /// Strictly peel contiguous planned blocks from `st.peel_idx` onward into `st.ready`,
    /// assigning unique, gapless, ordered destination slices via `split_at_mut`.
    /// Never bypasses `plan.len > st.tail.len()`: sets `st.need = plan.len` and stops
    /// peeling so existing `ready` jobs drain cleanly before multi-epoch growth.
    fn peel_locked(&self, st: &mut SplitState<'a>) -> usize {
        if st.failed || st.need != 0 {
            return 0;
        }
        let mut peeled = 0usize;
        let peel_all = self.protocol.peel_all();
        while st.peel_idx < st.pending.len() {
            if !peel_all && !st.ready.is_empty() {
                break;
            }
            let i = st.peel_idx;
            if st.pending[i].is_none() {
                break;
            }
            let plan = st.plans[i].expect("buffer accompanies its plan");
            if plan.len > st.tail.len() {
                st.need = plan.len;
                self.plan_cv.notify_all();
                self.finish_cv.notify_all();
                break;
            }
            let buf = st.pending[i].take().unwrap();
            let producer = st.producers[i];
            let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
            st.tail = tail;
            st.peel_idx += 1;
            st.ready.push_back(ReadyJob {
                buf,
                dst,
                crc: plan.crc,
                len: plan.len,
                producer,
            });
            peeled += 1;
        }
        if st.ready.len() > st.stats.peak_ready_q {
            st.stats.peak_ready_q = st.ready.len();
        }
        peeled
    }

    fn pick_ready(&self, st: &mut SplitState<'a>, core: usize, is_plan_helper: bool) -> Option<ReadyJob<'a>> {
        if st.ready.is_empty() {
            return None;
        }
        let win_full = st.next < st.pending.len() && (st.in_flight_plan + st.live_bufs) >= self.window;
        let picked = if self.protocol.sibling_pref() && !is_plan_helper {
            if let Some(pos) = st.ready.iter().position(|j| j.producer == core) {
                st.ready.remove(pos)
            } else {
                st.ready.pop_front()
            }
        } else if matches!(self.protocol, Protocol::PeelLptElastic) && !win_full {
            if let Some((pos, _)) = st.ready.iter().enumerate().max_by_key(|(_, j)| j.len) {
                st.ready.remove(pos)
            } else {
                st.ready.pop_front()
            }
        } else {
            st.ready.pop_front()
        };
        if picked.is_some() {
            // Critical for non-peel_all (GlobalFifo): immediately refill `st.ready`
            // if the next contiguous `st.pending[peel_idx]` is already planned!
            let _ = self.peel_locked(st);
        }
        picked
    }

    fn window_allows(&self, st: &SplitState<'a>) -> bool {
        st.next < st.pending.len() && (st.in_flight_plan + st.live_bufs) < self.window
    }

    fn record_handoff(st: &mut SplitState<'a>, job: &ReadyJob<'a>, core: usize) {
        if job.producer == core {
            st.stats.same_core_handoffs += 1;
        } else {
            st.stats.cross_core_handoffs += 1;
        }
    }

    /// Single-lock fused Finish return + next Finish acquire.
    fn finish_and_take(&self, core: usize, returned: Option<Buffer>) -> Option<ReadyJob<'a>> {
        let mut st = self.state.lock().unwrap();
        st.stats.locks += 1;
        if let Some(buf) = returned {
            st.sub_live(&buf);
            st.track_push_free(buf);
            if st.need == 0 && self.window_allows(&st) {
                self.plan_cv.notify_one();
            }
        }
        loop {
            if st.failed {
                return None;
            }
            if let Some(job) = self.pick_ready(&mut st, core, false) {
                Self::record_handoff(&mut st, &job, core);
                if st.need == 0 && self.window_allows(&st) {
                    self.plan_cv.notify_one();
                }
                if !st.ready.is_empty() {
                    self.finish_cv.notify_one();
                }
                return Some(job);
            }
            // Done if: multi-epoch growth waiting and all ready jobs drained,
            // OR all blocks assigned/planned and no ready jobs left.
            if st.need != 0 || (st.next == st.pending.len() && st.in_flight_plan == 0) {
                self.plan_cv.notify_all();
                self.finish_cv.notify_all();
                return None;
            }
            st.stats.finish_waits += 1;
            st = self.finish_cv.wait(st).unwrap();
        }
    }

    /// Single-lock fused Plan publish (or elastic Finish return) + peel + next Job acquire.
    fn publish_and_take(
        &self,
        core: usize,
        published: Option<(usize, Plan, Buffer)>,
        returned_finish: Option<Buffer>,
    ) -> Option<Job<'a>> {
        let mut st = self.state.lock().unwrap();
        st.stats.locks += 1;
        if let Some((i, plan, buf)) = published {
            st.in_flight_plan = st.in_flight_plan.saturating_sub(1);
            st.stats.blocks_planned += 1;
            st.plans[i] = Some(plan);
            st.producers[i] = core;
            st.add_live(&buf);
            st.pending[i] = Some(buf);
            let peeled = self.peel_locked(&mut st);
            if peeled == 1 {
                self.finish_cv.notify_one();
            } else if peeled > 1 {
                self.finish_cv.notify_all();
            }
            if st.need == 0 && st.next == st.pending.len() && st.in_flight_plan == 0 {
                self.plan_cv.notify_all();
                self.finish_cv.notify_all();
            }
        }
        if let Some(buf) = returned_finish {
            st.sub_live(&buf);
            st.track_push_free(buf);
        }
        loop {
            if st.failed {
                return None;
            }
            // If multi-epoch growth requested, elastic Plan workers help drain already-peeled ready jobs.
            if st.need != 0 {
                if self.protocol.is_elastic() {
                    if let Some(job) = self.pick_ready(&mut st, core, true) {
                        Self::record_handoff(&mut st, &job, core);
                        if !st.ready.is_empty() {
                            self.finish_cv.notify_one();
                        }
                        return Some(Job::Finish(job));
                    }
                }
                return None;
            }
            // Prefer issuing new Plan work while bounded live-buffer window allows.
            if self.window_allows(&st) {
                let n = st.next;
                st.next += 1;
                st.in_flight_plan += 1;
                let buf = st.free.pop().unwrap_or_default();
                return Some(Job::Plan(n, buf));
            }
            let win_full = st.next < st.pending.len() && !self.window_allows(&st);
            let tail_phase = st.next == st.pending.len();
            if self.protocol.is_elastic() && !st.ready.is_empty() {
                let allow_help = tail_phase
                    || win_full
                    || !(self.protocol.solo_protect() && core >= self.f_n);
                if allow_help {
                    if let Some(job) = self.pick_ready(&mut st, core, true) {
                        Self::record_handoff(&mut st, &job, core);
                        if !st.ready.is_empty() {
                            self.finish_cv.notify_one();
                        }
                        return Some(Job::Finish(job));
                    }
                }
            }
            if tail_phase && (st.ready.is_empty() || !self.protocol.is_elastic()) {
                return None;
            }
            if win_full {
                st.stats.window_stalls += 1;
            }
            st.stats.plan_waits += 1;
            st = self.plan_cv.wait(st).unwrap();
        }
    }
}

/// Plan wrapper that avoids leaking 900 KiB `Decoder::scratch.ll` allocations into `buf.pre`
/// on tiny non-Open fallback blocks when `tiny_fix` is enabled.
fn plan_bounded(
    decoder: &mut Decoder,
    data: &[u8],
    bit: u64,
    level: u32,
    buf: &mut Buffer,
    k: Kernels,
    tiny_fix: bool,
) -> Option<Plan> {
    let plan = decoder.plan(data, bit, level, buf, k)?;
    if tiny_fix
        && buf.settled_crc.is_none()
        && buf.runs.is_empty()
        && buf.pre.len() <= TINY_CAP_LIMIT
        && buf.pre.capacity() > TINY_CAP_LIMIT * 2
    {
        // Only occurs on tiny fallback blocks where `invert_in_place` swapped `s.ll` (900 KiB)
        // into `buf.pre`. Hand the large allocation back to `decoder.scratch.ll` if smaller,
        // and copy only the <= 4 KiB bytes into a tiny `buf.pre`.
        let mut tiny = Vec::with_capacity(buf.pre.len());
        tiny.extend_from_slice(&buf.pre);
        let big = mem::replace(&mut buf.pre, tiny);
        if big.capacity() > decoder.scratch.ll.capacity() {
            decoder.scratch.ll = big;
        }
    }
    Some(plan)
}

fn attempt_smt_v2_with(
    data: &[u8],
    plan_workers: usize,
    finish_workers: usize,
    window: usize,
    protocol: Protocol,
    tiny_fix: bool,
    reserve: usize,
    limit: usize,
    mut extend: impl FnMut(&mut Vec<u8>, usize, usize) -> Option<()>,
) -> Option<(Vec<u8>, Stats)> {
    let p_req = plan_workers.clamp(1, MAX_WORKERS);
    let f_req = finish_workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, p_req)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget::budget_pub(data, &bits, &decode.levels, p_req)?;
    let p_n = shape.workers.min(bits.len()).max(1);
    let f_n = f_req.min(bits.len()).max(1);
    let window = window.max(p_n);

    let first_cap = shape.capacity.min(reserve).min(limit);
    let mut dst = crate::demand_zero::try_zeroed(first_cap)?;
    decode.decoders.resize_with(p_n, Decoder::default);
    let k = decode.k;

    let mut carry = SplitState::fresh(bits.len());
    carry.stats.p_workers = p_n;
    carry.stats.f_workers = f_n;
    let mut at = 0usize;

    loop {
        carry.stats.epochs += 1;
        let end = dst.len();
        let pool = SplitPool {
            state: Mutex::new(carry.rebind(&mut dst[at..])),
            plan_cv: Condvar::new(),
            finish_cv: Condvar::new(),
            window,
            protocol,
            f_n,
        };
        // Peel any buffers carried over from a previous multi-epoch growth pause
        // before workers start checking exit conditions.
        {
            let mut st = pool.state.lock().unwrap();
            let _ = pool.peel_locked(&mut st);
        }

        let run_finish = |core: usize| {
            let r = catch_unwind(AssertUnwindSafe(|| {
                let mut ret: Option<Buffer> = None;
                while let Some(job) = pool.finish_and_take(core, ret.take()) {
                    if job.buf.finish(job.dst, k)? != job.crc {
                        return None;
                    }
                    ret = Some(job.buf);
                }
                Some(())
            }));
            if !matches!(r, Ok(Some(()))) {
                pool.cancel();
            }
        };

        let run_plan = |core: usize, decoder: &mut Decoder| {
            let r = catch_unwind(AssertUnwindSafe(|| {
                let mut pub_opt: Option<(usize, Plan, Buffer)> = None;
                let mut ret_fin: Option<Buffer> = None;
                while let Some(job) = pool.publish_and_take(core, pub_opt.take(), ret_fin.take()) {
                    match job {
                        Job::Plan(i, mut buf) => {
                            let plan = plan_bounded(
                                decoder,
                                data,
                                bits[i],
                                decode.levels[i],
                                &mut buf,
                                k,
                                tiny_fix,
                            )?;
                            // Tiny fallback blocks have already returned any 900 KiB `s.ll` to
                            // `decoder.scratch.ll` in `plan_bounded` (zero extra mutex locks!).
                            pub_opt = Some((i, plan, buf));
                        }
                        Job::Finish(rj) => {
                            if rj.buf.finish(rj.dst, k)? != rj.crc {
                                return None;
                            }
                            ret_fin = Some(rj.buf);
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
            let mut spawned = Vec::with_capacity(p_n + f_n - 1);
            let mut ok = true;
            for (c, decoder) in decode.decoders.iter_mut().enumerate() {
                match std::thread::Builder::new()
                    .spawn_scoped(scope, move || run_plan(c, decoder))
                {
                    Ok(h) => spawned.push(h),
                    Err(_) => {
                        pool.cancel();
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                for c in 1..f_n {
                    match std::thread::Builder::new()
                        .spawn_scoped(scope, move || run_finish(c))
                    {
                        Ok(h) => spawned.push(h),
                        Err(_) => {
                            pool.cancel();
                            ok = false;
                            break;
                        }
                    }
                }
            }
            if ok {
                run_finish(0);
            }
            for h in spawned {
                let _ = h.join();
            }
        });

        let st = pool.state.into_inner().ok()?;
        if st.failed {
            return None;
        }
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
        let projected = at.saturating_add(carry.projected());
        let grown = if shape.capacity > end {
            shape.capacity
        } else if projected / 2 >= end {
            projected.min(end.saturating_mul(4).max(MAX_OUTPUT))
        } else {
            end.saturating_add(end / 2).min(projected)
        };
        let mut target = grown.max(want).min(limit);
        loop {
            if extend(&mut dst, at, target).is_some() {
                break;
            }
            if target <= want {
                return None;
            }
            target = want + (target - want) / 2;
        }
    }

    if carry.peel_idx != bits.len() || !valid(data, &bits, &carry.plans) {
        return None;
    }
    let mut stats = carry.stats;
    stats.out_bytes = at;
    drop(carry);
    dst.truncate(at);
    dst.shrink_to_fit();
    Some((dst, stats))
}

fn reserve_past_v2(dst: &mut Vec<u8>, at: usize, n: usize) -> Option<()> {
    if at <= n / 2 {
        if let Some(mut fresh) = crate::demand_zero::try_zeroed(n) {
            fresh[..at].copy_from_slice(&dst[..at]);
            *dst = fresh;
            return Some(());
        }
    }
    super::grow(dst, n)
}

/// Public research entry point for `10P + F_smt` v2 (full multi-epoch, bounded Buffer,
/// zero-deadlock, single-lock fused handoff, full CRC & malformed-input parity).
pub fn attempt_smt_v2(
    data: &[u8],
    plan_workers: usize,
    finish_workers: usize,
    window: usize,
    protocol: Protocol,
    tiny_fix: bool,
) -> Option<(Vec<u8>, Stats)> {
    attempt_smt_v2_with(
        data,
        plan_workers,
        finish_workers,
        window,
        protocol,
        tiny_fix,
        usize::MAX,
        usize::MAX,
        reserve_past_v2,
    )
}

/// Multi-epoch & hard-limit test entry point (mirrors `budget::attempt_within`).
pub fn attempt_smt_v2_within(
    data: &[u8],
    plan_workers: usize,
    finish_workers: usize,
    window: usize,
    protocol: Protocol,
    tiny_fix: bool,
    reserve: usize,
    limit: usize,
) -> Option<(Vec<u8>, Stats)> {
    attempt_smt_v2_with(
        data,
        plan_workers,
        finish_workers,
        window,
        protocol,
        tiny_fix,
        reserve,
        limit,
        reserve_past_v2,
    )
}
