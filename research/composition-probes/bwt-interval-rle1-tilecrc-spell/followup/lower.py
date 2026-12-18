"""Source transformations for #3481 controlled follow-up arms (Q2 and Q3).
Leaves all root repository src/ files untouched; operates only on staged copies under target/."""
from pathlib import Path
import shutil

HERE = Path(__file__).resolve().parent


def replace_range(text, start, stop, replacement):
    a = text.index(start)
    b = text.index(stop, a)
    return text[:a] + replacement + text[b:]


def edited_length_reversible(src):
    """Patch interval_rle.rs to expose `edited_length_reversible` which returns
    `Some((final_n, saved_codes, saved_spelling))` and rolls back ALL mutations on `None`."""
    f = src / "open/interval_rle.rs"
    t = f.read_text()
    t = replace_range(
        t,
        "pub(super) fn try_pre_tour_rle1(",
        "    if !o.rle_meta.valid",
        """pub(super) fn edited_length_reversible(
    o: &mut Kernel, n: usize, m: usize, mark: u32, bits: u32,
) -> Option<(usize, usize, usize)> {
""",
    )
    t = replace_range(t, "    let use_oracle = ", "        // 1. Mass check", "    {\n")
    t = replace_range(
        t,
        "            if decline_reason == 0\n                && ORACLE_TRAINING",
        "    if let Some(t) = t0",
        "        }\n    }\n\n",
    )
    t = (
        t[: t.index("    // 7. Run OSF tour")]
        + "    Some((final_n, saved_codes, saved_spelling))\n}\n"
    )
    a = t.index("pub(super) fn edited_length_reversible(")
    t = t[:a] + t[a:].replace("return false;", "return None;")
    # Guard hit count cap BEFORE edits begin (no rollback needed before step 6).
    t = t.replace(
        "    while i < slice.len() {",
        "    while i < slice.len() && hits.len() < 4096 {",
    )
    for name in ["sb", "ib"]:
        before = f"for row in {name}.dst..{name}.dst + {name}.span {{"
        assert t.count(before) == 1
        t = t.replace(
            before,
            before + "\n                            if hits.len() >= 4096 { return None; }",
        )
    t = t.replace(
        "            hits.sort_unstable();",
        "            if hits.len() >= 4096 { return None; }\n            hits.sort_unstable();",
    )
    # CRITICAL for construction-state survival: inside step 6 edit loop, set decline_reason=6
    # and break so the rollback loop restores o.edges / o.lens / o.inline16 / o.spelling!
    t = t.replace(
        "            o.rle_meta.edit_buf.resize(new_len, h.letter);",
        "            if new_len > 2 * n { decline_reason = 6; break; }\n            o.rle_meta.edit_buf.resize(new_len, h.letter);",
    )
    t = replace_range(
        t,
        "// Thread-local block handoff",
        "pub struct CensusStats {",
        "// Metadata flags are always earned on these builds.\npub(crate) fn is_training() -> bool { false }\n#[derive(Default)]\n",
    )
    f.write_text(t)


