//! 100% safe (`#![forbid(unsafe_code)]`) persistent worker pool for direct A/B comparison
//! against `src/reusable.rs`'s B5-audited scoped direct-placement pool.
//!
//! Keeps persistent worker threads, per-worker `Decoder` (`Scratch<OpenCells>`, `ScanScratch`,
//! `SymBuf`), per-worker `Buffer` (`Program`, `pre`, `runs`), a warm reusable compressed-input
//! buffer, and recycled block-output `Vec<u8>` buffers across decodes.
//!
//! Because `#![forbid(unsafe_code)]` forbids erasing stack lifetimes across `'static` worker
//! threads, multi-block calls copy compressed `data` into a warm reused `Arc<Vec<u8>>` and
//! copy decoded blocks in order from recycled block buffers into the caller's `&mut Vec<u8>`
//! or `&mut [u8]` (single-block calls still run inline on the calling thread with zero copy
//! and zero worker wakeup).
#![forbid(unsafe_code)]

use crate::placed::contiguous::{self, Buffer, Decoder, Plan, MAX_BLOCKS};
use crate::placed::WINDOW_PER_WORKER;
use crate::pooled::{find_blocks, header_level, last_probe};
use crate::reusable::DecodeSliceError;
use crate::{decode_routed_block_compact, open, stream, Error, Kernels, Scratch};
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

struct JobBatch {
    input: Arc<Vec<u8>>,
    bits: Arc<Vec<u64>>,
    levels: Arc<Vec<u32>>,
    k: Kernels,
    next: usize,
    taken: usize,
    total: usize,
    window: usize,
    active_workers: usize,
    failed: bool,
    cancelled: bool,
    ready: BTreeMap<usize, (Plan, Vec<u8>)>,
    free_out: Vec<Vec<u8>>,
}

struct SafeCtrl {
    generation: u64,
    batch: Option<JobBatch>,
    running_workers: usize,
    shutdown: bool,
}

struct SafeShared {
    ctrl: Mutex<SafeCtrl>,
    work_cv: Condvar,
    reader_cv: Condvar,
    done_cv: Condvar,
}

struct TruncateOnDrop<'a> {
    out: &'a mut Vec<u8>,
    initial_len: usize,
    committed: bool,
}

impl Drop for TruncateOnDrop<'_> {
    fn drop(&mut self) {
        if !self.committed {
            self.out.truncate(self.initial_len);
        }
    }
}

struct ScrubSliceOnDrop<'a> {
    dst: &'a mut [u8],
    dirty: usize,
    committed: bool,
}

impl Drop for ScrubSliceOnDrop<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let n = self.dirty.min(self.dst.len());
            self.dst[..n].fill(0);
        }
    }
}

/// 100% safe persistent worker pool keeping threads, scratch memory, and recycled buffers
/// alive across decodes.
pub struct SafeParallelDecoder {
    threads: usize,
    kernels: Kernels,
    primary: Decoder,
    primary_buf: Buffer,
    input_buf: Vec<u8>,
    free_out: Vec<Vec<u8>>,
    shared: Option<Arc<SafeShared>>,
    handles: Vec<JoinHandle<()>>,
    seq_scratch: Option<Scratch<open::SeqRouted>>,
}

impl SafeParallelDecoder {
    pub fn new(threads: usize) -> Self {
        Self::with_kernels(threads, Kernels::detect())
    }

    pub fn with_kernels(threads: usize, kernels: Kernels) -> Self {
        let threads = threads.max(1);
        let mut handles = Vec::new();
        let shared = if threads > 1 {
            let s = Arc::new(SafeShared {
                ctrl: Mutex::new(SafeCtrl {
                    generation: 0,
                    batch: None,
                    running_workers: 0,
                    shutdown: false,
                }),
                work_cv: Condvar::new(),
                reader_cv: Condvar::new(),
                done_cv: Condvar::new(),
            });
            for i in 0..(threads - 1) {
                let s = Arc::clone(&s);
                let h = std::thread::Builder::new()
                    .name(format!("mibz2-safe-pool-{}", i + 1))
                    .spawn(move || worker_loop(s, i + 1))
                    .expect("spawn safe pool worker");
                handles.push(h);
            }
            Some(s)
        } else {
            None
        };
        Self {
            threads,
            kernels,
            primary: Decoder::default(),
            primary_buf: Buffer::default(),
            input_buf: Vec::new(),
            free_out: Vec::new(),
            shared,
            handles,
            seq_scratch: None,
        }
    }

