#![forbid(unsafe_code)]
#![allow(dead_code)]
//! Emission from nine grammar cuts (investigation `decoder-composition--grammar-cut-emission`;
//! protocol in README.md). Journal task T6.
//!
//! The Open replica (`open1.rs`, `open2.rs`, `corpora.rs`) is included unmodified from
//! `research/composition-probes/iterated-open-contraction/src/`. The corpus loader, `cases`, and
//! #2789's pooled cut and glue (`walk_pooled` and what it needs) are copied verbatim from
//! `research/synthesis/in-block-cut-glue-threaded-open/src/main.rs` (pin 04e37daf).
//!
//! Usage: grammar-cut-emission <exact|dev|confirm> <windows_dir> <cache_wikidata_bz2>

#[allow(dead_code)]
#[path = "../../iterated-open-contraction/src/corpora.rs"]
mod corpora;
#[allow(dead_code)]
#[path = "../../iterated-open-contraction/src/open1.rs"]
mod open1;
#[allow(dead_code)]
#[path = "../../iterated-open-contraction/src/open2.rs"]
mod open2;

use corpora::{build_guard_corpora, load_or_build_wikidata_bz2, sha256_hex};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item};
use mibz2::bwt::InverseBwt;
use mibz2::Kernels;
use open1::{lanes_fits, walk_perm, LanesArena, Open1Kernel};
use open2::{long_bounds, LabelledPerm, INLINE, LONG};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::sync::{Barrier, OnceLock};
use std::time::Instant;

// ---------------------------------------------------------------------------------------------
// Copied verbatim from #2789 (in-block-cut-glue-threaded-open/src/main.rs lines 33-555)
// ---------------------------------------------------------------------------------------------

/// Diagnostic phase marks (diag mode only): (thread, start_us, walked_us, copied_us, segments)
static DIAG: Mutex<Vec<(usize, f64, f64, f64, usize)>> = Mutex::new(Vec::new());
static DIAG_ON: AtomicBool = AtomicBool::new(false);
static T_CALL: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();

/// Anchors per block (frozen: README §3)
const S: usize = 256;
/// Interleaved lanes per thread
const LANES: usize = 4;
/// The anchor tag, bit 31 of an edge, as shipped
const TAG: u32 = 1 << 31;
/// Open's thin-run limit as shipped
const LIMIT: u32 = 16;
/// Rounds per block (frozen)
const ROUNDS: usize = 7;

// ---------------------------------------------------------------------------------------------
// Corpus: every block with its position, so the Huffman scan can be timed again
// ---------------------------------------------------------------------------------------------

struct Case {
    index: usize,
    bit: u64,
    level: u32,
    n: usize,
    orig_ptr: u32,
    runs: mibz2::runs::Runs,
    expected: Vec<u8>,
    open: bool,
}

fn cases(bz2: &[u8]) -> Vec<Case> {
    let k = Kernels::detect();
    let flags: Vec<bool> = corpora::extract_blocks(bz2)
        .iter()
        .map(|b| b.open_admitted)
        .collect();
    let mut shipped = mibz2::bwt::OpenCells::default();
    let mut out = Vec::new();
    let mut v = Vec::new();
    let mut pos = 0usize;
    while pos < bz2.len() {
        assert_eq!(&bz2[pos..pos + 3], b"BZh");
        let level = u32::from(bz2[pos + 3] - b'0');
        let mut bit = (pos as u64 + 4) * 8;
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(bz2, bit);
            match read_item(&mut br, level, syms)
                .map_err(|e| e.0)
                .expect("read_item")
            {
                Item::Block(b) => {
                    let mut runs = mibz2::runs::Runs::default();
                    let n = mibz2::runs::front(&b, &mut runs, k).expect("front");
                    shipped.invert_runs(&runs, n, b.orig_ptr, &mut out, k);
                    let idx = v.len();
                    v.push(Case {
                        index: idx,
                        bit,
                        level,
                        n,
                        orig_ptr: b.orig_ptr,
                        runs,
                        expected: out.clone(),
                        open: flags[idx],
                    });
                    bit = br.bit_pos();
                    syms = b.syms;
                }
                Item::End(_) => {
                    pos = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
            }
        }
    }
    assert_eq!(v.len(), flags.len());
    v
}

// ---------------------------------------------------------------------------------------------
// The threaded cut and glue
// ---------------------------------------------------------------------------------------------

/// One segment's record: the lane buffer it was staged in, where, how long, and the anchor
/// row it ended at
#[derive(Clone, Copy, Default)]
struct Seg {
    buf: u32,
    start: u32,
    len: u32,
    end: u32,
}

/// A thread's reusable staging: one buffer per lane
#[derive(Default)]
struct Stage {
    bufs: [Vec<u8>; LANES],
}

