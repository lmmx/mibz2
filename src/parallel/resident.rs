//! Worker-resident decode (research, feature `worker-resident`; claim worker-resident-decode,
//! design: research/explorations/worker-resident-decode/DESIGN.md).
//!
//! The `StreamDecoder`'s scanner and window, with no reader thread: a worker that publishes a
//! block then tries to become the window's one *drainer*, which takes the blocks in order from
//! `taken`, hands each to the caller's [`Consumer`] (one at a time, in file order, never past
//! a failed block) and gives its buffer back to the worker that decoded it. Each worker decodes
//! into its own `W` reused arenas, so after warm-up no block's output lands in fresh memory;
//! a worker whose arenas are all out drains if it can and otherwise waits for one back.
//!
//! Deadlock freedom: the worker holding block `taken`'s job never waits for an arena, because
//! all its outstanding arenas hold places below `taken`, which the drainer has already given
//! back; every waiter re-checks after each advance of `taken` and each return. The calling
//! thread waits for the end and drains too when woken (a scanner error, or a block no worker
//! is left to drain), so a block inserted by the scanner alone is never stranded.

use super::*;

/// The caller's per-block consumer: called once per block, in file order, with the block's
/// index (counted from the input's first block) and its decoded bytes, on whichever thread
/// drains it (usually the worker that decoded it). Its state carries across block boundaries.
pub trait Consumer: Send + 'static {
    fn block(&mut self, index: u64, bytes: &[u8]);
}

impl<F: FnMut(u64, &[u8]) + Send + 'static> Consumer for F {
    fn block(&mut self, index: u64, bytes: &[u8]) {
        self(index, bytes)
    }
}

/// What a resident decode did: blocks drained by the worker that decoded them (in its
/// cache), by another worker, and by the calling thread; times a worker waited for an arena;
/// arenas allocated (each worker's warm-up, never freed while the decoder lives)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub by_owner: u64,
    pub by_other: u64,
    pub by_caller: u64,
    pub arena_waits: u64,
    pub arenas: u64,
    /// blocks left by a drainer for their idle owner (owner-first)
    pub handoffs: u64,
}

/// The arena policy and the consumer, fixed for the decoder's life
pub(crate) struct ResCfg {
    consumer: Mutex<Box<dyn Consumer>>,
    /// arenas a worker may have out at once (0: the shared pool's buffers, as shipped: the
    /// arena-off ablation)
    w: usize,
    /// leave a ready block for its idle owner (iteration 2; opt-in ablation
    /// `MIBZ2_RESIDENT_OWNER_FIRST`, slower on the VM)
    owner_first: bool,
    next_id: AtomicUsize,
    arena_cv: Condvar,
}

impl ResCfg {
    pub(crate) fn wake_arena_waiters(&self) {
        self.arena_cv.notify_all();
    }
}

/// The drain's state, under the decoder's state lock
#[derive(Default)]
pub(crate) struct ResState {
    draining: bool,
    /// each worker's returned arenas, and how many it has out
    stash: Vec<Vec<Vec<u8>>>,
    out: Vec<usize>,
    /// the worker that decoded each place not yet drained, and whether its buffer is an arena
    owner: BTreeMap<u64, (usize, bool)>,
    /// the first failure in file order (the decode's error)
    failed: Option<Error>,
    waiting: usize,
    /// workers now waiting for an arena (idle): the drainer hands such a worker's next
    /// block to it, to consume in its own cache (the owner-first policy)
    idle: Vec<bool>,
    stats: Stats,
}

const CALLER: usize = usize::MAX;