    fn scan_bits(data: &[u8]) -> Option<Vec<u64>> {
        (data.len() as u64).checked_mul(8)?;
        let last = last_probe(data.len());
        let mut bits = Vec::new();
        let mut start = 0usize;
        while start < last {
            let end = (start + (64 << 10)).min(last);
            find_blocks(data, start, end, &mut bits);
            if bits.len() > MAX_BLOCKS {
                return None;
            }
            start = end;
        }
        Some(bits)
    }

    fn populate_levels(data: &[u8], bits: &[u64]) -> Vec<u32> {
        let mut level = 9u32;
        bits.iter()
            .map(|&bit| {
                if let Some(l) = header_level(data, bit) {
                    level = l;
                }
                level
            })
            .collect()
    }

    fn fallback_into_vec(&mut self, data: &[u8], out: &mut Vec<u8>) -> Result<usize, Error> {
        let start = out.len();
        let k = self.kernels;
        let s = self
            .seq_scratch
            .get_or_insert_with(Scratch::<open::SeqRouted>::default);
        let mut sc = stream::Scanner::new(stream::SliceSource(data));
        let mut syms = crate::block::SymBuf::default();
        loop {
            match sc.next_compact(syms)? {
                stream::CompactEvent::Block {
                    index,
                    bit,
                    symbols,
                    ..
                } => {
                    decode_routed_block_compact(&symbols, k, s, out).map_err(|kind| Error {
                        kind,
                        block: Some(index),
                        bit: Some(bit),
                    })?;
                    syms = symbols.syms;
                }
                stream::CompactEvent::Done => return Ok(out.len() - start),
            }
        }
    }

    fn fallback_into_slice(
        &mut self,
        data: &[u8],
        dst: &mut [u8],
        dirty: &mut usize,
    ) -> Result<usize, DecodeSliceError> {
        let k = self.kernels;
        let s = self
            .seq_scratch
            .get_or_insert_with(Scratch::<open::SeqRouted>::default);
        let mut sc = stream::Scanner::new(stream::SliceSource(data));
        let mut syms = crate::block::SymBuf::default();
        let mut block_out = Vec::new();
        let mut pos = 0usize;
        loop {
            match sc.next_compact(syms).map_err(DecodeSliceError::Decode)? {
                stream::CompactEvent::Block {
                    index,
                    bit,
                    symbols,
                    ..
                } => {
                    block_out.clear();
                    decode_routed_block_compact(&symbols, k, s, &mut block_out).map_err(
                        |kind| {
                            DecodeSliceError::Decode(Error {
                                kind,
                                block: Some(index),
                                bit: Some(bit),
                            })
                        },
                    )?;
                    if block_out.len() > dst.len() - pos {
                        return Err(DecodeSliceError::BufferTooSmall);
                    }
                    dst[pos..pos + block_out.len()].copy_from_slice(&block_out);
                    pos += block_out.len();
                    *dirty = (*dirty).max(pos);
                    syms = symbols.syms;
                }
                stream::CompactEvent::Done => return Ok(pos),
            }
        }
    }

