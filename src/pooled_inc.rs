//! Research only (`pooled-division`, never default; investigation
//! `decoder-composition--pshl-memory-relief`, research/composition-probes/pshl-memory-relief/):
//! the whole-block pool of `pooled.rs` with two memory levers, each independently switchable so
//! the physical comparison is factorial against the unchanged `pooled::decode_pooled_with`.
//!
//! - **Incremental discovery.** `pooled.rs` runs its stride-4 finder over the whole input on
//!   every worker before any block is decoded (one pass over all the compressed bytes, then a
//!   second as the blocks are read). Here the probe range is cut into fixed stripes and a worker
//!   scans the next stripe only when it has no published candidate it may decode (or, while the
//!   window holds it back, when fewer than two windows of candidates are known). Stripes are
//!   published in order, so the candidate list is always an ascending, exact prefix of the
//!   finder's; a block is read soon after its stripe was scanned, while those bytes are warm.
//! - **Window.** The number of candidates past the delivering chain a worker may start (the
//!   stock pool's `WINDOW_PER_WORKER * workers`, 36 at nine workers), which bounds finished
//!   blocks held for ordered delivery and their recycled buffers.
//!
//! Exactness is `pooled.rs`'s: the stripes partition the probe offsets exactly as
//! `block_magics`'s thread stripes do (`find_blocks(data, from, to)` probes `(from, to]`), so the
//! published candidates are exactly `block_magics(data, _)` once every stripe is in; the chain
//! only looks a candidate up once the stripe owning its probe is published; and anything the
//! chain does not accept hands the whole input to `decode_parallel`, whose bytes and errors are
//! production's.
#![forbid(unsafe_code)]

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Condvar, Mutex};

use crate::bits::Bits;
use crate::block::{self, CompactItem, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use crate::pooled::{find_blocks, header_level, last_probe, read48};
use crate::{bwt, decode_owned, Error, Kernels, Scratch};

/// Compressed probe range a stripe covers (a multiple of 4), as `CP1_r1`'s 256 KiB stripes
/// (research/composition-probes/simd-cert-adaptive-two-lane-entropy/)
pub const STRIPE_BYTES: usize = 256 * 1024;

/// How the pool finds candidates and how far ahead it may decode
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levers {
    /// candidates a worker may start past the one being delivered (stock: `4 * workers`)
    pub window: usize,
    /// find candidates stripe by stripe as decoding needs them (else the whole input first,
    /// on `workers` threads, as `pooled.rs`)
    pub incremental: bool,
}

/// What the run did, for the harness: a fallback means production's decoder, not the pool, made
/// the output, and such a run is refused as a timing of the pool
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IncStats {
    pub fallback: bool,
    pub candidates: u64,
    pub stripes: u64,
    /// stripes scanned while the window held the scanning worker back (lookahead scans)
    pub ahead_scans: u64,
    /// output buffers a worker had to allocate (none free to reuse)
    pub no_buffer: u64,
}

struct Done {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
}

struct State {
    /// published candidates (ascending, an exact prefix of the finder's) and their levels
    cands: Vec<u64>,
    levels: Vec<u32>,
    /// each published candidate's result once a worker has it
    results: Vec<Option<Option<Done>>>,
    /// finished stripes not yet published (an earlier stripe is still being scanned)
    pending: Vec<Option<Vec<u64>>>,
    /// stripes published, and the next stripe to hand out
    published: usize,
    next_stripe: usize,
    /// the next candidate to hand out
    next_cand: usize,
    /// the level carried from the last stream header seen while publishing
    last_level: Option<u32>,
    /// the candidate the chain waits for
    base: usize,
    free: Vec<Vec<u8>>,
    stats: IncStats,
    /// a scan panicked: the chain falls back
    broken: bool,
    /// the chain waits for a stripe to be published (workers then scan whatever the window)
    chain_wants: bool,
}

struct Pool<'a> {
    data: &'a [u8],
    extra: &'a [u64],
    stripe: usize,
    stripes: usize,
    last: usize,
    window: usize,
    state: Mutex<State>,
    stop: std::sync::atomic::AtomicBool,
    moved: Condvar,
}

