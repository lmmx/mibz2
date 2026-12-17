#!/usr/bin/env python3
"""Stage an instrumented copy of the #3612 Qbase port for the wall-budget census.

usage: stage.py PIN DEST

Exports PIN (the #3612 head) into DEST with `git archive`, then applies exact textual
edits to src/placed/contiguous.rs and src/placed/contiguous/budget.rs and adds
examples/qwb.rs. Each edit must match exactly once, so a moved pin refuses rather than
silently measuring something else. Production source in this repository is never touched.

The instrument records, per worker thread: every `take()` call (wait), every plan job
(with marks after the Huffman read, after the MTF/runs front and after inversion or the
deferred-tour program, plus the route taken), every finish job, and the thread's on-CPU
and run-queue time from /proc/thread-self/schedstat. It also stamps the serial phases of
`attempt_budget`: candidate scan, setup and budget, destination allocation, the epoch's
scope join, the chain validation, and truncation.
"""
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent


def sub(text: str, old: str, new: str, what: str) -> str:
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage: {what}: expected one match, found {n}")
    return text.replace(old, new)


QWB_MOD = r'''
/// Research instrument (qbase-wall-budget); staged copies only, never production.
pub mod qwb {
    use std::cell::RefCell;
    use std::sync::Mutex;
    use std::time::Instant;

    #[derive(Clone, Copy, Debug)]
    pub struct Ev {
        /// 0 wait (one `take` call), 1 plan, 2 finish
        pub kind: u8,
        /// 0 none, 1 deferred-tour program, 2 runs (other), 3 MTF column
        pub route: u8,
        pub block: u32,
        pub len: u64,
        pub t0: Instant,
        pub t1: Instant,
        /// plan only: after the Huffman read, after the front, after inversion/program,
        /// after Open's capped construction, after the exact edited length,
        /// after Open's first pass, after the strip image order, after induction,
        /// inside induction: after the two orders' nodes, after elimination, after bottoms
        pub m: [Option<Instant>; 11],
        /// finish only: ns inside the CRC folds
        pub crc: u64,
    }

    pub struct Thread {
        pub worker: usize,
        pub evs: Vec<Ev>,
        /// /proc/thread-self/schedstat at the worker's start and end: ns on CPU, ns waiting
        pub sched0: (u64, u64),
        pub sched1: (u64, u64),
    }

    thread_local! {
        pub static LOCAL: RefCell<Vec<Ev>> = const { RefCell::new(Vec::new()) };
        pub static MARKS: RefCell<([Option<Instant>; 11], u8)> = const { RefCell::new(([None; 11], 0)) };
    }
    thread_local! {
        pub static CRC_NS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    pub fn crc_take() -> u64 {
        CRC_NS.with(|c| c.replace(0))
    }
    pub fn crc_add(t0: Instant) {
        let d = t0.elapsed().as_nanos() as u64;
        CRC_NS.with(|c| c.set(c.get() + d));
    }
    pub static ALL: Mutex<Vec<Thread>> = Mutex::new(Vec::new());
    pub static PHASES: Mutex<Vec<(&'static str, Instant)>> = Mutex::new(Vec::new());

    pub fn phase(name: &'static str) {
        PHASES.lock().unwrap().push((name, Instant::now()));
    }
    pub fn mark(i: usize) {
        MARKS.with(|m| m.borrow_mut().0[i] = Some(Instant::now()));
    }
    pub fn route(r: u8) {
        MARKS.with(|m| m.borrow_mut().1 = r);
    }
    pub fn take_marks() -> ([Option<Instant>; 11], u8) {
        MARKS.with(|m| std::mem::replace(&mut *m.borrow_mut(), ([None; 11], 0)))
    }
    pub fn push(ev: Ev) {
        LOCAL.with(|l| l.borrow_mut().push(ev));
    }
    pub fn sched() -> (u64, u64) {
        let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
        let mut it = s.split_whitespace().map(|x| x.parse::<u64>().unwrap_or(0));
        (it.next().unwrap_or(0), it.next().unwrap_or(0))
    }
    pub fn flush(worker: usize, sched0: (u64, u64)) {
        let evs = LOCAL.with(|l| std::mem::take(&mut *l.borrow_mut()));
        let sched1 = sched();
        ALL.lock().unwrap().push(Thread { worker, evs, sched0, sched1 });
    }
    pub fn reset() {
        ALL.lock().unwrap().clear();
        PHASES.lock().unwrap().clear();
    }
}
'''