impl StreamDecoder {
    /// A resident decoder: `threads` workers with kernel `I`, `slots` blocks in the window,
    /// `w` arenas a worker (0: the shared pool's buffers), feeding `consumer`
    fn resident_with<I: super::super::bwt::InverseBwt + 'static>(
        threads: usize,
        slots: usize,
        k: Kernels,
        w: usize,
        consumer: Box<dyn Consumer>,
    ) -> StreamDecoder {
        let threads = threads.max(1);
        let slots = slots.max(threads) as u64;
        let mut sh = Shared::new(slots, None);
        sh.resident = Some(ResCfg {
            consumer: Mutex::new(consumer),
            w,
            owner_first: std::env::var_os("MIBZ2_RESIDENT_OWNER_FIRST").is_some(),
            next_id: AtomicUsize::new(0),
            arena_cv: Condvar::new(),
        });
        {
            let mut st = sh.lock();
            st.res.stash = (0..threads).map(|_| Vec::new()).collect();
            st.res.out = vec![0; threads];
            st.res.idle = vec![false; threads];
        }
        let shared = Arc::new(sh);
        let (in_tx, in_rx) = sync_channel::<Vec<u8>>(INPUT_QUEUE);
        let job_rx = Arc::new(Jobs::default());
        let job_tx = JobsTx(job_rx.clone());
        let mut handles = Vec::with_capacity(threads + 1);
        for i in 0..threads {
            let (shared, job_rx) = (shared.clone(), job_rx.clone());
            handles.push(
                std::thread::Builder::new()
                    .name(format!("mibz2-{i}"))
                    .spawn(move || resident_worker::<I>(&shared, &job_rx, k))
                    .expect("spawn a bz2 worker"),
            );
        }
        let sh = shared.clone();
        handles.push(
            std::thread::Builder::new()
                .name("mibz2-scan".into())
                .spawn(move || scanner(&sh, in_rx, job_tx))
                .expect("spawn the bz2 scanner"),
        );
        StreamDecoder {
            input: Mutex::new(Some(in_tx)),
            shared,
            handles: Mutex::new(handles),
            reader: Mutex::default(),
            threads,
            pipelined: false,
            kernel: std::any::type_name::<I>(),
            hub: None,
        }
    }

    /// Wait until every block is drained (Ok) or the decode failed (its first error in file
    /// order), draining on this thread whenever woken
    fn resident_wait(&self) -> Result<Stats, Error> {
        loop {
            drain(&self.shared, CALLER);
            let mut st = self.shared.lock();
            loop {
                if let Some(e) = &st.res.failed {
                    return Err(e.clone());
                }
                if st.cancelled {
                    return Err(st.stopped());
                }
                if st.end == Some(st.taken) && !st.res.draining {
                    return Ok(st.res.stats);
                }
                if !st.res.draining && st.ready.has(st.taken) {
                    break; // (drained at the top of the outer loop, outside the lock)
                }
                st.reader_waiting = true;
                st = self.shared.cv.wait(st).unwrap_or_else(|e| e.into_inner());
                st.reader_waiting = false;
            }
        }
    }
}

