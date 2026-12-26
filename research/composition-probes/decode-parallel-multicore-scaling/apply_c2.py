#!/usr/bin/env python3
"""Apply Candidate C2 (inline_front + producer_sticky_buf + targeted wake) to a
copied source tree (never modifying master), producing clean safe Rust.
Optionally pass --stats to print per-call Pool telemetry to stderr via an atomic
stats helper (not included in the clean .patch).
"""

import shutil
import sys
from pathlib import Path

src_root = Path(sys.argv[1]).resolve()
dst_root = Path(sys.argv[2]).resolve()
with_stats = "--stats" in sys.argv[3:]

if dst_root.exists():
    shutil.rmtree(dst_root)
dst_root.mkdir(parents=True)
for item in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "src", "examples", "tests", "benches"):
    p = src_root / item
    if p.is_dir():
        shutil.copytree(p, dst_root / item)
    elif p.exists():
        shutil.copy2(p, dst_root / item)

cont_rs = dst_root / "src/placed/contiguous.rs"
text = cont_rs.read_text()

# 1. Replace State & Pool definitions
old_state_pool = """struct State<'a> {
    /// Candidate i is planned at most once, and exactly once on success.
    next: usize,
    /// Every earlier candidate has a unique, gapless destination from the
    /// start of the output. The finish jobs may run in any order.
    front: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<Buffer>>,
    free: Vec<Buffer>,
    failed: bool,
    /// Whole length required by the next unassigned block. Zero while running.
    need: usize,
}

struct Pool<'a> {
    state: Mutex<State<'a>>,
    moved: Condvar,
    window: usize,
}

impl<'a> Pool<'a> {
    fn cancel(&self) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).failed = true;
        self.moved.notify_all();
    }

    /// A ready finish takes precedence. When a long inversion holds the
    /// prefix, other workers can still plan up to a fixed window ahead.
    fn take(&self) -> Option<Work<'a>> {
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
                    self.moved.notify_all();
                    return None;
                }
                let buf = st.pending[i].take().unwrap();
                let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                st.tail = tail;
                st.front += 1;
                self.moved.notify_all();
                return Some(Work::Finish(buf, dst, plan.crc));
            }
            if st.next < st.pending.len() && st.next - i < self.window {
                let n = st.next;
                st.next += 1;
                return Some(Work::Plan(n, st.free.pop().unwrap_or_default()));
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn worker(
        &self,
        data: &[u8],
        bits: &[u64],
        levels: &[u32],
        k: Kernels,
        decoder: &mut Decoder,
    ) -> Option<()> {
        while let Some(job) = self.take() {
            match job {
                Work::Plan(i, mut buf) => {
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    let mut st = self.state.lock().unwrap();
                    st.plans[i] = Some(plan);
                    st.pending[i] = Some(buf);
                    if i == st.front {
                        self.moved.notify_all();
                    }
                }
                Work::Finish(buf, dst, stored) => {
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }
                    self.state.lock().unwrap().free.push(buf);
                }
            }
        }
        Some(())
    }
}"""

stats_decl = """
#[cfg(feature = "out-scratch-flat")]
mod c2_stats {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    pub static PK_B: AtomicUsize = AtomicUsize::new(0);
    pub static PK_P: AtomicUsize = AtomicUsize::new(0);
    pub static INL: AtomicUsize = AtomicUsize::new(0);
    pub static P2F_DIFF: AtomicUsize = AtomicUsize::new(0);
    pub static F2P_DIFF: AtomicUsize = AtomicUsize::new(0);
    pub static NOTIFY_ONE: AtomicUsize = AtomicUsize::new(0);
    pub static NOTIFY_ALL: AtomicUsize = AtomicUsize::new(0);
    pub static TOTAL_ALLOC: AtomicUsize = AtomicUsize::new(0);
    pub fn reset() {
        for a in [&PK_B, &PK_P, &INL, &P2F_DIFF, &F2P_DIFF, &NOTIFY_ONE, &NOTIFY_ALL, &TOTAL_ALLOC] {
            a.store(0, Relaxed);
        }
    }
    pub fn max_into(a: &AtomicUsize, v: usize) {
        let mut cur = a.load(Relaxed);
        while v > cur {
            match a.compare_exchange_weak(cur, v, Relaxed, Relaxed) {
                Ok(_) => break,
                Err(x) => cur = x,
            }
        }
    }
}
""" if with_stats else ""

