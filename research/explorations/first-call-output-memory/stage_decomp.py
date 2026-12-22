#!/usr/bin/env python3
"""Stage pinned commit 4d84d9448edd36b86dda62a448cad677af9017c6 for matched direct-route decomposition.
Never modifies repository src/. Every replacement must match exactly once.
"""
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INPUTS = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]


def once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage_decomp: {path}: expected 1 match, found {n}: {old[:100]!r}")
    path.write_text(text.replace(old, new, 1))


def patch_lib(src: Path) -> None:
    lib = src / "lib.rs"
    once(lib, "pub mod bits;\n", "#[doc(hidden)]\npub mod decomp_stats;\npub mod bits;\n")
    once(
        lib,
        "pub(crate) fn decode_parallel_shaped(",
        "#[doc(hidden)]\npub fn decode_parallel_fallback(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {\n"
        "    decode_parallel_shaped(data, threads, whole::Shape::for_input(data.len()))\n}\n\n"
        "pub(crate) fn decode_parallel_shaped(",
    )


def patch_program(src: Path) -> None:
    prog = src / "open" / "out_tail_tour" / "program.rs"
    old_loop = """        for &(first, last, count) in &self.segments {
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
        (d == self.len).then_some(!sum)"""

    new_loop = """        let timing = crate::decomp_stats::active();
        let mut spell_ns = 0u64;
        let mut crc_ns = 0u64;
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
                let ts = if timing { Some(std::time::Instant::now()) } else { None };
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
                if let Some(t0) = ts {
                    spell_ns += t0.elapsed().as_nanos() as u64;
                }
                if d - at >= TILE {
                    let tc = if timing { Some(std::time::Instant::now()) } else { None };
                    sum = crc::update_with(sum, &dst[at..d], k);
                    if let Some(t0) = tc {
                        crc_ns += t0.elapsed().as_nanos() as u64;
                    }
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        let tc = if timing { Some(std::time::Instant::now()) } else { None };
        sum = crc::update_with(sum, &dst[at..d], k);
        if let Some(t0) = tc {
            crc_ns += t0.elapsed().as_nanos() as u64;
        }
        if timing {
            use std::sync::atomic::Ordering::Relaxed;
            crate::decomp_stats::NS_PROG_SPELL.fetch_add(spell_ns, Relaxed);
            crate::decomp_stats::NS_PROG_CRC.fetch_add(crc_ns, Relaxed);
        }
        (d == self.len).then_some(!sum)"""
    once(prog, old_loop, new_loop)


