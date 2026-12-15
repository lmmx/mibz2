//! Whole-output research arm for the compact-symbol pool. Each block is
//! inverted once. The planner determines its exact size, then the pool peels
//! its destination off the unassigned tail with `split_at_mut`. No output
//! page locks, materialised expanded blocks, or copies out of a ring.
//!
//! The scanner can return false candidates. Every speculative worker must
//! finish successfully and the walk must account for exactly every candidate,
//! stream marker, level, block CRC and combined CRC. Otherwise the caller
//! discards this destination and uses the production decoder.

use super::{header_level, read48, PAGE, WINDOW_PER_WORKER};
use crate::bits::Bits;
use crate::block::{self, CompactItem, Item, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC};
use crate::bwt::{InverseBwt, OpenCells};
use crate::pooled::{find_blocks, last_probe};
use crate::rle::{self, Expand, Run};
use crate::{crc, mtf, runs, Error, Kernels, Scratch};
use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Condvar, Mutex};

/// Use the ten physical cores of the target at most, including the
/// calling thread. Doubling pool workers on SMT lost in #3296.
const MAX_WORKERS: usize = 10;
/// Bound the speculative metadata even for hostile dense false magics.
const MAX_BLOCKS: usize = 16_384;
/// Only the research arm estimates space. A caller with storage supplies its
/// actual bound. The estimate is a capacity limit, never an output length.
const MAX_OUTPUT: usize = 1 << 30;
/// Budget one production assembly piece per block. The format's 900,000
/// rows limit the inverted input to RLE1, not the number of output bytes.
const PER_BLOCK: usize = 1 << 20;

/// Same disjoint probe intervals as `pooled::block_magics`. Check the
/// metadata limit every 64 KiB even inside an adversarial stripe, before a
/// list proportional to the entire input can be built. Include the caller.
fn candidates(data: &[u8], workers: usize) -> Option<Vec<u64>> {
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    let width = last.div_ceil(workers).div_ceil(4).max(1) * 4;
    let scan = |i: usize| {
        let mut v = Vec::new();
        let mut start = i * width;
        let stop = (start + width).min(last);
        while start < stop {
            let end = (start + (64 << 10)).min(stop);
            find_blocks(data, start, end, &mut v);
            if v.len() > MAX_BLOCKS {
                return None;
            }
            start = end;
        }
        Some(v)
    };
    std::thread::scope(|scope| {
        let mut parts = Vec::new();
        for i in 1..workers {
            parts.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || scan(i))
                    .ok()?,
            );
        }
        let mut bits = scan(0)?;
        for h in parts {
            let part = h.join().ok()??;
            if bits.len() + part.len() > MAX_BLOCKS {
                return None;
            }
            bits.extend(part);
        }
        Some(bits)
    })
}

#[derive(Default)]
struct Buffer {
    pre: Vec<u8>,
    runs: Vec<Run>,
}

#[derive(Clone, Copy)]
struct Plan {
    end: u64,
    level: u32,
    len: usize,
    crc: u32,
}

#[derive(Default)]
struct Decoder {
    scratch: Scratch<OpenCells>,
    scan: ScanScratch,
    syms: SymBuf,
}

/// Match the 64 MiB limit in stream::Scanner even for a Huffman table
/// padded with no-op steps. Include the byte containing the first bit.
/// A conservative refusal near the boundary defers to the stream decoder.
fn item_window(data: &[u8], bit: u64) -> &[u8] {
    let until = (bit / 8) as usize + (64 << 20);
    &data[..until.min(data.len())]
}

impl Decoder {
    /// The compact pool's scan and inversion, followed by #2835's RLE1 plan.
    /// The column path transfers its scratch allocation to the same buffer.
    fn plan(
        &mut self,
        data: &[u8],
        bit: u64,
        level: u32,
        buf: &mut Buffer,
        k: Kernels,
    ) -> Option<Plan> {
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
        if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            buf.pre.reserve(n.saturating_sub(buf.pre.len()));
            if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k) || buf.pre.len() != n {
                return None;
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
        Some(Plan {
            end: br.bit_pos(),
            level,
            len,
            crc: b.crc,
        })
    }
}

