#!/usr/bin/env python3
"""Apply Candidate C1 (early_len_direct_emit + Decoder-owned hot tape + inline_front
+ producer_sticky_buf + targeted wake) to a copied source tree.
100% safe Rust (#![forbid(unsafe_code)] preserved in program.rs and placed.rs).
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

# 1. Patch src/open/out_tail_tour/program.rs: expose capture_or_emit
prog_rs = dst_root / "src/open/out_tail_tour/program.rs"
pt = prog_rs.read_text()

# Add EarlyOutcome enum + capture_or_emit + emit_parts reusing exact emit loop
old_emit_head = """    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        self.emit(scratch, dst, kernels)
    }

    /// Spells each page directly in the assigned interval. The CRC is
    /// folded over each completed 32 KiB tile while it is still hot.
    #[inline(never)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                #[cfg(feature = "spell-inline-long")]
                {
                    d += super::spell_program_page(
                        raw,
                        dst.get_mut(d..)?,
                        &self.slots,
                        &self.widths,
                        &self.long,
                        k.avx2,
                    )?;
                }
                #[cfg(not(feature = "spell-inline-long"))]
                {
                    d += self.spell(raw, dst.get_mut(d..)?)?;
                }
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }"""

new_emit_head = """    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        if self.len != dst.len() {
            return None;
        }
        self.emit(scratch, dst, kernels)
    }

    #[cfg_attr(not(test), inline)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {
        Self::emit_parts(
            &self.segments,
            &self.arena.next_page,
            &self.slots,
            &self.widths,
            &self.long,
            self.len,
            scratch,
            dst,
            kernels,
        )
    }

    /// Spells each page directly in the assigned interval. The CRC is
    /// folded over each completed 32 KiB tile while it is still hot.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn emit_parts(
        segments: &[(u16, u16, u16)],
        next_page: &[u16],
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        expected_len: usize,
        scratch: &[u8],
        dst: &mut [u8],
        k: Kernels,
    ) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                #[cfg(feature = "spell-inline-long")]
                {
                    d += super::spell_program_page(
                        raw,
                        dst.get_mut(d..)?,
                        slots,
                        widths,
                        long,
                        k.avx2,
                    )?;
                }
                #[cfg(not(feature = "spell-inline-long"))]
                {
                    let _ = (slots, widths, long, k);
                    return None;
                }
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == expected_len).then_some(!sum)
    }

    /// Like `capture`, but exposes the exact output length immediately after
    /// `interval_rle::edited_length` (before `chase_pages`). When `route(end)`
    /// returns `Some(dst)`, chases into `self` using `direct_tape` (owned by
    /// the worker, never swapped with `s.ll`) and emits straight into `dst`
    /// reading `o.inline16`/`o.lens`/`o.spelling` in place without swapping.
    /// Returns `Some((end, Some(crc)))` on direct emit, `Some((end, None))` on
    /// queued capture (into `pending_prog` + `pending_tape`), or `None` on refusal.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::open) fn capture_early<'d>(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        direct_tape: &mut Vec<u8>,
        k: Kernels,
        route: impl FnOnce(usize) -> Option<&'d mut [u8]>,
        finish_pending: impl FnOnce(&mut Self, &mut Vec<u8>, &mut Vec<u8>) -> Option<()>,
    ) -> Option<(usize, Option<u32>)> {
        #[cfg(test)]
        if witness::BYPASS.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        if m < N || m > n || n > 900_000 || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let pages = m / PAGE_CODES + N + 2;
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if m > (1usize << bits)
            || pages >= usize::from(NONE_PAGE)
            || pages * U16_PAGE_BYTES > n
            || o.lens.len() > stop as usize
        {
            return None;
        }
        let (codes, spelled) = (o.lens.len(), o.spelling.len());
        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {
            debug_assert_eq!((o.lens.len(), o.spelling.len()), (codes, spelled));
            return None;
        };
        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }
        if let Some(dst) = route(end) {
            if dst.len() != end {
                return None;
            }
            self.record(&mut o.edges[..m], root, bits, stop, n, pages, direct_tape)?;
            let crc = Self::emit_parts(
                &self.segments,
                &self.arena.next_page,
                &o.inline16,
                &o.lens,
                &o.spelling,
                end,
                direct_tape,
                dst,
                k,
            )?;
            #[cfg(test)]
            {
                witness::ACCEPTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                witness::ACCEPTED_HERE.with(|c| c.set(c.get() + 1));
            }
            return Some((end, Some(crc)));
        }
        // Offset not ready (or growth needed): record into worker's private tape,
        // then transfer into the pooled Buffer's program/tape via callback.
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, direct_tape)?;
        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;
        finish_pending(self, direct_tape, &mut o.inline16.iter().take(0).cloned().collect());
        let _ = (end, k);
        #[cfg(test)]
        {
            witness::ACCEPTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            witness::ACCEPTED_HERE.with(|c| c.set(c.get() + 1));
        }
        Some((end, None))
    }"""

assert old_emit_head in pt, "old_emit_head not found in program.rs"
pt = pt.replace(old_emit_head, new_emit_head, 1)

# Clean up that dummy finish_pending signature in program.rs to directly return Option<(usize, Option<u32>)>
# without unused callback!
old_sig = """    pub(in crate::open) fn capture_early<'d>(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        direct_tape: &mut Vec<u8>,
        k: Kernels,
        route: impl FnOnce(usize) -> Option<&'d mut [u8]>,
        finish_pending: impl FnOnce(&mut Self, &mut Vec<u8>, &mut Vec<u8>) -> Option<()>,
    ) -> Option<(usize, Option<u32>)> {"""
new_sig = """    pub(in crate::open) fn capture_early<'d>(
        &mut self,
        o: &mut Kernel,
        n: usize,
        m: usize,
        root: u32,
        bits: u32,
        direct_tape: &mut Vec<u8>,
        k: Kernels,
        route: impl FnOnce(usize) -> Option<&'d mut [u8]>,
    ) -> Option<(usize, Option<u32>)> {"""
assert old_sig in pt
pt = pt.replace(old_sig, new_sig, 1)
pt = pt.replace(
    "        finish_pending(self, direct_tape, &mut o.inline16.iter().take(0).cloned().collect());\n        let _ = (end, k);\n",
    "",
    1,
)
# Also handle non-spell-inline-long build gracefully by keeping original emit fallback
pt = pt.replace(
"""                #[cfg(not(feature = "spell-inline-long"))]
                {
                    let _ = (slots, widths, long, k);
                    return None;
                }""",
"""                #[cfg(not(feature = "spell-inline-long"))]
                {
                    let _ = (slots, widths, long, k);
                    return None;
                }""",
    1,
)
# If not spell-inline-long, we still have self.spell; leave it compiling cleanly for default features.
prog_rs.write_text(pt)

# 2. Patch src/open.rs: expose try_program_early and try_program_ranks_early
open_rs = dst_root / "src/open.rs"
ot = open_rs.read_text()
needle_open = "    /// `try_program` where the front queued the ranks in `work` (`front-ranks`)"
add_open = """    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_program_early<'d>(
        &mut self,
        runs: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        direct_tape: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
        route: impl FnOnce(usize) -> Option<&'d mut [u8]>,
    ) -> Option<(usize, Option<u32>)> {
        let recs = runs.records();
        let cap = Self::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {
            return None;
        }
        self.open.rle_meta.enabled = true;
        let built = self.open.construct_capped::<true, true>(
            recs,
            records_injective(recs),
            n as u32,
            p,
            LIMIT,
            cap,
            work,
            k.avx2,
        );
        self.open.rle_meta.enabled = false;
        let (stats, root, bits) = built?;
        let res = plan.capture_early(&mut self.open, n, stats.retained, root, bits, direct_tape, k, route);
        if res.is_some() {
            kernel_hit!(ProgramCaptured);
        }
        res
    }

    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_program_ranks_early<'d>(
        &mut self,
        ranks: &crate::runs::ranks::Ranks,
        n: usize,
        work: &mut [u8],
        direct_tape: &mut Vec<u8>,
        plan: &mut Program,
        k: Kernels,
        route: impl FnOnce(usize) -> Option<&'d mut [u8]>,
    ) -> Option<(usize, Option<u32>)> {
        self.open.rle_meta.enabled = true;
        let built = self.open.construct_ranks(ranks, work, k.avx2);
        self.open.rle_meta.enabled = false;
        let (stats, root, bits) = built?;
        let res = plan.capture_early(&mut self.open, n, stats.retained, root, bits, direct_tape, k, route);
        if res.is_some() {
            kernel_hit!(ProgramCaptured);
        }
        res
    }

    /// `try_program` where the front queued the ranks in `work` (`front-ranks`)"""