stats_on_alloc = """                    c2_stats::TOTAL_ALLOC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    c2_stats::max_into(&c2_stats::PK_B, c2_stats::TOTAL_ALLOC.load(std::sync::atomic::Ordering::Relaxed));""" if with_stats else ""
stats_on_f2p_diff = """                    if owner != wid { c2_stats::F2P_DIFF.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }""" if with_stats else ""
stats_on_pend = """                    c2_stats::max_into(&c2_stats::PK_P, st.pending_count);""" if with_stats else ""
stats_on_inl = """                    c2_stats::INL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);""" if with_stats else ""
stats_on_p2f = """                    if owner != wid { c2_stats::P2F_DIFF.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }""" if with_stats else ""
stats_on_n1 = """                    c2_stats::NOTIFY_ONE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);""" if with_stats else ""
stats_on_na = """                    c2_stats::NOTIFY_ALL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);""" if with_stats else ""

new_state_pool = stats_decl + """struct State<'a> {
    /// Candidate i is planned at most once, and exactly once on success.
    next: usize,
    /// Every earlier candidate has a unique, gapless destination from the
    /// start of the output. The finish jobs may run in any order.
    front: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    pending: Vec<Option<Buffer>>,
    /// Per-worker sticky free lists (producer-affine Program/tape reuse);
    /// steals from the most recently populated sibling when empty.
    free: Vec<Vec<Buffer>>,
    /// Waiters sleeping in `moved.wait`.
    waiters: usize,
    /// Planner worker id for each pending block (for stats / stealing).
    planned_by: Vec<usize>,
    pending_count: usize,
    failed: bool,
    /// Whole length required by the next unassigned block. Zero while running.
    need: usize,
}

struct Pool<'a> {
    state: Mutex<State<'a>>,
    moved: Condvar,
    window: usize,
    workers: usize,
}

impl<'a> Pool<'a> {
    fn cancel(&self) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).failed = true;
        self.moved.notify_all();
    }

    fn wake_one(&self, st: &State<'a>) {
        if st.waiters > 0 {
            self.moved.notify_one();
""" + (stats_on_n1 + "\n" if with_stats else "") + """        }
    }

    fn wake_all(&self, st: &State<'a>) {
        if st.waiters > 0 {
            self.moved.notify_all();
""" + (stats_on_na + "\n" if with_stats else "") + """        }
    }

    fn pop_buf(st: &mut State<'a>, wid: usize) -> Buffer {
        if let Some(buf) = st.free.get_mut(wid).and_then(Vec::pop) {
            return buf;
        }
        for ow in 0..st.free.len() {
            if ow != wid {
                if let Some(buf) = st.free[ow].pop() {
                    let owner = ow;
                    let _ = owner;
""" + (stats_on_f2p_diff + "\n" if with_stats else "") + """                    return buf;
                }
            }
        }
""" + (stats_on_alloc + "\n" if with_stats else "") + """        Buffer::default()
    }

    fn push_buf(st: &mut State<'a>, wid: usize, buf: Buffer) {
        if let Some(list) = st.free.get_mut(wid) {
            list.push(buf);
        } else if let Some(list) = st.free.first_mut() {
            list.push(buf);
        } else {
            st.free.push(vec![buf]);
        }
    }

    fn take_front(st: &mut State<'a>) -> Option<Option<(usize, Buffer, &'a mut [u8], u32)>> {
        let i = st.front;
        if st.pending[i].is_none() {
            return None;
        }
        let plan = st.plans[i].expect("buffer accompanies its plan");
        if plan.len > st.tail.len() {
            st.need = plan.len;
            return Some(None);
        }
        let buf = st.pending[i].take().unwrap();
        st.pending_count -= 1;
        let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
        st.tail = tail;
        st.front += 1;
        Some(Some((i, buf, dst, plan.crc)))
    }

    /// A ready finish takes precedence. When a long inversion holds the
    /// prefix, other workers can still plan up to a fixed window ahead.
    fn take(&self, wid: usize) -> Option<Work<'a>> {
        let mut st = self.state.lock().unwrap();
        loop {
            let i = st.front;
            if st.failed || st.need != 0 || i == st.pending.len() {
                return None;
            }
            if let Some(res) = Self::take_front(&mut st) {
                match res {
                    None => {
                        self.wake_all(&st);
                        return None;
                    }
                    Some((idx, buf, dst, crc)) => {
                        let owner = st.planned_by[idx];
                        let _ = owner;
""" + (stats_on_p2f + "\n" if with_stats else "") + """                        if st.front == st.pending.len() {
                            self.wake_all(&st);
                        } else if st.pending[st.front].is_some()
                            || (st.next < st.pending.len() && st.next - st.front < self.window)
                        {
                            self.wake_one(&st);
                        }
                        return Some(Work::Finish(buf, dst, crc));
                    }
                }
            }
            if st.next < st.pending.len() && st.next - i < self.window {
                let n = st.next;
                st.next += 1;
                let buf = Self::pop_buf(&mut st, wid);
                return Some(Work::Plan(n, buf));
            }
            st.waiters += 1;
            st = self.moved.wait(st).unwrap();
            st.waiters -= 1;
        }
    }

    fn worker(
        &self,
        wid: usize,
        data: &[u8],
        bits: &[u64],
        levels: &[u32],
        k: Kernels,
        decoder: &mut Decoder,
    ) -> Option<()> {
        let _ = self.workers;
        while let Some(mut job) = self.take(wid) {
            loop {
                match job {
                    Work::Plan(i, mut buf) => {
                        let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                        let next_inline = {
                            let mut st = self.state.lock().unwrap();
                            st.plans[i] = Some(plan);
                            st.planned_by[i] = wid;
                            st.pending[i] = Some(buf);
                            st.pending_count += 1;
""" + (stats_on_pend + "\n" if with_stats else "") + """                            if i == st.front && st.need == 0 && !st.failed {
                                // Claim our own front finish immediately without releasing
                                // the lock or waking another worker.
                                match Self::take_front(&mut st) {
                                    Some(None) => {
                                        self.wake_all(&st);
                                        None
                                    }
                                    Some(Some((_idx, b, dst, crc))) => {
""" + (stats_on_inl + "\n" if with_stats else "") + """                                        if st.front == st.pending.len() {
                                            self.wake_all(&st);
                                        } else if st.pending[st.front].is_some()
                                            || (st.next < st.pending.len()
                                                && st.next - st.front < self.window)
                                        {
                                            self.wake_one(&st);
                                        }
                                        Some(Work::Finish(b, dst, crc))
                                    }
                                    None => None,
                                }
                            } else {
                                if i == st.front {
                                    self.wake_one(&st);
                                }
                                None
                            }
                        };
                        if let Some(inline_job) = next_inline {
                            job = inline_job;
                            continue;
                        }
                        break;
                    }
                    Work::Finish(buf, dst, stored) => {
                        if buf.finish(dst, k)? != stored {
                            return None;
                        }
                        let mut st = self.state.lock().unwrap();
                        Self::push_buf(&mut st, wid, buf);
                        break;
                    }
                }
            }
        }
        Some(())
    }
}"""