enum Task {
    Decode(usize, u64, u32, Option<Vec<u8>>),
    Scan(usize, bool),
}

/// The probe offset owning a magic at `bit` (pooled.rs's completeness argument)
fn probe_of(bit: u64) -> u64 {
    4 * (1 + bit / 32)
}

impl Pool<'_> {
    fn stopped(&self) -> bool {
        self.stop.load(std::sync::atomic::Ordering::Acquire)
    }

    /// The probe range `(from, to]` of stripe `s`
    fn bounds(&self, s: usize) -> (usize, usize) {
        (
            (s * self.stripe).min(self.last),
            ((s + 1) * self.stripe).min(self.last),
        )
    }

    fn scan(&self, s: usize) -> Vec<u64> {
        let (from, to) = self.bounds(s);
        let mut v = Vec::new();
        find_blocks(self.data, from, to, &mut v);
        if !self.extra.is_empty() {
            // (the tests' false magics, by the stripe owning their probe)
            v.extend(self.extra.iter().copied().filter(|&b| {
                let q = probe_of(b);
                q > from as u64 && q <= to as u64
            }));
            v.sort_unstable();
            v.dedup();
        }
        v
    }

    /// Publish every finished stripe that is next in order
    fn publish(&self, st: &mut State) {
        while st.published < self.stripes {
            let Some(v) = st.pending[st.published].take() else {
                break;
            };
            for c in v {
                if let Some(l) = header_level(self.data, c) {
                    st.last_level = Some(l);
                }
                st.cands.push(c);
                st.levels.push(st.last_level.unwrap_or(9));
                st.results.push(None);
            }
            st.published += 1;
        }
    }

    fn next_task(&self) -> Option<Task> {
        let mut st = self.state.lock().unwrap();
        loop {
            if self.stopped() {
                return None;
            }
            let i = st.next_cand;
            let in_window = i < st.base + self.window;
            if i < st.cands.len() && in_window {
                st.next_cand += 1;
                if i < st.base {
                    continue; // (the chain has passed it: a magic inside a block's payload)
                }
                let buf = st.free.pop();
                if buf.is_none() {
                    st.stats.no_buffer += 1;
                }
                return Some(Task::Decode(i, st.cands[i], st.levels[i], buf));
            }
            if st.next_stripe < self.stripes {
                // nothing published to decode within the window: scan; held back by the window
                // with fewer than two windows known: scan ahead (bounded lookahead); the chain
                // waiting on a stripe (false magics filling the window): scan regardless
                let starved = i >= st.cands.len() && in_window;
                let ahead = !in_window && st.cands.len() < st.base + 2 * self.window;
                if starved || ahead || st.chain_wants {
                    let s = st.next_stripe;
                    st.next_stripe += 1;
                    return Some(Task::Scan(s, ahead && !starved));
                }
            } else if st.published == self.stripes && i >= st.cands.len() {
                return None; // (every candidate handed out)
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn worker(&self, k: Kernels) {
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut scan = ScanScratch::default();
        let mut syms = block::SymBuf::default();
        while let Some(task) = self.next_task() {
            match task {
                Task::Scan(s, ahead) => {
                    let found = catch_unwind(AssertUnwindSafe(|| self.scan(s)));
                    let mut st = self.state.lock().unwrap();
                    match found {
                        Ok(v) => {
                            st.stats.stripes += 1;
                            if ahead {
                                st.stats.ahead_scans += 1;
                            }
                            st.pending[s] = Some(v);
                            self.publish(&mut st);
                        }
                        Err(_) => st.broken = true,
                    }
                    drop(st);
                    self.moved.notify_all();
                }
                Task::Decode(i, bit, level, given) => {
                    let res = catch_unwind(AssertUnwindSafe(|| {
                        let mut br = Bits::at(self.data, bit);
                        let item = block::read_item_compact_with_scratch(
                            &mut br,
                            level,
                            std::mem::take(&mut syms),
                            &mut scan,
                        );
                        if br.overran() {
                            if let Ok((CompactItem::Block(b), _)) = item {
                                syms = b.syms;
                            } else if let Ok((CompactItem::End(_), Some(s))) | Err((_, s)) = item {
                                syms = s;
                            }
                            return None;
                        }
                        let end = br.bit_pos();
                        let mut b = match item {
                            Ok((CompactItem::Block(b), _)) => b,
                            Ok((CompactItem::End(_), s)) => {
                                if let Some(s) = s {
                                    syms = s;
                                }
                                return None;
                            }
                            Err((_, s)) => {
                                syms = s;
                                return None;
                            }
                        };
                        let crc = b.crc;
                        let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {
                            syms = s;
                            let mut v = given.unwrap_or_default();
                            v.reserve(n.saturating_sub(v.len()));
                            v
                        });
                        if syms.bytes.capacity() == 0 {
                            syms = std::mem::take(&mut b.syms);
                        }
                        bytes.ok().map(|bytes| Done {
                            end,
                            level,
                            bytes,
                            crc,
                        })
                    }));
                    let res = res.unwrap_or_else(|_| {
                        scratch = Scratch::default();
                        scan = ScanScratch::default();
                        None
                    });
                    let mut st = self.state.lock().unwrap();
                    if i >= st.base {
                        st.results[i] = Some(res);
                    } else if let Some(d) = res {
                        Self::recycle(&mut st, self.window, d.bytes);
                    }
                    drop(st);
                    self.moved.notify_all();
                }
            }
        }
    }

    /// A buffer kept for reuse, up to one a window slot (as `pooled.rs`)
    fn recycle(st: &mut State, window: usize, v: Vec<u8>) {
        if st.free.len() < window {
            st.free.push(v);
        }
    }

    /// The index of the candidate at `bit`, once the stripe owning its probe is published;
    /// `None` when it is not a candidate (or a scan failed)
    fn find(&self, bit: u64) -> Option<usize> {
        let q = probe_of(bit);
        let mut st = self.state.lock().unwrap();
        loop {
            if st.broken {
                return None;
            }
            if st.published == self.stripes || q <= (st.published * self.stripe) as u64 {
                st.chain_wants = false;
                return st.cands.binary_search(&bit).ok();
            }
            if !st.chain_wants {
                st.chain_wants = true;
                self.moved.notify_all();
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    /// The decoded candidate `i`, once it is there (as `pooled.rs`'s `take`)
    fn take(&self, i: usize) -> Option<Done> {
        let mut st = self.state.lock().unwrap();
        if st.base != i {
            for j in st.base..i {
                if let Some(Some(d)) = st.results[j].take() {
                    Self::recycle(&mut st, self.window, d.bytes);
                }
            }
            st.base = i;
            self.moved.notify_all();
        }
        loop {
            if let Some(r) = st.results[i].take() {
                return r;
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn give_back(&self, v: Vec<u8>) {
        let mut st = self.state.lock().unwrap();
        Self::recycle(&mut st, self.window, v);
    }

    fn halt(&self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.moved.notify_all();
    }
}

struct Fallback;

/// `pooled.rs`'s chain, each candidate looked up once its stripe is published
fn chain(data: &[u8], pool: &Pool, mut sink: impl FnMut(&[u8])) -> Result<(), Fallback> {
    let len_bits = data.len() as u64 * 8;
    let mut bit = 0u64;
    let mut first = true;
    loop {
        let at = (bit / 8) as usize;
        if at == data.len() && !first {
            return Ok(());
        }
        let level = match data.get(at..at + 4) {
            Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
            _ => return Err(Fallback),
        };
        first = false;
        bit += 32;
        let mut combined = 0u32;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    let item = block::read_item(&mut br, level, Vec::new());
                    if br.overran() || br.bit_pos() > len_bits {
                        return Err(Fallback);
                    }
                    match item {
                        Ok(Item::End(stored)) if stored == combined => {}
                        _ => return Err(Fallback),
                    }
                    bit = br.bit_pos().div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    let Some(i) = pool.find(bit) else {
                        return Err(Fallback);
                    };
                    let Some(done) = pool.take(i) else {
                        return Err(Fallback);
                    };
                    if done.level != level {
                        return Err(Fallback);
                    }
                    combined = combined.rotate_left(1) ^ done.crc;
                    sink(&done.bytes);
                    bit = done.end;
                    pool.give_back(done.bytes);
                }
                _ => return Err(Fallback),
            }
        }
    }
}

/// The pool with `workers` workers (at least one) beside the calling thread, which follows the
/// chain and hands each block's bytes to `sink` in order; `threads` is only the fallback's
/// (`decode_parallel(data, threads)`). With `Levers { window: 4 * workers, incremental: false }`
/// it does what `pooled::decode_pooled_with` does.
#[doc(hidden)]
pub fn decode_pooled_levers(
    data: &[u8],
    threads: usize,
    workers: usize,
    levers: Levers,
    sink: impl FnMut(&[u8]),
) -> Result<IncStats, Error> {
    run(data, threads, workers, levers, STRIPE_BYTES, &[], sink)
}

fn run(
    data: &[u8],
    threads: usize,
    workers: usize,
    levers: Levers,
    stripe: usize,
    extra: &[u64],
    mut sink: impl FnMut(&[u8]),
) -> Result<IncStats, Error> {
    let workers = workers.max(1);
    let window = levers.window.max(1);
    let last = last_probe(data.len());
    // non-incremental: the whole input found first, in `workers` stripes, as `block_magics`
    let stripe = if levers.incremental {
        (stripe.max(4) / 4) * 4
    } else {
        last.div_ceil(workers).div_ceil(4).max(1) * 4
    };
    let stripes = last.div_ceil(stripe).max(1);
    let pool = Pool {
        data,
        extra,
        stripe,
        stripes,
        last,
        window,
        state: Mutex::new(State {
            cands: Vec::new(),
            levels: Vec::new(),
            results: Vec::new(),
            pending: (0..stripes).map(|_| None).collect(),
            published: 0,
            next_stripe: 0,
            next_cand: 0,
            last_level: None,
            base: 0,
            free: Vec::new(),
            stats: IncStats::default(),
            broken: false,
            chain_wants: false,
        }),
        stop: std::sync::atomic::AtomicBool::new(false),
        moved: Condvar::new(),
    };
    if !levers.incremental {
        // (every stripe scanned before any decode, on `workers` threads, as `pooled.rs`)
        let found: Vec<Vec<u64>> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..stripes)
                .map(|t| {
                    let pool = &pool;
                    s.spawn(move || pool.scan(t))
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mut st = pool.state.lock().unwrap();
        for (t, v) in found.into_iter().enumerate() {
            st.pending[t] = Some(v);
        }
        st.next_stripe = stripes;
        st.stats.stripes = stripes as u64;
        pool.publish(&mut st);
    }
    let k = Kernels::detect();
    let mut delivered = 0usize;
    let pool_ref = &pool;
    let res = std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(move || pool_ref.worker(k));
        }
        struct Halt<'p, 'a>(&'p Pool<'a>);
        impl Drop for Halt<'_, '_> {
            fn drop(&mut self) {
                self.0.halt();
            }
        }
        let _halt = Halt(&pool);
        chain(data, &pool, |b| {
            delivered += b.len();
            sink(b)
        })
    });
    let mut stats = {
        let st = pool.state.lock().unwrap();
        let mut s = st.stats;
        s.candidates = st.cands.len() as u64;
        s
    };
    match res {
        Ok(()) => Ok(stats),
        Err(Fallback) => {
            stats.fallback = true;
            let out = crate::decode_parallel(data, threads)?;
            sink(out.get(delivered..).unwrap_or(&[]));
            Ok(stats)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bzip2(text: &[u8], level: &str) -> Vec<u8> {
        let mut c = std::process::Command::new("bzip2")
            .args(["-c", level])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("bzip2 on PATH");
        let mut stdin = c.stdin.take().unwrap();
        let input = text.to_vec();
        let feed = std::thread::spawn(move || {
            use std::io::Write;
            stdin.write_all(&input).unwrap();
        });
        let enc = c.wait_with_output().unwrap().stdout;
        feed.join().unwrap();
        enc
    }

    fn text(n: u32) -> Vec<u8> {
        (0..n)
            .flat_map(|i| {
                format!("{} {}\n", i % 977, i.wrapping_mul(2_654_435_761) % 13).into_bytes()
            })
            .collect()
    }

    const LEVERS: [Levers; 4] = [
        Levers {
            window: 36,
            incremental: false,
        },
        Levers {
            window: 2,
            incremental: false,
        },
        Levers {
            window: 36,
            incremental: true,
        },
        Levers {
            window: 2,
            incremental: true,
        },
    ];

    /// Every lever, tiny stripes (many stripes per block, and blocks straddling stripes), false
    /// candidates everywhere: production's bytes, without falling back; and production's error
    /// on a truncated input
    #[test]
    fn levers_stay_exact() {
        let plain = text(150_000);
        // two streams back to back, levels 1 and 9 (a level change the chain must carry)
        let mut enc = bzip2(&plain, "-1");
        enc.extend(bzip2(&plain[..300_000], "-9"));
        let mut want = plain.clone();
        want.extend_from_slice(&plain[..300_000]);
        let extra: Vec<u64> = (0..enc.len() as u64 * 8).step_by(97).collect();
        for levers in LEVERS {
            for stripe in [4usize, 256, 4096, STRIPE_BYTES] {
                // (stripe 4: a stripe per probe, at one worker count)
                let ts: &[usize] = if stripe == 4 { &[2] } else { &[1, 2, 4] };
                for &t in ts {
                    for ex in [&[][..], &extra[..]] {
                        let mut out = Vec::new();
                        let stats = run(&enc, t + 1, t, levers, stripe, ex, |b| {
                            out.extend_from_slice(b)
                        })
                        .unwrap();
                        assert_eq!(out, want, "{levers:?} stripe {stripe} t {t}");
                        assert!(!stats.fallback, "{levers:?} stripe {stripe} t {t}");
                        if ex.is_empty() {
                            assert_eq!(
                                stats.candidates,
                                crate::pooled::block_magics(&enc, t).len() as u64
                            );
                        }
                    }
                    let bad = &enc[..enc.len() - 7];
                    let mut o = Vec::new();
                    let got = run(bad, t + 1, t, levers, stripe, &extra, |b| {
                        o.extend_from_slice(b)
                    })
                    .map(|_| ());
                    assert_eq!(got, crate::decode_parallel(bad, t + 1).map(|_| ()));
                }
            }
        }
    }

    /// Damaged inputs (bit flips across the stream, trailing garbage, empty and header-only):
    /// exactly production's result, bytes or error, on every lever
    #[test]
    fn damaged_inputs_match_production() {
        let plain = text(120_000);
        let enc = bzip2(&plain, "-1");
        let mut cases: Vec<Vec<u8>> = vec![Vec::new(), b"BZh9".to_vec(), enc[..10].to_vec()];
        let mut trailing = enc.clone();
        trailing.extend_from_slice(b"garbage");
        cases.push(trailing);
        for at in (0..enc.len() * 8).step_by(enc.len() * 8 / 23 + 1) {
            let mut c = enc.clone();
            c[at / 8] ^= 1 << (at % 8);
            cases.push(c);
        }
        for c in &cases {
            let want = crate::decode_parallel(c, 3);
            for levers in LEVERS {
                for stripe in [4usize, 4096] {
                    let mut out = Vec::new();
                    let got = run(c, 3, 2, levers, stripe, &[], |b| out.extend_from_slice(b))
                        .map(|_| out);
                    assert_eq!(
                        got.as_ref().map_err(|e| format!("{e:?}")),
                        want.as_ref().map_err(|e| format!("{e:?}")),
                        "{levers:?} stripe {stripe}"
                    );
                }
            }
        }
    }
}