impl Buffer {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {
            let sum = !crc::update_with(!0, &self.pre, k);
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        let mut exp = Expand::new(&self.pre, &self.runs);
        let mut s = !0;
        for piece in dst.chunks_mut(PAGE) {
            if !exp.fill_next(piece) {
                return None;
            }
            s = crc::update_with(s, piece, k);
        }
        Some(!s)
    }
}

enum Work<'a> {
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
            if st.failed || i == st.pending.len() {
                return None;
            }
            if let Some(buf) = st.pending[i].take() {
                let plan = st.plans[i].expect("buffer accompanies its plan");
                if plan.len > st.tail.len() {
                    st.failed = true;
                    self.moved.notify_all();
                    return None;
                }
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

    fn worker(&self, data: &[u8], bits: &[u64], levels: &[u32], k: Kernels) -> Option<()> {
        let mut decoder = Decoder::default();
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
}

/// Walk in bit order after joining. Even a valid-looking false magic or an
/// extra candidate after the end must invalidate the speculative destination.
fn valid(data: &[u8], bits: &[u64], plans: &[Option<Plan>]) -> bool {
    let mut bit = 0u64;
    let mut next = 0;
    while bit / 8 < data.len() as u64 {
        let Some(after_header) = bit.checked_add(32) else {
            return false;
        };
        bit = after_header;
        let Some(level) = header_level(data, bit) else {
            return false;
        };
        let mut combined = 0u32;
        loop {
            match read48(data, bit) {
                Some(END_MAGIC) => {
                    let mut br = Bits::at(data, bit);
                    let Ok(Item::End(stored)) = block::read_item(&mut br, level, Vec::new()) else {
                        return false;
                    };
                    if br.overran()
                        || br.bit_pos().div_ceil(8) > data.len() as u64
                        || stored != combined
                    {
                        return false;
                    }
                    bit = br.bit_pos().div_ceil(8) * 8;
                    break;
                }
                Some(BLOCK_MAGIC) => {
                    let Some(Some(plan)) = plans.get(next) else {
                        return false;
                    };
                    if bits[next] != bit || plan.level != level || plan.end <= bit {
                        return false;
                    }
                    combined = combined.rotate_left(1) ^ plan.crc;
                    bit = plan.end;
                    next += 1;
                }
                _ => return false,
            }
        }
    }
    !data.is_empty() && bit / 8 == data.len() as u64 && next == bits.len()
}

fn place(data: &[u8], bits: &[u64], output: &mut [u8], workers: usize) -> Option<usize> {
    if bits.len() > MAX_BLOCKS {
        return None;
    }
    let workers = workers.clamp(1, MAX_WORKERS).min(bits.len().max(1));
    let mut level = 9;
    let levels: Vec<_> = bits
        .iter()
        .map(|&bit| {
            if let Some(l) = header_level(data, bit) {
                level = l;
            }
            level
        })
        .collect();
    let size = output.len();
    let pool = Pool {
        state: Mutex::new(State {
            next: 0,
            front: 0,
            tail: output,
            plans: vec![None; bits.len()],
            pending: (0..bits.len()).map(|_| None).collect(),
            free: Vec::new(),
            failed: false,
        }),
        moved: Condvar::new(),
        window: workers * WINDOW_PER_WORKER,
    };
    let k = Kernels::detect();
    let run = || {
        // Wake every waiter even when a speculative parse panics. No
        // reference to the destination survives the enclosing scope.
        if !matches!(
            catch_unwind(AssertUnwindSafe(|| pool.worker(data, bits, &levels, k))),
            Ok(Some(()))
        ) {
            pool.cancel();
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..workers {
            if std::thread::Builder::new()
                .spawn_scoped(scope, run)
                .is_err()
            {
                pool.cancel();
                return;
            }
        }
        run();
    });
    let st = pool.state.into_inner().ok()?;
    if st.failed || st.front != bits.len() || !valid(data, bits, &st.plans) {
        return None;
    }
    Some(size - st.tail.len())
}

/// Fill a caller-owned destination. Only the returned prefix is valid. On
/// `None` discard the whole attempt, including any bytes already written.
#[doc(hidden)]
pub fn try_decode_into(data: &[u8], dst: &mut [u8], workers: usize) -> Option<usize> {
    let workers = workers.clamp(1, MAX_WORKERS);
    place(data, &candidates(data, workers)?, dst, workers)
}

/// Whole-output research arm. The boolean records fallback to production.
/// The destination is initially zeroed (normally demand-paged on Linux).
/// Its length is only an estimate and cannot authorise any output access.
#[doc(hidden)]
pub fn decode_whole(data: &[u8], threads: usize, workers: usize) -> Result<(Vec<u8>, bool), Error> {
    let workers = workers.clamp(1, MAX_WORKERS);
    let Some(bits) = candidates(data, workers) else {
        return crate::decode_parallel(data, threads).map(|out| (out, true));
    };
    let cap = data
        .len()
        .saturating_mul(24)
        .min(bits.len().saturating_mul(PER_BLOCK))
        .min(MAX_OUTPUT);
    let mut dst = vec![0u8; cap];
    if let Some(n) = place(data, &bits, &mut dst, workers) {
        dst.truncate(n);
        dst.shrink_to_fit();
        return Ok((dst, false));
    }
    drop(dst);
    drop(bits);
    crate::decode_parallel(data, threads).map(|out| (out, true))
}

// Included by CI's `--features pooled-division --lib pooled` filter.
#[cfg(all(test, not(miri)))]
mod pooled_contiguous_tests {
    use super::*;
    use crate::placed::tests::{bzip2, text};
    use crate::pooled::block_magics;

    fn noise(len: usize) -> Vec<u8> {
        let mut seed = 0xa11c_e123_4567_89abu64;
        (0..len)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            })
            .collect()
    }

    fn direct(enc: &[u8], raw: &[u8], workers: usize, spare: usize) {
        let mut bytes = vec![0xad; 23 + raw.len() + spare + 11];
        let dst = &mut bytes[23..23 + raw.len() + spare];
        let n = try_decode_into(enc, dst, workers).expect("direct placement");
        assert_eq!(n, raw.len());
        assert_eq!(&dst[..n], raw);
        assert!(bytes[..23].iter().all(|&b| b == 0xad));
        assert!(bytes[23 + n..].iter().all(|&b| b == 0xad));
    }

    #[test]
    fn unaligned_item_limit_starts_with_its_first_byte() {
        let n = 64 << 20;
        let data = vec![0; n + 64];
        for bit in 32..40 {
            assert_eq!(item_window(&data, bit).len(), 4 + n);
        }
        assert_eq!(item_window(&data, 40).len(), 5 + n);
        assert_eq!(item_window(&data[..64], 39).len(), 64);
    }

    #[test]
    fn dense_magics_are_bounded_across_stripes_and_tiles() {
        let stream = b"1AY&SY".repeat(MAX_BLOCKS);
        for workers in [1, 2, MAX_WORKERS] {
            assert_eq!(
                candidates(&stream, workers).unwrap(),
                block_magics(&stream, workers)
            );
            assert!(candidates(&stream.repeat(2), workers).is_none());
        }
    }

    #[test]
    fn multiple_streams_and_routes() {
        let a = text(46_000);
        let b = noise(221_789);
        let mut enc = bzip2(&a, "-1");
        enc.extend(bzip2(&[], "-7"));
        enc.extend(bzip2(&b, "-2"));
        let want = [a, b].concat();
        assert_eq!(crate::decode_parallel(&enc, 3).unwrap(), want);
        for w in [0, 1, 2, 4, 9] {
            direct(&enc, &want, w, 0);
            direct(&enc, &want, w, 37);
            let (out, fallback) = decode_whole(&enc, 3, w).unwrap();
            assert_eq!(out, want);
            assert!(!fallback);
        }
    }

    #[test]
    fn one_block_can_expand_beyond_the_inverted_row_limit() {
        let mut raw = noise(120_000);
        raw.extend(vec![b'X'; 850_000]);
        let enc = bzip2(&raw, "-9");
        assert_eq!(candidates(&enc, 3).unwrap().len(), 1);
        assert!(raw.len() > 900_000);
        let (out, fallback) = decode_whole(&enc, 3, 3).unwrap();
        assert!(!fallback);
        assert!(out == raw);
    }

    #[test]
    fn runs_across_tiles_and_capacity_fallback() {
        let mut raw = vec![42; 5 * PAGE - 2];
        raw.extend_from_slice(b"xxxxyyyyy");
        raw.extend(vec![50; 5 * PAGE]);
        let enc = bzip2(&raw, "-1");
        direct(&enc, &raw, usize::MAX, 5);
        let mut short = vec![0; raw.len() - 1];
        assert_eq!(try_decode_into(&enc, &mut short, 3), None);
        let (out, fallback) = decode_whole(&enc, 3, 3).unwrap();
        assert_eq!(out, raw);
        assert!(fallback);
    }

    #[test]
    fn empty_streams_and_short_destinations() {
        let empty = bzip2(&[], "-9");
        direct(&empty, b"", 1, 0);
        direct(&empty.repeat(3), b"", 2, 55);
        let raw = text(18_000);
        let enc = bzip2(&raw, "-1");
        for capacity in [0, 1, PAGE - 1, raw.len() - 1] {
            let mut dst = vec![0; capacity];
            assert_eq!(try_decode_into(&enc, &mut dst, 3), None);
        }
    }

    #[test]
    fn speculative_candidates_cannot_escape_the_chain() {
        let raw = noise(215_050);
        let enc = bzip2(&raw, "-1");
        let mut dst = vec![0; raw.len() * 2];
        let mut bits = block_magics(&enc, 2);
        assert!(bits.len() >= 3);
        assert_eq!(place(&enc, &bits, &mut dst, 3), Some(raw.len()));
        assert_eq!(place(&enc, &bits[1..], &mut dst, 3), None);
        // A false candidate whose own decode and CRC both succeed.
        bits.insert(1, bits[0]);
        assert_eq!(place(&enc, &bits, &mut dst, 3), None);
        bits[1] = bits[0] + 97;
        assert_eq!(place(&enc, &bits, &mut dst, 3), None);
    }

    #[test]
    fn recovery_matches_error_kind_block_and_bit() {
        let enc = bzip2(&noise(4096), "-1");
        let mut probes = vec![vec![], b"xyz".to_vec(), b"BZh9".to_vec()];
        for end in [1, 3, 5, 11, enc.len() / 2, enc.len() - 1] {
            probes.push(enc[..end].to_vec());
        }
        let mut trailing = enc.clone();
        trailing.extend_from_slice(b"BZh");
        probes.push(trailing);
        for at in [10, 11, enc.len() - 2] {
            let mut damaged = enc.clone();
            damaged[at] ^= 0x40;
            assert_eq!(try_decode_into(&damaged, &mut [0; 4096], 2), None);
            probes.push(damaged);
        }
        for i in 0..40 {
            let mut damaged = enc.clone();
            damaged[(i * 277 + 71) % enc.len()] ^= 1 << (i % 8);
            probes.push(damaged);
        }
        for (i, data) in probes.iter().enumerate() {
            let want = crate::decode_parallel(data, 2);
            let got = decode_whole(data, 2, 2).map(|(out, _)| out);
            assert_eq!(got, want, "case {i}");
        }
    }
}
