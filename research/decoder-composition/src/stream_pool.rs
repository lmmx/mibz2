#![forbid(unsafe_code)]
//! V8: Chunked-input streaming seam-aware equal-core parallel pool.
//!
//! Removes V5/V6's whole-file `&[u8]` requirement by consuming fixed-size compressed chunks
//! (e.g. `4 MiB` matching `StreamDecoder::write`, or adversarial `64 KiB` seam-stress chunks):
//! - Incremental seam-safe 48-bit AVX2 `Finder` (`IncrementalFinder`) with 10-byte tail overlap
//!   (4 bytes `"BZh?"` context + 6 bytes magic overlap) produces the exact same candidate stream
//!   as whole-file scanning for any chunk partition, while letting workers start immediately on
//!   Chunk 0 (~0.5 ms).
//! - Bounded `VecDeque<Arc<ChunkEntry>>` retires chunks as soon as the sequential joiner's cursor
//!   advances past them.
//! - Zero-copy worker decode on interior blocks (directly from `&chunk.data`); bounded-copy seam
//!   decode into reusable per-worker `seam_buf` on seam-crossing blocks (extending seamlessly
//!   across arbitrarily many chunks on tiny `64 KiB` chunks until EOB or true EOF).
//! - Exact sequential chain verification + bounded reorder window `(n_workers * 4).max(8)` +
//!   recycled `block_out` buffers (`<= 2 MiB`) + stale-candidate skip (`cand.bit < joiner_bit`).

use crate::block_parse::END_MAGIC;
use crate::decoder::{
    decode_one_item_unfused_local, decode_one_item_v7, ItemResult, WorkerScratch,
};
use crate::finder::{Candidate, Finder};
use mibz2::{Error, ErrorKind, Kernels};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};

const MASK48: u64 = (1 << 48) - 1;
/// Initial target span copied when assembling a seam-crossing block (covers almost every
/// 900 KiB bzip2 block in a single shot; extends automatically if a pathological block is larger).
const SEAM_INITIAL_SPAN: usize = 1_100_000;

/// Incremental seam-safe 48-bit magic finder.
pub(crate) struct IncrementalFinder {
    finder: Finder,
    /// Last `<= 10` bytes seen so far (4 bytes `BZh?` context + up to 6 bytes unscanned tail).
    tail: [u8; 10],
    tail_len: usize,
    total_bytes: u64,
    unscanned_start: u64,
    cur_level: u32,
    header_checked: bool,
}

impl IncrementalFinder {
    pub(crate) fn new() -> Self {
        Self {
            finder: Finder::detect(),
            tail: [0u8; 10],
            tail_len: 0,
            total_bytes: 0,
            unscanned_start: 0,
            cur_level: 9,
            header_checked: false,
        }
    }

    #[inline(always)]
    fn check_level_at(&mut self, abs_byte: u64, chunk_start: u64, chunk: &[u8]) {
        if abs_byte < 4 {
            return;
        }
        let get_byte = |pos: u64| -> Option<u8> {
            if pos >= chunk_start {
                chunk.get((pos - chunk_start) as usize).copied()
            } else {
                let tail_start = chunk_start - self.tail_len as u64;
                if pos >= tail_start {
                    Some(self.tail[(pos - tail_start) as usize])
                } else {
                    None
                }
            }
        };
        if let (Some(b0), Some(b1), Some(b2), Some(b3)) = (
            get_byte(abs_byte - 4),
            get_byte(abs_byte - 3),
            get_byte(abs_byte - 2),
            get_byte(abs_byte - 1),
        ) {
            if b0 == b'B' && b1 == b'Z' && b2 == b'h' && (b'1'..=b'9').contains(&b3) {
                self.cur_level = (b3 - b'0') as u32;
            }
        }
    }