assert old_state_pool in text, "old_state_pool not found"
text = text.replace(old_state_pool, new_state_pool, 1)

# 2. Update State::fresh, State::rebind, Decode::epoch
old_fresh_rebind = """impl State<'static> {
    fn fresh(count: usize) -> Self {
        State {
            next: 0,
            front: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free: Vec::new(),
            failed: false,
            need: 0,
        }
    }
}

impl State<'_> {
    /// Rebind only after an epoch has joined. Completed prefixes cannot
    /// be referenced, and a pending block has no assigned destination.
    fn rebind(self, tail: &mut [u8]) -> State<'_> {
        State {
            next: self.next,
            front: self.front,
            tail,
            plans: self.plans,
            pending: self.pending,
            free: self.free,
            failed: self.failed,
            need: 0,
        }
    }
}"""

new_fresh_rebind = """impl State<'static> {
    fn fresh(count: usize) -> Self {
        State {
            next: 0,
            front: 0,
            tail: &mut [],
            plans: vec![None; count],
            pending: (0..count).map(|_| None).collect(),
            free: Vec::new(),
            waiters: 0,
            planned_by: vec![0; count],
            pending_count: 0,
            failed: false,
            need: 0,
        }
    }
}

impl State<'_> {
    /// Rebind only after an epoch has joined. Completed prefixes cannot
    /// be referenced, and a pending block has no assigned destination.
    fn rebind(self, tail: &mut [u8]) -> State<'_> {
        State {
            next: self.next,
            front: self.front,
            tail,
            plans: self.plans,
            pending: self.pending,
            free: self.free,
            waiters: 0,
            planned_by: self.planned_by,
            pending_count: self.pending_count,
            failed: self.failed,
            need: 0,
        }
    }
}"""