def stage_contiguous(t: str) -> str:
    t = sub(t, "#[derive(Default)]\nstruct Buffer {", QWB_MOD + "\n#[derive(Default)]\nstruct Buffer {", "qwb module")
    # Plan marks: after the Huffman read.
    t = sub(t, """        if br.overran() {
            return None;
        }
        let s = &mut self.scratch;""", """        if br.overran() {
            return None;
        }
        qwb::mark(0);
        let s = &mut self.scratch;""", "mark huff")
    # Runs route: after the front.
    t = sub(t, """            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }""", """            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            qwb::mark(1);
            qwb::route(2);
            if ptr as usize >= n {
                return None;
            }""", "mark runs front")
    t = sub(t, """                {
                    self.syms = b.syms;
                    return Some(Plan {""", """                {
                    qwb::mark(2);
                    qwb::route(1);
                    self.syms = b.syms;
                    return Some(Plan {""", "mark program")
    # Column route: after MTF.
    t = sub(t, """            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;
            if ptr as usize >= n {
                return None;
            }""", """            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;
            qwb::mark(1);
            qwb::route(3);
            if ptr as usize >= n {
                return None;
            }""", "mark mtf")
    # Non-program routes: inversion end is the plan end (RLE1 plan included in it).
    # Worker loop: time every take and job.
    t = sub(t, """        while let Some(job) = self.take() {
            match job {
                Work::Plan(i, mut buf) => {
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    let mut st = self.state.lock().unwrap();""", """        loop {
            let w0 = std::time::Instant::now();
            let job = self.take();
            let w1 = std::time::Instant::now();
            qwb::push(qwb::Ev { kind: 0, route: 0, block: u32::MAX, len: 0, t0: w0, t1: w1, m: [None; 11], crc: 0 });
            let Some(job) = job else { break };
            match job {
                Work::Plan(i, mut buf) => {
                    let p0 = std::time::Instant::now();
                    let _ = qwb::take_marks();
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    let p1 = std::time::Instant::now();
                    let (m, route) = qwb::take_marks();
                    qwb::push(qwb::Ev { kind: 1, route, block: i as u32, len: plan.len as u64, t0: p0, t1: p1, m, crc: 0 });
                    let mut st = self.state.lock().unwrap();""", "worker loop plan")
    t = sub(t, """                Work::Finish(buf, dst, stored) => {
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }""", """                Work::Finish(buf, dst, stored) => {
                    let _ = qwb::crc_take();
                    let f0 = std::time::Instant::now();
                    let n = dst.len() as u64;
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }
                    let f1 = std::time::Instant::now();
                    qwb::push(qwb::Ev { kind: 2, route: 0, block: u32::MAX, len: n, t0: f0, t1: f1, m: [None; 11], crc: qwb::crc_take() });""", "worker loop finish")
    # Per-worker flush around the run closure.
    t = sub(t, """        let run = |decoder: &mut Decoder| {""", """        let run = |decoder: &mut Decoder, worker: usize| {
            let sched0 = qwb::sched();""", "run closure head")
    t = sub(t, """            ) {
                pool.cancel();
            }
        };""", """            ) {
                pool.cancel();
            }
            qwb::flush(worker, sched0);
        };""", "run closure tail")
    t = sub(t, """            for decoder in others {
                if std::thread::Builder::new()
                    .spawn_scoped(scope, || run(decoder))""", """            for (w, decoder) in others.iter_mut().enumerate() {
                if std::thread::Builder::new()
                    .spawn_scoped(scope, {
                        let run = &run;
                        move || run(decoder, w + 1)
                    })""", "spawn loop")
    t = sub(t, """            run(primary);
        });
        let st = pool.state.into_inner().ok()?;""", """            run(primary, 0);
        });
        qwb::phase("joined");
        let st = pool.state.into_inner().ok()?;""", "join phase")
    t = sub(t, """        if st.need == 0 && (st.front != self.bits.len() || !valid(self.data, self.bits, &st.plans))
        {
            return None;
        }
        Some(st)""", """        if st.need == 0 && (st.front != self.bits.len() || !valid(self.data, self.bits, &st.plans))
        {
            return None;
        }
        qwb::phase("valid");
        Some(st)""", "valid phase")
    return t


