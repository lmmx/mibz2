//! Early-Certificate Incremental Bounded-Window Pool (`CertPool`: `CP1` 1-lane & `CP2` 2L-Adaptive)
//! and Upgraded Two-Lane Serial-Scanner Reader (`BZ2L`), both `#![forbid(unsafe_code)]` with exact
//! bit-chain reconciliation and exact production fallback on malformed/mismatched inputs.
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use crate::bits::Bits;
use crate::block::{self, Item, ScanScratch, Symbols, BLOCK_MAGIC, END_MAGIC};
use crate::discovery::{find_m1_f4_block, find_m3_avx2_2b, header_prefilter, read48};
use crate::entropy2l::{
    certify_header, decode_certified_single, decode_two_certified_adaptive, CertResult,
    TwoLaneScratch,
};
use crate::{bwt, decode_owned, decode_parallel, Error, Kernels, Scratch};

/// Default compressed stripe size for incremental boundary discovery (256 KiB).
const STRIPE_BYTES: usize = 256 * 1024;
/// Runt threshold matching `src/block.rs::PAIR_GATE_SEL`.
const RUNT_SEL_MAX: u16 = 64;
/// Maximum consecutive runt blocks coalesced into one work unit.
const MAX_RUNT_BATCH: usize = 8;

/// Read current thread's `(exec_ns, wait_ns)` from Linux `/proc/thread-self/schedstat`.
pub fn thread_schedstat_ns() -> (u64, u64) {
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
        let mut it = s.split_whitespace();
        let run = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        return (run, wait);
    }
    (0, 0)
}

#[derive(Clone, Copy, Debug)]
pub struct CertPoolConfig {
    pub workers: usize,
    /// Window size in blocks (e.g., `2 * workers`, min 4).
    pub window: usize,
    /// L1d active-table budget for adaptive 2-lane entropy (`0` = disable 2-lane -> `CP1`; `7` = `CP2`).
    pub l1_table_budget: u8,
    /// If true, the calling thread helps execute unclaimed work while waiting for `results[i]`.
    pub caller_assist: bool,
    /// If true, use AVX2 `M3_avx2_2b`; if false, use zero-unsafe `M1_f4_block`.
    pub use_avx2: bool,
    /// If true, coalesce consecutive runt blocks (`n_sel < 64`).
    pub coalesce_runts: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CertPoolStats {
    pub discovery_ns: u64,
    pub ttfc_ns: u64,
    pub cold_checks: u64,
    pub prefilter_rejected: u64,
    pub cands_accepted: u64,
    pub runt_batches: u64,
    pub runt_blocks: u64,
    pub pairs_claimed: u64,
    pub pairs_used_2l: u64,
    pub caller_helped_blocks: u64,
    pub worker_exec_ns: u64,
    pub worker_wait_ns: u64,
    pub worker_idle_ns: u64,
    pub caller_exec_ns: u64,
    pub caller_wait_ns: u64,
    pub fallback: bool,
}

#[derive(Clone, Copy)]
struct Cand {
    bit: u64,
    level: u32,
    n_sel: u16,
    is_runt: bool,
}

struct Done {
    end: u64,
    level: u32,
    bytes: Vec<u8>,
    crc: u32,
    worker: usize,
}

enum Task {
    Single(usize),
    Pair(usize, usize),
    PairWithRunt(usize, usize, usize), // (large_a, runt_mid, large_b)
    RuntBatch(usize, usize),           // start..end (exclusive)
}

struct SharedState {
    cands: Vec<Cand>,
    results: Vec<Option<Option<Done>>>,
    next_stripe_byte: usize,
    discovery_done: bool,
    last_level: u32,
    next_claim: usize,
    base: usize,
    free: Vec<(usize, Vec<u8>)>,
    stats: CertPoolStats,
    t0: Instant,
    ttfc_recorded: bool,
}

struct CertPool<'a> {
    data: &'a [u8],
    cfg: CertPoolConfig,
    stop: AtomicBool,
    state: Mutex<SharedState>,
    moved: Condvar,
}

#[inline]
fn header_level(data: &[u8], bit: u64) -> Option<u32> {
    if bit % 8 != 0 || bit < 32 {
        return None;
    }
    match data.get((bit / 8 - 4) as usize..(bit / 8) as usize)? {
        [b'B', b'Z', b'h', l @ b'1'..=b'9'] => Some((l - b'0') as u32),
        _ => None,
    }
}