/// What one thread publishes after its walk
struct Done<'a> {
    stage: &'a Stage,
    segs: Vec<(u32, Seg)>,
}

struct Ctx<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],
    bits: u32,
    mask: u32,
    m: usize,
    n: usize,
    mark: u32,
    anchors: &'a [u32; S],
    next: AtomicUsize,
    bad: AtomicBool,
}

impl Ctx<'_> {
    /// The segment index whose anchor is `row`, if `row` is an anchor
    #[inline]
    fn seg_of(&self, row: u32) -> Option<usize> {
        let m = self.m as u64;
        let d = (u64::from(row) + m - u64::from(self.mark)) % m;
        let k = (d * S as u64).div_ceil(m) as usize;
        (k < S && self.anchors[k] == row).then_some(k)
    }

    /// Append the word of `edge` (untagged) to `buf` at `*cur`
    #[inline(always)]
    fn word(&self, edge: u32, buf: &mut Vec<u8>, cur: &mut usize) {
        let code = ((edge & !TAG) >> self.bits) as usize;
        let len = self.lens[code];
        if len != LONG {
            if *cur + INLINE > buf.len() {
                grow(buf, *cur + INLINE);
            }
            buf[*cur..*cur + INLINE].copy_from_slice(&self.inline[code]);
            *cur += usize::from(len);
        } else {
            let (s, e) = long_bounds(&self.inline[code]);
            let w = &self.spelling[s..e];
            if *cur + w.len() + INLINE > buf.len() {
                grow(buf, *cur + w.len() + INLINE);
            }
            buf[*cur..*cur + w.len()].copy_from_slice(w);
            *cur += w.len();
        }
    }

    /// Walk segments taken from the shared counter on four interleaved lanes
    fn walk(&self, t: usize, stage: &mut Stage) -> Vec<(u32, Seg)> {
        let mut segs = Vec::with_capacity(2 * S / LANES);
        let mut j = [0u32; LANES];
        let mut seg = [usize::MAX; LANES];
        let mut start = [0usize; LANES];
        let mut cur = [0usize; LANES];
        let mut steps = 0usize;
        let mut bytes = 0usize;
        let take = |i: usize,
                    j: &mut [u32; LANES],
                    seg: &mut [usize; LANES],
                    start: &mut [usize; LANES],
                    cur: &mut [usize; LANES],
                    stage: &mut Stage|
         -> bool {
            let s = self.next.fetch_add(1, Ordering::Relaxed);
            if s >= S {
                seg[i] = usize::MAX;
                return false;
            }
            seg[i] = s;
            start[i] = cur[i];
            let a = self.anchors[s];
            let e = self.edges[a as usize];
            self.word(e, &mut stage.bufs[i], &mut cur[i]);
            j[i] = e & self.mask;
            true
        };
        let mut active = 0;
        for i in 0..LANES {
            if take(i, &mut j, &mut seg, &mut start, &mut cur, stage) {
                active += 1;
                steps += 1;
            }
        }
        while active > 0 {
            if steps > self.m || bytes > self.n || self.bad.load(Ordering::Relaxed) {
                self.bad.store(true, Ordering::Relaxed);
                break;
            }
            for i in 0..LANES {
                if seg[i] == usize::MAX {
                    continue;
                }
                let e = self.edges[j[i] as usize];
                if e & TAG != 0 {
                    let len = cur[i] - start[i];
                    bytes += len;
                    segs.push((
                        seg[i] as u32,
                        Seg {
                            buf: (t * LANES + i) as u32,
                            start: start[i] as u32,
                            len: len as u32,
                            end: j[i],
                        },
                    ));
                    if take(i, &mut j, &mut seg, &mut start, &mut cur, stage) {
                        steps += 1;
                    } else {
                        active -= 1;
                    }
                    continue;
                }
                self.word(e, &mut stage.bufs[i], &mut cur[i]);
                j[i] = e & self.mask;
                steps += 1;
            }
        }
        segs
    }

    /// The induced order from the mark's segment: each segment's output offset, or `None`
    /// unless the cycle returns to the mark with exactly `n` bytes
    fn glue(&self, recs: &[Seg; S], seen: &[bool; S]) -> Option<[u32; S]> {
        let mut off = [u32::MAX; S];
        let mut total = 0usize;
        let mut s = 0usize; // the anchor at k = 0 is the mark
        for _ in 0..S {
            if !seen[s] || off[s] != u32::MAX {
                return None;
            }
            off[s] = total as u32;
            total += recs[s].len as usize;
            if recs[s].end == self.mark {
                return (total == self.n).then_some(off);
            }
            s = self.seg_of(recs[s].end)?;
        }
        None
    }
}