def patch_contiguous(src: Path) -> None:
    c = src / "placed" / "contiguous.rs"
    once(c, "pub(crate) const MAX_OUTPUT: usize = 1 << 30;", "pub const MAX_OUTPUT: usize = 1 << 30;")
    once(c, "pub(crate) mod budget;", "pub mod budget;")

    # Add planned_by to Buffer for cross-worker handoff tracking
    once(
        c,
        """#[derive(Default)]
struct Buffer {
    #[cfg(feature = "out-scratch-flat")]
    program: Option<Box<crate::open::Program>>,
    pre: Vec<u8>,
    runs: Vec<Run>,
    settled_crc: Option<u32>,
}""",
        """#[derive(Default)]
struct Buffer {
    #[cfg(feature = "out-scratch-flat")]
    program: Option<Box<crate::open::Program>>,
    pre: Vec<u8>,
    runs: Vec<Run>,
    settled_crc: Option<u32>,
    planned_by: usize,
}""",
    )

    # Add sink Vec to Decoder for D2_scratch_sink
    once(
        c,
        """#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
}""",
        """#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
    sink: Vec<u8>,
}""",
    )

    # Instrument Buffer::finish
    old_finish = """impl Buffer {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = &self.program {
            if prog.len != 0 {
                return prog.finish(&self.pre, dst, k);
            }
        }
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            let sum = !crc::update_with(!0, &self.pre, k);
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }"""

    new_finish = """impl Buffer {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        let timing = crate::decomp_stats::active();
        let tf = if timing { Some(std::time::Instant::now()) } else { None };
        let res = self.finish_inner(dst, k, timing);
        if let Some(t0) = tf {
            crate::decomp_stats::NS_FINISH_TOTAL.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        }
        res
    }

    fn finish_inner(&self, dst: &mut [u8], k: Kernels, timing: bool) -> Option<u32> {
        use std::sync::atomic::Ordering::Relaxed;
        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            let t0 = if timing { Some(std::time::Instant::now()) } else { None };
            dst.copy_from_slice(&self.pre);
            if let Some(t0) = t0 {
                crate::decomp_stats::NS_FINISH_SETTLED_COPY.fetch_add(t0.elapsed().as_nanos() as u64, Relaxed);
                crate::decomp_stats::N_SETTLED_COPY.fetch_add(1, Relaxed);
                crate::decomp_stats::BYTES_SETTLED_COPY.fetch_add(dst.len() as u64, Relaxed);
            }
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = &self.program {
            if prog.len != 0 {
                let t0 = if timing { Some(std::time::Instant::now()) } else { None };
                let r = prog.finish(&self.pre, dst, k);
                if let Some(t0) = t0 {
                    crate::decomp_stats::NS_FINISH_PROGRAM.fetch_add(t0.elapsed().as_nanos() as u64, Relaxed);
                    crate::decomp_stats::N_PROGRAM.fetch_add(1, Relaxed);
                    crate::decomp_stats::BYTES_PROGRAM.fetch_add(dst.len() as u64, Relaxed);
                }
                return r;
            }
        }
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            let t0 = if timing { Some(std::time::Instant::now()) } else { None };
            let sum = !crc::update_with(!0, &self.pre, k);
            dst.copy_from_slice(&self.pre);
            if let Some(t0) = t0 {
                crate::decomp_stats::NS_FINISH_LITERAL_COPY.fetch_add(t0.elapsed().as_nanos() as u64, Relaxed);
                crate::decomp_stats::N_LITERAL_COPY.fetch_add(1, Relaxed);
                crate::decomp_stats::BYTES_LITERAL_COPY.fetch_add(dst.len() as u64, Relaxed);
            }
            return Some(sum);
        }
        let tr = if timing { Some(std::time::Instant::now()) } else { None };
        let out = self.finish_rle_plan(dst, k);
        if let Some(t0) = tr {
            crate::decomp_stats::NS_FINISH_RLE_PLAN.fetch_add(t0.elapsed().as_nanos() as u64, Relaxed);
            crate::decomp_stats::N_RLE_PLAN.fetch_add(1, Relaxed);
            crate::decomp_stats::BYTES_RLE_PLAN.fetch_add(dst.len() as u64, Relaxed);
        }
        out
    }

    fn finish_rle_plan(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {"""
    once(c, old_finish, new_finish)

    # Support sink_mode in Work/State/Pool
    once(
        c,
        """enum Work<'a> {
    Plan(usize, Buffer),
    Finish(Buffer, &'a mut [u8], u32),
}""",
        """enum Work<'a> {
    Plan(usize, Buffer),
    Finish(Buffer, &'a mut [u8], usize, u32),
}""",
    )

    once(
        c,
        """struct State<'a> {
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
}""",
        """struct State<'a> {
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
    /// Sink mode (D2_scratch_sink): no contiguous tail; track total length here.
    sink_mode: bool,
    sink_len: usize,
    sink_cap: usize,
}""",
    )

    old_take = """            if st.pending[i].is_some() {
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
            st = self.moved.wait(st).unwrap();"""

    new_take = """            if st.pending[i].is_some() {
                let plan = st.plans[i].expect("buffer accompanies its plan");
                if st.sink_mode {
                    if plan.len > st.sink_cap.saturating_sub(st.sink_len) {
                        st.need = plan.len;
                        self.moved.notify_all();
                        return None;
                    }
                    let buf = st.pending[i].take().unwrap();
                    st.sink_len += plan.len;
                    st.front += 1;
                    self.moved.notify_all();
                    return Some(Work::Finish(buf, &mut [], plan.len, plan.crc));
                }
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
                return Some(Work::Finish(buf, dst, plan.len, plan.crc));
            }
            if st.next < st.pending.len() && st.next - i < self.window {
                let n = st.next;
                st.next += 1;
                return Some(Work::Plan(n, st.free.pop().unwrap_or_default()));
            }
            let tw = if crate::decomp_stats::active() { Some(std::time::Instant::now()) } else { None };
            st = self.moved.wait(st).unwrap();
            if let Some(t0) = tw {
                crate::decomp_stats::NS_POOL_WAIT.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            }"""
    once(c, old_take, new_take)

    old_worker = """    fn worker(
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
    }"""

    new_worker = """    fn worker(
        &self,
        data: &[u8],
        bits: &[u64],
        levels: &[u32],
        k: Kernels,
        decoder: &mut Decoder,
        worker_id: usize,
    ) -> Option<()> {
        let timing = crate::decomp_stats::active();
        let sink_mode = crate::decomp_stats::mode() == 2;
        while let Some(job) = self.take() {
            match job {
                Work::Plan(i, mut buf) => {
                    let tp = if timing { Some(std::time::Instant::now()) } else { None };
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    buf.planned_by = worker_id;
                    if let Some(t0) = tp {
                        crate::decomp_stats::NS_PLAN.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                        crate::decomp_stats::BLOCKS_TOTAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                    let mut st = self.state.lock().unwrap();
                    st.plans[i] = Some(plan);
                    st.pending[i] = Some(buf);
                    if i == st.front {
                        self.moved.notify_all();
                    }
                }
                Work::Finish(buf, dst, len, stored) => {
                    if timing {
                        use std::sync::atomic::Ordering::Relaxed;
                        if buf.planned_by == worker_id {
                            crate::decomp_stats::SAME_WORKER_FINISHES.fetch_add(1, Relaxed);
                        } else {
                            crate::decomp_stats::CROSS_WORKER_HANDOFFS.fetch_add(1, Relaxed);
                        }
                    }
                    let sum = if sink_mode {
                        if decoder.sink.len() < len {
                            decoder.sink.resize(len, 0);
                            crate::decomp_stats::SINK_MAX_LEN.fetch_max(decoder.sink.len() as u64, std::sync::atomic::Ordering::Relaxed);
                        }
                        buf.finish(&mut decoder.sink[..len], k)?
                    } else {
                        buf.finish(dst, k)?
                    };
                    if sum != stored {
                        return None;
                    }
                    self.state.lock().unwrap().free.push(buf);
                }
            }
        }
        Some(())
    }"""
    once(c, old_worker, new_worker)

    # Update fresh / rebind / epoch worker_id
    once(
        c,
        """            failed: false,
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
}""",
        """            failed: false,
            need: 0,
            sink_mode: false,
            sink_len: 0,
            sink_cap: 0,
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
            sink_mode: self.sink_mode,
            sink_len: self.sink_len,
            sink_cap: self.sink_cap,
        }
    }
}""",
    )

    once(
        c,
        """        let run = |decoder: &mut Decoder| {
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
        });""",
        """        let run = |decoder: &mut Decoder, wid: usize| {
            // Wake every waiter even when a speculative parse panics. No
            // reference to the destination survives the enclosing scope.
            if !matches!(
                catch_unwind(AssertUnwindSafe(|| {
                    pool.worker(self.data, self.bits, &self.levels, self.k, decoder, wid)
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
                    .spawn_scoped(scope, move || run(decoder, wid))
                    .is_err()
                {
                    pool.cancel();
                    return;
                }
            }
            run(primary, 0);
        });""",
    )

    once(
        c,
        """        if st.need == 0 && (st.front != self.bits.len() || !valid(self.data, self.bits, &st.plans))
        {
            return None;
        }""",
        """        let tv = if crate::decomp_stats::active() { Some(std::time::Instant::now()) } else { None };
        let invalid = st.need == 0 && (st.front != self.bits.len() || !valid(self.data, self.bits, &st.plans));
        if let Some(t0) = tv {
            crate::decomp_stats::NS_VALID.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        }
        if invalid {
            return None;
        }""",
    )

    # Append probe helpers to budget.rs
    budget = src / "placed" / "contiguous" / "budget.rs"
    helper = """

/// Pre-compute capacity for D1_prefault_cold (outside timed region).
#[doc(hidden)]
pub fn probe_capacity(data: &[u8], workers: usize) -> Option<usize> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let dec = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &dec.levels, workers)?;
    Some(shape.capacity)
}

/// Matched multi-arm entry for decomp_probe.
/// mode:
/// - 0 (D0_fresh) / 3 (D3_timed_fresh): fresh try_zeroed allocation
/// - 1 (D1_prefault_cold) / 4 (D3_timed_prefault): reuse `prealloc` (already faulted & touched before call)
/// - 2 (D2_scratch_sink): no contiguous destination; per-worker recycled sink
/// - 5 (D4_reuse): reuse `prealloc` without shrink_to_fit (caller retains capacity)
#[doc(hidden)]
pub fn probe_attempt(
    data: &[u8],
    workers: usize,
    limit: usize,
    mode: u8,
    prealloc: Option<&mut Vec<u8>>,
) -> Option<(Option<Vec<u8>>, usize, usize)> {
    use std::sync::atomic::Ordering::Relaxed;
    let timing = mode == 3 || mode == 4;
    crate::decomp_stats::MODE.store(mode, Relaxed);
    crate::decomp_stats::STATS_ON.store(timing, Relaxed);
    if timing {
        crate::decomp_stats::reset();
    }
    let workers = workers.clamp(1, MAX_WORKERS);
    let t0 = if timing { Some(std::time::Instant::now()) } else { None };
    let bits = candidates(data, workers)?;
    if let Some(t) = t0 {
        crate::decomp_stats::NS_CANDIDATES.store(t.elapsed().as_nanos() as u64, Relaxed);
    }
    let t1 = if timing { Some(std::time::Instant::now()) } else { None };
    let mut decode = Decode::new(data, &bits, 1)?;
    if let Some(t) = t1 {
        crate::decomp_stats::NS_DECODE_NEW.store(t.elapsed().as_nanos() as u64, Relaxed);
    }
    let t2 = if timing { Some(std::time::Instant::now()) } else { None };
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if let Some(t) = t2 {
        crate::decomp_stats::NS_BUDGET.store(t.elapsed().as_nanos() as u64, Relaxed);
    }
    if shape.capacity > limit {
        crate::decomp_stats::STATS_ON.store(false, Relaxed);
        return None;
    }
    if timing {
        crate::decomp_stats::SHAPE_CAPACITY.store(shape.capacity as u64, Relaxed);
        crate::decomp_stats::WORKERS_USED.store(shape.workers as u64, Relaxed);
    }
    if mode == 2 {
        // D2_scratch_sink
        let tr = if timing { Some(std::time::Instant::now()) } else { None };
        decode.decoders.resize_with(shape.workers, Decoder::default);
        if let Some(t) = tr {
            crate::decomp_stats::NS_RESIZE_DECODERS.store(t.elapsed().as_nanos() as u64, Relaxed);
        }
        let mut st0 = State::fresh(bits.len());
        st0.sink_mode = true;
        st0.sink_cap = shape.capacity;
        let te = if timing { Some(std::time::Instant::now()) } else { None };
        let state = decode.epoch(st0)?;
        if let Some(t) = te {
            crate::decomp_stats::NS_EPOCH_WALL.store(t.elapsed().as_nanos() as u64, Relaxed);
        }
        if state.need != 0 {
            crate::decomp_stats::STATS_ON.store(false, Relaxed);
            return None;
        }
        let len = state.sink_len;
        if timing {
            crate::decomp_stats::OUT_LEN.store(len as u64, Relaxed);
        }
        crate::decomp_stats::STATS_ON.store(false, Relaxed);
        return Some((None, len, shape.workers));
    }

    if mode == 5 {
        // D4_reuse: borrow caller's Vec, resize only if short, never shrink
        let dst = prealloc?;
        if dst.len() < shape.capacity {
            dst.try_reserve_exact(shape.capacity - dst.len()).ok()?;
            dst.resize(shape.capacity, 0);
        }
        decode.decoders.resize_with(shape.workers, Decoder::default);
        let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst[..shape.capacity]))?;
        if state.need != 0 {
            crate::decomp_stats::STATS_ON.store(false, Relaxed);
            return None;
        }
        let len = shape.capacity - state.tail.len();
        drop(state);
        crate::decomp_stats::STATS_ON.store(false, Relaxed);
        return Some((None, len, shape.workers));
    }

    let mut dst = if mode == 1 || mode == 4 {
        let mut v = mem::take(prealloc?);
        if v.len() < shape.capacity {
            crate::decomp_stats::STATS_ON.store(false, Relaxed);
            return None;
        }
        v.truncate(shape.capacity);
        v
    } else {
        let tz = if timing { Some(std::time::Instant::now()) } else { None };
        let v = crate::demand_zero::try_zeroed(shape.capacity)?;
        if let Some(t) = tz {
            crate::decomp_stats::NS_TRY_ZEROED.store(t.elapsed().as_nanos() as u64, Relaxed);
        }
        v
    };
    let tr = if timing { Some(std::time::Instant::now()) } else { None };
    decode.decoders.resize_with(shape.workers, Decoder::default);
    if let Some(t) = tr {
        crate::decomp_stats::NS_RESIZE_DECODERS.store(t.elapsed().as_nanos() as u64, Relaxed);
    }
    let te = if timing { Some(std::time::Instant::now()) } else { None };
    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst[..shape.capacity]))?;
    if let Some(t) = te {
        crate::decomp_stats::NS_EPOCH_WALL.store(t.elapsed().as_nanos() as u64, Relaxed);
    }
    if state.need != 0 {
        crate::decomp_stats::STATS_ON.store(false, Relaxed);
        return None;
    }
    let len = shape.capacity - state.tail.len();
    drop(state);
    dst.truncate(len);
    let ts = if timing { Some(std::time::Instant::now()) } else { None };
    dst.shrink_to_fit();
    if let Some(t) = ts {
        crate::decomp_stats::NS_SHRINK.store(t.elapsed().as_nanos() as u64, Relaxed);
    }
    if timing {
        crate::decomp_stats::OUT_LEN.store(len as u64, Relaxed);
    }
    crate::decomp_stats::STATS_ON.store(false, Relaxed);
    Some((Some(dst), len, shape.workers))
}
"""
    budget.write_text(budget.read_text() + helper)


def main() -> None:
    dest, pin = Path(sys.argv[1]), sys.argv[2]
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    root = subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    tar = subprocess.check_output(["git", "archive", pin, *INPUTS], cwd=root)
    subprocess.run(["tar", "-x", "-C", str(dest)], input=tar, check=True)
    src = dest / "src"
    shutil.copy(HERE / "decomp_stats.rs", src / "decomp_stats.rs")
    patch_lib(src)
    patch_program(src)
    patch_contiguous(src)
    shutil.copy(HERE / "decomp_probe.rs", dest / "examples" / "decomp_probe.rs")
    print(f"staged {pin} into {dest}")


if __name__ == "__main__":
    main()