assert old_fresh_rebind in text, "old_fresh_rebind not found"
text = text.replace(old_fresh_rebind, new_fresh_rebind, 1)

old_epoch = """    fn epoch<'b>(&mut self, state: State<'b>) -> Option<State<'b>> {
        let pool = Pool {
            state: Mutex::new(state),
            moved: Condvar::new(),
            window: self.decoders.len() * WINDOW_PER_WORKER,
        };
        let run = |decoder: &mut Decoder| {
            // Wake every waiter even when a speculative parse panics. No
            // reference to the destination survives the enclosing scope.
            if !matches!(
                catch_unwind(AssertUnwindSafe(|| {
                    pool.worker(self.data, self.bits, &self.levels, self.k, decoder)
                })),
                Ok(Some(()))
            ) {
                pool.cancel();
            }
        };
        std::thread::scope(|scope| {
            let (primary, others) = self.decoders.split_first_mut().unwrap();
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
        });"""

new_epoch = """    fn epoch<'b>(&mut self, mut state: State<'b>) -> Option<State<'b>> {
        let workers = self.decoders.len();
        if state.free.len() < workers {
            state.free.resize_with(workers, Vec::new);
        }
        let pool = Pool {
            state: Mutex::new(state),
            moved: Condvar::new(),
            window: workers * WINDOW_PER_WORKER,
            workers,
        };
        let run = |wid: usize, decoder: &mut Decoder| {
            // Wake every waiter even when a speculative parse panics. No
            // reference to the destination survives the enclosing scope.
            if !matches!(
                catch_unwind(AssertUnwindSafe(|| {
                    pool.worker(wid, self.data, self.bits, &self.levels, self.k, decoder)
                })),
                Ok(Some(()))
            ) {
                pool.cancel();
            }
        };
        std::thread::scope(|scope| {
            let (primary, others) = self.decoders.split_first_mut().unwrap();
            for (idx, decoder) in others.iter_mut().enumerate() {
                let wid = idx + 1;
                if std::thread::Builder::new()
                    .spawn_scoped(scope, move || run(wid, decoder))
                    .is_err()
                {
                    pool.cancel();
                    return;
                }
            }
            run(0, primary);
        });"""

assert old_epoch in text, "old_epoch not found"
text = text.replace(old_epoch, new_epoch, 1)

if with_stats:
    text += """
#[doc(hidden)]
pub fn reset_c2_stats() {
    #[cfg(feature = "out-scratch-flat")]
    c2_stats::reset();
}

#[doc(hidden)]
pub fn print_c2_stats() {
    #[cfg(feature = "out-scratch-flat")]
    {
        use std::sync::atomic::Ordering::Relaxed;
        eprintln!(
            "C2_STATS pkB={} pkP={} inl={} p2f_diff={} f2p_diff={} n1={} na={}",
            c2_stats::PK_B.load(Relaxed),
            c2_stats::PK_P.load(Relaxed),
            c2_stats::INL.load(Relaxed),
            c2_stats::P2F_DIFF.load(Relaxed),
            c2_stats::F2P_DIFF.load(Relaxed),
            c2_stats::NOTIFY_ONE.load(Relaxed),
            c2_stats::NOTIFY_ALL.load(Relaxed),
        );
    }
}
"""

cont_rs.write_text(text)
print(f"Applied C2 to {dst_root} (stats={with_stats})")