#[cold]
fn grow(buf: &mut Vec<u8>, need: usize) {
    let to = need.max(2 * buf.len()).max(64 * 1024);
    buf.resize(to, 0);
}

/// Copy, into `dst` (the output's bytes `lo..lo + dst.len()`), every segment's overlap
fn copy_slice(dst: &mut [u8], lo: usize, recs: &[Seg; S], off: &[u32; S], done: &[&Done]) {
    let hi = lo + dst.len();
    for s in 0..S {
        let (o, r) = (off[s] as usize, recs[s]);
        if off[s] == u32::MAX || r.len == 0 {
            continue;
        }
        let (a, b) = (o.max(lo), (o + r.len as usize).min(hi));
        if a >= b {
            continue;
        }
        let (t, i) = (r.buf as usize / LANES, r.buf as usize % LANES);
        let src = &done[t].stage.bufs[i][r.start as usize + (a - o)..r.start as usize + (b - o)];
        dst[a - lo..b - lo].copy_from_slice(src);
    }
}

/// A barrier: the standard one (`T_W`) or a spinning one (`P_W`)
trait Wait: Sync {
    fn wait_all(&self);
}

impl Wait for Barrier {
    fn wait_all(&self) {
        self.wait();
    }
}

/// A single-use spinning barrier for `w` threads
struct Spin {
    w: usize,
    arrived: AtomicUsize,
}

impl Wait for Spin {
    fn wait_all(&self) {
        self.arrived.fetch_add(1, Ordering::AcqRel);
        while self.arrived.load(Ordering::Acquire) < self.w {
            std::hint::spin_loop();
        }
    }
}

struct Shared<'c, 's> {
    ctx: &'c Ctx<'c>,
    published: &'c [OnceLock<Done<'s>>],
    barrier: &'c dyn Wait,
    glued: &'c AtomicBool,
    chunk: usize,
}

impl<'s> Shared<'_, 's> {
    /// One thread's part: walk, publish, wait, glue, copy its slice of the output
    fn run(&self, t: usize, stage: &'s mut Stage, dst: &mut [u8]) {
        let ctx = self.ctx;
        let diag = DIAG_ON.load(Ordering::Relaxed);
        let t0 = diag.then(|| T_CALL.get().unwrap().lock().unwrap().unwrap());
        let a = t0.map(us).unwrap_or(0.0);
        let segs = ctx.walk(t, stage);
        let b = t0.map(us).unwrap_or(0.0);
        let nseg = segs.len();
        let stage: &'s Stage = stage;
        let _ = self.published[t].set(Done { stage, segs });
        self.barrier.wait_all();
        if ctx.bad.load(Ordering::Relaxed) {
            self.glued.store(false, Ordering::Relaxed);
            return;
        }
        let done: Vec<&Done> = self
            .published
            .iter()
            .map(|p| p.get().expect("published"))
            .collect();
        let mut recs = [Seg::default(); S];
        let mut seen = [false; S];
        for d in &done {
            for &(s, r) in &d.segs {
                recs[s as usize] = r;
                seen[s as usize] = true;
            }
        }
        match ctx.glue(&recs, &seen) {
            Some(off) => copy_slice(dst, t * self.chunk, &recs, &off, &done),
            None => self.glued.store(false, Ordering::Relaxed),
        }
        if let Some(t0) = t0 {
            DIAG.lock().unwrap().push((t, a, b, us(t0), nseg));
        }
    }
}

/// The threaded cut and glue on `w` threads. Returns whether it took the block (otherwise
/// the reference emitter wrote `out`).
fn walk_threaded(
    perm: &mut LabelledPerm,
    n: usize,
    w: usize,
    stages: &mut [Stage],
    out: &mut Vec<u8>,
) -> bool {
    let m = perm.m as usize;
    if !lanes_fits(perm) || m < 4 * S {
        perm.emit_reference(n, out);
        return false;
    }
    let mark = perm.mark;
    let anchors: [u32; S] = std::array::from_fn(|k| {
        ((mark as u64 + (k as u64 * m as u64) / S as u64) % m as u64) as u32
    });
    for &a in &anchors {
        perm.edges[a as usize] |= TAG;
    }
    out.clear();
    out.resize(n, 0);
    let ok = {
        let ctx = Ctx {
            edges: &perm.edges[..m],
            spelling: &perm.spelling,
            inline: &perm.inline16,
            lens: &perm.lens,
            bits: perm.bits,
            mask: (1u32 << perm.bits) - 1,
            m,
            n,
            mark,
            anchors: &anchors,
            next: AtomicUsize::new(0),
            bad: AtomicBool::new(false),
        };
        let published: Vec<OnceLock<Done>> = (0..w).map(|_| OnceLock::new()).collect();
        let barrier = Barrier::new(w);
        let glued = AtomicBool::new(true);
        let chunk = n.div_ceil(w);
        let mut slices: Vec<&mut [u8]> = out.chunks_mut(chunk).collect();
        while slices.len() < w {
            slices.push(&mut []);
        }
        let sh = Shared {
            ctx: &ctx,
            published: &published,
            barrier: &barrier,
            glued: &glued,
            chunk,
        };
        let run = |t: usize, stage, dst: &mut [u8]| sh.run(t, stage, dst);
        let mut it = stages[..w].iter_mut();
        let st0 = it.next().expect("stage 0");
        let mut sl = slices.into_iter();
        let d0 = sl.next().expect("slice 0");
        if w == 1 {
            run(0, st0, d0);
        } else {
            std::thread::scope(|sc| {
                for (t, (st, d)) in it.zip(sl).enumerate() {
                    let run = &run;
                    sc.spawn(move || run(t + 1, st, d));
                }
                run(0, st0, d0);
            });
        }
        glued.load(Ordering::Relaxed)
    };
    for &a in &anchors {
        perm.edges[a as usize] &= !TAG;
    }
    if !ok {
        perm.emit_reference(n, out);
    }
    ok
}