impl<'a> CertPool<'a> {
    /// Extend incremental stripe discovery under the lock until either we have enough
    /// candidates ahead of `base` or we reach EOF. Fast: ~10–30 us per 256 KiB stripe!
    fn ensure_discovered(&self, st: &mut SharedState, min_ready_index: usize) {
        let mut raw_bits = Vec::new();
        while !st.discovery_done && st.cands.len() <= min_ready_index {
            let start_b = st.next_stripe_byte;
            let end_b = (start_b + STRIPE_BYTES).min(self.data.len());
            let dt0 = Instant::now();
            raw_bits.clear();
            let mut cold = 0u64;
            if self.cfg.use_avx2 {
                find_m3_avx2_2b(self.data, start_b, end_b, &mut raw_bits, &mut cold);
            } else {
                find_m1_f4_block(self.data, start_b, end_b, &mut raw_bits, &mut cold);
            }
            st.stats.cold_checks += cold;
            for &bit in &raw_bits {
                if let Some(lv) = header_level(self.data, bit) {
                    st.last_level = lv;
                }
                let lv = st.last_level;
                if let Some(n_sel) = header_prefilter(self.data, bit, lv) {
                    st.cands.push(Cand {
                        bit,
                        level: lv,
                        n_sel,
                        is_runt: n_sel < RUNT_SEL_MAX,
                    });
                    st.results.push(None);
                    st.stats.cands_accepted += 1;
                } else {
                    st.stats.prefilter_rejected += 1;
                }
            }
            st.stats.discovery_ns += dt0.elapsed().as_nanos() as u64;
            st.next_stripe_byte = end_b;
            if end_b >= self.data.len() {
                st.discovery_done = true;
            }
            if !st.ttfc_recorded && (!st.cands.is_empty() || st.discovery_done) {
                st.stats.ttfc_ns = st.t0.elapsed().as_nanos() as u64;
                st.ttfc_recorded = true;
            }
        }
    }

    fn take_buffer(st: &mut SharedState, worker: usize) -> Option<Vec<u8>> {
        if let Some(pos) = st.free.iter().rposition(|&(owner, _)| owner == worker) {
            Some(st.free.remove(pos).1)
        } else {
            st.free.pop().map(|(_, v)| v)
        }
    }

    fn recycle(st: &mut SharedState, cap: usize, worker: usize, v: Vec<u8>) {
        if st.free.len() < cap {
            st.free.push((worker, v));
        }
    }

    /// Claim the next task under lock if one is available within `[base, base + window)`.
    fn try_claim_task(
        &self,
        st: &mut SharedState,
        worker: usize,
        allow_pair: bool,
    ) -> Option<(Task, Vec<Option<Vec<u8>>>)> {
        if st.next_claim < st.base {
            st.next_claim = st.base;
        }
        let win_hi = st.base + self.cfg.window;
        if st.next_claim >= win_hi {
            return None;
        }
        self.ensure_discovered(st, st.next_claim + 2);
        if st.next_claim >= st.cands.len() {
            return None;
        }
        let i = st.next_claim;
        // 1. Runt coalescing
        if self.cfg.coalesce_runts && st.cands[i].is_runt {
            let mut end = i + 1;
            let limit = (i + MAX_RUNT_BATCH).min(win_hi).min(st.cands.len());
            while end < limit && st.cands[end].is_runt {
                end += 1;
            }
            st.next_claim = end;
            if end - i > 1 {
                st.stats.runt_batches += 1;
                st.stats.runt_blocks += (end - i) as u64;
                let bufs = (i..end).map(|_| Self::take_buffer(st, worker)).collect();
                return Some((Task::RuntBatch(i, end), bufs));
            }
            let b0 = Self::take_buffer(st, worker);
            return Some((Task::Single(i), vec![b0]));
        }
        // 2. Paired 2L-Adaptive claiming for two consecutive large blocks (or separated by 1 runt)
        if allow_pair && self.cfg.l1_table_budget > 0 && !st.cands[i].is_runt {
            if i + 1 < win_hi && i + 1 < st.cands.len() && !st.cands[i + 1].is_runt {
                st.next_claim = i + 2;
                st.stats.pairs_claimed += 1;
                let b0 = Self::take_buffer(st, worker);
                let b1 = Self::take_buffer(st, worker);
                return Some((Task::Pair(i, i + 1), vec![b0, b1]));
            }
            if i + 2 < win_hi
                && i + 2 < st.cands.len()
                && st.cands[i + 1].is_runt
                && !st.cands[i + 2].is_runt
            {
                st.next_claim = i + 3;
                st.stats.pairs_claimed += 1;
                let b0 = Self::take_buffer(st, worker);
                let b1 = Self::take_buffer(st, worker);
                let b2 = Self::take_buffer(st, worker);
                return Some((Task::PairWithRunt(i, i + 1, i + 2), vec![b0, b1, b2]));
            }
        }
        // 3. Single block
        st.next_claim = i + 1;
        let b0 = Self::take_buffer(st, worker);
        Some((Task::Single(i), vec![b0]))
    }

    fn publish(&self, idx: usize, res: Option<Done>) {
        let mut st = self.state.lock().unwrap();
        if idx >= st.base {
            st.results[idx] = Some(res);
        } else if let Some(d) = res {
            Self::recycle(&mut st, self.cfg.window, d.worker, d.bytes);
        }
        drop(st);
        self.moved.notify_all();
    }