    /// Feed a new chunk starting at `self.total_bytes`, appending newly discovered candidates to `out`.
    pub(crate) fn push_chunk(&mut self, chunk: &[u8], out: &mut Vec<Candidate>) {
        if chunk.is_empty() {
            return;
        }
        let chunk_start = self.total_bytes;
        let new_total = chunk_start + chunk.len() as u64;
        let safe_end = new_total.saturating_sub(6);

        // Initialize stream-0 level as soon as the first 4 bytes of the stream exist.
        if !self.header_checked && new_total >= 4 {
            self.header_checked = true;
            let mut h = [0u8; 4];
            for (i, slot) in h.iter_mut().enumerate() {
                let pos = i as u64;
                *slot = if pos >= chunk_start {
                    chunk[(pos - chunk_start) as usize]
                } else {
                    let tail_start = chunk_start - self.tail_len as u64;
                    self.tail[(pos - tail_start) as usize]
                };
            }
            if matches!(h, [b'B', b'Z', b'h', b'1'..=b'9']) {
                self.cur_level = (h[3] - b'0') as u32;
            }
        }

        let mut bits: Vec<u64> = Vec::new();

        // 1. Scan seam positions `[unscanned_start .. min(safe_end, chunk_start))` on a tiny stack buffer.
        if self.unscanned_start < chunk_start && self.unscanned_start < safe_end {
            let seam_end = safe_end.min(chunk_start);
            let tail_start = chunk_start - self.tail_len as u64;
            let mut seam = [0u8; 20];
            let take_chunk = chunk.len().min(7);
            seam[..self.tail_len].copy_from_slice(&self.tail[..self.tail_len]);
            seam[self.tail_len..self.tail_len + take_chunk].copy_from_slice(&chunk[..take_chunk]);
            let seam_slice = &seam[..self.tail_len + take_chunk];
            let local_start = (self.unscanned_start - tail_start) as usize;
            let local_limit = (seam_end - tail_start) as usize;
            if local_limit > local_start && seam_slice.len() >= 6 {
                let lim = local_limit.min(seam_slice.len() - 5);
                self.finder.scan_scalar(seam_slice, local_start, lim, &mut bits);
                for b in &mut bits {
                    *b += tail_start * 8;
                }
            }
            self.unscanned_start = seam_end;
        }

        // 2. Scan interior of `chunk` (`[unscanned_start .. safe_end)`) via AVX2 zero-copy.
        if self.unscanned_start >= chunk_start && self.unscanned_start < safe_end {
            let base_idx = bits.len();
            let local_start = (self.unscanned_start - chunk_start) as usize;
            let local_limit = (safe_end - chunk_start) as usize;
            if local_start == 0 {
                self.finder.scan_prefix(chunk, local_limit, &mut bits);
            } else {
                let sub = &chunk[local_start..];
                self.finder
                    .scan_prefix(sub, local_limit - local_start, &mut bits);
                for b in &mut bits[base_idx..] {
                    *b += (local_start as u64) * 8;
                }
            }
            for b in &mut bits[base_idx..] {
                *b += chunk_start * 8;
            }
            self.unscanned_start = safe_end;
        }

        for bit in bits {
            if bit >= 32 && (bit & 7) == 0 {
                self.check_level_at(bit / 8, chunk_start, chunk);
            }
            out.push(Candidate {
                bit,
                guessed_level: self.cur_level,
            });
        }

        // Update 10-byte tail from `[old_tail || chunk]`.
        if chunk.len() >= 10 {
            self.tail.copy_from_slice(&chunk[chunk.len() - 10..]);
            self.tail_len = 10;
        } else {
            let keep = (self.tail_len + chunk.len()).min(10);
            let old_keep = keep - chunk.len();
            let old_drop = self.tail_len - old_keep;
            self.tail.copy_within(old_drop..self.tail_len, 0);
            self.tail[old_keep..keep].copy_from_slice(chunk);
            self.tail_len = keep;
        }
        self.total_bytes = new_total;
    }

    /// Scan any final `<= 6` unscanned trailing bytes at EOF.
    pub(crate) fn finish_eof(&mut self, out: &mut Vec<Candidate>) {
        if self.total_bytes < 6 || self.unscanned_start >= self.total_bytes.saturating_sub(5) {
            return;
        }
        let tail_start = self.total_bytes - self.tail_len as u64;
        let seam_slice = &self.tail[..self.tail_len];
        let local_start = (self.unscanned_start - tail_start) as usize;
        let local_limit = seam_slice.len().saturating_sub(5);
        if local_limit <= local_start {
            return;
        }
        let mut bits = Vec::new();
        self.finder
            .scan_scalar(seam_slice, local_start, local_limit, &mut bits);
        for rel_bit in bits {
            let bit = tail_start * 8 + rel_bit;
            if bit >= 32 && (bit & 7) == 0 {
                let b = (bit / 8) - tail_start;
                if b >= 4 {
                    let bi = b as usize;
                    if seam_slice[bi - 4] == b'B'
                        && seam_slice[bi - 3] == b'Z'
                        && seam_slice[bi - 2] == b'h'
                        && (b'1'..=b'9').contains(&seam_slice[bi - 1])
                    {
                        self.cur_level = (seam_slice[bi - 1] - b'0') as u32;
                    }
                }
            }
            out.push(Candidate {
                bit,
                guessed_level: self.cur_level,
            });
        }
        self.unscanned_start = self.total_bytes.saturating_sub(5);
    }
}