/// Follow-up P: the same cut and glue handed to `w - 1` helpers already spinning in their
/// scope. Returns whether it took the block, and the timed part in µs: zeroing the output, then
/// from the epoch's advance to the last thread's report (spawn and join untimed).
fn walk_pooled(
    perm: &mut LabelledPerm,
    n: usize,
    w: usize,
    stages: &mut [Stage],
    out: &mut Vec<u8>,
) -> (bool, f64) {
    let m = perm.m as usize;
    assert!(w >= 2 && lanes_fits(perm) && m >= 4 * S);
    let mark = perm.mark;
    let anchors: [u32; S] = std::array::from_fn(|k| {
        ((mark as u64 + (k as u64 * m as u64) / S as u64) % m as u64) as u32
    });
    let tz = Instant::now();
    out.clear();
    out.resize(n, 0);
    let zero = us(tz);
    for &a in &anchors {
        perm.edges[a as usize] |= TAG;
    }
    let (ok, timed) = {
        let ctx = Ctx {
            edges: &perm.edges[..m],
            spelling: &perm.spelling,
            inline: &perm.inline16,
            lens: &perm.lens,
            bits: perm.bits,
            mask: (1u32 << perm.bits) - 1,
            m,
            n,
            mark,
            anchors: &anchors,
            next: AtomicUsize::new(0),
            bad: AtomicBool::new(false),
        };
        let published: Vec<OnceLock<Done>> = (0..w).map(|_| OnceLock::new()).collect();
        let barrier = Spin {
            w,
            arrived: AtomicUsize::new(0),
        };
        let glued = AtomicBool::new(true);
        let chunk = n.div_ceil(w);
        let mut slices: Vec<&mut [u8]> = out.chunks_mut(chunk).collect();
        while slices.len() < w {
            slices.push(&mut []);
        }
        let sh = Shared {
            ctx: &ctx,
            published: &published,
            barrier: &barrier,
            glued: &glued,
            chunk,
        };
        let ready = AtomicUsize::new(0);
        let epoch = AtomicUsize::new(0);
        let done = AtomicUsize::new(0);
        let mut it = stages[..w].iter_mut();
        let st0 = it.next().expect("stage 0");
        let mut sl = slices.into_iter();
        let d0 = sl.next().expect("slice 0");
        let mut timed = 0.0;
        std::thread::scope(|sc| {
            for (t, (st, d)) in it.zip(sl).enumerate() {
                let (sh, ready, epoch, done) = (&sh, &ready, &epoch, &done);
                sc.spawn(move || {
                    ready.fetch_add(1, Ordering::AcqRel);
                    while epoch.load(Ordering::Acquire) == 0 {
                        std::hint::spin_loop();
                    }
                    sh.run(t + 1, st, d);
                    done.fetch_add(1, Ordering::AcqRel);
                });
            }
            while ready.load(Ordering::Acquire) < w - 1 {
                std::hint::spin_loop();
            }
            let t0 = Instant::now();
            epoch.store(1, Ordering::Release);
            sh.run(0, st0, d0);
            while done.load(Ordering::Acquire) < w - 1 {
                std::hint::spin_loop();
            }
            timed = us(t0);
        });
        (glued.load(Ordering::Relaxed), timed)
    };
    for &a in &anchors {
        perm.edges[a as usize] &= !TAG;
    }
    if !ok {
        perm.emit_reference(n, out);
    }
    (ok, zero + timed)
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let k = v.len();
    if k % 2 == 1 {
        v[k / 2]
    } else {
        (v[k / 2 - 1] + v[k / 2]) / 2.0
    }
}

fn us(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e6
}

include!("main_t6.rs");
