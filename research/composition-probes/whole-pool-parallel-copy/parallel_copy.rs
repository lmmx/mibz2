//! Installed as a child of the shipped `pooled` module by stage.py.
#![forbid(unsafe_code)]

use super::{find_blocks, last_probe, Bits, Error, Fallback, Kernels, Pool, Walk};
use crate::{parallel, whole, ErrorKind};
use std::thread;

const MIN_INPUT: usize = 8 << 20;
const SAMPLES: usize = 16;
const SAMPLE: usize = 32 << 10;
const MAX_ADVANCE_BITS: u64 = (crate::stream::MAX_ITEM as u64 - (1 << 20)) * 8;

/// Amortise starting a pool over four projected admission windows. This hint
/// can only choose a decoder. It never establishes an offset or a valid block.
fn dense(data: &[u8]) -> bool {
    if data.len() < MIN_INPUT || !matches!(data, [b'B', b'Z', b'h', b'1'..=b'9', ..]) {
        return false;
    }
    let stride = data.len() / SAMPLES;
    let mut hits = Vec::with_capacity(parallel::POOL_WORKERS_FROM_TEN);
    for i in 0..SAMPLES {
        let start = i * stride;
        find_blocks(&data[start..start + SAMPLE], 0, SAMPLE, &mut hits);
        if hits.len() >= parallel::POOL_WORKERS_FROM_TEN {
            return true;
        }
    }
    false
}

fn workers_for(data: &[u8], threads: usize) -> Option<usize> {
    if threads < 10 || !dense(data) {
        return None;
    }
    parallel::pool_workers_here(threads, Kernels::detect())
}

/// Keep speculative parsing within the scanner's largest item view. A
/// corrupt length table can alternate updates without finishing a symbol.
/// Limit the reader before it starts, including on a false block candidate.
/// A prefix slice preserves the pool's absolute bit coordinates.
pub(super) fn item_bits(data: &[u8], bit: u64) -> Bits<'_> {
    let start = (bit / 8) as usize;
    let end = start
        .saturating_add(crate::stream::MAX_ITEM)
        .min(data.len());
    Bits::at(&data[..end], bit)
}

/// Keep even a stream filled with false magic from inflating the results
/// table. Scan in the finder's global probe coordinates, disjoint (from,to]
/// intervals. Every limit is a refusal to speculate, never a parse error.
fn candidates(data: &[u8], workers: usize) -> Option<Vec<u64>> {
    (data.len() as u64).checked_mul(8)?;
    let last = last_probe(data.len());
    let stripe = last.div_ceil(workers).div_ceil(4).max(1) * 4;
    thread::scope(|scope| {
        let mut parts = Vec::with_capacity(workers);
        for t in 0..workers {
            let mut from = (t * stripe).min(last);
            let to = ((t + 1) * stripe).min(last);
            parts.push(
                thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        let limit = 64 + (to - from) / 1024;
                        let mut cands = Vec::new();
                        while from < to {
                            let end = (from + (64 << 10)).min(to);
                            find_blocks(data, from, end, &mut cands);
                            if cands.len() > limit {
                                return None;
                            }
                            from = end;
                        }
                        Some(cands)
                    })
                    .ok()?,
            );
        }
        let mut out = Vec::new();
        for part in parts {
            out.extend(part.join().ok()??);
        }
        Some(out)
    })
}

/// Join workers even when the consumer unwinds or part of the team fails
/// to start. A worker can be waiting for the delivery frontier to advance.
struct Halt<'p, 'd>(&'p Pool<&'d [u8]>);

impl Drop for Halt<'_, '_> {
    fn drop(&mut self) {
        self.0.halt();
    }
}

fn assemble(data: &[u8], workers: usize, cands: Vec<u64>, shape: whole::Shape) -> Option<Vec<u8>> {
    let pool = Pool::from_candidates(data, workers, false, cands);
    let pool = &pool;
    let kernels = Kernels::detect();
    thread::scope(|s| {
        let _halt = Halt(pool);
        for worker in 0..workers {
            thread::Builder::new()
                .spawn_scoped(s, move || pool.worker(kernels, worker))
                .ok()?;
        }
        let mut walk = Walk::default();
        whole::assemble(shape, |spent| {
            if spent.capacity() != 0 {
                // Copiers finish out of order. This is a free buffer with
                // no known owner. The pool uses its shared LIFO (affinity
                // off), so never label it with the last delivered worker.
                pool.give_back(usize::MAX, spent);
            }
            let before = walk.bit;
            match walk.next(pool) {
                Ok(Some(done)) if done.end - before < MAX_ADVANCE_BITS => Some(Ok(done.bytes)),
                Ok(None) => None,
                // Preserve the stream scanner's 64 MiB item limit by refusing
                // even a near-limit advance. Cancel discards the partial Vec
                // without shrinking. No speculative error escapes to the API.
                Ok(Some(_)) | Err(Fallback) => Some(Err(Error::new(ErrorKind::Cancelled))),
            }
        })
        .ok()
    })
}

/// Both refusal and an invalid chain drop the entire speculation before the
/// real stream decoder runs. The boolean is solely for the experiment guard.
pub fn decode(data: &[u8], threads: usize) -> Result<(Vec<u8>, bool), Error> {
    if let Some(bytes) = workers_for(data, threads).and_then(|workers| {
        assemble(
            data,
            workers,
            candidates(data, workers)?,
            whole::Shape::for_input(data.len()),
        )
    }) {
        return Ok((bytes, true));
    }
    crate::decode_parallel(data, threads).map(|v| (v, false))
}

#[cfg(test)]
mod tests;