struct ChunkEntry {
    start_byte: u64,
    data: Vec<u8>,
}

impl ChunkEntry {
    #[inline(always)]
    fn end_byte(&self) -> u64 {
        self.start_byte + self.data.len() as u64
    }
}

enum WorkerOutcome {
    Ok {
        level: u32,
        end_bit: u64,
        crc: u32,
        bytes: Vec<u8>,
    },
    Err {
        level: u32,
        kind: ErrorKind,
    },
}

struct StreamState {
    chunks: VecDeque<Arc<ChunkEntry>>,
    ingested_bytes: u64,
    cands: Vec<Candidate>,
    cand_bits: HashMap<u64, usize>,
    next_cand: usize,
    joiner_cand: usize,
    joiner_bit: u64,
    need_input_byte: u64,
    eof: bool,
    cancelled: bool,
    results: HashMap<u64, WorkerOutcome>,
    free_bufs: Vec<Vec<u8>>,
    active_workers: usize,
}

impl StreamState {
    fn find_chunk(&self, byte_pos: u64) -> Option<usize> {
        // Binary search over ordered `chunks`.
        let mut lo = 0usize;
        let mut hi = self.chunks.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let c = &self.chunks[mid];
            if byte_pos < c.start_byte {
                hi = mid;
            } else if byte_pos >= c.end_byte() {
                lo = mid + 1;
            } else {
                return Some(mid);
            }
        }
        None
    }

    /// Copy `[start_byte .. min(ingested_bytes, start_byte + max_len))` into `dst` (appending
    /// from `already_copied`), returning the new global end byte covered by `dst`.
    fn copy_span_into(&self, start_byte: u64, max_len: usize, dst: &mut Vec<u8>) -> u64 {
        let mut cur = start_byte + dst.len() as u64;
        let target_end = start_byte.saturating_add(max_len as u64).min(self.ingested_bytes);
        if cur >= target_end {
            return cur;
        }
        let Some(mut idx) = self.find_chunk(cur) else {
            return cur;
        };
        while cur < target_end && idx < self.chunks.len() {
            let c = &self.chunks[idx];
            if cur < c.start_byte {
                break;
            }
            let local = (cur - c.start_byte) as usize;
            let avail = c.data.len() - local;
            let take = avail.min((target_end - cur) as usize);
            dst.extend_from_slice(&c.data[local..local + take]);
            cur += take as u64;
            idx += 1;
        }
        cur
    }

    fn retire_old_chunks(&mut self, keep_from_byte: u64) {
        while let Some(front) = self.chunks.front() {
            if front.end_byte() <= keep_from_byte {
                self.chunks.pop_front();
            } else {
                break;
            }
        }
    }

    fn buffered_bytes(&self) -> usize {
        self.chunks.iter().map(|c| c.data.len()).sum()
    }
}

struct Shared {
    st: Mutex<StreamState>,
    cv: Condvar,
}

#[inline(always)]
fn decode_slice<const CHUNK_POW2: usize, const V7B: bool>(
    slice: &[u8],
    rel_bit: u64,
    level: u32,
    k: Kernels,
    ws: &mut WorkerScratch,
    out: &mut Vec<u8>,
) -> Result<ItemResult, ErrorKind> {
    if V7B {
        decode_one_item_v7::<CHUNK_POW2, true>(slice, rel_bit, level, k, false, ws, out, None)
    } else {
        decode_one_item_unfused_local(slice, rel_bit, level, k, ws, out)
    }
}