/// Drain the window in order from `taken` while its next block is ready and no one else is
/// draining; `me` is the draining worker (or `CALLER`)
fn drain(shared: &Shared, me: usize) {
    let cfg = shared.resident.as_ref().expect("a resident decoder");
    let mut st = shared.lock();
    if st.res.draining || st.cancelled || st.res.failed.is_some() {
        return;
    }
    st.res.draining = true;
    loop {
        let taken = st.taken;
        // owner-first: a ready block whose owner is idle (waiting for an arena) is left for
        // it, and it is woken to drain from here in its own cache
        if cfg.owner_first && st.ready.has(taken) {
            if let Some(&(o, _)) = st.res.owner.get(&taken) {
                // (the calling thread never hands off: it would spin re-offering the block
                // until the owner wakes; review F4)
                if me != CALLER && o != me && o != CALLER && st.res.idle[o] {
                    st.res.stats.handoffs += 1;
                    cfg.arena_cv.notify_all();
                    break;
                }
            }
        }
        let Some(res) = st.ready.remove(&taken) else {
            break;
        };
        st.taken += 1;
        shared.ready_bytes.store(st.ready.bytes, Ordering::Release);
        let (owner, arena) = st.res.owner.remove(&taken).unwrap_or((CALLER, false));
        let wake_scanner = st.scanner_waiting;
        drop(st);
        if wake_scanner {
            shared.scan_cv.notify_one();
        }
        let fail = match res {
            Ok(v) => {
                let r = catch_unwind(AssertUnwindSafe(|| {
                    cfg.consumer
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .block(taken, &v)
                }));
                st = shared.lock();
                if me == CALLER {
                    st.res.stats.by_caller += 1;
                } else if me == owner {
                    st.res.stats.by_owner += 1;
                } else {
                    st.res.stats.by_other += 1;
                }
                if arena && owner != CALLER {
                    // (back in its owner's stash: no longer out; review F1)
                    st.res.out[owner] -= 1;
                    st.res.stash[owner].push(v);
                } else if !arena && cfg.w == 0 {
                    shared.push_free_out(&mut st, v);
                }
                if st.res.waiting > 0 {
                    cfg.arena_cv.notify_all();
                }
                r.err().map(|p| Error {
                    kind: ErrorKind::Internal(panic_message(p)),
                    block: Some(taken),
                    bit: None,
                })
            }
            Err(e) => {
                st = shared.lock();
                Some(e)
            }
        };
        if let Some(e) = fail {
            st.res.failed = Some(e);
            shared.cancel_locked(&mut st);
            st.res.draining = false;
            drop(st);
            shared.wake_all();
            cfg.arena_cv.notify_all();
            return;
        }
    }
    st.res.draining = false;
    let done = st.end == Some(st.taken);
    // (a block that became ready while this drain held the flag is drained by its inserter,
    // which saw the flag clear or set under this same lock: inserted before this check, it
    // was taken by the loop above)
    drop(st);
    if done || me != CALLER {
        shared.cv.notify_all();
    }
}

fn resident_worker<I: super::super::bwt::InverseBwt>(shared: &Shared, jobs: &Jobs, k: Kernels) {
    let cfg = shared.resident.as_ref().expect("a resident decoder");
    let me = cfg.next_id.fetch_add(1, Ordering::Relaxed);
    let mut scratch = Scratch::<I>::default();
    let slots = shared.slots as usize;
    loop {
        let Some((place, bit, mut symbols)) = jobs.recv() else {
            return;
        };
        if shared.stopped.load(Ordering::Acquire) {
            continue;
        }
        // an arena of this worker's: returned, new (up to `w` out), or wait for one back,
        // draining meanwhile
        let mut arena: Option<Vec<u8>> = None;
        if cfg.w > 0 {
            let mut st = shared.lock();
            loop {
                if st.cancelled {
                    break;
                }
                if let Some(v) = st.res.stash[me].pop() {
                    st.res.out[me] += 1;
                    arena = Some(v);
                    break;
                }
                if st.res.out[me] < cfg.w {
                    st.res.out[me] += 1;
                    st.res.stats.arenas += 1;
                    arena = Some(Vec::new());
                    break;
                }
                drop(st);
                drain(shared, me);
                st = shared.lock();
                if st.res.stash[me].is_empty() && st.res.out[me] >= cfg.w && !st.cancelled {
                    st.res.stats.arena_waits += 1;
                    st.res.waiting += 1;
                    st.res.idle[me] = true;
                    st = cfg.arena_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                    st.res.idle[me] = false;
                    st.res.waiting -= 1;
                }
            }
            if st.cancelled {
                continue;
            }
        }
        let mut used_arena = false;
        let res = catch_unwind(AssertUnwindSafe(|| {
            super::super::decode_owned(&mut symbols, k, &mut scratch, |n, syms| {
                let mut st = shared.lock();
                if syms.bytes.capacity() > 0 && st.free_syms.len() < slots {
                    st.free_syms.push(syms);
                }
                if n >= POOLED_FROM {
                    if let Some(v) = arena.take() {
                        used_arena = true;
                        return v;
                    }
                    if cfg.w == 0 {
                        return Shared::pop_free_out(&mut st)
                            .unwrap_or_else(|| Vec::with_capacity(n + n / 16 + 64));
                    }
                    Vec::with_capacity(n + n / 16 + 64)
                } else {
                    Vec::new()
                }
            })
        }));
        let res = match res {
            Ok(r) => r,
            Err(p) => {
                scratch = Scratch::default();
                Err(ErrorKind::Internal(panic_message(p)))
            }
        }
        .map_err(|kind| Error {
            kind,
            block: Some(place),
            bit: Some(bit),
        });
        let mut st = shared.lock();
        // an arena this block did not use (a small block, or an error) goes straight back
        if let Some(v) = arena.take() {
            st.res.out[me] -= 1;
            st.res.stash[me].push(v);
        }
        // an arena lost with a failed decode is no longer out
        if used_arena && res.is_err() {
            st.res.out[me] -= 1;
        }
        let used = used_arena && res.is_ok();
        if !st.cancelled {
            st.res.owner.insert(place, (me, used));
        }
        let _ = shared.insert_locked(&mut st, place, res);
        if symbols.syms.bytes.capacity() > 0 && st.free_syms.len() < slots {
            st.free_syms.push(std::mem::take(&mut symbols.syms));
        }
        drop(st);
        drain(shared, me);
    }
}