    fn decode_one_candidate(
        &self,
        cand: Cand,
        given: Option<Vec<u8>>,
        k: Kernels,
        worker: usize,
        scratch: &mut Scratch<bwt::OpenCells>,
        scan: &mut ScanScratch,
        syms: &mut Vec<u16>,
    ) -> Option<Done> {
        let res = catch_unwind(AssertUnwindSafe(|| {
            let mut br = Bits::at(self.data, cand.bit);
            let item =
                block::read_item_with_scratch(&mut br, cand.level, std::mem::take(syms), scan);
            if br.overran() {
                match item {
                    Ok(Item::Block(b)) => *syms = b.syms,
                    Err((_, s)) => *syms = s,
                    _ => {}
                }
                return None;
            }
            let end = br.bit_pos();
            let mut b = match item {
                Ok(Item::Block(b)) => b,
                Ok(Item::End(_)) => return None,
                Err((_, s)) => {
                    *syms = s;
                    return None;
                }
            };
            let crc = b.crc;
            let bytes = decode_owned(&mut b, k, scratch, |n, s| {
                *syms = s;
                let mut v = given.unwrap_or_default();
                v.reserve(n.saturating_sub(v.len()));
                v
            });
            if syms.capacity() == 0 {
                *syms = std::mem::take(&mut b.syms);
            }
            bytes.ok().map(|bytes| Done {
                end,
                level: cand.level,
                bytes,
                crc,
                worker,
            })
        }));
        res.unwrap_or_else(|_| {
            *scratch = Scratch::default();
            *scan = ScanScratch::default();
            None
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_task(
        &self,
        task: Task,
        mut bufs: Vec<Option<Vec<u8>>>,
        k: Kernels,
        worker: usize,
        scratch: &mut Scratch<bwt::OpenCells>,
        ts: &mut TwoLaneScratch,
        syms_a: &mut Vec<u16>,
        syms_b: &mut Vec<u16>,
    ) -> (u64, u64) {
        let mut blocks_done = 0u64;
        let mut used_2l = 0u64;
        match task {
            Task::Single(i) => {
                let cand = {
                    let st = self.state.lock().unwrap();
                    st.cands[i]
                };
                let done = self.decode_one_candidate(
                    cand,
                    bufs.pop().flatten(),
                    k,
                    worker,
                    scratch,
                    &mut ts.a,
                    syms_a,
                );
                self.publish(i, done);
                blocks_done += 1;
            }
            Task::RuntBatch(start, end) => {
                let cands: Vec<Cand> = {
                    let st = self.state.lock().unwrap();
                    st.cands[start..end].to_vec()
                };
                for (offset, cand) in cands.into_iter().enumerate() {
                    if self.stop.load(Ordering::Acquire) {
                        return (blocks_done, used_2l);
                    }
                    let given = bufs.get_mut(offset).and_then(Option::take);
                    let done = self.decode_one_candidate(
                        cand,
                        given,
                        k,
                        worker,
                        scratch,
                        &mut ts.a,
                        syms_a,
                    );
                    self.publish(start + offset, done);
                    blocks_done += 1;
                }
            }
            Task::Pair(ia, ib) | Task::PairWithRunt(ia, _, ib) => {
                let runt_mid = match task {
                    Task::PairWithRunt(_, ir, _) => Some(ir),
                    _ => None,
                };
                let (ca, cr_opt, cb) = {
                    let st = self.state.lock().unwrap();
                    (st.cands[ia], runt_mid.map(|ir| (ir, st.cands[ir])), st.cands[ib])
                };
                let given_a = bufs.get_mut(0).and_then(Option::take);
                let (given_r, given_b) = if runt_mid.is_some() {
                    (
                        bufs.get_mut(1).and_then(Option::take),
                        bufs.get_mut(2).and_then(Option::take),
                    )
                } else {
                    (None, bufs.get_mut(1).and_then(Option::take))
                };
                let ha = certify_header(self.data, ca.bit, ca.level, &mut ts.a, &mut ts.hdr_a);
                let hb = certify_header(self.data, cb.bit, cb.level, &mut ts.b, &mut ts.hdr_b);
                match (ha, hb) {
                    (Ok(CertResult::Block), Ok(CertResult::Block)) => {
                        let out = decode_two_certified_adaptive(
                            self.data,
                            ts,
                            std::mem::take(syms_a),
                            std::mem::take(syms_b),
                            self.cfg.l1_table_budget,
                        );
                        if out.used_two_lane {
                            used_2l += 1;
                        }
                        // Immediately invert & publish A (zero head-of-line delay waiting for B's BWT!)
                        let done_a = match out.a {
                            Ok((mut sym_a, end_a)) => {
                                let crc = sym_a.crc;
                                let bytes = catch_unwind(AssertUnwindSafe(|| {
                                    decode_owned(&mut sym_a, k, scratch, |n, s| {
                                        *syms_a = s;
                                        let mut v = given_a.unwrap_or_default();
                                        v.reserve(n.saturating_sub(v.len()));
                                        v
                                    })
                                }));
                                if syms_a.capacity() == 0 {
                                    *syms_a = std::mem::take(&mut sym_a.syms);
                                }
                                match bytes {
                                    Ok(Ok(bytes)) => Some(Done {
                                        end: end_a,
                                        level: ca.level,
                                        bytes,
                                        crc,
                                        worker,
                                    }),
                                    _ => None,
                                }
                            }
                            Err((_, s)) => {
                                *syms_a = s;
                                None
                            }
                        };
                        self.publish(ia, done_a);
                        blocks_done += 1;

                        // Decode & publish intervening runt (if any) in order before B
                        if let Some((ir, cr)) = cr_opt {
                            let done_r = self.decode_one_candidate(
                                cr, given_r, k, worker, scratch, &mut ts.a, syms_a,
                            );
                            self.publish(ir, done_r);
                            blocks_done += 1;
                        }

                        // Now invert & publish B
                        let done_b = match out.b {
                            Ok((mut sym_b, end_b)) => {
                                let crc = sym_b.crc;
                                let bytes = catch_unwind(AssertUnwindSafe(|| {
                                    decode_owned(&mut sym_b, k, scratch, |n, s| {
                                        *syms_b = s;
                                        let mut v = given_b.unwrap_or_default();
                                        v.reserve(n.saturating_sub(v.len()));
                                        v
                                    })
                                }));
                                if syms_b.capacity() == 0 {
                                    *syms_b = std::mem::take(&mut sym_b.syms);
                                }
                                match bytes {
                                    Ok(Ok(bytes)) => Some(Done {
                                        end: end_b,
                                        level: cb.level,
                                        bytes,
                                        crc,
                                        worker,
                                    }),
                                    _ => None,
                                }
                            }
                            Err((_, s)) => {
                                *syms_b = s;
                                None
                            }
                        };
                        self.publish(ib, done_b);
                        blocks_done += 1;
                    }
                    (Ok(CertResult::Block), _) => {
                        let done_a = match decode_certified_single(
                            self.data,
                            &ts.hdr_a,
                            &mut ts.a,
                            std::mem::take(syms_a),
                        ) {
                            Ok((mut sym_a, end_a)) => {
                                let crc = sym_a.crc;
                                let bytes = decode_owned(&mut sym_a, k, scratch, |n, s| {
                                    *syms_a = s;
                                    let mut v = given_a.unwrap_or_default();
                                    v.reserve(n.saturating_sub(v.len()));
                                    v
                                });
                                bytes.ok().map(|bytes| Done {
                                    end: end_a,
                                    level: ca.level,
                                    bytes,
                                    crc,
                                    worker,
                                })
                            }
                            Err((_, s)) => {
                                *syms_a = s;
                                None
                            }
                        };
                        self.publish(ia, done_a);
                        if let Some((ir, cr)) = cr_opt {
                            let done_r = self.decode_one_candidate(
                                cr, given_r, k, worker, scratch, &mut ts.a, syms_a,
                            );
                            self.publish(ir, done_r);
                            blocks_done += 1;
                        }
                        self.publish(ib, None);
                        blocks_done += 2;
                    }
                    (_, Ok(CertResult::Block)) => {
                        self.publish(ia, None);
                        if let Some((ir, cr)) = cr_opt {
                            let done_r = self.decode_one_candidate(
                                cr, given_r, k, worker, scratch, &mut ts.a, syms_a,
                            );
                            self.publish(ir, done_r);
                            blocks_done += 1;
                        }
                        let done_b = match decode_certified_single(
                            self.data,
                            &ts.hdr_b,
                            &mut ts.b,
                            std::mem::take(syms_b),
                        ) {
                            Ok((mut sym_b, end_b)) => {
                                let crc = sym_b.crc;
                                let bytes = decode_owned(&mut sym_b, k, scratch, |n, s| {
                                    *syms_b = s;
                                    let mut v = given_b.unwrap_or_default();
                                    v.reserve(n.saturating_sub(v.len()));
                                    v
                                });
                                bytes.ok().map(|bytes| Done {
                                    end: end_b,
                                    level: cb.level,
                                    bytes,
                                    crc,
                                    worker,
                                })
                            }
                            Err((_, s)) => {
                                *syms_b = s;
                                None
                            }
                        };
                        self.publish(ib, done_b);
                        blocks_done += 2;
                    }
                    _ => {
                        self.publish(ia, None);
                        if let Some((ir, cr)) = cr_opt {
                            let done_r = self.decode_one_candidate(
                                cr, given_r, k, worker, scratch, &mut ts.a, syms_a,
                            );
                            self.publish(ir, done_r);
                            blocks_done += 1;
                        }
                        self.publish(ib, None);
                        blocks_done += 2;
                    }
                }
            }
        }
        (blocks_done, used_2l)
    }

    fn worker_loop(&self, k: Kernels, worker: usize) {
        let (exec0, wait0) = thread_schedstat_ns();
        let mut idle_ns = 0u64;
        let mut local_2l = 0u64;
        let mut scratch = Scratch::<bwt::OpenCells>::default();
        let mut ts = TwoLaneScratch::default();
        let mut syms_a: Vec<u16> = Vec::new();
        let mut syms_b: Vec<u16> = Vec::new();
        loop {
            let claimed = {
                let mut st = self.state.lock().unwrap();
                loop {
                    if self.stop.load(Ordering::Acquire) {
                        break None;
                    }
                    if let Some(t) = self.try_claim_task(&mut st, worker, true) {
                        break Some(t);
                    }
                    if st.discovery_done && st.next_claim >= st.cands.len() {
                        break None;
                    }
                    let wt = Instant::now();
                    st = self.moved.wait(st).unwrap();
                    idle_ns += wt.elapsed().as_nanos() as u64;
                }
            };
            let Some((task, bufs)) = claimed else {
                break;
            };
            let (_, u2l) =
                self.execute_task(task, bufs, k, worker, &mut scratch, &mut ts, &mut syms_a, &mut syms_b);
            local_2l += u2l;
        }
        let (exec1, wait1) = thread_schedstat_ns();
        let mut st = self.state.lock().unwrap();
        st.stats.worker_exec_ns += exec1.saturating_sub(exec0);
        st.stats.worker_wait_ns += wait1.saturating_sub(wait0);
        st.stats.worker_idle_ns += idle_ns;
        st.stats.pairs_used_2l += local_2l;
    }

    fn find_cand_for_bit(&self, bit: u64) -> Option<usize> {
        let mut st = self.state.lock().unwrap();
        let byte = (bit / 8) as usize;
        // Make sure discovery has covered `byte`
        while !st.discovery_done && st.next_stripe_byte <= byte {
            let next_need = st.cands.len();
            self.ensure_discovered(&mut st, next_need);
            self.moved.notify_all();
        }
        st.cands.binary_search_by_key(&bit, |c| c.bit).ok()
    }

    fn take_with_assist(
        &self,
        i: usize,
        k: Kernels,
        caller_scratch: &mut Option<Box<Scratch<bwt::OpenCells>>>,
        caller_ts: &mut Option<Box<TwoLaneScratch>>,
        caller_syms_a: &mut Vec<u16>,
        caller_syms_b: &mut Vec<u16>,
    ) -> Option<Done> {
        let mut st = self.state.lock().unwrap();
        if st.base != i {
            for j in st.base..i {
                if let Some(Some(d)) = st.results[j].take() {
                    Self::recycle(&mut st, self.cfg.window, d.worker, d.bytes);
                }
            }
            st.base = i;
            if st.next_claim < i {
                st.next_claim = i;
            }
            self.ensure_discovered(&mut st, i + self.cfg.window);
            self.moved.notify_all();
        }
        loop {
            if let Some(r) = st.results[i].take() {
                return r;
            }
            // If caller_assist is enabled and there's an unclaimed task in window, help decode!
            if self.cfg.caller_assist {
                if let Some((task, bufs)) = self.try_claim_task(&mut st, usize::MAX, false) {
                    drop(st);
                    let sc = caller_scratch
                        .get_or_insert_with(|| Box::new(Scratch::<bwt::OpenCells>::default()));
                    let ts = caller_ts.get_or_insert_with(|| Box::new(TwoLaneScratch::default()));
                    let (n_blk, u2l) = self.execute_task(
                        task,
                        bufs,
                        k,
                        usize::MAX,
                        sc,
                        ts,
                        caller_syms_a,
                        caller_syms_b,
                    );
                    st = self.state.lock().unwrap();
                    st.stats.caller_helped_blocks += n_blk;
                    st.stats.pairs_used_2l += u2l;
                    continue;
                }
            }
            st = self.moved.wait(st).unwrap();
        }
    }

    fn give_back(&self, worker: usize, v: Vec<u8>) {
        let mut st = self.state.lock().unwrap();
        Self::recycle(&mut st, self.cfg.window, worker, v);
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.moved.notify_all();
    }
}

struct Fallback;

fn run_chain(
    data: &[u8],
    pool: &CertPool<'_>,
    k: Kernels,
    mut sink: impl FnMut(&[u8]),
) -> Result<(), Fallback> {
    let len_bits = data.len() as u64 * 8;
    let mut bit = 0u64;
    let mut first = true;
    let mut caller_scratch: Option<Box<Scratch<bwt::OpenCells>>> = None;
    let mut caller_ts: Option<Box<TwoLaneScratch>> = None;
    let mut caller_syms_a: Vec<u16> = Vec::new();
    let mut caller_syms_b: Vec<u16> = Vec::new();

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
                    let Some(i) = pool.find_cand_for_bit(bit) else {
                        return Err(Fallback);
                    };
                    let Some(done) = pool.take_with_assist(
                        i,
                        k,
                        &mut caller_scratch,
                        &mut caller_ts,
                        &mut caller_syms_a,
                        &mut caller_syms_b,
                    ) else {
                        return Err(Fallback);
                    };
                    if done.level != level {
                        return Err(Fallback);
                    }
                    combined = combined.rotate_left(1) ^ done.crc;
                    sink(&done.bytes);
                    bit = done.end;
                    pool.give_back(done.worker, done.bytes);
                }
                _ => return Err(Fallback),
            }
        }
    }
}