def apply(src, arm, change, suffix):
    assert arm in ("Q2", "Q3")
    edited_length_reversible(src)

    # Remove old TLS pre-tour hook from Kernel::walk so Kernel::walk is pure stock OSF walk.
    o = src / "open.rs"
    t = o.read_text()
    t = replace_range(
        t,
        '        #[cfg(all(feature = "out-scratch-flat", any(arm_g_crc',
        '        #[cfg(feature = "out-scratch-flat")]\n        if self.tour.try_walk(',
        "",
    )
    o.write_text(t)

    sub = src / "open/out_tail_tour"
    sub.mkdir()
    shutil.copy2(HERE / "program.rs", sub / "program.rs")
    (sub / "program").mkdir()
    shutil.copy2(HERE / "checks.rs", sub / "program/checks.rs")
    suffix(sub / "program.rs", "#[cfg(test)] mod checks;")
    suffix(src / "open/out_tail_tour.rs", "pub(crate) mod program;")

    # Unified construction-state survival entry point on OpenCellsOf<false>.
    suffix(
        o,
        """
pub(crate) use out_tail_tour::program::{LocalTour, Program};

#[derive(Debug)]
pub(crate) enum PlanOutcome {
    EarlyFinished(u32),
    Deferred(usize),
    Materialized,
    Failed,
}

impl OpenCellsOf<false> {
    #[inline(always)]
    pub(crate) fn kernel_ref(&self) -> &Kernel {
        &self.open
    }

    #[inline(always)]
    pub(crate) fn kernel_mut(&mut self) -> &mut Kernel {
        &mut self.open
    }

    /// Unified single-pass planning with construction-state survival:
    /// - Checks `cap` / `within_cap` once.
    /// - Calls `construct_capped` at most once (zero double construction on `None` or decline).
    /// - On `edited_length` or Phase-1 decline, rolls back cleanly and calls `self.open.walk`
    ///   immediately on the already-constructed graph.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plan_invert<'a>(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        work: &mut Vec<u8>,
        pre: &mut Vec<u8>,
        prog: &mut Program,
        local_tour: &mut LocalTour,
        k: Kernels,
        mut claim_early: impl FnMut(usize) -> Option<&'a mut [u8]>,
    ) -> PlanOutcome {
        let recs = r.records();
        let Some(cap) = Self::cap(recs.len(), n, p) else {
            pre.reserve(n.saturating_sub(pre.len()));
            return if self.fallback.invert_runs(r, n, p, pre, k) {
                PlanOutcome::Materialized
            } else {
                PlanOutcome::Failed
            };
        };
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {
            pre.reserve(n.saturating_sub(pre.len()));
            return if self.fallback.invert_runs(r, n, p, pre, k) {
                PlanOutcome::Materialized
            } else {
                PlanOutcome::Failed
            };
        }
        if n < 65_536 {
            pre.reserve(n.saturating_sub(pre.len()));
            let ran = self.open.try_run_with::<true, true>(
                recs,
                records_injective(recs),
                n,
                p,
                LIMIT,
                cap,
                pre,
            );
            if ran.is_some() {
                return PlanOutcome::Materialized;
            }
            return if self.fallback.invert_runs(r, n, p, pre, k) {
                PlanOutcome::Materialized
            } else {
                PlanOutcome::Failed
            };
        }
        #[cfg(placement_audit)]
        crate::placement_probe::OPEN_CONSTRUCTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some((stats, root, bits)) = self.open.construct_capped::<true, true>(
            recs,
            records_injective(recs),
            n as u32,
            p,
            LIMIT,
            cap,
            work,
        ) else {
            // Construction hit cap (e.g. dense text blocks): go straight to fallback!
            #[cfg(placement_audit)]
            crate::placement_probe::SURVIVED_CAP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            pre.reserve(n.saturating_sub(pre.len()));
            return if self.fallback.invert_runs(r, n, p, pre, k) {
                PlanOutcome::Materialized
            } else {
                PlanOutcome::Failed
            };
        };
        if let Some(prep) = out_tail_tour::program::prepare(&mut self.open, n, stats.retained, root, bits) {
            // Q3: If i == st.front before Phase 1, publish exact length early, peel dst,
            // run Phase 1 into worker-local `work` (already >= n + 16), and emit directly!
            if let Some(dst) = claim_early(prep.edited_len) {
                return match local_tour.run_and_emit(&mut self.open, prep, work, dst, k) {
                    Some(crc) => PlanOutcome::EarlyFinished(crc),
                    None => PlanOutcome::Failed,
                };
            }
            // Q2 (and Q3 out-of-order): run Phase 1 into `pre` without swapping dictionary yet.
            if prog.record_prepared(&mut self.open, prep, pre).is_some() {
                return PlanOutcome::Deferred(prep.edited_len);
            }
        }
        // Declined after construction: `self.open` is pristine! Walk directly without rebuilding!
        #[cfg(placement_audit)]
        {
            use std::sync::atomic::Ordering::Relaxed;
            crate::placement_probe::DECLINES.fetch_add(1, Relaxed);
            crate::placement_probe::SURVIVED_WALK.fetch_add(1, Relaxed);
        }
        pre.reserve(n.saturating_sub(pre.len()));
        self.open.walk(n, stats.retained, root, bits, pre);
        PlanOutcome::Materialized
    }
}
""",
    )

    # Patch src/placed/contiguous.rs for cache-resident direct finish + Q3 early publication
    c = src / "placed/contiguous.rs"
    change(
        c,
        "use std::sync::{Condvar, Mutex};",
        "use std::sync::atomic::{AtomicUsize, Ordering};\nuse std::sync::{Condvar, Mutex};",
    )
    change(
        c,
        "struct Buffer {",
        "struct Buffer {\n    program: Option<Box<crate::open::Program>>,",
    )
    change(
        c,
        "struct Decoder {\n    scratch: Scratch<OpenCells>,\n    scan: ScanScratch,\n    syms: SymBuf,\n}",
        """struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
    local_tour: crate::open::LocalTour,
}""",
    )
    change(
        c,
        "impl Decoder {",
        """enum PlanResult {
    AlreadyFinished,
    Deferred(Plan),
    Materialized(Plan),
}

impl Decoder {
    fn plan_direct<'a>(
        &mut self,
        data: &[u8],
        bit: u64,
        level: u32,
        buf: &mut Buffer,
        k: Kernels,
        mut claim_early: impl FnMut(u64, u32, usize, u32) -> Option<&'a mut [u8]>,
    ) -> Option<PlanResult> {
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
        let end_bit = br.bit_pos();
        let s = &mut self.scratch;
        let ptr = b.orig_ptr;
        if let Some(prog) = buf.program.as_mut() {
            prog.reset();
        }
        if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            let prog = buf.program.get_or_insert_with(Box::default);
            match s.inverse.plan_invert(
                &s.runs,
                n,
                ptr,
                &mut s.rle,
                &mut buf.pre,
                prog,
                &mut self.local_tour,
                k,
                |edited_len| {
                    if cfg!(q3_early) {
                        claim_early(end_bit, level, edited_len, b.crc)
                    } else {
                        None
                    }
                },
            ) {
                crate::open::PlanOutcome::EarlyFinished(crc) => {
                    self.syms = b.syms;
                    return (crc == b.crc).then_some(PlanResult::AlreadyFinished);
                }
                crate::open::PlanOutcome::Deferred(len) => {
                    self.syms = b.syms;
                    return Some(PlanResult::Deferred(Plan {
                        end: end_bit,
                        level,
                        len,
                        crc: b.crc,
                    }));
                }
                crate::open::PlanOutcome::Materialized => {
                    if buf.pre.len() != n {
                        return None;
                    }
                }
                crate::open::PlanOutcome::Failed => return None,
            }
        } else {
            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {
                mem::swap(&mut buf.pre, &mut s.ll);
            } else {
                s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);
            }
            if buf.pre.len() != n {
                return None;
            }
        }
        self.syms = b.syms;
        let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;
        Some(PlanResult::Materialized(Plan {
            end: end_bit,
            level,
            len,
            crc: b.crc,
        }))
    }
""",
    )
    change(
        c,
        "        // A literal block is already contiguous.",
        """        if let Some(prog) = &self.program {
            if prog.len != 0 {
                return prog.finish(&self.pre, dst, k);
            }
        }
        // A literal block is already contiguous.""",
    )
    change(
        c,
        """struct Pool<'a> {
    state: Mutex<State<'a>>,
    moved: Condvar,
    window: usize,
}""",
        """struct Pool<'a> {
    state: Mutex<State<'a>>,
    moved: Condvar,
    window: usize,
    front_hint: AtomicUsize,
}""",
    )
    change(
        c,
        """    fn take(&self) -> Option<Work<'a>> {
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
    }""",
        """    fn take(&self, local_buf: &mut Option<Buffer>) -> Option<Work<'a>> {
        let mut st = self.state.lock().unwrap();
        loop {
            let i = st.front;
            if st.failed || st.need != 0 || i == st.pending.len() {
                if let Some(b) = local_buf.take() {
                    st.free.push(b);
                }
                return None;
            }
            if st.pending[i].is_some() {
                let plan = st.plans[i].expect("buffer accompanies its plan");
                if plan.len > st.tail.len() {
                    st.need = plan.len;
                    self.moved.notify_all();
                    if let Some(b) = local_buf.take() {
                        st.free.push(b);
                    }
                    return None;
                }
                let buf = st.pending[i].take().unwrap();
                let (dst, tail) = mem::take(&mut st.tail).split_at_mut(plan.len);
                st.tail = tail;
                st.front += 1;
                self.front_hint.store(st.front, Ordering::Release);
                self.moved.notify_all();
                return Some(Work::Finish(buf, dst, plan.crc));
            }
            if st.next < st.pending.len() && st.next - i < self.window {
                let n = st.next;
                st.next += 1;
                let buf = local_buf
                    .take()
                    .or_else(|| st.free.pop())
                    .unwrap_or_default();
                return Some(Work::Plan(n, buf));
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
        let mut local_buf: Option<Buffer> = None;
        while let Some(job) = self.take(&mut local_buf) {
            match job {
                Work::Plan(i, mut buf) => {
                    let res = decoder.plan_direct(
                        data,
                        bits[i],
                        levels[i],
                        &mut buf,
                        k,
                        |end_bit, level, len, crc| {
                            if self.front_hint.load(Ordering::Acquire) != i {
                                return None;
                            }
                            let mut st = self.state.lock().unwrap();
                            if !st.failed && st.need == 0 && i == st.front && len <= st.tail.len() {
                                st.plans[i] = Some(Plan {
                                    end: end_bit,
                                    level,
                                    len,
                                    crc,
                                });
                                let (dst, tail) = mem::take(&mut st.tail).split_at_mut(len);
                                st.tail = tail;
                                st.front += 1;
                                self.front_hint.store(st.front, Ordering::Release);
                                self.moved.notify_all();
                                return Some(dst);
                            }
                            None
                        },
                    )?;
                    match res {
                        PlanResult::AlreadyFinished => {
                            local_buf = Some(buf);
                        }
                        PlanResult::Deferred(plan) => {
                            let direct = {
                                let mut st = self.state.lock().unwrap();
                                st.plans[i] = Some(plan);
                                if !st.failed
                                    && st.need == 0
                                    && i == st.front
                                    && plan.len <= st.tail.len()
                                {
                                    let (dst, tail) =
                                        mem::take(&mut st.tail).split_at_mut(plan.len);
                                    st.tail = tail;
                                    st.front += 1;
                                    self.front_hint.store(st.front, Ordering::Release);
                                    self.moved.notify_all();
                                    Some((buf, dst))
                                } else {
                                    buf.program
                                        .as_mut()
                                        .unwrap()
                                        .take_dict(decoder.scratch.inverse.kernel_mut());
                                    #[cfg(placement_audit)]
                                    {
                                        use crate::placement_probe::{PEAK_BUFFERS, PEAK_JOB};
                                        use std::sync::atomic::Ordering::Relaxed;
                                        let spare = |b: &Buffer| {
                                            b.program.as_ref().map_or(0, |p| {
                                                std::mem::size_of::<crate::open::Program>()
                                                    + p.spare()
                                            })
                                        };
                                        let pending =
                                            st.pending.iter().flatten().chain(st.free.iter());
                                        let extra = spare(&buf);
                                        PEAK_JOB.fetch_max(extra, Relaxed);
                                        PEAK_BUFFERS.fetch_max(
                                            extra + pending.map(spare).sum::<usize>(),
                                            Relaxed,
                                        );
                                    }
                                    st.pending[i] = Some(buf);
                                    if i == st.front {
                                        if plan.len > st.tail.len() {
                                            st.need = plan.len;
                                        }
                                        self.moved.notify_all();
                                    }
                                    None
                                }
                            };
                            if let Some((buf, dst)) = direct {
                                let crc = buf.program.as_ref().unwrap().finish_borrowed(
                                    decoder.scratch.inverse.kernel_ref(),
                                    &buf.pre,
                                    dst,
                                    k,
                                )?;
                                if crc != plan.crc {
                                    return None;
                                }
                                local_buf = Some(buf);
                            }
                        }
                        PlanResult::Materialized(plan) => {
                            let direct = {
                                let mut st = self.state.lock().unwrap();
                                st.plans[i] = Some(plan);
                                if !st.failed
                                    && st.need == 0
                                    && i == st.front
                                    && plan.len <= st.tail.len()
                                {
                                    let (dst, tail) =
                                        mem::take(&mut st.tail).split_at_mut(plan.len);
                                    st.tail = tail;
                                    st.front += 1;
                                    self.front_hint.store(st.front, Ordering::Release);
                                    self.moved.notify_all();
                                    Some((buf, dst))
                                } else {
                                    st.pending[i] = Some(buf);
                                    if i == st.front {
                                        if plan.len > st.tail.len() {
                                            st.need = plan.len;
                                        }
                                        self.moved.notify_all();
                                    }
                                    None
                                }
                            };
                            if let Some((buf, dst)) = direct {
                                if buf.finish(dst, k)? != plan.crc {
                                    return None;
                                }
                                local_buf = Some(buf);
                            }
                        }
                    }
                }
                Work::Finish(buf, dst, stored) => {
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }
                    if local_buf.is_none() {
                        local_buf = Some(buf);
                    } else {
                        self.state.lock().unwrap().free.push(buf);
                    }
                }
            }
        }
        Some(())
    }""",
    )
    change(
        c,
        """        let pool = Pool {
            state: Mutex::new(state),
            moved: Condvar::new(),
            window: self.decoders.len() * WINDOW_PER_WORKER,
        };""",
        """        let initial_front = state.front;
        let pool = Pool {
            state: Mutex::new(state),
            moved: Condvar::new(),
            window: self.decoders.len() * WINDOW_PER_WORKER,
            front_hint: AtomicUsize::new(initial_front),
        };""",
    )