/// `data` decoded on `threads` workers in resident mode with `w` arenas a worker, each block
/// handed to `consumer` in file order; returns the consumer and what the drain did, or the
/// decode's first error in file order (as `decode_parallel`'s)
pub fn decode_with<C: Consumer>(
    data: &[u8],
    threads: usize,
    w: usize,
    consumer: C,
) -> Result<(C, Stats), Error> {
    // the consumer is shared with the workers as a trait object, and taken back at the end
    struct Shell<C>(Arc<Mutex<Option<C>>>);
    impl<C: Consumer> Consumer for Shell<C> {
        fn block(&mut self, index: u64, bytes: &[u8]) {
            if let Some(c) = self.0.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                c.block(index, bytes)
            }
        }
    }
    let cell = Arc::new(Mutex::new(Some(consumer)));
    let threads = threads.max(1);
    let (slots, k, shell) = (
        SLOTS_PER_THREAD * threads,
        Kernels::detect(),
        Box::new(Shell(cell.clone())),
    );
    // the workers' kernel as `StreamDecoder::new`'s plain workers would have it at this count
    // (iteration 3): lazy letters (`OpenCells`) where its plan is lazy or open at full count,
    // `Cells` otherwise (iteration 1 used `OpenCells` at every count, slower on text at 1)
    let plan = Plan::for_threads(threads);
    let dec = if plan.lazy() || plan.open_at_full_count(threads, false) || resident_force_open() {
        StreamDecoder::resident_with::<super::super::bwt::OpenCells>(threads, slots, k, w, shell)
    } else {
        StreamDecoder::resident_with::<super::super::bwt::Cells>(threads, slots, k, w, shell)
    };
    let res = std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let res = dec.resident_wait();
        dec.cancel();
        res
    });
    drop(dec);
    let stats = res?;
    let c = cell
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .expect("the consumer, once");
    Ok((c, stats))
}

/// (ablation) iteration 1's kernel choice, `OpenCells` at every count
fn resident_force_open() -> bool {
    std::env::var_os("MIBZ2_RESIDENT_OPEN_ALWAYS").is_some()
}

/// [`decode_with`] with two arenas a worker (the design's default)
pub fn decode<C: Consumer>(data: &[u8], threads: usize, consumer: C) -> Result<(C, Stats), Error> {
    decode_with(data, threads, 2, consumer)
}

/// Ordered-output mode: the whole output, contiguous, appended block by block in file order
/// by the drainer (the destination exists again, by the caller's choice)
pub fn decode_to_vec(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    let v = Vec::with_capacity(data.len().saturating_mul(4));
    let (v, _) = decode(data, threads, AppendTo(v))?;
    Ok(v.0)
}

struct AppendTo(Vec<u8>);