/// Decode `data` using `CertPool` with exact production fallback on any malformed/mismatched stream.
pub fn decode_cert_pool(
    data: &[u8],
    cfg: CertPoolConfig,
    mut sink: impl FnMut(&[u8]),
) -> Result<CertPoolStats, Error> {
    let (cexec0, cwait0) = thread_schedstat_ns();
    let t0 = Instant::now();
    let k = Kernels::detect();
    let window = cfg.window.max(4);
    let mut cfg = cfg;
    cfg.window = window;

    let init_level = match data.get(0..4) {
        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
        _ => 9,
    };

    let pool = CertPool {
        data,
        cfg,
        stop: AtomicBool::new(false),
        state: Mutex::new(SharedState {
            cands: Vec::new(),
            results: Vec::new(),
            next_stripe_byte: 0,
            discovery_done: false,
            last_level: init_level,
            next_claim: 0,
            base: 0,
            free: Vec::with_capacity(window),
            stats: CertPoolStats::default(),
            t0,
            ttfc_recorded: false,
        }),
        moved: Condvar::new(),
    };

    // Prime the first stripe immediately so workers wake straight into certified work
    {
        let mut st = pool.state.lock().unwrap();
        pool.ensure_discovered(&mut st, window);
    }

    let mut emitted = 0usize;
    let res = std::thread::scope(|s| {
        for w in 0..cfg.workers {
            let pool = &pool;
            s.spawn(move || pool.worker_loop(k, w));
        }
        let r = run_chain(data, &pool, k, |bytes| {
            emitted += bytes.len();
            sink(bytes);
        });
        pool.halt();
        r
    });

    let (cexec1, cwait1) = thread_schedstat_ns();
    let mut stats = pool.state.lock().unwrap().stats;
    stats.caller_exec_ns = cexec1.saturating_sub(cexec0);
    stats.caller_wait_ns = cwait1.saturating_sub(cwait0);

    match res {
        Ok(()) => Ok(stats),
        Err(Fallback) => {
            stats.fallback = true;
            let bytes = decode_parallel(data, cfg.workers.max(1))?;
            if emitted < bytes.len() {
                sink(&bytes[emitted..]);
            }
            Ok(stats)
        }
    }
}