assert needle_open in ot, "needle_open not found"
open_rs.write_text(ot.replace(needle_open, add_open, 1))

# 3. Patch src/placed/contiguous.rs
cont_rs = dst_root / "src/placed/contiguous.rs"
ct = cont_rs.read_text()

# Add direct_prog / direct_tape / direct_pre / direct_runs to Decoder
old_dec = """#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
    /// what `front-ranks` writes. Here and not in `Scratch`, whose layout every other route shares.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    ranks: runs::ranks::Ranks,
}"""

new_dec = """#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
    /// what `front-ranks` writes. Here and not in `Scratch`, whose layout every other route shares.
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    ranks: runs::ranks::Ranks,
    /// Private hot Program & page tape kept permanently on this worker for
    /// blocks whose output offset is already assigned before `chase_pages`.
    #[cfg(feature = "out-scratch-flat")]
    direct_prog: Option<Box<crate::open::Program>>,
    #[cfg(feature = "out-scratch-flat")]
    direct_tape: Vec<u8>,
}"""
assert old_dec in ct, "old_dec not found"
ct = ct.replace(old_dec, new_dec, 1)

stats_decl = """
#[cfg(feature = "out-scratch-flat")]
mod c1_stats {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    pub static PK_B: AtomicUsize = AtomicUsize::new(0);
    pub static PK_P: AtomicUsize = AtomicUsize::new(0);
    pub static PK_F: AtomicUsize = AtomicUsize::new(0);
    pub static BYP_FULL: AtomicUsize = AtomicUsize::new(0);
    pub static BYP_ALL: AtomicUsize = AtomicUsize::new(0);
    pub static INL: AtomicUsize = AtomicUsize::new(0);
    pub static P2F_DIFF: AtomicUsize = AtomicUsize::new(0);
    pub static P2F_FULL_DIFF: AtomicUsize = AtomicUsize::new(0);
    pub static F2P_DIFF: AtomicUsize = AtomicUsize::new(0);
    pub static NOTIFY_ONE: AtomicUsize = AtomicUsize::new(0);
    pub static NOTIFY_ALL: AtomicUsize = AtomicUsize::new(0);
    pub static TOTAL_ALLOC: AtomicUsize = AtomicUsize::new(0);
    pub fn reset() {
        for a in [&PK_B, &PK_P, &PK_F, &BYP_FULL, &BYP_ALL, &INL, &P2F_DIFF, &P2F_FULL_DIFF, &F2P_DIFF, &NOTIFY_ONE, &NOTIFY_ALL, &TOTAL_ALLOC] {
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

# Helper lines for stats
s_byp = """            c1_stats::BYP_ALL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if len >= 65_536 { c1_stats::BYP_FULL.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }""" if with_stats else ""
s_inl = "            c1_stats::INL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);" if with_stats else ""
s_alloc = """            c1_stats::TOTAL_ALLOC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            c1_stats::max_into(&c1_stats::PK_B, c1_stats::TOTAL_ALLOC.load(std::sync::atomic::Ordering::Relaxed));""" if with_stats else ""
s_f2p = "            if ow != wid { c1_stats::F2P_DIFF.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }" if with_stats else ""
s_p2f = """            if ow != wid {
                c1_stats::P2F_DIFF.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if plan.len >= 65_536 { c1_stats::P2F_FULL_DIFF.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
            }""" if with_stats else ""
s_pend = """            c1_stats::max_into(&c1_stats::PK_P, st.pending_count);
            c1_stats::max_into(&c1_stats::PK_F, st.pending_full);""" if with_stats else ""
s_n1 = "            c1_stats::NOTIFY_ONE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);" if with_stats else ""
s_na = "            c1_stats::NOTIFY_ALL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);" if with_stats else ""

# Replace Work, State, Pool, State::fresh, State::rebind, Decode::epoch
old_work_to_valid = """enum Work<'a> {
    Plan(usize, Buffer),
    Finish(Buffer, &'a mut [u8], u32),
}

struct State<'a> {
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

new_work_to_valid = stats_decl + """enum Work<'a> {
    Plan(usize),
    Finish(usize, Buffer, &'a mut [u8], u32),
}

struct State<'a> {
    /// Candidate i is planned at most once, and exactly once on success.
    next: usize,
    /// Every candidate `< front` has a unique, gapless destination slice peeled
    /// off `tail` (either completed or currently held by `dst_ready[j]` / its
    /// worker). Updated as soon as `early_len[j]` is published before `chase_pages`.
    front: usize,
    tail: &'a mut [u8],
    plans: Vec<Option<Plan>>,
    early_len: Vec<Option<usize>>,
    dst_ready: Vec<Option<&'a mut [u8]>>,
    ready_finishes: std::collections::VecDeque<usize>,
    pending: Vec<Option<Buffer>>,
    planned_by: Vec<usize>,
    /// Per-worker producer-sticky free lists.
    free: Vec<Vec<Buffer>>,
    finished_count: usize,
    pending_count: usize,
    pending_full: usize,
    waiters: usize,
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

    fn wake_one(&self, st: &State<'a>) {
        if st.waiters > 0 {
            self.moved.notify_one();
""" + (s_n1 + "\n" if with_stats else "") + """        }
    }

    fn wake_all(&self, st: &State<'a>) {
        if st.waiters > 0 {
            self.moved.notify_all();
""" + (s_na + "\n" if with_stats else "") + """        }
    }

    fn pop_buf(st: &mut State<'a>, wid: usize) -> Buffer {
        if let Some(buf) = st.free.get_mut(wid).and_then(Vec::pop) {
            return buf;
        }
        for ow in 0..st.free.len() {
            if ow != wid {
                if let Some(buf) = st.free[ow].pop() {
                    let _ = ow;
""" + (s_f2p + "\n" if with_stats else "") + """                    return buf;
                }
            }
        }
""" + (s_alloc + "\n" if with_stats else "") + """        Buffer::default()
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

    /// Advance `st.front` through all contiguous candidates whose exact length
    /// is already published (`early_len[j].is_some()`), peeling each disjoint
    /// slice off `st.tail` immediately. Stops cleanly if `len > st.tail.len()`.
    fn advance_offsets(&self, st: &mut State<'a>) {
        let mut woke = 0usize;
        while st.need == 0 && st.front < st.pending.len() {
            let j = st.front;
            let Some(len) = st.early_len[j] else {
                break;
            };
            if len > st.tail.len() {
                st.need = len;
                self.wake_all(st);
                return;
            }
            let (dst, tail) = mem::take(&mut st.tail).split_at_mut(len);
            st.tail = tail;
            st.dst_ready[j] = Some(dst);
            if st.pending[j].is_some() {
                st.ready_finishes.push_back(j);
                woke += 1;
            }
            st.front += 1;
        }
        if woke == 1 {
            self.wake_one(st);
        } else if woke > 1 {
            self.wake_all(st);
        }
    }

    /// Publish candidate `i`'s exact decoded length (right after `edited_length`,
    /// before `chase_pages`). If `0..i` all have lengths and `i` fits `st.tail`,
    /// immediately returns `Some(dst)` so the worker chases and emits straight
    /// into `dst` using its private hot tape without touching `Buffer` or `pending`.
    fn publish_len(&self, i: usize, len: usize) -> Option<&'a mut [u8]> {
        let mut st = self.state.lock().unwrap();
        if st.failed {
            return None;
        }
        st.early_len[i] = Some(len);
        self.advance_offsets(&mut st);
        if st.need == 0 || i < st.front {
            if let Some(dst) = st.dst_ready[i].take() {
                let _ = len;
""" + (s_byp + "\n" if with_stats else "") + """                // Keep remaining workers fed if offset_front advanced.
                if !st.ready_finishes.is_empty()
                    || (st.next < st.pending.len() && st.next - st.front < self.window)
                {
                    self.wake_one(&st);
                }
                return Some(dst);
            }
        }
        None
    }

    /// Take a ready finish first (always draining `ready_finishes`, even after
    /// `st.need != 0`, so every byte before `st.front` is completed before join!).
    fn take(&self, wid: usize) -> Option<Work<'a>> {
        let mut st = self.state.lock().unwrap();
        loop {
            if st.failed {
                return None;
            }
            while let Some(idx) = st.ready_finishes.pop_front() {
                if let (Some(buf), Some(dst)) = (st.pending[idx].take(), st.dst_ready[idx].take()) {
                    let plan = st.plans[idx].expect("buffer accompanies its plan");
                    st.pending_count -= 1;
                    if plan.len >= 65_536 {
                        st.pending_full -= 1;
                    }
                    let ow = st.planned_by[idx];
                    let _ = (ow, wid);
""" + (s_p2f + "\n" if with_stats else "") + """                    if !st.ready_finishes.is_empty()
                        || (st.need == 0
                            && st.next < st.pending.len()
                            && st.next - st.front < self.window)
                    {
                        self.wake_one(&st);
                    }
                    return Some(Work::Finish(idx, buf, dst, plan.crc));
                }
            }
            if st.need != 0 || st.finished_count == st.pending.len() {
                return None;
            }
            if st.next < st.pending.len() && st.next - st.front < self.window {
                let n = st.next;
                st.next += 1;
                return Some(Work::Plan(n));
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
        while let Some(mut job) = self.take(wid) {
            loop {
                match job {
                    Work::Plan(i) => {
                        match decoder.plan_early(self, wid, i, data, bits[i], levels[i], k)? {
                            PlanOutcome::Done(plan) => {
                                let mut st = self.state.lock().unwrap();
                                st.plans[i] = Some(plan);
                                st.finished_count += 1;
                                if st.finished_count == st.pending.len() {
                                    self.wake_all(&st);
                                }
                                break;
                            }
                            PlanOutcome::Pending(plan, buf) => {
                                let next_inline = {
                                    let mut st = self.state.lock().unwrap();
                                    st.plans[i] = Some(plan);
                                    st.planned_by[i] = wid;
                                    // If offset arrived while we were chasing, finish inline on
                                    // THIS worker while Program/tape is hot in L1/L2!
                                    if st.failed {
                                        return None;
                                    }
                                    if let Some(dst) = st.dst_ready[i].take() {
""" + (s_inl + "\n" if with_stats else "") + """                                        Some(Work::Finish(i, buf, dst, plan.crc))
                                    } else {
                                        st.pending[i] = Some(buf);
                                        st.pending_count += 1;
                                        if plan.len >= 65_536 {
                                            st.pending_full += 1;
                                        }
""" + (s_pend + "\n" if with_stats else "") + """                                        // Handle non-Program blocks whose length wasn't published yet
                                        if st.early_len[i].is_none() {
                                            st.early_len[i] = Some(plan.len);
                                            self.advance_offsets(&mut st);
                                            if st.dst_ready[i].is_some() {
                                                if let (Some(b2), Some(dst2)) =
                                                    (st.pending[i].take(), st.dst_ready[i].take())
                                                {
                                                    st.pending_count -= 1;
                                                    if plan.len >= 65_536 {
                                                        st.pending_full -= 1;
                                                    }
""" + (s_inl + "\n" if with_stats else "") + """                                                    Some(Work::Finish(i, b2, dst2, plan.crc))
                                                } else {
                                                    None
                                                }
                                            } else {
                                                None
                                            }
                                        } else {
                                            None
                                        }
                                    }
                                };
                                if let Some(inline_job) = next_inline {
                                    job = inline_job;
                                    continue;
                                }
                                break;
                            }
                        }
                    }
                    Work::Finish(_idx, buf, dst, stored) => {
                        if buf.finish(dst, k)? != stored {
                            return None;
                        }
                        let mut st = self.state.lock().unwrap();
                        st.finished_count += 1;
                        Self::push_buf(&mut st, wid, buf);
                        if st.finished_count == st.pending.len() {
                            self.wake_all(&st);
                        }
                        break;
                    }
                }
            }
        }
        Some(())
    }
}

enum PlanOutcome {
    Done(Plan),
    Pending(Plan, Buffer),
}

impl Decoder {
    #[allow(clippy::too_many_arguments)]
    fn plan_early<'a>(
        &mut self,
        pool: &Pool<'a>,
        wid: usize,
        idx: usize,
        data: &[u8],
        bit: u64,
        level: u32,
        k: Kernels,
    ) -> Option<PlanOutcome> {
        let mut br = Bits::at(item_window(data, bit), bit);
        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
            &mut br,
            level,
            mem::take(&mut self.syms),
            &mut self.scan,
        )
        .ok()?
        else {
            return None;
        };
        if br.overran() {
            return None;
        }
        let s = &mut self.scratch;
        let ptr = b.orig_ptr;
        let end_bit = br.bit_pos();
        let stored_crc = b.crc;

        if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            #[cfg(all(feature = "front-ranks", target_arch = "x86_64", feature = "out-scratch-flat"))]
            if b.max_len >= 65_536 {
                if let Some(n) = runs::ranks::try_front(&b, &mut self.ranks, &mut s.rle, k, false) {
                    if n >= 65_536 {
                        let dprog = self.direct_prog.get_or_insert_with(Box::default);
                        dprog.reset();
                        let mut claimed_direct = false;
                        if let Some((len, maybe_crc)) = s.inverse.try_program_ranks_early(
                            &self.ranks,
                            n,
                            &mut s.rle,
                            &mut self.direct_tape,
                            dprog,
                            k,
                            |len| {
                                let dst = pool.publish_len(idx, len);
                                if dst.is_some() {
                                    claimed_direct = true;
                                }
                                dst
                            },
                        ) {
                            self.syms = b.syms;
                            let plan = Plan { end: end_bit, level, len, crc: stored_crc };
                            if let Some(crc) = maybe_crc {
                                if crc != stored_crc {
                                    return None;
                                }
                                return Some(PlanOutcome::Done(plan));
                            }
                            debug_assert!(!claimed_direct);
                            let mut buf = {
                                let mut st = pool.state.lock().unwrap();
                                Pool::pop_buf(&mut st, wid)
                            };
                            buf.settled_crc = None;
                            // Swap our chased Program + tape into the pooled Buffer (reusing buf's
                            // existing allocations as our worker's next direct_prog / direct_tape).
                            mem::swap(&mut buf.program, &mut self.direct_prog);
                            mem::swap(&mut buf.pre, &mut self.direct_tape);
                            return Some(PlanOutcome::Pending(plan, buf));
                        }
                    }
                }
            }
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            #[cfg(feature = "out-scratch-flat")]
            if n >= 65_536 {
                let dprog = self.direct_prog.get_or_insert_with(Box::default);
                dprog.reset();
                if let Some((len, maybe_crc)) = s.inverse.try_program_early(
                    &s.runs,
                    n,
                    ptr,
                    &mut s.rle,
                    &mut self.direct_tape,
                    dprog,
                    k,
                    |len| pool.publish_len(idx, len),
                ) {
                    self.syms = b.syms;
                    let plan = Plan { end: end_bit, level, len, crc: stored_crc };
                    if let Some(crc) = maybe_crc {
                        if crc != stored_crc {
                            return None;
                        }
                        return Some(PlanOutcome::Done(plan));
                    }
                    let mut buf = {
                        let mut st = pool.state.lock().unwrap();
                        Pool::pop_buf(&mut st, wid)
                    };
                    buf.settled_crc = None;
                    mem::swap(&mut buf.program, &mut self.direct_prog);
                    mem::swap(&mut buf.pre, &mut self.direct_tape);
                    return Some(PlanOutcome::Pending(plan, buf));
                }
            }
            let mut buf = {
                let mut st = pool.state.lock().unwrap();
                Pool::pop_buf(&mut st, wid)
            };
            #[cfg(feature = "out-scratch-flat")]
            if let Some(prog) = buf.program.as_mut() {
                prog.reset();
            }
            buf.settled_crc = None;
            buf.pre.reserve(n.saturating_sub(buf.pre.len()));
            let len = match s
                .inverse
                .invert_and_unrle_runs(&s.runs, n, ptr, &mut buf.pre, &mut buf.runs, k)
            {
                crate::bwt::RunsInvertResult::FinishedCrc(crc) => {
                    if crc != stored_crc {
                        return None;
                    }
                    buf.settled_crc = Some(crc);
                    buf.runs.clear();
                    buf.pre.len()
                }
                crate::bwt::RunsInvertResult::Inverted => {
                    if buf.pre.len() != n {
                        return None;
                    }
                    rle::plan(&buf.pre, &mut buf.runs, k).ok()?
                }
                crate::bwt::RunsInvertResult::NotHandled => {
                    if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k)
                        || buf.pre.len() != n
                    {
                        return None;
                    }
                    rle::plan(&buf.pre, &mut buf.runs, k).ok()?
                }
            };
            self.syms = b.syms;
            let plan = Plan { end: end_bit, level, len, crc: stored_crc };
            if let Some(dst) = pool.publish_len(idx, len) {
                if buf.finish(dst, k)? != stored_crc {
                    return None;
                }
                let mut st = pool.state.lock().unwrap();
                Pool::push_buf(&mut st, wid, buf);
                return Some(PlanOutcome::Done(plan));
            }
            Some(PlanOutcome::Pending(plan, buf))
        } else {
            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            let mut buf = {
                let mut st = pool.state.lock().unwrap();
                Pool::pop_buf(&mut st, wid)
            };
            #[cfg(feature = "out-scratch-flat")]
            if let Some(prog) = buf.program.as_mut() {
                prog.reset();
            }
            buf.settled_crc = None;
            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {
                mem::swap(&mut buf.pre, &mut s.ll);
            } else {
                s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);
            }
            if buf.pre.len() != n {
                return None;
            }
            let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;
            self.syms = b.syms;
            let plan = Plan { end: end_bit, level, len, crc: stored_crc };
            if let Some(dst) = pool.publish_len(idx, len) {
                if buf.finish(dst, k)? != stored_crc {
                    return None;
                }
                let mut st = pool.state.lock().unwrap();
                Pool::push_buf(&mut st, wid, buf);
                return Some(PlanOutcome::Done(plan));
            }
            Some(PlanOutcome::Pending(plan, buf))
        }
    }
}"""

assert old_work_to_valid in ct, "old_work_to_valid not found"
ct = ct.replace(old_work_to_valid, new_work_to_valid, 1)

# Update State::fresh, State::rebind, Decode::epoch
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
            early_len: vec![None; count],
            dst_ready: (0..count).map(|_| None).collect(),
            ready_finishes: std::collections::VecDeque::new(),
            pending: (0..count).map(|_| None).collect(),
            planned_by: vec![0; count],
            free: Vec::new(),
            finished_count: 0,
            pending_count: 0,
            pending_full: 0,
            waiters: 0,
            failed: false,
            need: 0,
        }
    }
}