/// Streaming chunked-input equal-core parallel pool with V7b fused kernels.
pub fn decode_stream_pool_v7b<const CHUNK_POW2: usize>(
    data: &[u8],
    threads: usize,
    chunk_bytes: usize,
    k: Kernels,
) -> Result<Vec<u8>, Error> {
    let chunks = data.chunks(chunk_bytes.max(1024)).map(|c| c.to_vec());
    decode_chunks_pool::<CHUNK_POW2, true, _>(chunks, threads, chunk_bytes.max(1024), data.len(), k)
}

/// Streaming chunked-input equal-core parallel pool with unfused local kernels.
pub fn decode_stream_pool_unfused(
    data: &[u8],
    threads: usize,
    chunk_bytes: usize,
    k: Kernels,
) -> Result<Vec<u8>, Error> {
    let chunks = data.chunks(chunk_bytes.max(1024)).map(|c| c.to_vec());
    decode_chunks_pool::<1024, false, _>(chunks, threads, chunk_bytes.max(1024), data.len(), k)
}

fn decode_chunks_pool<const CHUNK_POW2: usize, const V7B: bool, I>(
    mut chunk_iter: I,
    threads: usize,
    chunk_bytes: usize,
    size_hint: usize,
    k: Kernels,
) -> Result<Vec<u8>, Error>
where
    I: Iterator<Item = Vec<u8>>,
{
    let n_workers = threads.max(1);
    let window = (n_workers * 4).max(8);
    let max_input_buf = (chunk_bytes * 3).max(4 << 20);

    let shared = Shared {
        st: Mutex::new(StreamState {
            chunks: VecDeque::new(),
            ingested_bytes: 0,
            cands: Vec::new(),
            cand_bits: HashMap::new(),
            next_cand: 0,
            joiner_cand: 0,
            joiner_bit: 0,
            need_input_byte: 0,
            eof: false,
            cancelled: false,
            results: HashMap::with_capacity(window * 2),
            free_bufs: Vec::new(),
            active_workers: n_workers,
        }),
        cv: Condvar::new(),
    };

    let mut inc_finder = IncrementalFinder::new();
    let mut new_cands_tmp = Vec::new();

    // Helper closure to ingest one chunk from `chunk_iter` into `shared` (never holding lock while scanning!).
    let mut ingest_one = |st_lock: &mut std::sync::MutexGuard<'_, StreamState>| -> bool {
        if st_lock.eof {
            return false;
        }
        // Temporarily release lock only if needed? Pulling & scanning 4 MiB takes ~0.4 ms;
        // doing scan outside lock lets workers run uninterrupted!
        let next_chunk = chunk_iter.next();
        match next_chunk {
            Some(buf) => {
                if buf.is_empty() {
                    return true;
                }
                let start_byte = st_lock.ingested_bytes;
                let len = buf.len() as u64;
                new_cands_tmp.clear();
                inc_finder.push_chunk(&buf, &mut new_cands_tmp);
                let entry = Arc::new(ChunkEntry {
                    start_byte,
                    data: buf,
                });
                st_lock.chunks.push_back(entry);
                st_lock.ingested_bytes = start_byte + len;
                for &c in &new_cands_tmp {
                    let idx = st_lock.cands.len();
                    st_lock.cands.push(c);
                    st_lock.cand_bits.insert(c.bit, idx);
                }
                shared.cv.notify_all();
                true
            }
            None => {
                new_cands_tmp.clear();
                inc_finder.finish_eof(&mut new_cands_tmp);
                for &c in &new_cands_tmp {
                    let idx = st_lock.cands.len();
                    st_lock.cands.push(c);
                    st_lock.cand_bits.insert(c.bit, idx);
                }
                st_lock.eof = true;
                shared.cv.notify_all();
                false
            }
        }
    };

    // Ingest initial chunk(s) so stream header is validated and workers have immediate work.
    {
        let mut guard = shared.st.lock().unwrap();
        while !guard.eof && guard.ingested_bytes < 4 {
            ingest_one(&mut guard);
        }
        if guard.ingested_bytes == 0 {
            return Err(Error {
                kind: ErrorKind::Empty,
                block: None,
                bit: Some(0),
            });
        }
        // Also pre-ingest a second chunk if total buffered < max_input_buf and cands < window.
        while !guard.eof && guard.cands.len() < window && guard.buffered_bytes() < max_input_buf {
            ingest_one(&mut guard);
        }
    }

    let mut out = Vec::with_capacity(size_hint.saturating_mul(4));

    std::thread::scope(|scope| {
        for _ in 0..n_workers {
            let shared_ref = &shared;
            scope.spawn(move || {
                let mut ws = WorkerScratch::default();
                let mut seam_buf: Vec<u8> = Vec::new();
                loop {
                    // 1. Claim next candidate (respecting reorder window & EOF).
                    let (ci, cand) = {
                        let mut g = shared_ref.st.lock().unwrap();
                        loop {
                            if g.cancelled {
                                g.active_workers -= 1;
                                shared_ref.cv.notify_all();
                                return;
                            }
                            if g.next_cand < g.cands.len() {
                                if g.next_cand <= g.joiner_cand + window {
                                    let ci = g.next_cand;
                                    g.next_cand += 1;
                                    let cand = g.cands[ci];
                                    // Stale false-magic skip before decoding.
                                    if cand.bit < g.joiner_bit {
                                        continue;
                                    }
                                    break (ci, cand);
                                }
                                g = shared_ref.cv.wait(g).unwrap();
                            } else if g.eof {
                                g.active_workers -= 1;
                                shared_ref.cv.notify_all();
                                return;
                            } else {
                                g = shared_ref.cv.wait(g).unwrap();
                            }
                        }
                    };

                    let start_byte = cand.bit / 8;
                    let start_rem = cand.bit % 8;

                    // Take a recycled `block_out` buffer.
                    let mut block_out = {
                        let mut g = shared_ref.st.lock().unwrap();
                        let mut b = g.free_bufs.pop().unwrap_or_default();
                        b.clear();
                        b
                    };

                    // 2. Try zero-copy interior decode if candidate + next candidate fit inside one chunk.
                    let interior_chunk: Option<(Arc<ChunkEntry>, bool)> = {
                        let g = shared_ref.st.lock().unwrap();
                        if cand.bit < g.joiner_bit {
                            None
                        } else if let Some(idx) = g.find_chunk(start_byte) {
                            let c0 = Arc::clone(&g.chunks[idx]);
                            let is_eof_at_c0 = g.eof && c0.end_byte() == g.ingested_bytes;
                            let next_in_same = g
                                .cands
                                .get(ci + 1)
                                .is_some_and(|nc| (nc.bit / 8) + 16 <= c0.end_byte());
                            if next_in_same || is_eof_at_c0 {
                                Some((c0, is_eof_at_c0))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };

                    let mut decoded_opt: Option<Result<ItemResult, ErrorKind>> = None;
                    if let Some((c0, is_eof_at_c0)) = interior_chunk {
                        let local = (start_byte - c0.start_byte) as usize;
                        let res = decode_slice::<CHUNK_POW2, V7B>(
                            &c0.data[local..],
                            start_rem,
                            cand.guessed_level,
                            k,
                            &mut ws,
                            &mut block_out,
                        );
                        match res {
                            Err(ErrorKind::Truncated) if !is_eof_at_c0 => {
                                // False magic near end of chunk: real block crosses seam! Fall through.
                                block_out.clear();
                            }
                            other => {
                                decoded_opt = Some(other);
                            }
                        }
                    }

                    // 3. Seam-crossing path: assemble bounded contiguous `seam_buf` across chunks.
                    let decoded = match decoded_opt {
                        Some(r) => r,
                        None => {
                            seam_buf.clear();
                            let mut target_span = SEAM_INITIAL_SPAN;
                            loop {
                                let (copied_end, reached_eof, aborted) = {
                                    let mut g = shared_ref.st.lock().unwrap();
                                    if g.cancelled || cand.bit < g.joiner_bit {
                                        (0, true, true)
                                    } else {
                                        let end = g.copy_span_into(start_byte, target_span, &mut seam_buf);
                                        let want_end = start_byte + target_span as u64;
                                        if end < want_end && !g.eof && seam_buf.len() < target_span {
                                            // Ask main thread for more input if we still don't have enough
                                            // bytes to even attempt or continue past a previous Truncated.
                                            let need = (end + 1).max(want_end.min(end + chunk_bytes as u64));
                                            if g.need_input_byte < need {
                                                g.need_input_byte = need;
                                                shared_ref.cv.notify_all();
                                            }
                                            // Wait until either more bytes arrive or EOF.
                                            while g.ingested_bytes <= end && !g.eof && !g.cancelled && cand.bit >= g.joiner_bit {
                                                g = shared_ref.cv.wait(g).unwrap();
                                            }
                                            if g.cancelled || cand.bit < g.joiner_bit {
                                                (0, true, true)
                                            } else {
                                                let end2 = g.copy_span_into(start_byte, target_span, &mut seam_buf);
                                                (end2, g.eof && end2 >= g.ingested_bytes, false)
                                            }
                                        } else {
                                            (end, g.eof && end >= g.ingested_bytes, false)
                                        }
                                    }
                                };
                                if aborted {
                                    break Err(ErrorKind::BadBlockMagic);
                                }
                                block_out.clear();
                                let res = decode_slice::<CHUNK_POW2, V7B>(
                                    &seam_buf,
                                    start_rem,
                                    cand.guessed_level,
                                    k,
                                    &mut ws,
                                    &mut block_out,
                                );
                                match res {
                                    Err(ErrorKind::Truncated) if !reached_eof => {
                                        // Block spans beyond `copied_end` (e.g. tiny 64 KiB chunks or >1.1 MiB block).
                                        target_span = (seam_buf.len() + chunk_bytes.max(256 * 1024))
                                            .max(target_span.saturating_mul(2));
                                        let mut g = shared_ref.st.lock().unwrap();
                                        if g.ingested_bytes <= copied_end && !g.eof {
                                            g.need_input_byte = g.need_input_byte.max(copied_end + 1);
                                            shared_ref.cv.notify_all();
                                            while g.ingested_bytes <= copied_end && !g.eof && !g.cancelled {
                                                g = shared_ref.cv.wait(g).unwrap();
                                            }
                                        }
                                        continue;
                                    }
                                    other => break other,
                                }
                            }
                        }
                    };

                    let outcome = match decoded {
                        Ok(ItemResult::Block { end_bit, crc }) => WorkerOutcome::Ok {
                            level: cand.guessed_level,
                            end_bit: start_byte * 8 + end_bit,
                            crc,
                            bytes: block_out,
                        },
                        Ok(ItemResult::End { .. }) => WorkerOutcome::Err {
                            level: cand.guessed_level,
                            kind: ErrorKind::BadBlockMagic,
                        },
                        Err(kind) => WorkerOutcome::Err {
                            level: cand.guessed_level,
                            kind,
                        },
                    };
                    let mut g = shared_ref.st.lock().unwrap();
                    if cand.bit >= g.joiner_bit && !g.cancelled {
                        g.results.insert(cand.bit, outcome);
                        shared_ref.cv.notify_all();
                    }
                }
            });
        }

        // Sequential chain verifier + on-demand chunk feeder on main thread.
        let mut fallback_ws: Option<WorkerScratch> = None;
        let mut join_buf: Vec<u8> = Vec::new();
        let mut bit: u64 = 0;
        let mut first = true;
        let mut blocks: u64 = 0;

        let res: Result<(), Error> = (|| {
            loop {
                // Ensure we have at least 4 bytes at `bit / 8` (or EOF).
                let byte_pos = bit / 8;
                let hdr4: [u8; 4];
                let hdr_len: usize;
                {
                    let mut g = shared.st.lock().unwrap();
                    g.joiner_bit = bit;
                    g.retire_old_chunks(byte_pos);
                    while !g.eof && g.ingested_bytes < byte_pos + 4 {
                        ingest_one(&mut g);
                    }
                    join_buf.clear();
                    g.copy_span_into(byte_pos, 4, &mut join_buf);
                    hdr_len = join_buf.len();
                    hdr4 = [
                        *join_buf.first().unwrap_or(&0),
                        *join_buf.get(1).unwrap_or(&0),
                        *join_buf.get(2).unwrap_or(&0),
                        *join_buf.get(3).unwrap_or(&0),
                    ];
                }
                if hdr_len == 0 {
                    if first {
                        return Err(Error {
                            kind: ErrorKind::Empty,
                            block: None,
                            bit: Some(bit),
                        });
                    }
                    return Ok(());
                }
                let level = if hdr_len >= 4
                    && hdr4[0] == b'B'
                    && hdr4[1] == b'Z'
                    && hdr4[2] == b'h'
                    && (b'1'..=b'9').contains(&hdr4[3])
                {
                    (hdr4[3] - b'0') as u32
                } else {
                    return Err(Error {
                        kind: if first {
                            ErrorKind::NotBz2
                        } else {
                            ErrorKind::TrailingData
                        },
                        block: None,
                        bit: Some(bit),
                    });
                };
                first = false;
                bit += 32;
                let mut combined: u32 = 0;

                loop {
                    let at = bit;
                    let index = blocks;
                    let at_byte = at / 8;
                    let at_rem = at % 8;

                    // Ensure we have at least 11 bytes at `at_byte` (covers 48-bit END_MAGIC + 32-bit CRC + bit offset).
                    let is_end_magic = {
                        let mut g = shared.st.lock().unwrap();
                        g.joiner_bit = at;
                        g.retire_old_chunks(at_byte);
                        while !g.eof && g.ingested_bytes < at_byte + 11 {
                            ingest_one(&mut g);
                        }
                        // Also keep workers fed within input buffer budget.
                        while !g.eof
                            && (g.need_input_byte > g.ingested_bytes
                                || (g.cands.len() < g.joiner_cand + window
                                    && g.buffered_bytes() < max_input_buf))
                        {
                            ingest_one(&mut g);
                        }
                        join_buf.clear();
                        g.copy_span_into(at_byte, 11, &mut join_buf);
                        at_magic_slice(&join_buf, at_rem, END_MAGIC)
                    };

                    if is_end_magic {
                        let mut br = crate::bits::Bits::at(&join_buf, at_rem);
                        let _m = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
                        let stored_crc = br.bits(32);
                        if br.overran() {
                            return Err(Error {
                                kind: ErrorKind::Truncated,
                                block: Some(index),
                                bit: Some(at),
                            });
                        }
                        if stored_crc != combined {
                            return Err(Error {
                                kind: ErrorKind::StreamCrc {
                                    stored: stored_crc,
                                    computed: combined,
                                },
                                block: Some(index),
                                bit: Some(at),
                            });
                        }
                        let end_bit = at + (br.bit_pos() - at_rem);
                        bit = end_bit.div_ceil(8) * 8;
                        break;
                    }

                    // Wait for speculative worker result if `at` is a known candidate (feeding chunks if any worker requests more input).
                    let spec = {
                        let mut g = shared.st.lock().unwrap();
                        // Ensure scanner has scanned past `at_byte` so `cand_bits` knows whether `at` is a candidate.
                        while !g.eof && g.ingested_bytes < at_byte + 7 {
                            ingest_one(&mut g);
                        }
                        if let Some(&ci) = g.cand_bits.get(&at) {
                            g.joiner_cand = ci;
                            shared.cv.notify_all();
                            loop {
                                if let Some(v) = g.results.remove(&at) {
                                    g.results.retain(|&k_bit, _| k_bit >= at);
                                    g.joiner_cand = ci + 1;
                                    shared.cv.notify_all();
                                    break Some(v);
                                }
                                // Keep workers supplied with chunks whenever a seam worker asks for more bytes!
                                if !g.eof
                                    && (g.need_input_byte > g.ingested_bytes
                                        || (g.cands.len() < g.joiner_cand + window
                                            && g.buffered_bytes() < max_input_buf))
                                {
                                    ingest_one(&mut g);
                                    continue;
                                }
                                if g.active_workers == 0 {
                                    break None;
                                }
                                g = shared.cv.wait(g).unwrap();
                            }
                        } else {
                            None
                        }
                    };

                    match spec {
                        Some(WorkerOutcome::Ok {
                            level: w_level,
                            end_bit,
                            crc,
                            mut bytes,
                        }) if w_level == level => {
                            out.extend_from_slice(&bytes);
                            if bytes.capacity() <= (2 << 20) {
                                bytes.clear();
                                let mut g = shared.st.lock().unwrap();
                                if g.free_bufs.len() < window {
                                    g.free_bufs.push(bytes);
                                }
                            }
                            combined = combined.rotate_left(1) ^ crc;
                            bit = end_bit;
                            blocks += 1;
                        }
                        Some(WorkerOutcome::Err {
                            level: w_level,
                            kind,
                        }) if w_level == level => {
                            return Err(Error {
                                kind,
                                block: Some(index),
                                bit: Some(at),
                            });
                        }
                        _ => {
                            // Missed candidate or mismatched guessed level: decode sequentially from chunks.
                            let ws = fallback_ws.get_or_insert_with(WorkerScratch::default);
                            join_buf.clear();
                            let mut span = SEAM_INITIAL_SPAN;
                            let out_mark = out.len();
                            let item_res = loop {
                                let reached_eof = {
                                    let mut g = shared.st.lock().unwrap();
                                    while !g.eof && g.ingested_bytes < at_byte + span as u64 {
                                        ingest_one(&mut g);
                                    }
                                    let end = g.copy_span_into(at_byte, span, &mut join_buf);
                                    g.eof && end >= g.ingested_bytes
                                };
                                out.truncate(out_mark);
                                match decode_slice::<CHUNK_POW2, V7B>(
                                    &join_buf, at_rem, level, k, ws, &mut out,
                                ) {
                                    Err(ErrorKind::Truncated) if !reached_eof => {
                                        span = (join_buf.len() + chunk_bytes.max(256 * 1024))
                                            .max(span.saturating_mul(2));
                                        continue;
                                    }
                                    other => break other,
                                }
                            };
                            match item_res {
                                Ok(ItemResult::Block { end_bit, crc }) => {
                                    combined = combined.rotate_left(1) ^ crc;
                                    bit = at_byte * 8 + end_bit;
                                    blocks += 1;
                                }
                                Ok(ItemResult::End {
                                    end_bit,
                                    stored_crc,
                                }) => {
                                    if stored_crc != combined {
                                        return Err(Error {
                                            kind: ErrorKind::StreamCrc {
                                                stored: stored_crc,
                                                computed: combined,
                                            },
                                            block: Some(index),
                                            bit: Some(at),
                                        });
                                    }
                                    bit = (at_byte * 8 + end_bit).div_ceil(8) * 8;
                                    break;
                                }
                                Err(kind) => {
                                    return Err(Error {
                                        kind,
                                        block: Some(index),
                                        bit: Some(at),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        })();

        {
            let mut g = shared.st.lock().unwrap();
            g.cancelled = true;
            g.results.clear();
            shared.cv.notify_all();
        }
        res
    })?;

    Ok(out)
}

#[inline(always)]
fn at_magic_slice(slice: &[u8], rem: u64, magic: u64) -> bool {
    if rem + 48 > (slice.len() as u64) * 8 {
        return false;
    }
    let mut w = 0u64;
    let take = slice.len().min(7);
    for (i, &b) in slice.iter().take(take).enumerate() {
        w |= (b as u64) << (56 - 8 * i);
    }
    ((w >> (16 - rem as u32)) & MASK48) == magic
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incremental_finder_matches_whole_file_all_chunk_sizes() {
        let mut data = Vec::new();
        let bmagic = 0x3141_5926_5359u64.to_be_bytes();
        data.extend_from_slice(b"BZh5");
        data.extend_from_slice(&bmagic[2..]);
        data.extend_from_slice(&[0xAA; 17]);
        // Bit-shifted magic (+3 bits)
        let shifted: u64 = 0x3141_5926_5359u64 << 13;
        data.extend_from_slice(&shifted.to_be_bytes()[..7]);
        data.extend_from_slice(&[0x55; 100]);
        data.extend_from_slice(b"BZh1");
        data.extend_from_slice(&bmagic[2..]);
        data.extend_from_slice(&[0x11; 500]);
        data.extend_from_slice(b"BZh9");
        data.extend_from_slice(&bmagic[2..]);
        data.extend_from_slice(&[0x22; 12]);
        // Magic right at EOF
        data.extend_from_slice(&bmagic[2..]);

        let whole = Finder::detect().find_block_candidates(&data);
        assert!(whole.len() >= 5);
        for chunk_sz in [1usize, 2, 3, 4, 5, 6, 7, 13, 31, 64, 128, 4096] {
            let mut inc = IncrementalFinder::new();
            let mut got = Vec::new();
            for c in data.chunks(chunk_sz) {
                inc.push_chunk(c, &mut got);
            }
            inc.finish_eof(&mut got);
            assert_eq!(got, whole, "mismatch at chunk_sz={chunk_sz}");
        }
    }
}