// ============================================================================
// BZ2L: Serial-scanner BzReader upgraded with AVX2 discovery + 2L-Adaptive
// ============================================================================

#[derive(Clone, Copy, Debug, Default)]
pub struct Bz2lStats {
    pub scanner_exec_ns: u64,
    pub scanner_wait_ns: u64,
    pub worker_exec_ns: u64,
    pub worker_wait_ns: u64,
    pub worker_idle_ns: u64,
    pub caller_exec_ns: u64,
    pub caller_wait_ns: u64,
    pub pairs_used_2l: u64,
    pub discovery_ns: u64,
    pub fallback: bool,
}

struct Bz2lShared {
    jobs: VecDeque<(usize, Symbols)>,
    ready: Vec<Option<Option<(Vec<u8>, u32)>>>,
    free_syms: Vec<Vec<u16>>,
    free_out: Vec<Vec<u8>>,
    scanner_done: bool,
    failed: bool,
    taken: usize,
    issued: usize,
    stats: Bz2lStats,
}

/// Serial-scanner architecture upgraded with AVX2 discovery + L1d-budgeted 2L-Adaptive Huffman
/// scanning on the single scanner thread, feeding `workers` BWT worker threads.
/// Isolates how much cheaper serial entropy alone moves `BZ`'s starvation ceiling!
pub fn decode_bz2l(
    data: &[u8],
    workers: usize,
    slots: usize,
    l1_table_budget: u8,
    mut sink: impl FnMut(&[u8]),
) -> Result<Bz2lStats, Error> {
    let (cexec0, cwait0) = thread_schedstat_ns();
    let k = Kernels::detect();
    let slots = slots.max(workers * 2).max(4);
    let workers = workers.max(1);

    // Quick discovery of block candidates so the single scanner can pair consecutive blocks
    let dt0 = Instant::now();
    let mut cand_bits = Vec::new();
    let mut cold = 0u64;
    find_m3_avx2_2b(data, 0, data.len(), &mut cand_bits, &mut cold);
    let disc_ns = dt0.elapsed().as_nanos() as u64;

    let shared = Mutex::new(Bz2lShared {
        jobs: VecDeque::new(),
        ready: Vec::new(),
        free_syms: Vec::new(),
        free_out: Vec::new(),
        scanner_done: false,
        failed: false,
        taken: 0,
        issued: 0,
        stats: Bz2lStats {
            discovery_ns: disc_ns,
            ..Default::default()
        },
    });
    let cv_job = Condvar::new();
    let cv_slot = Condvar::new();
    let cv_ready = Condvar::new();
    let stop = AtomicBool::new(false);

    // Stream metadata needed for exact combined CRC verification
    struct StreamEnd {
        after_block: usize,
        stored_crc: u32,
    }
    let stream_ends: Mutex<Vec<StreamEnd>> = Mutex::new(Vec::new());

    let mut emitted = 0usize;
    let ok = std::thread::scope(|s| {
        // 1. Single upgraded scanner thread (2L-Adaptive interleaved Huffman!)
        let sh = &shared;
        let cv_j = &cv_job;
        let cv_s = &cv_slot;
        let cv_r = &cv_ready;
        let stp = &stop;
        let se = &stream_ends;
        let cbits = &cand_bits;
        s.spawn(move || {
            let (sex0, sw0) = thread_schedstat_ns();
            let mut ts = TwoLaneScratch::default();
            let mut bit = 0u64;
            let mut first = true;
            let mut blk_idx = 0usize;
            let mut local_2l = 0u64;
            let len_bits = data.len() as u64 * 8;

            let mut push_job = |sym: Symbols, idx: usize| -> bool {
                let mut g = sh.lock().unwrap();
                while g.issued - g.taken >= slots && !stp.load(Ordering::Acquire) {
                    g = cv_s.wait(g).unwrap();
                }
                if stp.load(Ordering::Acquire) {
                    return false;
                }
                if g.ready.len() <= idx {
                    g.ready.resize_with(idx + 1, || None);
                }
                g.jobs.push_back((idx, sym));
                g.issued += 1;
                drop(g);
                cv_j.notify_one();
                true
            };

            let mut take_syms = || -> Vec<u16> {
                let mut g = sh.lock().unwrap();
                g.free_syms.pop().unwrap_or_default()
            };

            let failed = 'scan: loop {
                if stp.load(Ordering::Acquire) {
                    break false;
                }
                let at = (bit / 8) as usize;
                if at == data.len() && !first {
                    break false;
                }
                let level = match data.get(at..at + 4) {
                    Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                    _ => break true,
                };
                first = false;
                bit += 32;
                loop {
                    if stp.load(Ordering::Acquire) {
                        break 'scan false;
                    }
                    match read48(data, bit) {
                        Some(END_MAGIC) => {
                            let mut br = Bits::at(data, bit);
                            match block::read_item(&mut br, level, Vec::new()) {
                                Ok(Item::End(stored))
                                    if !br.overran() && br.bit_pos() <= len_bits =>
                                {
                                    se.lock().unwrap().push(StreamEnd {
                                        after_block: blk_idx,
                                        stored_crc: stored,
                                    });
                                    bit = br.bit_pos().div_ceil(8) * 8;
                                    break;
                                }
                                _ => break 'scan true,
                            }
                        }
                        Some(BLOCK_MAGIC) => {
                            // Try to look ahead to the next discovered candidate in the same stream for 2L pairing!
                            let next_cand = if l1_table_budget > 0 {
                                cbits
                                    .binary_search(&bit)
                                    .ok()
                                    .and_then(|pos| cbits.get(pos + 1).copied())
                                    .filter(|&nb| header_level(data, nb).is_none())
                            } else {
                                None
                            };

                            if let Some(bit_b) = next_cand {
                                let ha = certify_header(data, bit, level, &mut ts.a, &mut ts.hdr_a);
                                let hb =
                                    certify_header(data, bit_b, level, &mut ts.b, &mut ts.hdr_b);
                                if matches!(ha, Ok(CertResult::Block))
                                    && matches!(hb, Ok(CertResult::Block))
                                    && ts.hdr_a.active_tables + ts.hdr_b.active_tables
                                        <= l1_table_budget
                                    && ts.hdr_a.n_sel >= RUNT_SEL_MAX as usize
                                    && ts.hdr_b.n_sel >= RUNT_SEL_MAX as usize
                                {
                                    let sa = take_syms();
                                    let sb = take_syms();
                                    let out = decode_two_certified_adaptive(
                                        data,
                                        &mut ts,
                                        sa,
                                        sb,
                                        l1_table_budget,
                                    );
                                    if out.used_two_lane {
                                        local_2l += 1;
                                    }
                                    match (out.a, out.b) {
                                        (Ok((sym_a, end_a)), Ok((sym_b, end_b)))
                                            if end_a == bit_b =>
                                        {
                                            if !push_job(sym_a, blk_idx) {
                                                break 'scan false;
                                            }
                                            blk_idx += 1;
                                            if !push_job(sym_b, blk_idx) {
                                                break 'scan false;
                                            }
                                            blk_idx += 1;
                                            bit = end_b;
                                            continue;
                                        }
                                        (Ok((sym_a, end_a)), _) => {
                                            // `bit_b` was a false positive inside block A; still keep exact A!
                                            if !push_job(sym_a, blk_idx) {
                                                break 'scan false;
                                            }
                                            blk_idx += 1;
                                            bit = end_a;
                                            continue;
                                        }
                                        _ => break 'scan true,
                                    }
                                }
                            }
                            // Standard single-block scan
                            let mut br = Bits::at(data, bit);
                            let sa = take_syms();
                            match block::read_item_with_scratch(&mut br, level, sa, &mut ts.a) {
                                Ok(Item::Block(sym)) if !br.overran() => {
                                    bit = br.bit_pos();
                                    if !push_job(sym, blk_idx) {
                                        break 'scan false;
                                    }
                                    blk_idx += 1;
                                }
                                _ => break 'scan true,
                            }
                        }
                        _ => break 'scan true,
                    }
                }
            };

            let (sex1, sw1) = thread_schedstat_ns();
            let mut g = sh.lock().unwrap();
            g.scanner_done = true;
            if failed {
                g.failed = true;
            }
            g.stats.scanner_exec_ns = sex1.saturating_sub(sex0);
            g.stats.scanner_wait_ns = sw1.saturating_sub(sw0);
            g.stats.pairs_used_2l = local_2l;
            drop(g);
            cv_j.notify_all();
            cv_r.notify_all();
        });

        // 2. W worker threads
        for _ in 0..workers {
            let sh = &shared;
            let cv_j = &cv_job;
            let cv_r = &cv_ready;
            let stp = &stop;
            s.spawn(move || {
                let (wex0, ww0) = thread_schedstat_ns();
                let mut idle_ns = 0u64;
                let mut scratch = Scratch::<bwt::OpenCells>::default();
                loop {
                    let (job, given_out) = {
                        let mut g = sh.lock().unwrap();
                        loop {
                            if stp.load(Ordering::Acquire) {
                                break (None, None);
                            }
                            if let Some(j) = g.jobs.pop_front() {
                                let out = g.free_out.pop();
                                break (Some(j), out);
                            }
                            if g.scanner_done {
                                break (None, None);
                            }
                            let wt = Instant::now();
                            g = cv_j.wait(g).unwrap();
                            idle_ns += wt.elapsed().as_nanos() as u64;
                        }
                    };
                    let Some((idx, mut sym)) = job else {
                        break;
                    };
                    let crc = sym.crc;
                    let mut ret_syms: Option<Vec<u16>> = None;
                    let res = decode_owned(&mut sym, k, &mut scratch, |n, s| {
                        ret_syms = Some(s);
                        let mut v = given_out.unwrap_or_default();
                        v.reserve(n.saturating_sub(v.len()));
                        v
                    });
                    let mut g = sh.lock().unwrap();
                    if let Some(sv) = ret_syms {
                        if g.free_syms.len() < slots {
                            g.free_syms.push(sv);
                        }
                    }
                    g.ready[idx] = Some(res.ok().map(|v| (v, crc)));
                    drop(g);
                    cv_r.notify_all();
                }
                let (wex1, ww1) = thread_schedstat_ns();
                let mut g = sh.lock().unwrap();
                g.stats.worker_exec_ns += wex1.saturating_sub(wex0);
                g.stats.worker_wait_ns += ww1.saturating_sub(ww0);
                g.stats.worker_idle_ns += idle_ns;
            });
        }

        // 3. Ordered delivery on calling thread
        let mut next_blk = 0usize;
        let mut combined = 0u32;
        let mut end_idx = 0usize;
        let ok = loop {
            let item = {
                let mut g = shared.lock().unwrap();
                loop {
                    if next_blk < g.ready.len() {
                        if let Some(r) = g.ready[next_blk].take() {
                            break Some(r);
                        }
                    }
                    if g.scanner_done && next_blk >= g.issued {
                        break None;
                    }
                    if g.failed {
                        break Some(None);
                    }
                    g = cv_ready.wait(g).unwrap();
                }
            };
            match item {
                Some(Some((bytes, crc))) => {
                    // Check stream end boundary BEFORE applying this block's CRC if an empty stream preceded it
                    loop {
                        let se = stream_ends.lock().unwrap();
                        if let Some(e) = se.get(end_idx) {
                            if e.after_block == next_blk {
                                if e.stored_crc != combined {
                                    stop.store(true, Ordering::Release);
                                    cv_job.notify_all();
                                    cv_slot.notify_all();
                                    break;
                                }
                                combined = 0;
                                end_idx += 1;
                                continue;
                            }
                        }
                        break;
                    }
                    if stop.load(Ordering::Acquire) {
                        break false;
                    }
                    combined = combined.rotate_left(1) ^ crc;
                    emitted += bytes.len();
                    sink(&bytes);
                    next_blk += 1;
                    let mut g = shared.lock().unwrap();
                    g.taken = next_blk;
                    if g.free_out.len() < slots {
                        g.free_out.push(bytes);
                    }
                    drop(g);
                    cv_slot.notify_one();
                }
                Some(None) => {
                    stop.store(true, Ordering::Release);
                    cv_job.notify_all();
                    cv_slot.notify_all();
                    break false;
                }
                None => {
                    // Verify trailing stream end(s)
                    let g = shared.lock().unwrap();
                    if g.failed {
                        break false;
                    }
                    let se = stream_ends.lock().unwrap();
                    let mut crc_ok = true;
                    while let Some(e) = se.get(end_idx) {
                        if e.after_block != next_blk || e.stored_crc != combined {
                            crc_ok = false;
                            break;
                        }
                        combined = 0;
                        end_idx += 1;
                    }
                    break crc_ok && end_idx == se.len();
                }
            }
        };
        stop.store(true, Ordering::Release);
        cv_job.notify_all();
        cv_slot.notify_all();
        ok
    });

    let (cexec1, cwait1) = thread_schedstat_ns();
    let mut stats = shared.lock().unwrap().stats;
    stats.caller_exec_ns = cexec1.saturating_sub(cexec0);
    stats.caller_wait_ns = cwait1.saturating_sub(cwait0);

    if ok {
        Ok(stats)
    } else {
        stats.fallback = true;
        let bytes = decode_parallel(data, workers)?;
        if emitted < bytes.len() {
            sink(&bytes[emitted..]);
        }
        Ok(stats)
    }
}