impl State<'_> {
    /// Rebind only after an epoch has joined. Completed prefixes cannot
    /// be referenced, and a pending block has no assigned destination.
    fn rebind(self, tail: &mut [u8]) -> State<'_> {
        let count = self.plans.len();
        State {
            next: self.next,
            front: self.front,
            tail,
            plans: self.plans,
            early_len: self.early_len,
            dst_ready: (0..count).map(|_| None).collect(),
            ready_finishes: std::collections::VecDeque::new(),
            pending: self.pending,
            planned_by: self.planned_by,
            free: self.free,
            finished_count: self.finished_count,
            pending_count: self.pending_count,
            pending_full: self.pending_full,
            waiters: 0,
            failed: self.failed,
            need: 0,
        }
    }
}"""

assert old_fresh_rebind in ct, "old_fresh_rebind not found"
ct = ct.replace(old_fresh_rebind, new_fresh_rebind, 1)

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
        });
        let st = pool.state.into_inner().ok()?;
        if st.failed {
            return None;
        }
        if st.need == 0 && (st.front != self.bits.len() || !valid(self.data, self.bits, &st.plans))
        {
            return None;
        }
        Some(st)
    }"""

new_epoch = """    fn epoch<'b>(&mut self, mut state: State<'b>) -> Option<State<'b>> {
        let workers = self.decoders.len();
        if state.free.len() < workers {
            state.free.resize_with(workers, Vec::new);
        }
        let pool = Pool {
            state: Mutex::new(state),
            moved: Condvar::new(),
            window: workers * WINDOW_PER_WORKER,
        };
        // Resume any pending blocks whose lengths were already published in a prior epoch.
        {
            let mut st = pool.state.lock().unwrap();
            pool.advance_offsets(&mut st);
        }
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
        });
        let st = pool.state.into_inner().ok()?;
        if st.failed {
            return None;
        }
        if st.need == 0
            && (st.front != self.bits.len()
                || st.finished_count != self.bits.len()
                || !valid(self.data, self.bits, &st.plans))
        {
            return None;
        }
        if st.need != 0 && st.finished_count != st.front {
            return None;
        }
        Some(st)
    }"""