def stage_budget(t: str) -> str:
    t = sub(t, """    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > limit {
        return None;
    }
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    decode.decoders.resize_with(shape.workers, Decoder::default);""", """    let workers = workers.clamp(1, MAX_WORKERS);
    qwb::phase("start");
    let bits = candidates(data, workers)?;
    qwb::phase("candidates");
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > limit {
        return None;
    }
    qwb::phase("setup");
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    decode.decoders.resize_with(shape.workers, Decoder::default);
    qwb::phase("alloc");
    if std::env::var_os("QWB_PREFAULT").is_some() {
        for i in (0..dst.len()).step_by(4096) {
            dst[i] = 0;
        }
    }
    qwb::phase("prefault");""", "budget phases")
    t = sub(t, """    dst.truncate(len);
    dst.shrink_to_fit();
    Some((dst, shape.workers))
}""", """    dst.truncate(len);
    dst.shrink_to_fit();
    qwb::phase("truncated");
    Some((dst, shape.workers))
}

/// Research entry (qbase-wall-budget staged copies only).
pub fn qwb_attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
    attempt_budget(data, workers, MAX_OUTPUT)
}""", "budget tail")
    return t


def main() -> None:
    pin, dest = sys.argv[1], pathlib.Path(sys.argv[2])
    if dest.exists():
        sys.exit(f"stage: {dest} exists")
    dest.mkdir(parents=True)
    root = subprocess.check_output(["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True).strip()
    archive = subprocess.run(["git", "-C", root, "archive", pin], check=True, capture_output=True).stdout
    subprocess.run(["tar", "-x", "-C", str(dest)], input=archive, check=True)
    c = dest / "src/placed/contiguous.rs"
    c.write_text(stage_contiguous(c.read_text()))
    b = dest / "src/placed/contiguous/budget.rs"
    b.write_text(stage_budget(b.read_text()))
    # The budget module is pub(crate); expose the research entry through a pub re-export.
    p = dest / "src/placed/contiguous.rs"
    p.write_text(sub(p.read_text(), "pub(crate) mod budget;", "pub mod budget;", "budget visibility"))
    o = dest / "src/open.rs"
    o.write_text(sub(o.read_text(), """        let (stats, root, bits) = built?;
        plan.capture(""", """        let (stats, root, bits) = built?;
        crate::placed::contiguous::qwb::mark(3);
        plan.capture(""", "open build mark"))
    ot = o.read_text()
    ot = sub(ot, """        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }
        #[cfg(feature = "trace")]
        crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);
        #[cfg(feature = "out-scratch-flat")]
        let queues = &mut out[..];""", """        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }
        crate::placed::contiguous::qwb::mark(5);
        #[cfg(feature = "trace")]
        crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);
        #[cfg(feature = "out-scratch-flat")]
        let queues = &mut out[..];""", "pass1 mark")
    ot = sub(ot, """        let mut cursors = if INDUCE {
            #[cfg(feature = "a6b-endpoint-redesign")]""", """        crate::placed::contiguous::qwb::mark(6);
        let mut cursors = if INDUCE {
            #[cfg(feature = "a6b-endpoint-redesign")]""", "strips mark")
    ot = sub(ot, """        stats.bands = self.bands.len();
        // the image order and the arena are dead from here""", """        crate::placed::contiguous::qwb::mark(7);
        stats.bands = self.bands.len();
        // the image order and the arena are dead from here""", "induced mark")
    o.write_text(ot)
    x = dest / "src/open/endpoint/out_scratch_flat.rs"
    whole = x.read_text()
    cut = whole.index("    fn induced_out_scratch_flat_with<L: Links>(")
    head, xt = whole[:cut], whole[cut:]
    xt = sub(xt, """        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;""", """        crate::placed::contiguous::qwb::mark(8);
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;""", "nodes mark")
    xt = sub(xt, """        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);""", """        stats.steps = steps;
        crate::placed::contiguous::qwb::mark(9);
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        crate::placed::contiguous::qwb::mark(10);""", "eliminate marks")
    x.write_text(head + xt)
    g = dest / "src/open/out_tail_tour/program.rs"
    gt = g.read_text()
    gt = sub(gt, """        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }""", """        crate::placed::contiguous::qwb::mark(4);
        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }""", "edited length mark")
    gt = sub(gt, """                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);""", """                if d - at >= TILE {
                    let c0 = std::time::Instant::now();
                    sum = crc::update_with(sum, &dst[at..d], k);
                    crate::placed::contiguous::qwb::crc_add(c0);""", "crc tile timing")
    gt = sub(gt, """        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)""", """        let c0 = std::time::Instant::now();
        sum = crc::update_with(sum, &dst[at..d], k);
        crate::placed::contiguous::qwb::crc_add(c0);
        (d == self.len).then_some(!sum)""", "crc tail timing")
    g.write_text(gt)
    (dest / "examples/qwb.rs").write_text((HERE / "qwb.rs").read_text())
    print(f"staged {pin} into {dest}")


if __name__ == "__main__":
    main()