impl Consumer for AppendTo {
    fn block(&mut self, _: u64, bytes: &[u8]) {
        self.0.extend_from_slice(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compress(data: &[u8], level: u32) -> Vec<u8> {
        use std::io::Write;
        let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    /// words of varied length, so blocks differ in size and route
    fn text(seed: u64, n: usize) -> Vec<u8> {
        const W: [&str; 10] = [
            "the",
            "claim",
            "\"id\":",
            "Q42",
            "label",
            "en",
            "  ",
            "{",
            "}\n",
            "aaaaaaaaaaaaaaaaaaaaaaaa",
        ];
        let mut x = seed | 1;
        let mut v = Vec::with_capacity(n + 32);
        while v.len() < n {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            v.extend_from_slice(W[(x % W.len() as u64) as usize].as_bytes());
            v.push(b' ');
        }
        v.truncate(n);
        v
    }

    /// two streams, small blocks (level 1), so many blocks and a stream boundary
    fn input() -> (Vec<u8>, Vec<u8>) {
        let (a, b) = (text(7, 700_000), text(11, 450_000));
        let mut z = compress(&a, 1);
        z.extend_from_slice(&compress(&b, 1));
        ([a, b].concat(), z)
    }

    #[test]
    fn exact_in_order_every_policy() {
        let (plain, z) = input();
        for threads in [1, 2, 3, 4] {
            for w in [0, 1, 2, 4] {
                let (got, stats) = decode_with(&z, threads, w, AppendTo(Vec::new())).unwrap();
                assert!(got.0 == plain, "threads {threads} w {w}");
                let mut next = 0u64;
                let (_, _) = decode_with(&z, threads, w, move |i: u64, _: &[u8]| {
                    assert_eq!(i, next);
                    next += 1;
                })
                .unwrap();
                // never more arenas than `w` a worker; all of them once any worker waited
                assert!(
                    stats.arenas <= (w * threads) as u64,
                    "arenas {} w {w} threads {threads}",
                    stats.arenas
                );
                let n = stats.by_owner + stats.by_other + stats.by_caller;
                assert!(n >= 5, "blocks drained {n}");
            }
        }
        assert_eq!(decode_to_vec(&z, 3).unwrap(), plain);
    }

    #[test]
    fn errors_as_decode_parallel() {
        let (_, z) = input();
        let mut cases: Vec<Vec<u8>> = vec![
            z[..z.len() / 3].to_vec(),
            z[..z.len() - 1].to_vec(),
            Vec::new(),
            b"BZh9".to_vec(),
        ];
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        for _ in 0..24 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let mut d = z.clone();
            let i = (x as usize) % d.len();
            d[i] ^= 1 << ((x >> 40) % 8);
            cases.push(d);
        }
        let mut t = z.clone();
        t.extend_from_slice(b"trailing");
        cases.push(t);
        for d in &cases {
            let want = crate::decode_parallel(d, 3);
            for w in [0, 2] {
                let got = decode_with(d, 3, w, AppendTo(Vec::new()));
                match (&want, &got) {
                    (Ok(a), Ok((b, _))) => assert!(a == &b.0),
                    (Err(a), Err(b)) => assert_eq!((&a.kind, a.block), (&b.kind, b.block)),
                    _ => panic!(
                        "decode_parallel {:?} resident {:?}",
                        want.as_ref().map(Vec::len),
                        got.as_ref().map(|g| g.0 .0.len())
                    ),
                }
            }
        }
    }

    #[test]
    fn consumer_stops_before_a_failed_block() {
        let (_, z) = input();
        let spans: Vec<_> = crate::scan(&z).map(|r| r.unwrap()).collect();
        let bad = spans[spans.len() / 2].clone();
        let mut d = z.clone();
        // the block's stored CRC: the 32 bits after its 48-bit magic
        let bit = bad.start_bit + 48 + 7;
        d[(bit / 8) as usize] ^= 0x80 >> (bit % 8);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let Err(err) = decode_with(&d, 4, 2, move |i: u64, _: &[u8]| s2.lock().unwrap().push(i))
        else {
            panic!("decoded a corrupted block")
        };
        assert_eq!(err.block, Some(bad.index));
        let seen = seen.lock().unwrap();
        assert_eq!(*seen, (0..bad.index).collect::<Vec<_>>());
    }
}