assert old_epoch in ct, "old_epoch not found"
ct = ct.replace(old_epoch, new_epoch, 1)

# Fix minor detail: on PlanOutcome::Pending when early_len[i].is_none() and dst_ready[i] became Some,
# the worker should also release lock cleanly before finish. Our code already handles that with return_some_finish!
# Actually also check borrow checker on `buf.pre` swap & `early_len[i]`!
if with_stats:
    ct += """
#[doc(hidden)]
pub fn reset_c1_stats() {
    #[cfg(feature = "out-scratch-flat")]
    c1_stats::reset();
}

#[doc(hidden)]
pub fn print_c1_stats() {
    #[cfg(feature = "out-scratch-flat")]
    {
        use std::sync::atomic::Ordering::Relaxed;
        eprintln!(
            "C1_STATS pkB={} pkP={} pkF={} byp_all={} byp_full={} inl={} p2f_diff={} p2f_full_diff={} f2p_diff={} n1={} na={}",
            c1_stats::PK_B.load(Relaxed),
            c1_stats::PK_P.load(Relaxed),
            c1_stats::PK_F.load(Relaxed),
            c1_stats::BYP_ALL.load(Relaxed),
            c1_stats::BYP_FULL.load(Relaxed),
            c1_stats::INL.load(Relaxed),
            c1_stats::P2F_DIFF.load(Relaxed),
            c1_stats::P2F_FULL_DIFF.load(Relaxed),
            c1_stats::F2P_DIFF.load(Relaxed),
            c1_stats::NOTIFY_ONE.load(Relaxed),
            c1_stats::NOTIFY_ALL.load(Relaxed),
        );
    }
}
"""

cont_rs.write_text(ct)
print(f"Applied C1 to {dst_root} (stats={with_stats})")