    /// Run multi-block parallel decode on the safe persistent pool, delivering each completed
    /// block in order to `sink(block_bytes)` (returning `Ok(())` to continue or `Err(too_small)`
    /// to stop early).
    fn run_parallel_blocks<F>(&mut self, data: &[u8], bits: Vec<u64>, mut sink: F) -> Option<bool>
    where
        F: FnMut(&[u8]) -> bool,
    {
        let levels = Self::populate_levels(data, &bits);
        let total = bits.len();
        if total == 1 || self.shared.is_none() {
            // Inline single-thread execution on `self.primary` (zero input copy, zero wakeup).
            let mut plans = vec![None; total];
            let mut tmp = self.free_out.pop().unwrap_or_default();
            let mut ok = true;
            let mut fit = true;
            for i in 0..total {
                let Some(plan) =
                    self.primary
                        .plan(data, bits[i], levels[i], &mut self.primary_buf, self.kernels)
                else {
                    ok = false;
                    break;
                };
                tmp.resize(plan.len, 0);
                match self.primary_buf.finish(&mut tmp[..plan.len], self.kernels) {
                    Some(crc) if crc == plan.crc => {
                        plans[i] = Some(plan);
                        if !sink(&tmp[..plan.len]) {
                            fit = false;
                            break;
                        }
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            self.free_out.push(tmp);
            if !ok {
                return None;
            }
            if !fit {
                return Some(false);
            }
            return contiguous::valid(data, &bits, &plans).then_some(true);
        }

        // Copy compressed input into warm reusable `self.input_buf`.
        self.input_buf.clear();
        self.input_buf.extend_from_slice(data);
        let input_arc = Arc::new(std::mem::take(&mut self.input_buf));
        let bits_arc = Arc::new(bits);
        let levels_arc = Arc::new(levels);
        let bg_workers = (self.threads - 1).min(total);
        let window = (bg_workers + 1) * WINDOW_PER_WORKER;
        let shared = Arc::clone(self.shared.as_ref().unwrap());
        {
            let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
            g.generation = g.generation.wrapping_add(1);
            g.batch = Some(JobBatch {
                input: Arc::clone(&input_arc),
                bits: Arc::clone(&bits_arc),
                levels: Arc::clone(&levels_arc),
                k: self.kernels,
                next: 0,
                taken: 0,
                total,
                window,
                active_workers: bg_workers,
                failed: false,
                cancelled: false,
                ready: BTreeMap::new(),
                free_out: std::mem::take(&mut self.free_out),
            });
        }
        shared.work_cv.notify_all();

        let mut plans = vec![None; total];
        let mut failed = false;
        let mut too_small = false;

        // Calling thread drains completed blocks in order (and helps decode when ready is empty
        // and background workers are fewer than `self.threads`).
        loop {
            let item = {
                let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    let b = g.batch.as_mut().expect("batch active");
                    if b.failed {
                        failed = true;
                        break None;
                    }
                    let want = b.taken;
                    if want == b.total {
                        break None;
                    }
                    if let Some((plan, buf)) = b.ready.remove(&want) {
                        b.taken += 1;
                        shared.work_cv.notify_all();
                        break Some((want, plan, buf));
                    }
                    // Help decode the next block on the calling thread if work is available!
                    if b.next < b.total && b.next - b.taken < b.window {
                        let idx = b.next;
                        b.next += 1;
                        let out_buf = b.free_out.pop().unwrap_or_default();
                        let bit = b.bits[idx];
                        let level = b.levels[idx];
                        let k = b.k;
                        drop(g);
                        let res = decode_one_block(
                            &mut self.primary,
                            &mut self.primary_buf,
                            &input_arc,
                            bit,
                            level,
                            k,
                            out_buf,
                        );
                        g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
                        let b = g.batch.as_mut().expect("batch active");
                        match res {
                            Some((plan, out_buf)) => {
                                b.ready.insert(idx, (plan, out_buf));
                                if idx == b.taken {
                                    shared.reader_cv.notify_one();
                                }
                            }
                            None => {
                                b.failed = true;
                                b.cancelled = true;
                                shared.work_cv.notify_all();
                                failed = true;
                                break None;
                            }
                        }
                        continue;
                    }
                    g = shared.reader_cv.wait(g).unwrap_or_else(|e| e.into_inner());
                }
            };
            let Some((idx, plan, buf)) = item else {
                break;
            };
            plans[idx] = Some(plan);
            let fit = sink(&buf[..plan.len]);
            let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(b) = g.batch.as_mut() {
                if b.free_out.len() < self.threads * WINDOW_PER_WORKER + 4 {
                    b.free_out.push(buf);
                }
                if !fit {
                    too_small = true;
                    b.cancelled = true;
                    shared.work_cv.notify_all();
                    break;
                }
            }
        }

        // Wait for all background workers to leave this batch so we can reclaim `input_buf`
        // and `free_out` with zero reallocation.
        let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = g.batch.as_mut() {
            b.cancelled = true;
        }
        shared.work_cv.notify_all();
        while g.running_workers > 0 {
            g = shared.done_cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
        if let Some(b) = g.batch.take() {
            failed |= b.failed;
            self.free_out = b.free_out;
            for (_, (_, v)) in b.ready.into_iter() {
                if self.free_out.len() < self.threads * WINDOW_PER_WORKER + 4 {
                    self.free_out.push(v);
                }
            }
            drop(b.input);
        }
        drop(g);

        if let Ok(v) = Arc::try_unwrap(input_arc) {
            self.input_buf = v;
        }
        if failed {
            return None;
        }
        if too_small {
            return Some(false);
        }
        contiguous::valid(data, &bits_arc, &plans).then_some(true)
    }

    /// Decode into a caller-supplied `&mut Vec<u8>` (0-unsafe, zero `memset` on repeat calls).
    /// Truncates back to `initial_len` on ANY error or panic unwind.
    pub fn decode_into(&mut self, data: &[u8], out: &mut Vec<u8>) -> Result<usize, Error> {
        let start = out.len();
        let mut guard = TruncateOnDrop {
            out,
            initial_len: start,
            committed: false,
        };
        if let Some(bits) = Self::scan_bits(data) {
            if bits.is_empty() {
                if contiguous::valid(data, &[], &[]) {
                    guard.committed = true;
                    return Ok(0);
                }
            } else {
                let mut written = 0usize;
                let ok = self.run_parallel_blocks(data, bits, |blk| {
                    guard.out.extend_from_slice(blk);
                    written += blk.len();
                    true
                });
                if ok == Some(true) {
                    guard.committed = true;
                    return Ok(written);
                }
            }
        }
        guard.out.truncate(start);
        let n = self.fallback_into_vec(data, guard.out)?;
        guard.committed = true;
        Ok(n)
    }

    /// Decode into a caller-supplied `&mut [u8]` (0-unsafe, zero `memset` on repeat calls).
    /// Scrubs dirty bytes to zero on ANY error or `BufferTooSmall`.
    pub fn decode_into_slice(
        &mut self,
        data: &[u8],
        dst: &mut [u8],
    ) -> Result<usize, DecodeSliceError> {
        let mut guard = ScrubSliceOnDrop {
            dst,
            dirty: 0,
            committed: false,
        };
        if let Some(bits) = Self::scan_bits(data) {
            if bits.is_empty() {
                if contiguous::valid(data, &[], &[]) {
                    guard.committed = true;
                    return Ok(0);
                }
            } else {
                let mut pos = 0usize;
                let res = self.run_parallel_blocks(data, bits, |blk| {
                    if blk.len() > guard.dst.len() - pos {
                        return false;
                    }
                    guard.dst[pos..pos + blk.len()].copy_from_slice(blk);
                    pos += blk.len();
                    guard.dirty = pos;
                    true
                });
                match res {
                    Some(true) => {
                        guard.committed = true;
                        return Ok(pos);
                    }
                    Some(false) => {
                        return Err(DecodeSliceError::BufferTooSmall);
                    }
                    None => {
                        guard.dst[..guard.dirty].fill(0);
                        guard.dirty = 0;
                    }
                }
            }
        }
        let n = self.fallback_into_slice(data, guard.dst, &mut guard.dirty)?;
        guard.committed = true;
        Ok(n)
    }
}

impl Drop for SafeParallelDecoder {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.as_ref() {
            {
                let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
                g.shutdown = true;
            }
            shared.work_cv.notify_all();
        }
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

fn decode_one_block(
    decoder: &mut Decoder,
    buf: &mut Buffer,
    data: &[u8],
    bit: u64,
    level: u32,
    k: Kernels,
    mut out: Vec<u8>,
) -> Option<(Plan, Vec<u8>)> {
    let plan = decoder.plan(data, bit, level, buf, k)?;
    if out.len() < plan.len {
        out.resize(plan.len, 0);
    }
    let crc = buf.finish(&mut out[..plan.len], k)?;
    if crc != plan.crc {
        return None;
    }
    Some((plan, out))
}

fn worker_loop(shared: Arc<SafeShared>, worker_id: usize) {
    let mut decoder = Decoder::default();
    let mut buf = Buffer::default();
    let mut seen_gen = 0u64;
    loop {
        let (input, bits, levels, k) = {
            let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if g.shutdown {
                    return;
                }
                if g.generation != seen_gen {
                    let taken = g.batch.as_ref().and_then(|b| {
                        (!b.cancelled && !b.failed && worker_id <= b.active_workers).then(|| {
                            (
                                Arc::clone(&b.input),
                                Arc::clone(&b.bits),
                                Arc::clone(&b.levels),
                                b.k,
                            )
                        })
                    });
                    if let Some(job) = taken {
                        seen_gen = g.generation;
                        g.running_workers += 1;
                        break job;
                    }
                }
                g = shared.work_cv.wait(g).unwrap_or_else(|e| e.into_inner());
            }
        };

        let panicked = catch_unwind(AssertUnwindSafe(|| loop {
            let job = {
                let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    let Some(b) = g.batch.as_mut() else {
                        break None;
                    };
                    if b.cancelled || b.failed || b.next >= b.total {
                        break None;
                    }
                    if b.next - b.taken < b.window {
                        let idx = b.next;
                        b.next += 1;
                        let out_buf = b.free_out.pop().unwrap_or_default();
                        break Some((idx, out_buf));
                    }
                    g = shared.work_cv.wait(g).unwrap_or_else(|e| e.into_inner());
                }
            };
            let Some((idx, out_buf)) = job else {
                break;
            };
            let res = decode_one_block(
                &mut decoder,
                &mut buf,
                &input,
                bits[idx],
                levels[idx],
                k,
                out_buf,
            );
            let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
            let Some(b) = g.batch.as_mut() else {
                break;
            };
            match res {
                Some((plan, out_buf)) => {
                    b.ready.insert(idx, (plan, out_buf));
                    if idx == b.taken {
                        shared.reader_cv.notify_one();
                    }
                }
                None => {
                    b.failed = true;
                    b.cancelled = true;
                    shared.reader_cv.notify_one();
                    shared.work_cv.notify_all();
                    break;
                }
            }
        }))
        .is_err();

        drop(input);
        drop(bits);
        drop(levels);
        let mut g = shared.ctrl.lock().unwrap_or_else(|e| e.into_inner());
        if panicked {
            if let Some(b) = g.batch.as_mut() {
                b.failed = true;
                b.cancelled = true;
            }
            shared.reader_cv.notify_one();
            shared.work_cv.notify_all();
        }
        g.running_workers -= 1;
        if g.running_workers == 0 {
            shared.done_cv.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    fn bzip2(raw: &[u8], level: &str) -> Vec<u8> {
        let mut child = Command::new("bzip2")
            .args([level, "-c"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn bzip2");
        child.stdin.take().unwrap().write_all(raw).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        out.stdout
    }

    #[test]
    fn safe_pool_exact_and_error_safe() {
        let raw: Vec<u8> = (0..380_000)
            .map(|i| b"the quick brown fox jumps over the lazy dog\n"[i % 44])
            .collect();
        let bz = bzip2(&raw, "-1");
        let empty_bz = bzip2(&[], "-9");

        let mut bad_crc = bz.clone();
        let n = bad_crc.len();
        bad_crc[n - 2] ^= 0x01;

        let mut bad_mid = bz.clone();
        bad_mid[n / 2] ^= 0xFF;

        for threads in [1, 4] {
            let mut dec = SafeParallelDecoder::new(threads);
            let mut v = Vec::new();
            let mut s = vec![0xAAu8; raw.len() + 32];

            // Valid repeat decodes
            for _ in 0..2 {
                v.clear();
                v.extend_from_slice(b"PRE");
                assert_eq!(dec.decode_into(&bz, &mut v).unwrap(), raw.len());
                assert_eq!(&v[..3], b"PRE");
                assert_eq!(&v[3..], raw.as_slice());

                assert_eq!(dec.decode_into_slice(&bz, &mut s).unwrap(), raw.len());
                assert_eq!(&s[..raw.len()], raw.as_slice());

                v.clear();
                assert_eq!(dec.decode_into(&empty_bz, &mut v).unwrap(), 0);
                assert!(v.is_empty());
            }

            // Adversarial errors never expose unverified bytes
            for bad in [&bad_crc, &bad_mid, &bz[..bz.len() - 5].to_vec()] {
                let want = crate::decode(bad).unwrap_err();
                v.clear();
                v.extend_from_slice(b"KEEP");
                assert_eq!(dec.decode_into(bad, &mut v).unwrap_err(), want);
                assert_eq!(v.as_slice(), b"KEEP");

                s.fill(0xEE);
                assert_eq!(
                    dec.decode_into_slice(bad, &mut s).unwrap_err(),
                    DecodeSliceError::Decode(want)
                );
                assert!(!s.windows(32).any(|w| w == &raw[..32]));
            }

            // BufferTooSmall scrubs written prefix
            let mut short = vec![0xEEu8; raw.len() / 2];
            assert_eq!(
                dec.decode_into_slice(&bz, &mut short).unwrap_err(),
                DecodeSliceError::BufferTooSmall
            );
            assert!(!short.windows(32).any(|w| w == &raw[..32]));
        }
    }
}
